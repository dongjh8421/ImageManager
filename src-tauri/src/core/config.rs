//! 配置持久化（需求 §4.2）。
//!
//! 用户偏好保存为 JSON，启动时恢复：格式筛选、窗口大小、最近目录、
//! 自定义规则参数等。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::error::{AppError, AppResult};
use super::formats::FormatCategory;
use super::models::{SortBy, SortOrder};

/// 用户偏好（§2.1.2 记忆偏好 + §4.2）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    /// 上次选中的格式大类。
    pub selected_categories: Vec<FormatCategory>,
    /// 上次选中的具体扩展名。
    pub selected_extensions: Vec<String>,
    /// 排序字段 / 方向。
    pub sort_by: SortBy,
    pub sort_order: SortOrder,
    /// 最近使用的源 / 目标目录。
    pub recent_source_dirs: Vec<PathBuf>,
    pub recent_target_dirs: Vec<PathBuf>,
    /// 是否显示 EXIF 信息叠加。
    pub show_exif_overlay: bool,
    /// 缩略图缓存上限（字节）。
    pub cache_limit_bytes: u64,
    /// 窗口尺寸。
    pub window_width: u32,
    pub window_height: u32,
    /// 自定义分类规则参数（规则名 → 任意 JSON 参数）。
    pub custom_rule_params: serde_json::Value,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            selected_categories: vec![FormatCategory::Raw, FormatCategory::Compressed],
            selected_extensions: Vec::new(),
            sort_by: SortBy::DateTaken,
            sort_order: SortOrder::Desc,
            recent_source_dirs: Vec::new(),
            recent_target_dirs: Vec::new(),
            show_exif_overlay: true,
            cache_limit_bytes: 2 * 1024 * 1024 * 1024,
            window_width: 1280,
            window_height: 820,
            custom_rule_params: serde_json::Value::Null,
        }
    }
}

/// 偏好读写存储。
pub trait PreferencesStore: Send + Sync {
    /// 加载偏好（不存在则返回默认值）。
    fn load(&self) -> AppResult<Preferences>;

    /// 保存偏好。
    fn save(&self, prefs: &Preferences) -> AppResult<()>;
}

/// 基于 JSON 文件的实现骨架。
pub struct JsonPreferencesStore {
    pub config_path: PathBuf,
}

impl PreferencesStore for JsonPreferencesStore {
    fn load(&self) -> AppResult<Preferences> {
        if !self.config_path.exists() {
            return Ok(Preferences::default());
        }
        let data = std::fs::read_to_string(&self.config_path)
            .map_err(|e| AppError::Config(format!("读取配置失败: {}", e)))?;
        if data.trim().is_empty() {
            return Ok(Preferences::default());
        }
        serde_json::from_str(&data).map_err(|e| AppError::Config(format!("配置解析失败: {}", e)))
    }

    fn save(&self, prefs: &Preferences) -> AppResult<()> {
        if let Some(parent) = self.config_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        let data = serde_json::to_string_pretty(prefs)?;
        std::fs::write(&self.config_path, data)
            .map_err(|e| AppError::Config(format!("写入配置失败: {}", e)))?;
        Ok(())
    }
}
