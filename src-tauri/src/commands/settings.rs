//! 缓存与配置命令（§2.1.4 设置项 / §4.2）。

use tauri::State;

use crate::core::config::Preferences;
use crate::core::error::AppResult;
use crate::core::thumbnail::CacheStats;
use crate::state::AppState;

/// 当前缩略图缓存统计（设置页显示占用量）。
#[tauri::command]
pub async fn get_cache_stats(state: State<'_, AppState>) -> AppResult<CacheStats> {
    state.thumbnail_cache.stats()
}

/// 一键清空缓存。
#[tauri::command]
pub async fn clear_cache(state: State<'_, AppState>) -> AppResult<()> {
    state.thumbnail_cache.clear()
}

/// 设置缓存容量上限。
#[tauri::command]
pub async fn set_cache_limit(state: State<'_, AppState>, limit_bytes: u64) -> AppResult<()> {
    state.thumbnail_cache.set_limit(limit_bytes)
}

/// 读取用户偏好（启动时恢复）。
#[tauri::command]
pub async fn load_preferences(state: State<'_, AppState>) -> AppResult<Preferences> {
    state.preferences_store.load()
}

/// 保存用户偏好。
#[tauri::command]
pub async fn save_preferences(state: State<'_, AppState>, prefs: Preferences) -> AppResult<()> {
    state.preferences_store.save(&prefs)?;
    // 同步到内存
    if let Ok(mut p) = state.preferences.lock() {
        *p = prefs;
    }
    Ok(())
}
