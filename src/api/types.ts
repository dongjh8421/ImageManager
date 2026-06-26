/**
 * 前端类型定义。
 *
 * 与后端 `src-tauri/src/core/models.rs` 等保持一致（后端为权威来源）。
 * 字段命名遵循后端 `#[serde(rename_all = "camelCase")]`。
 */

export type FormatCategory = "raw" | "compressed" | "modern" | "video" | "custom";

/** 媒体种类：决定预览走图片查看器还是视频播放器。 */
export type MediaKind = "image" | "video";

export type SortBy = "date_taken" | "file_name" | "file_size";
export type SortOrder = "asc" | "desc";

export interface ExifSummary {
  dateTaken: string | null;
  cameraModel: string | null;
  lensModel: string | null;
  dimensions: [number, number] | null;
  iso: number | null;
  aperture: number | null;
  shutterSpeed: string | null;
  focalLength: number | null;
}

/** 视频元数据（§2.1.3）。 */
export interface VideoMeta {
  dateRecorded: string | null;
  deviceModel: string | null;
  dimensions: [number, number] | null;
  durationSecs: number | null;
  codec: string | null;
  frameRate: number | null;
  bitRate: number | null;
}

export interface ImageItem {
  path: string;
  fileName: string;
  extension: string;
  category: FormatCategory;
  mediaKind: MediaKind;
  sizeBytes: number;
  hasPair: boolean;
  /** 拍摄/录制日期（扫描时读取，用于日期筛选和排序）。 */
  dateTaken: string | null;
  exif: ExifSummary | null;
  video: VideoMeta | null;
}

export interface Thumbnail {
  sourcePath: string;
  bytes: number[];
  width: number;
  height: number;
}

export interface BrowseQuery {
  directory: string;
  categories: FormatCategory[];
  extensions: string[];
  sortBy: SortBy;
  sortOrder: SortOrder;
  recursive: boolean;
  /** 日期范围起始 (YYYY-MM-DD)，可选 */
  dateFrom?: string;
  /** 日期范围结束 (YYYY-MM-DD)，可选 */
  dateTo?: string;
  /** 单独筛选年份，可选 */
  dateYear?: number;
  /** 单独筛选月份，可选 */
  dateMonth?: number;
  /** 单独筛选日，可选 */
  dateDay?: number;
}

/* —— 分类 —— */

export type DateGranularity = "year" | "month" | "day" | "flat_day";

export interface ClassifyOptions {
  splitRaw: boolean;
  dateGranularity: DateGranularity;
  extra: unknown;
}

export interface RuleInfo {
  id: string;
  name: string;
  description: string;
}

export type Operation = "move" | "copy";
export type ConflictPolicy = "rename" | "skip" | "overwrite";

export interface PlannedAction {
  source: string;
  destination: string;
  conflictResolved: boolean;
}

export interface ExecuteRequest {
  targetRoot: string;
  operation: Operation;
  conflictPolicy: ConflictPolicy;
}

export interface ExecuteResult {
  succeeded: number;
  skipped: number;
  failed: number;
  batchId: string;
}

export interface LogBatch {
  batchId: string;
  timestamp: string;
  operation: Operation;
  actions: PlannedAction[];
}

/* —— 缓存 / 配置 —— */

export interface CacheStats {
  usedBytes: number;
  limitBytes: number;
  entryCount: number;
}

/* —— 瓦片金字塔（模块 B） —— */

export interface PyramidInfo {
  tilesDir: string;
  width: number;
  height: number;
  tileSize: number;
  maxLevel: number;
}

export interface Preferences {
  selectedCategories: FormatCategory[];
  selectedExtensions: string[];
  sortBy: SortBy;
  sortOrder: SortOrder;
  recentSourceDirs: string[];
  recentTargetDirs: string[];
  showExifOverlay: boolean;
  cacheLimitBytes: number;
  windowWidth: number;
  windowHeight: number;
  customRuleParams: unknown;
}
