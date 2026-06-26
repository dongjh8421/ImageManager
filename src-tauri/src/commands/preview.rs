//! 预览相关命令：目录扫描、缩略图、EXIF、大图解码。

use std::path::PathBuf;

use tauri::State;

use crate::core::error::AppResult;
use crate::core::models::{BrowseQuery, ExifSummary, ImageItem, Thumbnail, VideoMeta};
use crate::core::pyramid::{self, PyramidInfo};
use crate::state::AppState;

/// 扫描目录并返回筛选 + 排序后的图像列表（驱动缩略图网格）。
#[tauri::command]
pub async fn browse_directory(
    state: State<'_, AppState>,
    query: BrowseQuery,
) -> AppResult<Vec<ImageItem>> {
    state.scanner.scan(&query)
}

/// 获取单张缩略图（命中缓存或现场生成，§2.1.4）。
#[tauri::command]
pub async fn get_thumbnail(state: State<'_, AppState>, path: String) -> AppResult<Thumbnail> {
    let source = std::path::PathBuf::from(&path);
    // 先尝试缓存
    if let Ok(Some(cached)) = state.thumbnail_cache.peek(&source) {
        return Ok(cached);
    }
    // 缓存未命中，现场生成
    state.thumbnail_cache.get_or_generate(&source)
}

/// 读取单张图像的完整 EXIF（灯箱侧栏）。
#[tauri::command]
pub async fn get_exif(state: State<'_, AppState>, path: String) -> AppResult<ExifSummary> {
    state.exif.read(&std::path::PathBuf::from(&path))
}

/// 读取视频元数据（灯箱侧栏：时长/编码/帧率/录制时间等）。
#[tauri::command]
pub async fn get_video_metadata(state: State<'_, AppState>, path: String) -> AppResult<VideoMeta> {
    state.video.read_metadata(&std::path::PathBuf::from(&path))
}

/// 解码大图用于灯箱预览（返回 JPEG 编码字节，浏览器可直接显示）。
/// 仅图片使用；视频由前端原生 `<video>` 直接播放。
#[tauri::command]
pub async fn get_preview_image(
    state: State<'_, AppState>,
    path: String,
    max_edge: u32,
) -> AppResult<Vec<u8>> {
    // 限制最大解码边长，防止超大图像（如一亿像素）在浏览器端消耗过多 GPU 内存。
    // 超过 8192 会超出浏览器纹理上限，导致缩放时画面抽搐。
    const MAX_PREVIEW_EDGE: u32 = 8192;
    let max_edge = if max_edge == 0 || max_edge > MAX_PREVIEW_EDGE {
        MAX_PREVIEW_EDGE
    } else {
        max_edge
    };

    let source = PathBuf::from(&path);
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if let Some(decoder) = state.decoders.pick(&ext) {
        let decoded = decoder.decode_scaled(&source, max_edge)?;
        // 将 RGBA 编码为 JPEG 返回给前端
        let img = image::RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba)
            .ok_or_else(|| {
                crate::core::error::AppError::Decode(format!("预览 RGBA 数据损坏: {}", path))
            })?;
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 95);
        encoder
            .encode_image(&image::DynamicImage::ImageRgba8(img))
            .map_err(|e| {
                crate::core::error::AppError::Decode(format!("预览 JPEG 编码失败: {}", e))
            })?;
        Ok(buf.into_inner())
    } else {
        Err(crate::core::error::AppError::UnsupportedFormat(format!(
            "不支持预览: {}",
            path
        )))
    }
}

/// 把视频转码为浏览器可直接播放的 H.264 MP4，返回输出文件的绝对路径。
///
/// 前端在原生 `<video>` 无法播放某编码（典型：Windows WebView2 不支持 H.265/HEVC）
/// 时调用，拿到返回路径后用 `convertFileSrc` 播放转码结果。同源文件只转一次（缓存）。
#[tauri::command]
pub async fn transcode_video(state: State<'_, AppState>, path: String) -> AppResult<String> {
    let source = PathBuf::from(&path);
    let out_dir = state.cache_dir.join("transcoded");
    let out = state.video.transcode_to_h264(&source, &out_dir)?;
    Ok(out.to_string_lossy().into_owned())
}

/// 确保瓦片金字塔已生成（模块 B）。
///
/// 前端 OpenSeadragon 通过 `getTileUrl` 按需加载瓦片，实现一亿像素图像的 1:1 查看。
/// 首次调用解码+切瓦片（几秒），后续秒开（磁盘缓存命中）。
#[tauri::command]
pub async fn ensure_pyramid(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<PyramidInfo> {
    let source = PathBuf::from(&path);
    pyramid::ensure_pyramid(&source, &state.decoders, &state.cache_dir)
}

/// 打开独立原生灯箱进程（替代 WebView 渲染）。
/// viewer 在自己的主线程运行 winit，避免与 Tauri 主事件循环互相干扰。
#[tauri::command]
pub async fn open_native_lightbox(path: String) -> AppResult<()> {
    let viewer = viewer_executable()?;
    std::process::Command::new(viewer)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| crate::core::error::AppError::Other(format!("启动原生查看器失败: {e}")))
}

fn viewer_executable() -> AppResult<PathBuf> {
    let exe = std::env::current_exe()
        .map_err(|e| crate::core::error::AppError::Other(format!("无法定位当前程序: {e}")))?;
    let dir = exe
        .parent()
        .ok_or_else(|| crate::core::error::AppError::Other("无法定位程序目录".to_string()))?;
    let candidate = dir.join(if cfg!(windows) {
        "imagemanager-viewer.exe"
    } else {
        "imagemanager-viewer"
    });
    if candidate.exists() {
        return Ok(candidate);
    }

    #[cfg(debug_assertions)]
    {
        let debug_candidate = dir.join("deps").join(if cfg!(windows) {
            "imagemanager-viewer.exe"
        } else {
            "imagemanager-viewer"
        });
        if debug_candidate.exists() {
            return Ok(debug_candidate);
        }
    }

    Err(crate::core::error::AppError::Other(format!(
        "找不到原生查看器: {}",
        candidate.display()
    )))
}
