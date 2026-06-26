//! 文件操作执行（需求 §2.2.3 / §2.2.4）。

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::classifier::ClassifyPlan;
use crate::core::error::AppResult;

/// 源文件处理方式（§6 决策：默认移动）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Move,
    Copy,
}

/// 文件名冲突策略（§2.2.4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    Rename,
    Skip,
    Overwrite,
}

/// 单条计划动作。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedAction {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub conflict_resolved: bool,
}

/// 执行参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteRequest {
    pub target_root: PathBuf,
    pub operation: Operation,
    pub conflict_policy: ConflictPolicy,
}

/// 执行结果摘要。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteResult {
    pub succeeded: usize,
    pub skipped: usize,
    pub failed: usize,
    pub batch_id: String,
}

/// 执行器接口。
pub trait Executor: Send + Sync {
    fn plan(&self, plan: &ClassifyPlan, request: &ExecuteRequest) -> AppResult<Vec<PlannedAction>>;
    fn execute(
        &self,
        actions: &[PlannedAction],
        request: &ExecuteRequest,
    ) -> AppResult<ExecuteResult>;
}

/// 默认实现。
pub struct FsExecutor;

impl Executor for FsExecutor {
    fn plan(&self, plan: &ClassifyPlan, request: &ExecuteRequest) -> AppResult<Vec<PlannedAction>> {
        let mut actions = Vec::new();
        let mut used_destinations: HashSet<PathBuf> = HashSet::new();

        for (sub, items) in plan {
            let base = request.target_root.join(sub);
            for item in items {
                let dest = base.join(&item.file_name);
                let destination_exists = dest.exists() || used_destinations.contains(&dest);
                let resolved = match request.conflict_policy {
                    ConflictPolicy::Skip if destination_exists => {
                        continue; // skip this file
                    }
                    ConflictPolicy::Overwrite => dest.clone(),
                    ConflictPolicy::Rename => {
                        let mut candidate = dest.clone();
                        let mut counter = 1;
                        while candidate.exists() || used_destinations.contains(&candidate) {
                            let stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                            let ext = dest.extension().and_then(|s| s.to_str()).unwrap_or("");
                            let new_name = if ext.is_empty() {
                                format!("{}_{}", stem, counter)
                            } else {
                                format!("{}_{}.{}", stem, counter, ext)
                            };
                            candidate = base.join(&new_name);
                            counter += 1;
                        }
                        candidate
                    }
                    _ => dest.clone(),
                };

                let conflict_resolved = resolved != dest;
                used_destinations.insert(resolved.clone());
                actions.push(PlannedAction {
                    source: item.path.clone(),
                    destination: resolved,
                    conflict_resolved,
                });
            }
        }

        Ok(actions)
    }

    fn execute(
        &self,
        actions: &[PlannedAction],
        request: &ExecuteRequest,
    ) -> AppResult<ExecuteResult> {
        let mut succeeded = 0;
        let mut skipped = 0;
        let mut failed = 0;

        for action in actions {
            // 确保目标目录存在
            if let Some(parent) = action.destination.parent() {
                fs::create_dir_all(parent).ok();
            }

            let result = match request.operation {
                Operation::Move => fs::rename(&action.source, &action.destination),
                Operation::Copy => fs::copy(&action.source, &action.destination).map(|_| ()),
            };

            match result {
                Ok(()) => succeeded += 1,
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        skipped += 1;
                    } else {
                        failed += 1;
                    }
                }
            }
        }

        let batch_id = format!(
            "batch_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        );

        Ok(ExecuteResult {
            succeeded,
            skipped,
            failed,
            batch_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::core::formats::{FormatCategory, MediaKind};
    use crate::core::models::ImageItem;

    use super::*;

    fn unique_temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!(
            "imagemanager-fileops-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn image_item(path: PathBuf) -> ImageItem {
        ImageItem {
            file_name: path.file_name().unwrap().to_string_lossy().to_string(),
            extension: "jpg".to_string(),
            category: FormatCategory::Compressed,
            media_kind: MediaKind::Image,
            size_bytes: 1,
            has_pair: false,
            date_taken: None,
            exif: None,
            video: None,
            path,
        }
    }

    #[test]
    fn plan_renames_when_destination_file_already_exists() {
        let dir = unique_temp_dir();
        let source_dir = dir.join("source");
        let target_root = dir.join("target");
        std::fs::create_dir_all(&source_dir).unwrap();
        std::fs::create_dir_all(target_root.join("RAW")).unwrap();
        let source = source_dir.join("same.jpg");
        let existing = target_root.join("RAW/same.jpg");
        std::fs::write(&source, b"a").unwrap();
        std::fs::write(&existing, b"b").unwrap();

        let mut plan: ClassifyPlan = BTreeMap::new();
        plan.insert(PathBuf::from("RAW"), vec![image_item(source)]);
        let request = ExecuteRequest {
            target_root: target_root.clone(),
            operation: Operation::Copy,
            conflict_policy: ConflictPolicy::Rename,
        };

        let actions = FsExecutor.plan(&plan, &request).unwrap();

        assert_eq!(actions[0].destination, target_root.join("RAW/same_1.jpg"));
        assert!(actions[0].conflict_resolved);

        std::fs::remove_dir_all(dir).ok();
    }
}
