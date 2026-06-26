//! 应用级共享状态。
//!
//! 通过 Tauri 的 `manage`/`State` 注入，向各 command 提供已装配的服务实例。

use std::path::PathBuf;
use std::sync::Mutex;

use crate::classifier::ClassifierRegistry;
use crate::core::config::{JsonPreferencesStore, Preferences, PreferencesStore};
use crate::core::decoder::DecoderRegistry;
use crate::core::exif::KamadakExifReader;
use crate::core::formats::FormatRegistry;
use crate::core::scanner::WalkdirScanner;
use crate::core::thumbnail::DiskThumbnailCache;
use crate::core::video::FfmpegVideoService;
use crate::fileops::{Executor, FsExecutor, OperationLog};

/// 全局应用状态。
pub struct AppState {
    pub formats: FormatRegistry,
    pub scanner: Box<dyn crate::core::scanner::Scanner>,
    pub exif: Box<dyn crate::core::exif::ExifReader>,
    pub decoders: DecoderRegistry,
    /// 视频封面帧 + 元数据服务。
    pub video: Box<dyn crate::core::video::VideoService>,
    pub thumbnail_cache: Box<dyn crate::core::thumbnail::ThumbnailCache>,
    pub classifiers: ClassifierRegistry,
    pub executor: Box<dyn Executor>,
    /// 操作日志按目标根目录构造，运行时可替换。
    pub operation_log: Mutex<Option<Box<dyn OperationLog>>>,
    /// 内存中的当前偏好（与磁盘配置同步）。
    pub preferences: Mutex<Preferences>,
    /// 偏好持久化存储。
    pub preferences_store: Box<dyn PreferencesStore>,
    /// 缓存根目录（缩略图、转码产物、瓦片金字塔共用）。
    pub cache_dir: PathBuf,
}

impl AppState {
    /// 装配默认实现。具体平台路径在运行时解析。
    pub fn bootstrap() -> Self {
        let formats = FormatRegistry::new();

        // 缩略图缓存目录
        let cache_dir = if cfg!(target_os = "macos") {
            dirs_next::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".imagemanager/cache")
        } else {
            dirs_next::data_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("ImageManager/cache")
        };

        // 偏好配置文件路径
        let config_path = if cfg!(target_os = "macos") {
            dirs_next::home_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join(".imagemanager/preferences.json")
        } else {
            dirs_next::data_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("ImageManager/preferences.json")
        };

        Self {
            formats: formats.clone(),
            scanner: Box::new(WalkdirScanner::new(formats)),
            exif: Box::new(KamadakExifReader),
            decoders: DecoderRegistry::with_defaults(),
            video: Box::new(FfmpegVideoService),
            thumbnail_cache: Box::new(DiskThumbnailCache::new(
                cache_dir.clone(),
                DecoderRegistry::with_defaults(),
                Box::new(FfmpegVideoService),
            )),
            classifiers: ClassifierRegistry::with_builtins(),
            executor: Box::new(FsExecutor),
            operation_log: Mutex::new(None),
            preferences: Mutex::new(Preferences::default()),
            preferences_store: Box::new(JsonPreferencesStore { config_path }),
            cache_dir,
        }
    }
}

/// 简单的 dirs 功能（避免添加额外依赖）。
mod dirs_next {
    use std::path::PathBuf;

    pub fn home_dir() -> Option<PathBuf> {
        std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .ok()
            .map(PathBuf::from)
    }

    pub fn data_dir() -> Option<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            home_dir().map(|h| h.join("Library/Application Support"))
        }
        #[cfg(target_os = "windows")]
        {
            std::env::var("APPDATA").ok().map(PathBuf::from)
        }
        #[cfg(target_os = "linux")]
        {
            std::env::var("XDG_DATA_HOME")
                .ok()
                .map(PathBuf::from)
                .or_else(|| home_dir().map(|h| h.join(".local/share")))
        }
    }
}
