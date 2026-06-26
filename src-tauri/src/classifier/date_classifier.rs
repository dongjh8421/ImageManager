//! 规则 1：按拍摄日期 + 相机型号归类（需求 §2.2.2）。

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::core::error::AppResult;
use crate::core::models::{ImageItem, FALLBACK_DATE_TAKEN};

use super::base::{Classifier, ClassifyOptions, ClassifyPlan, DateGranularity};

pub const UNKNOWN_CAMERA: &str = "Unknown_Camera";

pub struct DateClassifier;

fn date_parts(date_str: Option<String>) -> (String, String, String) {
    let date = date_str.unwrap_or_else(|| FALLBACK_DATE_TAKEN.to_string());
    let date = date.trim();
    let year = date.get(0..4).unwrap_or("1990");
    let month = date.get(5..7).unwrap_or("01");
    let day = date.get(8..10).unwrap_or("01");

    (year.to_string(), month.to_string(), day.to_string())
}

impl Classifier for DateClassifier {
    fn name(&self) -> &str {
        "按拍摄日期 + 相机型号"
    }

    fn description(&self) -> &str {
        "依据 EXIF 拍摄日期，按 年/月/日/相机型号 归类（粒度可调）"
    }

    fn classify(&self, files: &[ImageItem], options: &ClassifyOptions) -> AppResult<ClassifyPlan> {
        let mut plan: ClassifyPlan = BTreeMap::new();

        for item in files {
            // 获取日期：图片取 EXIF date_taken，视频取 video date_recorded
            let date_str = item
                .date_taken
                .clone()
                .or_else(|| item.exif.as_ref().and_then(|e| e.date_taken.clone()))
                .or_else(|| item.video.as_ref().and_then(|v| v.date_recorded.clone()));

            let camera = item
                .exif
                .as_ref()
                .and_then(|e| e.camera_model.clone())
                .or_else(|| item.video.as_ref().and_then(|v| v.device_model.clone()))
                .unwrap_or_else(|| UNKNOWN_CAMERA.to_string())
                .replace(' ', "_");

            let (year, month, day) = date_parts(date_str);
            let year_month = format!("{year}-{month}");
            let full_date = format!("{year_month}-{day}");

            // 构建目标路径
            let mut sub = PathBuf::new();
            if options.split_raw {
                sub = sub.join(item.category.top_level_dir());
            }
            match options.date_granularity {
                DateGranularity::Year => {
                    sub = sub.join(&year);
                }
                DateGranularity::Month => {
                    sub = sub.join(&year).join(&year_month);
                }
                DateGranularity::Day => {
                    sub = sub.join(&year).join(&year_month).join(&full_date);
                }
                DateGranularity::FlatDay => {
                    sub = sub.join(&full_date);
                }
            }
            sub = sub.join(&camera);

            plan.entry(sub).or_default().push(item.clone());
        }

        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::core::formats::{FormatCategory, MediaKind};
    use crate::core::models::{ExifSummary, ImageItem};

    use super::*;

    fn item_with_scan_date_and_exif_camera() -> ImageItem {
        ImageItem {
            path: PathBuf::from("/tmp/L100001.rwl"),
            file_name: "L100001.rwl".to_string(),
            extension: "rwl".to_string(),
            category: FormatCategory::Raw,
            media_kind: MediaKind::Image,
            size_bytes: 42,
            has_pair: false,
            date_taken: Some("2020-03-04 12:34:56".to_string()),
            exif: Some(ExifSummary {
                camera_model: Some("LEICA D-LUX 7".to_string()),
                ..Default::default()
            }),
            video: None,
        }
    }

    #[test]
    fn date_classifier_uses_scan_date_when_exif_date_is_not_loaded() {
        let classifier = DateClassifier;
        let options = ClassifyOptions {
            split_raw: true,
            date_granularity: DateGranularity::Day,
            extra: serde_json::Value::Null,
        };

        let plan = classifier
            .classify(&[item_with_scan_date_and_exif_camera()], &options)
            .unwrap();

        assert!(plan.contains_key(&PathBuf::from(
            "RAW/2020/2020-03/2020-03-04/LEICA_D-LUX_7"
        )));
    }

    #[test]
    fn date_classifier_uses_1990_01_01_for_unknown_dates() {
        let classifier = DateClassifier;
        let options = ClassifyOptions {
            split_raw: false,
            date_granularity: DateGranularity::Day,
            extra: serde_json::Value::Null,
        };
        let mut item = item_with_scan_date_and_exif_camera();
        item.date_taken = None;
        item.exif = Some(ExifSummary {
            camera_model: Some("Unknown Maker".to_string()),
            ..Default::default()
        });

        let plan = classifier.classify(&[item], &options).unwrap();

        assert!(plan.contains_key(&PathBuf::from(
            "1990/1990-01/1990-01-01/Unknown_Maker"
        )));
    }

    #[test]
    fn date_classifier_can_group_days_without_year_month_subdirectories() {
        let classifier = DateClassifier;
        let options = ClassifyOptions {
            split_raw: true,
            date_granularity: DateGranularity::FlatDay,
            extra: serde_json::Value::Null,
        };

        let plan = classifier
            .classify(&[item_with_scan_date_and_exif_camera()], &options)
            .unwrap();

        assert!(plan.contains_key(&PathBuf::from(
            "RAW/2020-03-04/LEICA_D-LUX_7"
        )));
    }
}
