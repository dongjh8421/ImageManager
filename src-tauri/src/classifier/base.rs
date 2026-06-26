//! 分类器框架（需求 §4.1 插件化）。
//!
//! 对应文档中的 `BaseClassifier`：每个分类规则只需实现 `classify`，
//! 输入文件列表，输出「目标子目录 → 文件列表」的映射。核心分类流程
//! （预览、冲突处理、移动/复制、撤销）由 `fileops` 统一承接。

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::error::AppResult;
use crate::core::models::ImageItem;

/// 分类粒度（规则 1 用：年/月/日）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateGranularity {
    Year,
    Month,
    Day,
    FlatDay,
}

/// 分类规则的运行时选项（§2.2.3 步骤 4「配置选项」）。
///
/// 不同规则消费不同字段；自定义规则可读取 `extra`。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClassifyOptions {
    /// 是否分离 `RAW / 非RAW / 视频` 大文件夹（§2.2.2 规则 1）。
    pub split_raw: bool,
    /// 日期粒度。
    pub date_granularity: DateGranularity,
    /// 自定义规则的额外参数。
    pub extra: serde_json::Value,
}

impl Default for ClassifyOptions {
    fn default() -> Self {
        Self {
            split_raw: true,
            date_granularity: DateGranularity::Day,
            extra: serde_json::Value::Null,
        }
    }
}

/// 分类计划：相对于目标根目录的「子目录 → 文件列表」。
///
/// 等价于文档中 `classify` 的返回 `{目标子目录: [文件列表]}`。
/// 使用 `BTreeMap` 保证预览顺序稳定。
pub type ClassifyPlan = BTreeMap<PathBuf, Vec<ImageItem>>;

/// 分类器接口（对应文档 `BaseClassifier`）。
pub trait Classifier: Send + Sync {
    /// 分类规则显示名称（UI 下拉项）。
    fn name(&self) -> &str;

    /// 规则描述。
    fn description(&self) -> &str;

    /// 核心方法：将文件列表映射到目标子目录。
    ///
    /// 返回的路径是相对于「目标根目录」的相对路径。
    fn classify(&self, files: &[ImageItem], options: &ClassifyOptions) -> AppResult<ClassifyPlan>;
}
