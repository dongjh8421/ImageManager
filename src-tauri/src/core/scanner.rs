//! 目录扫描器。
//!
//! 负责遍历目录、按格式筛选、识别 RAW↔非RAW 配对、排序，产出
//! `Vec<ImageItem>`。基于 `walkdir`。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::BufReader;
use std::path::Path;

use super::error::AppResult;
use super::exif::{normalize_exif_datetime, read_rawler_metadata};
use super::formats::{FormatRegistry, VIDEO_EXTENSIONS};
use super::models::{BrowseQuery, ImageItem, SortBy, SortOrder, FALLBACK_DATE_TAKEN};
use super::video::read_video_date_taken;

#[derive(Debug, Default, Clone)]
struct PairKinds {
    has_raw: bool,
    has_non_raw_image: bool,
}

impl PairKinds {
    fn add(&mut self, category: super::formats::FormatCategory) {
        if category.is_raw() {
            self.has_raw = true;
        } else if !category.is_video() {
            self.has_non_raw_image = true;
        }
    }

    fn is_pair(&self) -> bool {
        self.has_raw && self.has_non_raw_image
    }
}

/// 目录扫描器。
pub trait Scanner: Send + Sync {
    /// 按查询条件扫描目录，返回排序后的图像条目列表。
    fn scan(&self, query: &BrowseQuery) -> AppResult<Vec<ImageItem>>;

    /// 仅检测某目录中的 RAW↔非RAW 配对关系（§2.1.3 配对提示）。
    /// 返回「文件名主干 → 是否成对」。
    fn detect_pairs(&self, dir: &Path) -> AppResult<HashMap<String, bool>>;
}

/// 基于 walkdir 的扫描器实现。
pub struct WalkdirScanner {
    pub formats: FormatRegistry,
}

impl WalkdirScanner {
    pub fn new(formats: FormatRegistry) -> Self {
        Self { formats }
    }

    /// 从路径提取文件名主干（不含扩展名）。
    fn file_stem(path: &Path) -> String {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string()
    }

    /// 提取扩展名（小写，不含点）。
    fn extension(path: &Path) -> Option<String> {
        path.extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_lowercase())
    }

    /// 快速读取 EXIF DateTimeOriginal，失败返回 None（不抛错，扫描不中断）。
    fn read_date_taken(path: &Path) -> Option<String> {
        let ext = Self::extension(path)?;
        if VIDEO_EXTENSIONS.contains(&ext.as_str()) {
            return read_video_date_taken(path);
        }

        let file = fs::File::open(path).ok()?;
        let mut reader = BufReader::new(file);
        let exif_reader = exif::Reader::new();
        let exif = match exif_reader.read_from_container(&mut reader) {
            Ok(exif) => exif,
            Err(_) => return read_rawler_metadata(path).and_then(|summary| summary.date_taken),
        };

        for field in exif.fields() {
            if field.tag == exif::Tag::DateTimeOriginal {
                let s = field
                    .display_value()
                    .to_string()
                    .trim()
                    .trim_matches('"')
                    .to_string();
                if !s.is_empty() {
                    return normalize_exif_datetime(&s);
                }
            }
        }
        None
    }

    /// 构建条目：包含文件基本信息 + 扫描时读取的 date_taken。
    fn build_item(
        path: std::path::PathBuf,
        formats: &FormatRegistry,
        paired_stems: &HashSet<String>,
        date_taken: Option<String>,
    ) -> Option<ImageItem> {
        let ext = Self::extension(&path)?;
        let category = formats.category_of(&ext)?;
        let metadata = fs::metadata(&path).ok()?;
        let stem = Self::file_stem(&path);

        Some(ImageItem {
            file_name: path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string(),
            extension: ext,
            category,
            media_kind: category.media_kind(),
            size_bytes: metadata.len(),
            has_pair: paired_stems.contains(&stem),
            date_taken,
            exif: None,
            video: None,
            path,
        })
    }

    /// 检查 date_str 是否在 [from, to] 范围内。
    /// date_str 格式可能是 "YYYY-MM-DD" 或带时间的 ISO8601。
    fn date_in_range(date_str: &str, from: &Option<String>, to: &Option<String>) -> bool {
        let d = &date_str[..date_str.len().min(10)]; // YYYY-MM-DD prefix
        if let Some(ref from) = from {
            if d < from.as_str() {
                return false;
            }
        }
        if let Some(ref to) = to {
            if d > to.as_str() {
                return false;
            }
        }
        true
    }

    fn date_matches_parts(date_str: &str, query: &BrowseQuery) -> bool {
        let d = &date_str[..date_str.len().min(10)];
        let year = d.get(0..4).and_then(|v| v.parse::<u16>().ok());
        let month = d.get(5..7).and_then(|v| v.parse::<u8>().ok());
        let day = d.get(8..10).and_then(|v| v.parse::<u8>().ok());

        if query.date_year.is_some() && year != query.date_year {
            return false;
        }
        if query.date_month.is_some() && month != query.date_month {
            return false;
        }
        if query.date_day.is_some() && day != query.date_day {
            return false;
        }
        true
    }

    fn needs_date_filter(query: &BrowseQuery) -> bool {
        query.date_from.is_some()
            || query.date_to.is_some()
            || query.date_year.is_some()
            || query.date_month.is_some()
            || query.date_day.is_some()
    }
}

