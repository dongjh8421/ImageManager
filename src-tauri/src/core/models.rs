//! 跨层共享的数据模型。
//!
//! 这些结构同时用于领域层与 IPC 层（派生 `Serialize`/`Deserialize`），
//! 是前端 TypeScript 类型的权威来源（见 `src/api/types.ts`）。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::formats::{FormatCategory, MediaKind};

/// 缺少 EXIF/视频日期时使用的统一兜底日期。
pub const FALLBACK_DATE_TAKEN: &str = "1990-01-01";

/// 单条媒体（图片 / 视频）的元信息条目（缩略图网格的数据单元）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageItem {
    /// 绝对路径。
    pub path: PathBuf,
    /// 文件名（含扩展名）。
    pub file_name: String,
    /// 小写扩展名（不含点）。
    pub extension: String,
    /// 所属格式大类。
    pub category: FormatCategory,
    /// 媒体种类（图片 / 视频），决定预览走查看器还是播放器。
    pub media_kind: MediaKind,
    /// 文件字节大小。
    pub size_bytes: u64,
    /// 是否存在同名配对（RAW↔非RAW，§6：文件名相同即配对；视频不参与配对）。
    pub has_pair: bool,
    /// 拍摄/录制日期（扫描时读取，用于日期范围筛选和排序）。
    /// 格式：YYYY-MM-DD (或带时间的 ISO8601 字符串)。
    pub date_taken: Option<String>,
    /// 精简 EXIF 摘要（图片用，懒加载，可能为 None）。
    pub exif: Option<ExifSummary>,
    /// 视频元数据（仅视频，懒加载，可能为 None）。
    pub video: Option<VideoMeta>,
}

/// EXIF 摘要（网格 / 灯箱信息叠加用，§2.1.3）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExifSummary {
    /// 拍摄时间 `DateTimeOriginal`（ISO8601 字符串，缺失则 None）。
    pub date_taken: Option<String>,
    /// 相机型号 `Model`（原始字符串，未做下划线替换）。
    pub camera_model: Option<String>,
    /// 镜头型号（预留扩展用）。
    pub lens_model: Option<String>,
    /// 分辨率 (宽, 高)。
    pub dimensions: Option<(u32, u32)>,
    /// ISO 感光度。
    pub iso: Option<u32>,
    /// 光圈 f 值。
    pub aperture: Option<f32>,
    /// 快门速度（如 "1/250"）。
    pub shutter_speed: Option<String>,
    /// 焦距（mm）。
    pub focal_length: Option<f32>,
}

/// 视频元数据（§2.1.3 信息叠加 / 分类日期来源）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoMeta {
    /// 录制时间（容器 `creation_time` 等，ISO8601，缺失则 None）。
    pub date_recorded: Option<String>,
    /// 拍摄设备型号（容器元数据，缺失则 None）。
    pub device_model: Option<String>,
    /// 分辨率 (宽, 高)。
    pub dimensions: Option<(u32, u32)>,
    /// 时长（秒）。
    pub duration_secs: Option<f64>,
    /// 视频编码（如 "h264" / "hevc"）。
    pub codec: Option<String>,
    /// 帧率（fps）。
    pub frame_rate: Option<f32>,
    /// 码率（bps）。
    pub bit_rate: Option<u64>,
}

/// 缩略图载荷：返回给前端的解码结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thumbnail {
    /// 来源图像路径。
    pub source_path: PathBuf,
    /// 缩略图字节（JPEG，§2.1.4：256px / q85）。
    pub bytes: Vec<u8>,
    /// 宽。
    pub width: u32,
    /// 高。
    pub height: u32,
}

/// 排序方式（§3 工具栏「排序」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    DateTaken,
    FileName,
    FileSize,
}

/// 排序方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    Asc,
    Desc,
}

/// 浏览查询参数：扫描目录时的筛选 + 排序。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BrowseQuery {
    /// 源目录。
    pub directory: PathBuf,
    /// 选中的格式大类（多选，空表示全部）。
    pub categories: Vec<FormatCategory>,
    /// 选中的具体扩展名（与 `categories` 取交集；空表示不额外限制）。
    pub extensions: Vec<String>,
    /// 排序字段。
    pub sort_by: SortBy,
    /// 排序方向。
    pub sort_order: SortOrder,
    /// 是否递归子目录。
    pub recursive: bool,
    /// 日期范围起始（YYYY-MM-DD，可选）。
    pub date_from: Option<String>,
    /// 日期范围结束（YYYY-MM-DD，可选）。
    pub date_to: Option<String>,
    /// 单独筛选年份（YYYY，可选）。
    pub date_year: Option<u16>,
    /// 单独筛选月份（1-12，可选）。
    pub date_month: Option<u8>,
    /// 单独筛选日（1-31，可选）。
    pub date_day: Option<u8>,
}

impl Default for BrowseQuery {
    fn default() -> Self {
        Self {
            directory: PathBuf::new(),
            categories: Vec::new(),
            extensions: Vec::new(),
            sort_by: SortBy::DateTaken,
            sort_order: SortOrder::Desc,
            recursive: true,
            date_from: None,
            date_to: None,
            date_year: None,
            date_month: None,
            date_day: None,
        }
    }
}
