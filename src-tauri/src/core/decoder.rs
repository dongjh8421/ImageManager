//! 图像解码接口。
//!
//! 分两类后端：RAW 解码（`rawler`/dnglab）与普通位图解码（`image`）。
//! 解码器面向缩略图生成与大图预览，需求 §2.3：RAW 解码异步、不阻塞 UI。
//!
//! RAW 走双路径：
//! 1. 快速路径 `full_image()` —— 提取相机内嵌的全尺寸 JPEG 预览。富士 GFX 一亿像素
//!    内嵌接近全分辨率 JPEG，秒开、零 demosaic，是缩略图/大图预览的默认路径。
//! 2. 精确路径 `develop_rgb_image()` —— 真正 demosaic（支持富士压缩/X-Trans），
//!    仅在没有内嵌预览时兜底。
//!
//! 注意：rawler 内部依赖 image 0.24，其返回的 `DynamicImage` 与本项目的 image 0.25
//! 类型不互通。所有跨界数据都降到原始 RGBA `Vec<u8>` 缓冲来传递。

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use rawler::imgop::develop::RawDevelop;
use rawler::RawFile;

use super::error::{AppError, AppResult};

/// 解码产物：原始 RGBA 像素缓冲（供缩略图缩放或大图显示）。
#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    /// RGBA8 像素数据，长度 = width * height * 4。
    pub rgba: Vec<u8>,
}

fn resize_to_max_edge(img: image::DynamicImage, max_edge: u32) -> image::DynamicImage {
    if max_edge == 0 || (img.width() <= max_edge && img.height() <= max_edge) {
        return img;
    }

    let (w, h) = (img.width(), img.height());
    let (nw, nh) = if w >= h {
        (
            max_edge,
            (h as f64 * max_edge as f64 / w as f64).round().max(1.0) as u32,
        )
    } else {
        (
            (w as f64 * max_edge as f64 / h as f64).round().max(1.0) as u32,
            max_edge,
        )
    };
    img.resize(nw, nh, image::imageops::FilterType::Triangle)
}

fn decoded_from_dynamic(img: image::DynamicImage) -> DecodedImage {
    let rgba = img.to_rgba8();
    DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

/// 用 rawler 提取相机内嵌的全尺寸预览（快速路径）。
///
/// rawler 的 `full_image()` 比手写扫描 JPEG 标记更可靠，能正确处理富士等厂商的
/// 非标内嵌预览。返回的是 image 0.24 的 `DynamicImage`，这里立即降到 RGBA 缓冲，
/// 不让 0.24 类型逃逸出本函数。
fn rawler_embedded_full(path: &Path) -> Option<DecodedImage> {
    let file = File::open(path).ok()?;
    let mut rawfile = RawFile::new(path, BufReader::new(file));
    let decoder = rawler::get_decoder(&mut rawfile).ok()?;
    // full_image -> Result<Option<DynamicImage>>：两层都要解开。
    let dynimg = decoder.full_image(&mut rawfile).ok().flatten()?;
    let rgba = dynimg.into_rgba8(); // image 0.24 RgbaImage（inherent 方法，无需 0.24 trait）
    let (w, h) = (rgba.width(), rgba.height());
    Some(DecodedImage {
        width: w,
        height: h,
        rgba: rgba.into_raw(),
    })
}

/// 用 rawler demosaic 真正展开 RAW（精确路径，较慢，仅在无内嵌预览时兜底）。
fn rawler_develop(path: &Path) -> AppResult<DecodedImage> {
    let raw = rawler::decode_file(path)
        .map_err(|e| AppError::Decode(format!("RAW 解码失败 {}: {}", path.display(), e)))?;
    // develop_intermediate 跑完整 pipeline（去马赛克/白平衡/sRGB），
    // 再用 to_dynamic_image 转成 image 0.24 的 DynamicImage。
    let intermediate = RawDevelop::default()
        .develop_intermediate(&raw)
        .map_err(|e| AppError::Decode(format!("RAW demosaic 失败 {}: {}", path.display(), e)))?;
    let dynimg = intermediate
        .to_dynamic_image()
        .ok_or_else(|| AppError::Decode(format!("RAW 转图像失败: {}", path.display())))?;
    let rgba = dynimg.into_rgba8(); // image 0.24，降到 RGBA 缓冲传出
    let (w, h) = (rgba.width(), rgba.height());
    Ok(DecodedImage {
        width: w,
        height: h,
        rgba: rgba.into_raw(),
    })
}

/// 解出一张 RAW 的完整位图：先用内嵌全尺寸预览，没有再 demosaic。
fn raw_decode_full(path: &Path) -> AppResult<DecodedImage> {
    if let Some(decoded) = rawler_embedded_full(path) {
        return Ok(decoded);
    }
    rawler_develop(path)
}

/// 通用图像解码器。
pub trait ImageDecoder: Send + Sync {
    /// 是否能解码该扩展名。
    fn supports(&self, ext: &str) -> bool;

    /// 解码到内存像素缓冲。
    fn decode(&self, path: &Path) -> AppResult<DecodedImage>;

    /// 仅解码到指定最大边长（缩略图优化路径，可利用 RAW 内嵌预览）。
    /// 默认退回全尺寸解码。
    fn decode_scaled(&self, path: &Path, max_edge: u32) -> AppResult<DecodedImage> {
        let img = self.decode(path)?;
        let (w, h) = (img.width, img.height);
        if w <= max_edge && h <= max_edge {
            return Ok(img);
        }
        let rgba = image::RgbaImage::from_raw(img.width, img.height, img.rgba)
            .ok_or_else(|| AppError::Decode(format!("缩放 RGBA 数据损坏: {}", path.display())))?;
        Ok(decoded_from_dynamic(resize_to_max_edge(
            image::DynamicImage::ImageRgba8(rgba),
            max_edge,
        )))
    }
}

/// RAW 解码器（基于 `rawler`/dnglab，内嵌预览优先 + demosaic 兜底）。
pub struct RawDecoder;

impl ImageDecoder for RawDecoder {
    fn supports(&self, ext: &str) -> bool {
        let ext = ext.trim_start_matches('.').to_lowercase();
        matches!(
            ext.as_str(),
            "cr2" | "cr3" | "nef" | "arw" | "dng" | "orf" | "raf" | "rw2" | "rwl" | "pef" | "srw"
        )
    }

    fn decode(&self, path: &Path) -> AppResult<DecodedImage> {
        raw_decode_full(path)
    }

    fn decode_scaled(&self, path: &Path, max_edge: u32) -> AppResult<DecodedImage> {
        let decoded = raw_decode_full(path)?;
        if max_edge == 0 || (decoded.width <= max_edge && decoded.height <= max_edge) {
            return Ok(decoded);
        }
        let rgba = image::RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba)
            .ok_or_else(|| AppError::Decode(format!("RAW RGBA 数据损坏: {}", path.display())))?;
        Ok(decoded_from_dynamic(resize_to_max_edge(
            image::DynamicImage::ImageRgba8(rgba),
            max_edge,
        )))
    }
}