impl Scanner for WalkdirScanner {
    fn scan(&self, query: &BrowseQuery) -> AppResult<Vec<ImageItem>> {
        let need_dates = Self::needs_date_filter(query) || query.sort_by == SortBy::DateTaken;

        // 收集目录下同名 RAW + 非 RAW 图片，用于配对检测；视频不参与配对。
        let mut pair_kinds_by_stem: HashMap<String, PairKinds> = HashMap::new();
        for entry in walkdir::WalkDir::new(&query.directory)
            .max_depth(if query.recursive { usize::MAX } else { 1 })
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            if let Some(ext) = Self::extension(entry.path()) {
                if let Some(category) = self.formats.category_of(&ext) {
                    pair_kinds_by_stem
                        .entry(Self::file_stem(entry.path()))
                        .or_default()
                        .add(category);
                }
            }
        }
        let paired_stems: HashSet<String> = pair_kinds_by_stem
            .into_iter()
            .filter_map(|(stem, kinds)| kinds.is_pair().then_some(stem))
            .collect();

        // 第二次遍历：构建 ImageItem
        let mut items: Vec<ImageItem> = Vec::new();
        for entry in walkdir::WalkDir::new(&query.directory)
            .max_depth(if query.recursive { usize::MAX } else { 1 })
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            let ext = match Self::extension(entry.path()) {
                Some(e) => e,
                None => continue,
            };

            // 格式筛选
            if !self.formats.is_supported(&ext) {
                continue;
            }
            if let Some(cat) = self.formats.category_of(&ext) {
                if !query.categories.is_empty() && !query.categories.contains(&cat) {
                    continue;
                }
            }
            if !query.extensions.is_empty() && !query.extensions.contains(&ext) {
                continue;
            }

            // 读取拍摄日期（仅在需要时，避免 I/O 开销）
            let date_taken = if need_dates {
                Some(
                    Self::read_date_taken(entry.path())
                        .unwrap_or_else(|| FALLBACK_DATE_TAKEN.to_string()),
                )
            } else {
                None
            };

            // 日期范围过滤
            if let Some(ref d) = date_taken {
                if !Self::date_in_range(d, &query.date_from, &query.date_to) {
                    continue;
                }
                if !Self::date_matches_parts(d, query) {
                    continue;
                }
            } else {
                // 如果设了日期筛选但文件无日期信息，则跳过
                if Self::needs_date_filter(query) {
                    continue;
                }
            }

