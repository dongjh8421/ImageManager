//! 操作日志与撤销（需求 §2.2.4）。

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::executor::{Operation, PlannedAction};
use crate::core::error::{AppError, AppResult};

pub const LOG_FILE_NAME: &str = ".imagemanager_log.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogBatch {
    pub batch_id: String,
    pub timestamp: String,
    pub operation: Operation,
    pub actions: Vec<PlannedAction>,
}

/// 操作日志存储（支持撤销）。
pub trait OperationLog: Send + Sync {
    fn append(&self, batch: &LogBatch) -> AppResult<()>;
    fn list(&self) -> AppResult<Vec<LogBatch>>;
    fn undo(&self, batch_id: &str) -> AppResult<()>;
}

/// 基于目标根目录 JSON 文件的实现。
pub struct JsonOperationLog {
    pub target_root: PathBuf,
}

impl JsonOperationLog {
    fn log_path(&self) -> PathBuf {
        self.target_root.join(LOG_FILE_NAME)
    }

    fn read_all(&self) -> AppResult<Vec<LogBatch>> {
        let path = self.log_path();
        if !path.exists() {
            return Ok(Vec::new());
        }
        let data = fs::read_to_string(&path)
            .map_err(|e| AppError::FileOp(format!("读取日志失败: {}", e)))?;
        if data.trim().is_empty() {
            return Ok(Vec::new());
        }
        serde_json::from_str(&data).map_err(|e| AppError::FileOp(format!("日志解析失败: {}", e)))
    }

    fn write_all(&self, batches: &[LogBatch]) -> AppResult<()> {
        let path = self.log_path();
        let data = serde_json::to_string_pretty(batches)?;
        fs::write(&path, data).map_err(|e| AppError::FileOp(format!("写入日志失败: {}", e)))?;
        Ok(())
    }
}

impl OperationLog for JsonOperationLog {
    fn append(&self, batch: &LogBatch) -> AppResult<()> {
        let mut batches = self.read_all()?;
        batches.push(batch.clone());
        self.write_all(&batches)
    }

    fn list(&self) -> AppResult<Vec<LogBatch>> {
        self.read_all()
    }

    fn undo(&self, batch_id: &str) -> AppResult<()> {
        let mut batches = self.read_all()?;
        let idx = batches
            .iter()
            .position(|b| b.batch_id == batch_id)
            .ok_or_else(|| AppError::FileOp(format!("未找到批次: {}", batch_id)))?;

        let batch = batches.remove(idx);
        self.write_all(&batches)?;

        // 回退动作：移动 → 移回原处，复制 → 删除副本
        for action in &batch.actions {
            match batch.operation {
                Operation::Move => {
                    let _ = fs::rename(&action.destination, &action.source);
                }
                Operation::Copy => {
                    let _ = fs::remove_file(&action.destination);
                }
            }
        }

        Ok(())
    }
}
