//! 文件操作层：执行（移动/复制 + 冲突处理）与操作日志/撤销。

pub mod executor;
pub mod log;

pub use executor::{
    ConflictPolicy, ExecuteRequest, ExecuteResult, Executor, FsExecutor, Operation, PlannedAction,
};
pub use log::{JsonOperationLog, LogBatch, OperationLog};
