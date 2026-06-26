//! DZI 瓦片金字塔生成器（模块 B）。
//!
//! 将全尺寸位图按 256px 切块，生成多层 LOD，供 OpenSeadragon 按需加载，
//! 彻底替代 CSS 降采样止血方案，实现一亿像素图像的 1:1 查看。
//!
//! 约定：
//! - Level 0 = 原图分辨率（OpenSeadragon 标准）
//! - 每降一层尺寸减半（Triangle 重采样）
//! - 瓦片 256×256，无 overlap（简化 DZI）
//! - 缓存到 `cache_dir/tiles/{path_hash}/`，元数据写 `pyramid.json`

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::decoder::DecoderRegistry;
use super::error::{AppError, AppResult};

/// 金字塔元信息（返回给前端）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PyramidInfo {
    /// 瓦片目录绝对路径，前端用 `convertFileSrc` 拼 URL。
    pub tiles_dir: String,
    /// 原图宽。
    pub width: u32,
    /// 原图高。
    pub height: u32,
    /// 瓦片尺寸（px）。
    pub tile_size: u32,
    /// 最大层级（即原图层级，对应 OpenSeadragon getTileUrl 的 level）。
    pub max_level: u32,
}

/// 确保金字塔已生成（已缓存则直接返回元信息，未缓存则解码+切瓦片）。
pub fn ensure_pyramid(
    source_path: &Path,
    decoders: &DecoderRegistry,
    cache_dir: &Path,
) -> AppResult<PyramidInfo> {
    // 基于路径哈希的缓存目录
    let mut hasher = DefaultHasher::new();
    source_path.to_string_lossy().hash(&mut hasher);
    let hash = format!("{:016x}", hasher.finish());
    let tiles_dir = cache_dir.join("tiles").join(&hash);
    let meta_path = tiles_dir.join("pyramid.json");

    // 已缓存：直接读元信息返回
    if meta_path.exists() {
        let json = std::fs::read_to_string(&meta_path)
            .map_err(|e| AppError::Cache(format!("读取金字塔元数据失败: {e}")))?;
        return serde_json::from_str(&json)
            .map_err(|e| AppError::Cache(format!("解析金字塔元数据失败: {e}")));
    }

    // 解码全尺寸（绕过 MAX_PREVIEW_EDGE 上限，瓦片金字塔本身就是大图解决方案）
    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let decoder = decoders
        .pick(&ext)
        .ok_or_else(|| AppError::UnsupportedFormat(format!("无法解码: {ext}")))?;
    let decoded = decoder.decode(source_path)?;
    let (w, h) = (decoded.width, decoded.height);
    let max_dim = w.max(h);

    let img = image::RgbaImage::from_raw(w, h, decoded.rgba).ok_or_else(|| {
        AppError::Decode(format!("金字塔 RGBA 数据损坏: {}", source_path.display()))
    })?;
    let dyn_img = image::DynamicImage::ImageRgba8(img);

    let tile_size: u32 = 256;
    // OpenSeadragon 约定：level 0 = 最小瓦片(1x1), max_level = 原图分辨率。
    let max_level = (max_dim as f64).log2().floor() as u32;

    std::fs::create_dir_all(&tiles_dir)
        .map_err(|e| AppError::Cache(format!("创建瓦片目录失败: {e}")))?;

    // 逐层生成瓦片：level 0 最小 → max_level 原图
    for level in 0..=max_level {
        let scale = 1.0f64 / (1u64 << (max_level - level)) as f64;
        let lw = ((w as f64 * scale).ceil() as u32).max(1);
        let lh = ((h as f64 * scale).ceil() as u32).max(1);

        let level_img = if level == max_level {
            dyn_img.clone()
        } else {
            dyn_img.resize_exact(lw, lh, image::imageops::FilterType::Triangle)
        };

        let cols = (lw + tile_size - 1) / tile_size;
        let rows = (lh + tile_size - 1) / tile_size;
        let level_dir = tiles_dir.join(level.to_string());
        std::fs::create_dir_all(&level_dir)
            .map_err(|e| AppError::Cache(format!("创建层级目录失败: {e}")))?;

        for row in 0..rows {
            for col in 0..cols {
                let x = col * tile_size;
                let y = row * tile_size;
                let tw = tile_size.min(lw.saturating_sub(x));
                let th = tile_size.min(lh.saturating_sub(y));
                let tile = level_img.crop_imm(x, y, tw, th);
                let tile_path = level_dir.join(format!("{col}_{row}.jpg"));
                tile
                    .save(&tile_path)
                    .map_err(|e| AppError::Cache(format!("瓦片写入失败 {tile_path:?}: {e}")))?;
            }
        }
    }

    let info = PyramidInfo {
        tiles_dir: tiles_dir.to_string_lossy().into_owned(),
        width: w,
        height: h,
        tile_size,
        max_level,
    };

    // 写元数据文件（下次秒开）
    let json = serde_json::to_string(&info)
        .map_err(|e| AppError::Cache(format!("序列化金字塔元数据失败: {e}")))?;
    std::fs::write(&meta_path, json)
        .map_err(|e| AppError::Cache(format!("写入金字塔元数据失败: {e}")))?;

    Ok(info)
}
