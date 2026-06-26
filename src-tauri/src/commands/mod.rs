//! Tauri command（IPC）层。
//!
//! 所有 `#[tauri::command]` 函数集中于此，是前端唯一的后端入口。
//! 命令只做参数编排与错误归并，业务逻辑下沉至 `core`/`classifier`/`fileops`。

pub mod classify;
pub mod preview;
pub mod settings;
