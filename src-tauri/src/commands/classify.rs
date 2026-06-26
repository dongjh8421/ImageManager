//! 分类相关命令：列举规则、预览计划、执行、撤销（§2.2）。

use std::path::PathBuf;

use tauri::State;

use crate::classifier::{ClassifyOptions, RuleInfo};
use crate::core::error::AppResult;
use crate::core::models::ImageItem;
use crate::fileops::{
    ExecuteRequest, ExecuteResult, JsonOperationLog, LogBatch, OperationLog, PlannedAction,
};
use crate::state::AppState;

fn hydrate_classification_metadata(
    mut files: Vec<ImageItem>,
    exif: &dyn crate::core::exif::ExifReader,
    video: &dyn crate::core::video::VideoService,
) -> Vec<ImageItem> {
    for item in &mut files {
        if item.media_kind == crate::core::formats::MediaKind::Video {
            if item.video.is_none() {
                if let Ok(meta) = video.read_metadata(&item.path) {
                    if item.date_taken.is_none() {
                        item.date_taken = meta.date_recorded.clone();
                    }
                    item.video = Some(meta);
                }
            }
        } else if item.exif.is_none() {
            if let Ok(summary) = exif.read(&item.path) {
                if item.date_taken.is_none() {
                    item.date_taken = summary.date_taken.clone();
                }
                item.exif = Some(summary);
            }
        }
    }

    files
}

/// 列举全部可用分类规则（驱动「一键分类」下拉）。
#[tauri::command]
pub async fn list_rules(state: State<'_, AppState>) -> AppResult<Vec<RuleInfo>> {
    Ok(state.classifiers.list())
}

/// 生成分类预览清单（§2.2.3 步骤 5）。
#[tauri::command]
pub async fn preview_classification(
    state: State<'_, AppState>,
    source_dir: String,
    rule_id: String,
    options: ClassifyOptions,
    request: ExecuteRequest,
) -> AppResult<Vec<PlannedAction>> {
    let classifier = state
        .classifiers
        .get(&rule_id)
        .ok_or_else(|| crate::core::error::AppError::Classify(format!("未知规则: {}", rule_id)))?;

    // 先扫描源目录
    let query = crate::core::models::BrowseQuery {
        directory: PathBuf::from(&source_dir),
        categories: Vec::new(),
        extensions: Vec::new(),
        sort_by: crate::core::models::SortBy::FileName,
        sort_order: crate::core::models::SortOrder::Asc,
        recursive: true,
        date_from: None,
        date_to: None,
        date_year: None,
        date_month: None,
        date_day: None,
    };
    let files = hydrate_classification_metadata(
        state.scanner.scan(&query)?,
        state.exif.as_ref(),
        state.video.as_ref(),
    );

    let plan = classifier.classify(&files, &options)?;
    state.executor.plan(&plan, &request)
}

/// 执行分类（§2.2.3 步骤 6），写操作日志。
#[tauri::command]
pub async fn execute_classification(
    state: State<'_, AppState>,
    actions: Vec<PlannedAction>,
    request: ExecuteRequest,
) -> AppResult<ExecuteResult> {
    let result = state.executor.execute(&actions, &request)?;

    // 记录操作日志
    let log = JsonOperationLog {
        target_root: request.target_root.clone(),
    };
    let batch = LogBatch {
        batch_id: result.batch_id.clone(),
        timestamp: chrono::Utc::now().to_rfc3339(),
        operation: request.operation,
        actions: actions.clone(),
    };
    log.append(&batch).ok();

    Ok(result)
}

/// 列举目标根目录下的操作日志批次（§2.2.4）。
#[tauri::command]
pub async fn list_operation_log(
    _state: State<'_, AppState>,
    target_root: String,
) -> AppResult<Vec<LogBatch>> {
    let log = JsonOperationLog {
        target_root: PathBuf::from(target_root),
    };
    log.list()
}

/// 撤销指定批次（§2.2.4）。
#[tauri::command]
pub async fn undo_operation(
    _state: State<'_, AppState>,
    target_root: String,
    batch_id: String,
) -> AppResult<()> {
    let log = JsonOperationLog {
        target_root: PathBuf::from(target_root),
    };
    log.undo(&batch_id)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use crate::core::decoder::DecodedImage;
    use crate::core::error::AppResult;
    use crate::core::exif::ExifReader;
    use crate::core::formats::{FormatCategory, MediaKind};
    use crate::core::models::{ExifSummary, ImageItem, VideoMeta};
    use crate::core::video::VideoService;

    use super::hydrate_classification_metadata;

    struct FakeExif;

    impl ExifReader for FakeExif {
        fn read(&self, _path: &Path) -> AppResult<ExifSummary> {
            Ok(ExifSummary {
                date_taken: Some("2019-07-08 09:10:11".to_string()),
                camera_model: Some("LEICA D-LUX 7".to_string()),
                ..Default::default()
            })
        }
    }

    struct FakeVideo;

    impl VideoService for FakeVideo {
        fn supports(&self, _ext: &str) -> bool {
            true
        }

        fn extract_poster(&self, _path: &Path, _at_secs: Option<f64>) -> AppResult<DecodedImage> {
            Ok(DecodedImage {
                width: 1,
                height: 1,
                rgba: vec![0, 0, 0, 255],
            })
        }

        fn read_metadata(&self, _path: &Path) -> AppResult<VideoMeta> {
            Ok(VideoMeta::default())
        }

        fn transcode_to_h264(&self, path: &Path, _out_dir: &Path) -> AppResult<PathBuf> {
            Ok(path.to_path_buf())
        }
    }

    #[test]
    fn hydrate_metadata_loads_exif_for_classification() {
        let item = ImageItem {
            path: PathBuf::from("/tmp/L100001.jpg"),
            file_name: "L100001.jpg".to_string(),
            extension: "jpg".to_string(),
            category: FormatCategory::Compressed,
            media_kind: MediaKind::Image,
            size_bytes: 42,
            has_pair: false,
            date_taken: None,
            exif: None,
            video: None,
        };

        let hydrated = hydrate_classification_metadata(vec![item], &FakeExif, &FakeVideo);

        assert_eq!(
            hydrated[0].date_taken.as_deref(),
            Some("2019-07-08 09:10:11")
        );
        assert_eq!(
            hydrated[0]
                .exif
                .as_ref()
                .and_then(|exif| exif.camera_model.as_deref()),
            Some("LEICA D-LUX 7")
        );
    }
}
