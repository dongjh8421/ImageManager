//! 规则 2：按文件类型归类（需求 §2.2.2）。

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::core::error::AppResult;
use crate::core::models::ImageItem;

use super::base::{Classifier, ClassifyOptions, ClassifyPlan};

pub struct TypeClassifier;

impl Classifier for TypeClassifier {
    fn name(&self) -> &str {
        "按文件类型"
    }

    fn description(&self) -> &str {
        "每种格式一个文件夹，便于了解格式分布"
    }

    fn classify(&self, files: &[ImageItem], _options: &ClassifyOptions) -> AppResult<ClassifyPlan> {
        let mut plan: ClassifyPlan = BTreeMap::new();
        for item in files {
            // JPG/JPEG 归到 JPEG/
            let dir_name = match item.extension.as_str() {
                "jpg" | "jpeg" => "JPEG".to_string(),
                "tif" | "tiff" => "TIFF".to_string(),
                ext => ext.to_uppercase(),
            };
            let sub = PathBuf::from(&dir_name);
            plan.entry(sub).or_default().push(item.clone());
        }
        Ok(plan)
    }
}
