/**
 * 格式筛选栏（§2.1.2 / §3）。
 *
 * 多选格式、全选/反选。
 */

import type { FormatCategory } from "../api/types";

interface FilterBarProps {
  categories: { key: FormatCategory; label: string }[];
  selected: FormatCategory[];
  onChange: (next: FormatCategory[]) => void;
}

export function FilterBar({ categories, selected, onChange }: FilterBarProps) {
  const allKeys = categories.map((c) => c.key);

  const toggle = (key: FormatCategory) => {
    if (selected.includes(key)) {
      onChange(selected.filter((k) => k !== key));
    } else {
      onChange([...selected, key]);
    }
  };

  const selectAll = () => onChange([...allKeys]);
  const invert = () => onChange(allKeys.filter((k) => !selected.includes(k)));

  return (
    <div className="filter-bar">
      <span className="filter-bar__label">格式筛选:</span>
      {categories.map(({ key, label }) => (
        <label key={key} className="filter-bar__item">
          <input
            type="checkbox"
            checked={selected.includes(key)}
            onChange={() => toggle(key)}
          />
          {label}
        </label>
      ))}
      <button className="filter-bar__action" onClick={selectAll}>
        全选
      </button>
      <button className="filter-bar__action" onClick={invert}>
        反选
      </button>
    </div>
  );
}