/// 普通位图解码器（基于 `image`：JPEG/PNG/WebP/BMP/TIFF）。
pub struct BitmapDecoder;

impl ImageDecoder for BitmapDecoder {
    fn supports(&self, ext: &str) -> bool {
        let ext = ext.trim_start_matches('.').to_lowercase();
        matches!(
            ext.as_str(),
            "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tiff" | "tif"
        )
    }

    fn decode(&self, path: &Path) -> AppResult<DecodedImage> {
        let img = image::open(path)
            .map_err(|e| AppError::Decode(format!("无法解码 {}: {}", path.display(), e)))?;
        let rgba = img.to_rgba8();
        Ok(DecodedImage {
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
        })
    }

    fn decode_scaled(&self, path: &Path, max_edge: u32) -> AppResult<DecodedImage> {
        let img = image::open(path)
            .map_err(|e| AppError::Decode(format!("无法解码 {}: {}", path.display(), e)))?;
        Ok(decoded_from_dynamic(resize_to_max_edge(img, max_edge)))
    }
}

/// 解码器调度：按扩展名选择合适的后端。
pub struct DecoderRegistry {
    decoders: Vec<Box<dyn ImageDecoder>>,
}

impl DecoderRegistry {
    /// 构造并注册默认解码器（RAW + 位图）。
    pub fn with_defaults() -> Self {
        Self {
            decoders: vec![Box::new(RawDecoder), Box::new(BitmapDecoder)],
        }
    }

    /// 追加自定义解码器。
    pub fn register(&mut self, decoder: Box<dyn ImageDecoder>) {
        self.decoders.push(decoder);
    }

    /// 选择能处理该扩展名的解码器。
    pub fn pick(&self, ext: &str) -> Option<&dyn ImageDecoder> {
        self.decoders
            .iter()
            .find(|d| d.supports(ext))
            .map(|d| d.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_to_max_edge_preserves_aspect_ratio() {
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::new(4000, 1000));

        let resized = resize_to_max_edge(img, 1200);

        assert_eq!(resized.width(), 1200);
        assert_eq!(resized.height(), 300);
    }

    #[test]
    fn raw_decoder_rejects_non_raw_bytes() {
        // 一个内容其实是 JPEG 的假 .raf：rawler 不会把它当成合法 RAW，
        // 既没有可提取的内嵌预览，也无法 demosaic，应返回错误（而非误判）。
        let path = std::env::temp_dir().join("imagemanager-fake-decoder-test.raf");
        let bytes = {
            let mut buf = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image::RgbaImage::new(8, 8))
                .write_to(&mut buf, image::ImageFormat::Jpeg)
                .unwrap();
            buf.into_inner()
        };
        std::fs::write(&path, bytes).unwrap();

        let result = RawDecoder.decode_scaled(&path, 256);

        std::fs::remove_file(&path).ok();
        assert!(result.is_err());
    }
}
