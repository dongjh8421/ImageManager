/**
 * 应用根组件 + 全局状态。
 *
 * 布局对应需求 §3 界面草图。
 */

import { useCallback, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import { FilterBar } from "./components/FilterBar";
import { Toolbar } from "./components/Toolbar";
import { ThumbnailGrid } from "./components/ThumbnailGrid";
import { StatusBar } from "./components/StatusBar";
import { ClassifyBar } from "./components/ClassifyBar";
import { Lightbox } from "./components/Lightbox";
import { ClassifyDialog } from "./components/ClassifyDialog";
import { SettingsDialog } from "./components/SettingsDialog";
import { browseDirectory } from "./api/client";
import type {
  BrowseQuery,
  FormatCategory,
  ImageItem,
  SortBy,
  SortOrder,
} from "./api/types";

/** 前端可选择的格式分类标签 */
const CATEGORY_LABELS: { key: FormatCategory; label: string }[] = [
  { key: "raw", label: "RAW" },
  { key: "compressed", label: "JPEG/PNG" },
  { key: "modern", label: "HEIC/AVIF" },
  { key: "video", label: "视频" },
];

function dateParts(dateTaken: string | null): { year: number; month: number; day: number } | null {
  if (!dateTaken) return null;
  const match = dateTaken.slice(0, 10).match(/^(\d{4})-(\d{2})-(\d{2})$/);
  if (!match) return null;

  return {
    year: Number(match[1]),
    month: Number(match[2]),
    day: Number(match[3]),
  };
}

export function App() {
  // 目录
  const [sourceDir, setSourceDir] = useState<string>("");
  // 递归子目录
  const [recursive, setRecursive] = useState(true);
  // 筛选
  const [selectedCategories, setSelectedCategories] = useState<
    FormatCategory[]
  >(["raw", "compressed"]);
  // 排序
  const [sortBy, setSortBy] = useState<SortBy>("date_taken");
  const [sortOrder, setSortOrder] = useState<SortOrder>("desc");
  // 搜索
  const [search, setSearch] = useState("");
  // 日期筛选
  const [dateYear, setDateYear] = useState<number | "">("");
  const [dateMonth, setDateMonth] = useState<number | "">("");
  const [dateDay, setDateDay] = useState<number | "">("");
  // 数据
  const [items, setItems] = useState<ImageItem[]>([]);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  // 灯箱
  const [lightboxIndex, setLightboxIndex] = useState<number | null>(null);
  // 对话框
  const [classifyOpen, setClassifyOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  // 加载
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(async () => {
    if (!sourceDir) return;
    setLoading(true);
    try {
      const query: BrowseQuery = {
        directory: sourceDir,
        categories: selectedCategories,
        extensions: [],
        sortBy,
        sortOrder,
        recursive,
        dateYear: dateYear || undefined,
        dateMonth: dateMonth || undefined,
        dateDay: dateDay || undefined,
      };
      const result = await browseDirectory(query);
      setItems(result);
      setSelected(new Set());
    } catch (e) {
      console.error("浏览目录失败:", e);
    } finally {
      setLoading(false);
    }
  }, [sourceDir, selectedCategories, sortBy, sortOrder, recursive, dateYear, dateMonth, dateDay]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  // 多条件过滤：搜索 + 日期范围
  // 监听原生灯箱导航事件

  useEffect(() => {
    const unlisten = listen<string>("lightbox-nav", (event) => {
      if (event.payload === "close") {
        setLightboxIndex(null);
      } else if (event.payload === "prev") {
        setLightboxIndex((idx) => idx !== null ? Math.max(0, idx - 1) : null);
      } else if (event.payload === "next") {
        setLightboxIndex((idx) => idx !== null ? Math.min(items.length - 1, idx + 1) : null);
      }
    });
    return () => { unlisten.then((u) => u()); };
  }, [items.length]);
  const filtered = useMemo(() => {
    let list = items;

    // 搜索过滤
    if (search) {
      const s = search.toLowerCase();
      list = list.filter((it) => it.fileName.toLowerCase().includes(s));
    }

    // 日期筛选（后端已做，前端兜底）
    if (dateYear || dateMonth || dateDay) {
      list = list.filter((it) => {
        const parts = dateParts(it.dateTaken);
        if (!parts) return false;
        if (dateYear && parts.year !== dateYear) return false;
        if (dateMonth && parts.month !== dateMonth) return false;
        if (dateDay && parts.day !== dateDay) return false;
        return true;
      });
    }

    return list;
  }, [items, search, dateYear, dateMonth, dateDay]);

  const dateOptions = useMemo(() => {
    const years = new Set<number>();
    const months = new Set<number>();
    const days = new Set<number>();

    for (const item of items) {
      const parts = dateParts(item.dateTaken);
      if (!parts) continue;
      years.add(parts.year);
      months.add(parts.month);
      days.add(parts.day);
    }

    return {
      years: Array.from(years).sort((a, b) => b - a),
      months: Array.from(months).sort((a, b) => a - b),
      days: Array.from(days).sort((a, b) => a - b),
    };
  }, [items]);

  return (
    <div className="app">
      <header className="app__top">
        <FilterBar
          categories={CATEGORY_LABELS}
          selected={selectedCategories}
          onChange={setSelectedCategories}
        />
        <Toolbar
          sourceDir={sourceDir}
          onSelectDir={setSourceDir}
          sortBy={sortBy}
          sortOrder={sortOrder}
          onSortByChange={setSortBy}
          onSortOrderChange={setSortOrder}
          search={search}
          onSearchChange={setSearch}
          dateYear={dateYear}
          dateMonth={dateMonth}
          dateDay={dateDay}
          dateOptions={dateOptions}
          onDateYearChange={setDateYear}
          onDateMonthChange={setDateMonth}
          onDateDayChange={setDateDay}
          recursive={recursive}
          onRecursiveChange={setRecursive}
          onOpenSettings={() => setSettingsOpen(true)}
        />
      </header>

      <main className="app__main">
        {!sourceDir ? (
          <div className="grid grid--empty">
            请选择源目录以浏览图片 / 视频
          </div>
        ) : loading ? (
          <div className="grid grid--empty">正在加载...</div>
        ) : (
          <ThumbnailGrid
            items={filtered}
            selected={selected}
            onSelect={setSelected}
            onOpen={(index) => setLightboxIndex(index)}
          />
        )}
      </main>

      <footer className="app__bottom">
        <StatusBar total={items.length} selectedCount={selected.size} />
        <ClassifyBar onStartClassify={() => setClassifyOpen(true)} />
      </footer>

      {lightboxIndex !== null && (
        <Lightbox
          items={filtered}
          index={lightboxIndex}
          onClose={() => setLightboxIndex(null)}
          onNavigate={setLightboxIndex}
        />
      )}

      {classifyOpen && (
        <ClassifyDialog
          initialSourceDir={sourceDir}
          onClose={() => setClassifyOpen(false)}
        />
      )}
      {settingsOpen && (
        <SettingsDialog onClose={() => setSettingsOpen(false)} />
      )}
    </div>
  );
}
