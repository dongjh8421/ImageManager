//! 规则 3 预留：按相机型号归类。

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::core::error::AppResult;
use crate::core::models::ImageItem;

use super::base::{Classifier, ClassifyOptions, ClassifyPlan};
use super::date_classifier::UNKNOWN_CAMERA;

pub struct CameraClassifier;

impl Classifier for CameraClassifier {
    fn name(&self) -> &str {
        "按相机型号"
    }

    fn description(&self) -> &str {
        "依据 EXIF 相机型号归类（扩展示例）"
    }

    fn classify(&self, files: &[ImageItem], options: &ClassifyOptions) -> AppResult<ClassifyPlan> {
        let mut plan: ClassifyPlan = BTreeMap::new();
        for item in files {
            let camera = item
                .exif
                .as_ref()
                .and_then(|e| e.camera_model.clone())
                .or_else(|| item.video.as_ref().and_then(|v| v.device_model.clone()))
                .unwrap_or_else(|| UNKNOWN_CAMERA.to_string())
                .replace(' ', "_");

            let mut sub = PathBuf::new();
            if options.split_raw {
                sub = sub.join(item.category.top_level_dir());
            }
            sub = sub.join(&camera);
            plan.entry(sub).or_default().push(item.clone());
        }
        Ok(plan)
    }
}
