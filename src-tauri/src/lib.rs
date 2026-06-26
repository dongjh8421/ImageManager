//! ImageManager 后端库 crate。
//!
//! 架构分层：
//! - [`core`]      领域模型与服务接口（trait）
//! - [`classifier`] 插件式分类器框架（§4.1）
//! - [`fileops`]   文件操作执行 + 操作日志/撤销
//! - [`commands`]  Tauri IPC 命令层（前端入口）
//! - [`state`]     应用级共享状态

pub mod classifier;
pub mod commands;
pub mod core;
pub mod fileops;
pub mod state;

use state::AppState;

/// 构建并运行 Tauri 应用。
///
/// 在此注册共享状态与全部 command handler。
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::bootstrap())
        .invoke_handler(tauri::generate_handler![
            // —— 预览 ——
            commands::preview::browse_directory,
            commands::preview::get_thumbnail,
            commands::preview::get_exif,
            commands::preview::get_video_metadata,
            commands::preview::get_preview_image,
            commands::preview::transcode_video,
            commands::preview::ensure_pyramid,
            commands::preview::open_native_lightbox,
            // —— 分类 ——
            commands::classify::list_rules,
            commands::classify::preview_classification,
            commands::classify::execute_classification,
            commands::classify::list_operation_log,
            commands::classify::undo_operation,
            // —— 缓存 / 配置 ——
            commands::settings::get_cache_stats,
            commands::settings::clear_cache,
            commands::settings::set_cache_limit,
            commands::settings::load_preferences,
            commands::settings::save_preferences,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
