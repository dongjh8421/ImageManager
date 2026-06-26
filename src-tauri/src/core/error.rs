//! 全局错误类型。
//!
//! 所有 Tauri command 对外返回 `Result<T, AppError>`，前端收到序列化后的
//! 错误对象。领域层内部各模块可定义更细的错误并向此处归并。

use serde::Serialize;

/// 应用统一错误类型。
///
/// 派生 `Serialize` 以便跨 IPC 边界传给前端。
#[derive(Debug, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "message")]
pub enum AppError {
    /// 文件 / 目录 IO 失败。
    #[error("IO 错误: {0}")]
    Io(String),

    /// 不支持或无法识别的图像格式。
    #[error("不支持的格式: {0}")]
    UnsupportedFormat(String),

    /// RAW / 位图解码失败。
    #[error("解码失败: {0}")]
    Decode(String),

    /// EXIF 读取失败。
    #[error("EXIF 解析失败: {0}")]
    Exif(String),

    /// 缩略图缓存相关错误。
    #[error("缓存错误: {0}")]
    Cache(String),

    /// 分类规则不存在或参数非法。
    #[error("分类错误: {0}")]
    Classify(String),

    /// 文件操作（移动 / 复制 / 撤销）失败。
    #[error("文件操作失败: {0}")]
    FileOp(String),

    /// 配置读写 / 反序列化失败。
    #[error("配置错误: {0}")]
    Config(String),

    /// 其他未归类错误。
    #[error("{0}")]
    Other(String),
}

/// 领域层统一 `Result` 别名。
pub type AppResult<T> = Result<T, AppError>;

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Config(e.to_string())
    }
}
