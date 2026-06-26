/**
 * 缩略图网格（§2.1.3 / §3）。
 *
 * 虚拟滚动（react-virtuoso）、缩略图懒加载（getThumbnail）、
 * 多选、配对角标、视频时长角标。
 */

import {
  forwardRef,
  useCallback,
  useEffect,
  useRef,
  useState,
  type HTMLAttributes,
} from "react";
import { VirtuosoGrid } from "react-virtuoso";

import type { ImageItem, Thumbnail } from "../api/types";
import { getThumbnail } from "../api/client";

interface ThumbnailGridProps {
  items: ImageItem[];
  selected: Set<string>;
  onSelect: (next: Set<string>) => void;
  onOpen: (index: number) => void;
}

/** 缩略图缓存：path → Thumbnail */
const thumbCache = new Map<string, Thumbnail>();

function ThumbCell({
  item,
  isSelected,
  onSelect,
  onOpen,
  index,
}: {
  item: ImageItem;
  isSelected: boolean;
  onSelect: (path: string) => void;
  onOpen: (index: number) => void;
  index: number;
}) {
  const [thumb, setThumb] = useState<Thumbnail | null>(
    thumbCache.get(item.path) ?? null
  );
  const [src, setSrc] = useState<string | undefined>();
  const loading = useRef(false);

  useEffect(() => {
    setThumb(thumbCache.get(item.path) ?? null);
    loading.current = false;
  }, [item.path]);

  useEffect(() => {
    if (thumb || loading.current) return;
    loading.current = true;
    getThumbnail(item.path)
      .then((t) => {
        thumbCache.set(item.path, t);
        setThumb(t);
      })
      .catch(() => {});
  }, [item.path, thumb]);

  useEffect(() => {
    if (!thumb) {
      setSrc(undefined);
      return;
    }

    const url = URL.createObjectURL(
      new Blob([new Uint8Array(thumb.bytes)], { type: "image/jpeg" })
    );
    setSrc(url);

    return () => URL.revokeObjectURL(url);
  }, [thumb]);

  return (
    <div
      className={`thumb-cell${isSelected ? " thumb-cell--selected" : ""}`}
      onClick={() => onOpen(index)}
    >
      <div className="thumb-cell__img">
        {src ? (
          <img src={src} alt={item.fileName} loading="lazy" />
        ) : (
          <div className="thumb-cell__placeholder" />
        )}
        {item.hasPair && <span className="thumb-cell__pair-badge">RAW+JPEG</span>}
        {item.mediaKind === "video" && (
          <span className="thumb-cell__video-badge">▶</span>
        )}
      </div>
      <div className="thumb-cell__info">
        <span className="thumb-cell__name">{item.fileName}</span>
        {/* EXIF 日期 + 机型叠加 */}
        {item.dateTaken && (
          <span className="thumb-cell__date">
            {item.dateTaken.slice(0, 10)}
          </span>
        )}
      </div>
      <input
        type="checkbox"
        className="thumb-cell__check"
        checked={isSelected}
        onChange={(e) => {
          e.stopPropagation();
          onSelect(item.path);
        }}
        onClick={(e) => e.stopPropagation()}
      />
    </div>
  );
}

const GridList = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(
  ({ style, ...props }, ref) => (
    <div
      {...props}
      ref={ref}
      className="grid"
      style={style}
    />
  )
);
GridList.displayName = "GridList";

const GridItem = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(
  ({ style, ...props }, ref) => (
    <div
      {...props}
      ref={ref}
      className="grid__item"
      style={style}
    />
  )
);
GridItem.displayName = "GridItem";

export function ThumbnailGrid({
  items,
  selected,
  onSelect,
  onOpen,
}: ThumbnailGridProps) {
  const toggleSelect = useCallback(
    (path: string) => {
      const next = new Set(selected);
      if (next.has(path)) next.delete(path);
      else next.add(path);
      onSelect(next);
    },
    [selected, onSelect]
  );

  if (items.length === 0) {
    return (
      <div className="grid grid--empty">
        请选择源目录以浏览图片 / 视频
      </div>
    );
  }

  return (
    <VirtuosoGrid
      className="grid-scroller"
      data={items}
      computeItemKey={(_, item) => item.path}
      components={{
        List: GridList,
        Item: GridItem,
      }}
      increaseViewportBy={{ top: 600, bottom: 900 }}
      overscan={{ main: 600, reverse: 300 }}
      itemContent={(i, item) => (
        <ThumbCell
          item={item}
          index={i}
          isSelected={selected.has(item.path)}
          onSelect={toggleSelect}
          onOpen={onOpen}
        />
      )}
    />
  );
}
