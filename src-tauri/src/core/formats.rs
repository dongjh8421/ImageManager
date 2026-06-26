//! 图像 / 视频格式定义与归类。
//!
//! 框架按需求文档 §2.1.1 将扩展名分为四大类，并在分类逻辑中统一区分
//! `RAW / 非RAW / 视频`（需求文档 §6 决策：大类分这三种）。

use serde::{Deserialize, Serialize};

/// 格式所属的大类（用于 UI 筛选分组与显示）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatCategory {
    /// 原始 RAW 格式（各品牌相机）。
    Raw,
    /// 通用压缩位图（JPEG/PNG/WebP/BMP/TIFF）。
    Compressed,
    /// 新型压缩格式（HEIC/HEIF/AVIF）。
    Modern,
    /// 视频（MP4/MOV/...）。
    Video,
    /// 用户自定义扩展名（预留）。
    Custom,
}

impl FormatCategory {
    /// 是否属于 RAW 大类。
    pub fn is_raw(self) -> bool {
        matches!(self, FormatCategory::Raw)
    }

    /// 是否为视频大类。
    pub fn is_video(self) -> bool {
        matches!(self, FormatCategory::Video)
    }

    /// 该格式对应的媒体种类（图片 / 视频），供 UI 选择查看器或播放器。
    pub fn media_kind(self) -> MediaKind {
        match self {
            FormatCategory::Video => MediaKind::Video,
            _ => MediaKind::Image,
        }
    }

    /// 分类时的顶层大类目录名（§2.2.1）：`RAW` / `非RAW` / `视频`。
    pub fn top_level_dir(self) -> &'static str {
        match self {
            FormatCategory::Raw => "RAW",
            FormatCategory::Video => "视频",
            _ => "非RAW",
        }
    }
}

/// 媒体种类：决定预览走图片查看器还是视频播放器。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Image,
    Video,
}

/// 内置 RAW 扩展名（小写，不含点）。
pub const RAW_EXTENSIONS: &[&str] = &[
    "cr2", "cr3", "nef", "arw", "dng", "orf", "raf", "rw2", "rwl", "pef", "srw",
];

/// 内置压缩位图扩展名。
pub const COMPRESSED_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp", "tiff", "tif"];

/// 内置新型格式扩展名。
pub const MODERN_EXTENSIONS: &[&str] = &["heic", "heif", "avif"];

/// 内置视频扩展名（§2.1.1）。
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "m4v", "avi", "mkv", "webm", "wmv", "flv", "mpg", "mpeg", "3gp", "mts", "m2ts",
];

/// 注册表：统一管理受支持扩展名 → 大类的映射，并支持运行时扩展（§2.1.1 其他）。
#[derive(Debug, Clone)]
pub struct FormatRegistry {
    /// 扩展名（小写）→ 大类的映射。
    mapping: std::collections::HashMap<String, FormatCategory>,
    /// 用户自定义扩展名（维护一份独立列表以便列举）。
    custom_extensions: Vec<String>,
}

impl FormatRegistry {
    /// 使用内置扩展名构造。
    pub fn new() -> Self {
        let mut mapping = std::collections::HashMap::new();
        for &ext in RAW_EXTENSIONS {
            mapping.insert(ext.to_string(), FormatCategory::Raw);
        }
        for &ext in COMPRESSED_EXTENSIONS {
            mapping.insert(ext.to_string(), FormatCategory::Compressed);
        }
        for &ext in MODERN_EXTENSIONS {
            mapping.insert(ext.to_string(), FormatCategory::Modern);
        }
        for &ext in VIDEO_EXTENSIONS {
            mapping.insert(ext.to_string(), FormatCategory::Video);
        }
        Self {
            mapping,
            custom_extensions: Vec::new(),
        }
    }

    /// 注册自定义扩展名（§2.1.1「其他 — 可扩展配置」）。
    pub fn register_custom(&mut self, ext: &str) {
        let ext = ext.trim_start_matches('.').to_lowercase();
        if !ext.is_empty() && !self.mapping.contains_key(&ext) {
            self.mapping.insert(ext.clone(), FormatCategory::Custom);
            self.custom_extensions.push(ext);
        }
    }

    /// 判断扩展名是否受支持。
    pub fn is_supported(&self, ext: &str) -> bool {
        let ext = ext.trim_start_matches('.').to_lowercase();
        self.mapping.contains_key(&ext)
    }

    /// 返回扩展名对应的大类（不支持则 `None`）。
    pub fn category_of(&self, ext: &str) -> Option<FormatCategory> {
        let ext = ext.trim_start_matches('.').to_lowercase();
        self.mapping.get(&ext).copied()
    }
}

impl Default for FormatRegistry {
    fn default() -> Self {
        Self::new()
    }
}
