//! 分类器模块 + 注册表。
//!
//! 注册表持有所有可用分类规则，供 IPC 层按名称查找与列举（驱动 UI 下拉）。
//! 新增规则只需实现 [`base::Classifier`] 并在此 `register`。

pub mod base;
pub mod camera_classifier;
pub mod date_classifier;
pub mod type_classifier;

pub use base::{Classifier, ClassifyOptions, ClassifyPlan, DateGranularity};

use camera_classifier::CameraClassifier;
use date_classifier::DateClassifier;
use type_classifier::TypeClassifier;

/// 分类规则的元信息（传给前端用于渲染规则列表）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleInfo {
    /// 内部 id（稳定标识，UI 选择后回传）。
    pub id: String,
    /// 显示名称。
    pub name: String,
    /// 描述。
    pub description: String,
}

/// 分类器注册表。
pub struct ClassifierRegistry {
    classifiers: Vec<(String, Box<dyn Classifier>)>,
}

impl ClassifierRegistry {
    /// 构造并注册全部内置规则。
    pub fn with_builtins() -> Self {
        let mut reg = Self {
            classifiers: Vec::new(),
        };
        reg.register("date", Box::new(DateClassifier));
        reg.register("type", Box::new(TypeClassifier));
        reg.register("camera", Box::new(CameraClassifier));
        reg
    }

    /// 注册一个分类器（自定义规则接入点）。
    pub fn register(&mut self, id: &str, classifier: Box<dyn Classifier>) {
        self.classifiers.push((id.to_string(), classifier));
    }

    /// 按 id 查找分类器。
    pub fn get(&self, id: &str) -> Option<&dyn Classifier> {
        self.classifiers
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, c)| c.as_ref())
    }

    /// 列举全部规则元信息（驱动 UI）。
    pub fn list(&self) -> Vec<RuleInfo> {
        self.classifiers
            .iter()
            .map(|(id, c)| RuleInfo {
                id: id.clone(),
                name: c.name().to_string(),
                description: c.description().to_string(),
            })
            .collect()
    }
}
