/**
 * 工具栏（§3）：源目录选择、排序、搜索、日期范围、递归开关、设置入口。
 */

import { open } from "@tauri-apps/plugin-dialog";
import type { SortBy, SortOrder } from "../api/types";

interface ToolbarProps {
  sourceDir: string;
  onSelectDir: (dir: string) => void;
  sortBy: SortBy;
  sortOrder: SortOrder;
  onSortByChange: (s: SortBy) => void;
  onSortOrderChange: (s: SortOrder) => void;
  search: string;
  onSearchChange: (s: string) => void;
  dateYear: number | "";
  dateMonth: number | "";
  dateDay: number | "";
  dateOptions: {
    years: number[];
    months: number[];
    days: number[];
  };
  onDateYearChange: (value: number | "") => void;
  onDateMonthChange: (value: number | "") => void;
  onDateDayChange: (value: number | "") => void;
  recursive: boolean;
  onRecursiveChange: (r: boolean) => void;
  onOpenSettings: () => void;
}

const SORT_LABELS: { key: SortBy; label: string }[] = [
  { key: "date_taken", label: "拍摄日期" },
  { key: "file_name", label: "文件名" },
  { key: "file_size", label: "文件大小" },
];

export function Toolbar({
  sourceDir,
  onSelectDir,
  sortBy,
  sortOrder,
  onSortByChange,
  onSortOrderChange,
  search,
  onSearchChange,
  dateYear,
  dateMonth,
  dateDay,
  dateOptions,
  onDateYearChange,
  onDateMonthChange,
  onDateDayChange,
  recursive,
  onRecursiveChange,
  onOpenSettings,
}: ToolbarProps) {
  const pickDir = async () => {
    const selected = await open({ directory: true, multiple: false });
    if (selected && typeof selected === "string") {
      onSelectDir(selected);
    }
  };
  const hasDateFilter = Boolean(dateYear || dateMonth || dateDay);
  const clearDateFilter = () => {
    onDateYearChange("");
    onDateMonthChange("");
    onDateDayChange("");
  };

  return (
    <div className="toolbar">
      <button className="toolbar__pick-dir" onClick={pickDir}>
        📁 {sourceDir ? sourceDir.split("/").pop() : "选择目录"}
      </button>

      <label className="toolbar__recursive" title="包含子目录">
        <input
          type="checkbox"
          checked={recursive}
          onChange={(e) => onRecursiveChange(e.target.checked)}
        />
        子目录
      </label>

      <select
        className="toolbar__sort"
        value={sortBy}
        onChange={(e) => onSortByChange(e.target.value as SortBy)}
      >
        {SORT_LABELS.map(({ key, label }) => (
          <option key={key} value={key}>
            {label}
          </option>
        ))}
      </select>
      <button
        className="toolbar__order"
        onClick={() =>
          onSortOrderChange(sortOrder === "desc" ? "asc" : "desc")
        }
      >
        {sortOrder === "desc" ? "↓" : "↑"}
      </button>

      <div className="toolbar__date-range">
        <select
          className="toolbar__date"
          value={dateYear}
          onChange={(e) => onDateYearChange(e.target.value ? Number(e.target.value) : "")}
          title="按年份筛选"
        >
          <option value="">年份</option>
          {dateOptions.years.map((year) => (
            <option key={year} value={year}>
              {year}
            </option>
          ))}
        </select>
        <select
          className="toolbar__date toolbar__date--short"
          value={dateMonth}
          onChange={(e) => onDateMonthChange(e.target.value ? Number(e.target.value) : "")}
          title="按月份筛选"
        >
          <option value="">月份</option>
          {dateOptions.months.map((month) => (
            <option key={month} value={month}>
              {month.toString().padStart(2, "0")}
            </option>
          ))}
        </select>
        <select
          className="toolbar__date toolbar__date--short"
          value={dateDay}
          onChange={(e) => onDateDayChange(e.target.value ? Number(e.target.value) : "")}
          title="按日期筛选"
        >
          <option value="">日期</option>
          {dateOptions.days.map((day) => (
            <option key={day} value={day}>
              {day.toString().padStart(2, "0")}
            </option>
          ))}
        </select>
        {hasDateFilter && (
          <button
            className="toolbar__date-clear"
            type="button"
            onClick={clearDateFilter}
            title="清除日期筛选"
          >
            清除
          </button>
        )}
      </div>

      <input
        className="toolbar__search"
        type="text"
        placeholder="🔍 搜索..."
        value={search}
        onChange={(e) => onSearchChange(e.target.value)}
      />
      <button className="toolbar__settings" onClick={onOpenSettings}>
        ⚙ 设置
      </button>
    </div>
  );
}
