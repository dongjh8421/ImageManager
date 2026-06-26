//! EXIF 读取器。
//!
//! 为浏览（信息叠加）与分类（日期 + 机型）提供 EXIF 数据。
//! 基于 `kamadak-exif`。RAW 文件无法通过容器读取 EXIF，回退到 rawler 内嵌预览。

use std::fs;
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::Path;

use rawler::decoders::{RawDecodeParams, RawMetadata};
use rawler::RawFile;

use super::error::{AppError, AppResult};
use super::models::ExifSummary;

/// EXIF 读取器。
pub trait ExifReader: Send + Sync {
    /// 读取一张图像的 EXIF 摘要。
    fn read(&self, path: &Path) -> AppResult<ExifSummary>;

    /// 批量读取（并行优化）。
    fn read_batch(&self, paths: &[&Path]) -> AppResult<Vec<ExifSummary>> {
        paths.iter().map(|p| self.read(p)).collect()
    }
}

/// 基于 kamadak-exif 的实现。
pub struct KamadakExifReader;

/// 从 EXIF 字段中安全提取字符串值。
fn exif_str(field: &exif::Field) -> Option<String> {
    let s = field
        .display_value()
        .to_string()
        .trim()
        .trim_matches('"')
        .to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// 规范化 EXIF 常见日期格式，便于前端/筛选统一按 YYYY-MM-DD 比较。
pub fn normalize_exif_datetime(value: &str) -> Option<String> {
    let value = value.trim().trim_matches('"');
    if value.len() < 10 {
        return None;
    }

    let mut normalized = value.to_string();
    let bytes = normalized.as_bytes();
    if bytes.get(4) == Some(&b':') && bytes.get(7) == Some(&b':') {
        normalized.replace_range(4..5, "-");
        normalized.replace_range(7..8, "-");
    }
    Some(normalized)
}

/// 从 EXIF 字段中安全提取数值。
fn exif_num<T: std::str::FromStr>(field: &exif::Field) -> Option<T> {
    field.display_value().to_string().trim().parse::<T>().ok()
}

/// 从 EXIF 字段中提取分数值。
fn exif_frac(field: &exif::Field) -> Option<f32> {
    if let exif::Value::Rational(ref v) = field.value {
        v.first().map(|r| r.to_f64() as f32)
    } else {
        exif_num::<f32>(field)
    }
}

impl ExifReader for KamadakExifReader {
    fn read(&self, path: &Path) -> AppResult<ExifSummary> {
        match self.read_via_kamadak(path) {
            Ok(summary) => Ok(summary),
            Err(_) => self.raw_fallback(path),
        }
    }
}

impl KamadakExifReader {
    /// 通过 kamadak-exif 的容器读取路径解析 EXIF（适用 JPEG/TIFF）。
    fn read_via_kamadak(&self, path: &Path) -> AppResult<ExifSummary> {
        let file = File::open(path).map_err(|e| AppError::Exif(format!("无法打开文件: {}", e)))?;
        let mut reader = BufReader::new(file);
        let exif_reader = exif::Reader::new();
        let exif = exif_reader
            .read_from_container(&mut reader)
            .map_err(|e| AppError::Exif(format!("EXIF 解析失败: {}", e)))?;

        let mut summary = ExifSummary::default();

        for field in exif.fields() {
            match field.tag {
                exif::Tag::DateTimeOriginal => {
                    summary.date_taken =
                        exif_str(field).and_then(|value| normalize_exif_datetime(&value));
                }
                exif::Tag::Model => {
                    summary.camera_model = exif_str(field);
                }
                exif::Tag::LensModel => {
                    summary.lens_model = exif_str(field);
                }
                exif::Tag::PixelXDimension => {
                    let w = exif_num::<u32>(field);
                    summary.dimensions = match (w, summary.dimensions) {
                        (Some(w), Some((_, h))) => Some((w, h)),
                        (Some(w), None) => Some((w, 0)),
                        _ => None,
                    };
                }
                exif::Tag::PixelYDimension => {
                    let h = exif_num::<u32>(field);
                    summary.dimensions = match (h, summary.dimensions) {
                        (Some(h), Some((w, _))) => Some((w, h)),
                        (Some(h), None) => Some((0, h)),
                        _ => None,
                    };
                }
                exif::Tag::ISOSpeed => {
                    summary.iso = exif_num::<u32>(field);
                }
                exif::Tag::FNumber => {
                    summary.aperture = exif_frac(field);
                }
                exif::Tag::ExposureTime => {
                    if let exif::Value::Rational(ref v) = field.value {
                        if let Some(r) = v.first() {
                            summary.shutter_speed =
                                Some(format!("1/{}", (1.0 / r.to_f64()) as u32));
                        }
                    }
                }
                exif::Tag::FocalLength => {
                    summary.focal_length = exif_frac(field);
                }
                _ => {}
            }
        }

        // 如果 PixelXDimension/PixelYDimension 没取到，尝试用图片本身的尺寸
        if summary.dimensions.is_none() || summary.dimensions == Some((0, 0)) {
            if let Ok((w, h)) = image::image_dimensions(path) {
                summary.dimensions = Some((w, h));
            }
        }

        Ok(summary)
    }

    /// RAW 回退：提取内嵌 JPEG 字节 → kamadak-exif 解析完整 EXIF。
    fn raw_fallback(&self, path: &Path) -> AppResult<ExifSummary> {
        if let Some(summary) = read_rawler_metadata(path) {
            return Ok(summary);
        }

        if let Some(jpeg_bytes) = extract_largest_embedded_jpeg(path) {
            let mut cursor = Cursor::new(&jpeg_bytes);
            let exif_reader = exif::Reader::new();
            if let Ok(exif) = exif_reader.read_from_container(&mut cursor) {
                let mut summary = ExifSummary::default();
                for field in exif.fields() {
                    match field.tag {
                        exif::Tag::DateTimeOriginal => {
                            summary.date_taken =
                                exif_str(field).and_then(|v| normalize_exif_datetime(&v));
                        }
                        exif::Tag::Model => {
                            summary.camera_model = exif_str(field);
                        }
                        exif::Tag::LensModel => {
                            summary.lens_model = exif_str(field);
                        }
                        exif::Tag::PixelXDimension => {
                            let w = exif_num::<u32>(field);
                            summary.dimensions = match (w, summary.dimensions) {
                                (Some(w), Some((_, h))) => Some((w, h)),
                                (Some(w), None) => Some((w, 0)),
                                _ => None,
                            };
                        }
                        exif::Tag::PixelYDimension => {
                            let h = exif_num::<u32>(field);
                            summary.dimensions = match (h, summary.dimensions) {
                                (Some(h), Some((w, _))) => Some((w, h)),
                                (Some(h), None) => Some((0, h)),
                                _ => None,
                            };
                        }
                        exif::Tag::ISOSpeed => summary.iso = exif_num::<u32>(field),
                        exif::Tag::FNumber => summary.aperture = exif_frac(field),
                        exif::Tag::ExposureTime => {
                            if let exif::Value::Rational(ref v) = field.value {
                                if let Some(r) = v.first() {
                                    summary.shutter_speed =
                                        Some(format!("1/{}", (1.0 / r.to_f64()) as u32));
                                }
                            }
                        }
                        exif::Tag::FocalLength => summary.focal_length = exif_frac(field),
                        _ => {}
                    }
                }
                if summary.dimensions.is_none() || summary.dimensions == Some((0, 0)) {
                    if let Ok((w, h)) = image::image_dimensions(path) {
                        summary.dimensions = Some((w, h));
                    }
                }
                return Ok(summary);
            }
        }
        let mut summary = ExifSummary::default();
        if let Ok((w, h)) = image::image_dimensions(path) {
            summary.dimensions = Some((w, h));
        }
        Ok(summary)
    }
}

fn rational_to_f32(r: &rawler::formats::tiff::Rational) -> f32 {
    r.n as f32 / r.d.max(1) as f32
}

fn rational_to_shutter(r: &rawler::formats::tiff::Rational) -> Option<String> {
    let secs = rational_to_f32(r);
    if secs <= 0.0 {
        return None;
    }
    if secs < 1.0 {
        Some(format!("1/{}", (1.0 / secs).round() as u32))
    } else {
        Some(format!("{secs:.1}s"))
    }
}

fn summary_from_raw_metadata(meta: RawMetadata, width: Option<u32>, height: Option<u32>) -> ExifSummary {
    let exif = meta.exif;
    let camera_model = match (meta.make.trim(), meta.model.trim()) {
        ("", "") => None,
        ("", model) => Some(model.to_string()),
        (make, "") => Some(make.to_string()),
        (make, model) if model.to_lowercase().contains(&make.to_lowercase()) => Some(model.to_string()),
        (make, model) => Some(format!("{make} {model}")),
    };

    ExifSummary {
        date_taken: exif
            .date_time_original
            .or(exif.create_date)
            .or(exif.modify_date)
            .and_then(|value| normalize_exif_datetime(&value)),
        camera_model,
        lens_model: exif.lens_model.or_else(|| meta.lens.map(|lens| lens.lens_model)),
        dimensions: width.zip(height),
        iso: exif
            .iso_speed
            .or(exif.recommended_exposure_index)
            .or_else(|| exif.iso_speed_ratings.map(u32::from)),
        aperture: exif.fnumber.as_ref().map(rational_to_f32),
        shutter_speed: exif.exposure_time.as_ref().and_then(rational_to_shutter),
        focal_length: exif.focal_length.as_ref().map(rational_to_f32),
    }
}

pub fn read_rawler_metadata(path: &Path) -> Option<ExifSummary> {
    let file = File::open(path).ok()?;
    let mut rawfile = RawFile::new(path, BufReader::new(file));
    let decoder = rawler::get_decoder(&mut rawfile).ok()?;
    let meta = decoder
        .raw_metadata(&mut rawfile, RawDecodeParams::default())
        .ok()?;

    // `raw_metadata` is cheap and reliable for RAF/RWL. Dimensions are only available after
    // raw decode in rawler 0.6, so decode them opportunistically and keep metadata if it fails.
    let dims = rawler::decode_file(path)
        .ok()
        .map(|raw| (raw.width as u32, raw.height as u32));
    Some(summary_from_raw_metadata(
        meta,
        dims.map(|(w, _)| w),
        dims.map(|(_, h)| h),
    ))
}

/// 从 RAW 文件中扫描并提取最大的内嵌 JPEG 原始字节（不解码）。
fn extract_largest_embedded_jpeg(path: &Path) -> Option<Vec<u8>> {
    let data = fs::read(path).ok()?;
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    while i + 1 < data.len() {
        if data[i] == 0xff && data[i + 1] == 0xd8 {
            let start = i;
            let mut j = i + 2;
            let mut found = false;
            while j + 1 < data.len() {
                if data[j] == 0xff && data[j + 1] == 0xd9 {
                    ranges.push((start, j + 2));
                    i = j + 2;
                    found = true;
                    break;
                }
                j += 1;
            }
            if !found {
                break;
            }
        } else {
            i += 1;
        }
    }
    ranges.sort_by_key(|(s, e)| std::cmp::Reverse(e.saturating_sub(*s)));
    ranges
        .into_iter()
        .filter(|(s, e)| e.saturating_sub(*s) > 1024)
        .map(|(s, e)| data[s..e].to_vec())
        .next()
}
