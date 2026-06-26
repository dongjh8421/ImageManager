//! 领域核心层。
//!
//! 定义与框架无关的数据模型、错误、格式定义以及各项服务接口（trait）。
//! 上层 IPC（`commands`）与插件（`classifier`、`fileops`）均依赖此层。

pub mod config;
pub mod decoder;
pub mod error;
pub mod exif;
pub mod formats;
pub mod models;
pub mod native_viewer;
pub mod pyramid;
pub mod scanner;
pub mod thumbnail;
pub mod video;

pub use error::{AppError, AppResult};
