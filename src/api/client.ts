/**
 * 后端 IPC 客户端。
 *
 * 对 `@tauri-apps/api` 的 `invoke` 做类型化封装，是前端调用后端
 * command 的唯一入口（命令名与 `src-tauri/src/commands/*` 一一对应）。
 */

import { invoke } from "@tauri-apps/api/core";

import type {
  BrowseQuery,
  CacheStats,
  ClassifyOptions,
  ExecuteRequest,
  ExecuteResult,
  ExifSummary,
  ImageItem,
  LogBatch,
  PlannedAction,
  Preferences,
  PyramidInfo,
  RuleInfo,
  Thumbnail,
  VideoMeta,
} from "./types";

/* —— 预览 —— */

export function browseDirectory(query: BrowseQuery): Promise<ImageItem[]> {
  return invoke("browse_directory", { query });
}

export function getThumbnail(path: string): Promise<Thumbnail> {
  return invoke("get_thumbnail", { path });
}

export function getExif(path: string): Promise<ExifSummary> {
  return invoke("get_exif", { path });
}

export function getVideoMetadata(path: string): Promise<VideoMeta> {
  return invoke("get_video_metadata", { path });
}

export function getPreviewImage(path: string, maxEdge: number): Promise<number[]> {
  return invoke("get_preview_image", { path, maxEdge });
}

/**
 * 把视频转码为浏览器可直接播放的 H.264 MP4，返回转码后文件的绝对路径。
 * 原生 <video> 无法播放某编码（典型：Windows 下 H.265）时调用。
 */
export function transcodeVideo(path: string): Promise<string> {
  return invoke("transcode_video", { path });
}

/* —— 瓦片金字塔（模块 B） —— */

export function ensurePyramid(path: string): Promise<PyramidInfo> {
  return invoke("ensure_pyramid", { path });
}

export function openNativeLightbox(path: string): Promise<void> {
  return invoke("open_native_lightbox", { path });
}

/* —— 分类 —— */

export function listRules(): Promise<RuleInfo[]> {
  return invoke("list_rules");
}

export function previewClassification(
  sourceDir: string,
  ruleId: string,
  options: ClassifyOptions,
  request: ExecuteRequest,
): Promise<PlannedAction[]> {
  return invoke("preview_classification", { sourceDir, ruleId, options, request });
}

export function executeClassification(
  actions: PlannedAction[],
  request: ExecuteRequest,
): Promise<ExecuteResult> {
  return invoke("execute_classification", { actions, request });
}

export function listOperationLog(targetRoot: string): Promise<LogBatch[]> {
  return invoke("list_operation_log", { targetRoot });
}

export function undoOperation(targetRoot: string, batchId: string): Promise<void> {
  return invoke("undo_operation", { targetRoot, batchId });
}

/* —— 缓存 / 配置 —— */

export function getCacheStats(): Promise<CacheStats> {
  return invoke("get_cache_stats");
}

export function clearCache(): Promise<void> {
  return invoke("clear_cache");
}

export function setCacheLimit(limitBytes: number): Promise<void> {
  return invoke("set_cache_limit", { limitBytes });
}

export function loadPreferences(): Promise<Preferences> {
  return invoke("load_preferences");
}

export function savePreferences(prefs: Preferences): Promise<void> {
  return invoke("save_preferences", { prefs });
}