            if let Some(item) =
                Self::build_item(entry.into_path(), &self.formats, &paired_stems, date_taken)
            {
                items.push(item);
            }
        }

        // 排序
        items.sort_by(|a, b| {
            let cmp = match query.sort_by {
                SortBy::FileName => a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()),
                SortBy::FileSize => a.size_bytes.cmp(&b.size_bytes),
                SortBy::DateTaken => a
                    .date_taken
                    .as_deref()
                    .unwrap_or(FALLBACK_DATE_TAKEN)
                    .cmp(b.date_taken.as_deref().unwrap_or(FALLBACK_DATE_TAKEN))
                    .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase())),
            };
            match query.sort_order {
                SortOrder::Asc => cmp,
                SortOrder::Desc => cmp.reverse(),
            }
        });

        Ok(items)
    }

    fn detect_pairs(&self, dir: &Path) -> AppResult<HashMap<String, bool>> {
        let mut pair_kinds_by_stem: HashMap<String, PairKinds> = HashMap::new();
        for entry in walkdir::WalkDir::new(dir)
            .max_depth(1)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
        {
            if let Some(ext) = Self::extension(entry.path()) {
                if let Some(category) = self.formats.category_of(&ext) {
                    pair_kinds_by_stem
                        .entry(Self::file_stem(entry.path()))
                        .or_default()
                        .add(category);
                }
            }
        }
        let result: HashMap<String, bool> = pair_kinds_by_stem
            .into_iter()
            .map(|(stem, kinds)| (stem, kinds.is_pair()))
            .collect();
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;
    use crate::core::formats::FormatCategory;
    use crate::core::models::{BrowseQuery, SortBy, SortOrder};

    fn paired_stems(entries: &[(&str, super::super::formats::FormatCategory)]) -> HashSet<String> {
        let mut pair_kinds_by_stem: HashMap<String, PairKinds> = HashMap::new();
        for (stem, category) in entries {
            pair_kinds_by_stem
                .entry((*stem).to_string())
                .or_default()
                .add(*category);
        }

        pair_kinds_by_stem
            .into_iter()
            .filter_map(|(stem, kinds)| kinds.is_pair().then_some(stem))
            .collect()
    }

    #[test]
    fn pair_requires_raw_and_non_raw_image_with_same_stem() {
        let stems = paired_stems(&[
            ("single", super::super::formats::FormatCategory::Raw),
            ("movie", super::super::formats::FormatCategory::Video),
            ("movie", super::super::formats::FormatCategory::Raw),
            ("photo", super::super::formats::FormatCategory::Raw),
            ("photo", super::super::formats::FormatCategory::Compressed),
        ]);

        assert!(stems.contains("photo"));
        assert!(!stems.contains("single"));
        assert!(!stems.contains("movie"));
    }

    #[test]
    fn build_item_uses_precomputed_paired_stems() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("imagemanager-pair-{stamp}.rwl"));
        std::fs::write(&path, b"raw").unwrap();

        let mut paired = HashSet::new();
        paired.insert(path.file_stem().unwrap().to_string_lossy().to_string());

        let item = WalkdirScanner::build_item(
            path.clone(),
            &FormatRegistry::new(),
            &paired,
            Some("2024-01-02".to_string()),
        )
        .unwrap();

        std::fs::remove_file(path).ok();

        assert!(item.has_pair);
    }

    #[test]
    fn date_parts_filter_can_match_month_without_year() {
        let query = BrowseQuery {
            directory: PathBuf::from("/tmp"),
            categories: Vec::new(),
            extensions: Vec::new(),
            sort_by: SortBy::DateTaken,
            sort_order: SortOrder::Asc,
            recursive: false,
            date_from: None,
            date_to: None,
            date_year: None,
            date_month: Some(3),
            date_day: None,
        };

        assert!(WalkdirScanner::date_matches_parts("2024-03-19", &query));
        assert!(WalkdirScanner::date_matches_parts("1990-03-01", &query));
        assert!(!WalkdirScanner::date_matches_parts("2024-04-19", &query));
    }

    #[test]
    fn date_filter_keeps_unknown_date_files_at_fallback_date() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("imagemanager-scan-{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("unknown-date.jpg");
        std::fs::write(&path, b"not a real jpeg").unwrap();

        let scanner = WalkdirScanner::new(FormatRegistry::new());
        let items = scanner
            .scan(&BrowseQuery {
                directory: PathBuf::from(&dir),
                categories: vec![FormatCategory::Compressed],
                extensions: Vec::new(),
                sort_by: SortBy::DateTaken,
                sort_order: SortOrder::Asc,
                recursive: false,
                date_from: Some("1990-01-01".to_string()),
                date_to: Some("1990-12-31".to_string()),
                date_year: None,
                date_month: None,
                date_day: None,
            })
            .unwrap();

        std::fs::remove_dir_all(&dir).ok();

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].date_taken.as_deref(), Some("1990-01-01"));
    }
}
