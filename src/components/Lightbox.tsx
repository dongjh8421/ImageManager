/**
 * 大图 / 视频灯箱预览（§2.1.3）。
 *
 * - 图片：调后端 open_native_lightbox → winit 原生窗口渲染，无 GPU 纹理上限
 * - 视频：内置原生 <video> 播放器，H.265 转码兜底
 */

import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";

import type { ExifSummary, ImageItem, VideoMeta } from "../api/types";
import { getExif, getPreviewImage, getVideoMetadata, transcodeVideo } from "../api/client";

interface LightboxProps {
  items: ImageItem[];
  index: number;
  onClose: () => void;
  onNavigate: (index: number) => void;
}

export function Lightbox({ items, index, onClose, onNavigate }: LightboxProps) {
  const current = items[index];
  const isVideo = current?.mediaKind === "video";

  const [exif, setExif] = useState<ExifSummary | null>(null);
  const [videoMeta, setVideoMeta] = useState<VideoMeta | null>(null);
  const [infoOpen, setInfoOpen] = useState(false);

  const [videoSrc, setVideoSrc] = useState<string | null>(null);
  const [videoTranscoding, setVideoTranscoding] = useState(false);
  const videoTranscodeTried = useRef(false);

  const [imageSrc, setImageSrc] = useState<string | null>(null);
  const [imageLoading, setImageLoading] = useState(false);

  // 视频重置
  useEffect(() => {
    videoTranscodeTried.current = false;
    setVideoTranscoding(false);
    setVideoSrc(current && isVideo ? convertFileSrc(current.path) : null);
    setImageSrc(null);
    setImageLoading(false);
  }, [current, isVideo]);

  const handleVideoError = useCallback(async () => {
    if (!current || videoTranscodeTried.current) return;
    videoTranscodeTried.current = true;
    setVideoTranscoding(true);
    try { const out = await transcodeVideo(current.path); setVideoSrc(convertFileSrc(out)); }
    catch { /* ignore */ }
    finally { setVideoTranscoding(false); }
  }, [current]);

  // 加载元数据 + 图片预览
  useEffect(() => {
    if (!current) return;
    let disposed = false;
    setExif(null);
    setVideoMeta(null);
    setInfoOpen(false);

    if (isVideo) {
      getVideoMetadata(current.path).then(m => { if (!disposed) setVideoMeta(m); }).catch(() => {});
    } else {
      setImageLoading(true);
      setImageSrc(null);
      Promise.all([
        getExif(current.path).then((e) => {
          if (!disposed) setExif(e);
        }).catch(() => {}),
        getPreviewImage(current.path, 8192).then((bytes) => {
          if (disposed) return;
          const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)], { type: "image/jpeg" }));
          setImageSrc(url);
        }).catch(() => {
          if (!disposed) setImageSrc(null);
        }),
      ]).finally(() => {
        if (!disposed) setImageLoading(false);
      });
    }
    return () => {
      disposed = true;
    };
  }, [current, isVideo]);

  useEffect(() => {
    return () => {
      if (imageSrc) {
        URL.revokeObjectURL(imageSrc);
      }
    };
  }, [imageSrc]);

  // 键盘导航
  const keyDown = useCallback((e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    if (e.key === "ArrowLeft") onNavigate(Math.max(0, index - 1));
    if (e.key === "ArrowRight") onNavigate(Math.min(items.length - 1, index + 1));
  }, [index, items.length, onClose, onNavigate]);

  useEffect(() => {
    window.addEventListener("keydown", keyDown);
    return () => window.removeEventListener("keydown", keyDown);
  }, [keyDown]);

  if (!current) return null;

  return (
    <div className="lightbox" onClick={onClose}>
      <div className="lightbox__content" onClick={e => e.stopPropagation()}>
        <button className="lightbox__close" onClick={onClose}>✕</button>
        <button className={`lightbox__info-toggle${infoOpen ? " lightbox__info-toggle--active" : ""}`} onClick={() => setInfoOpen(o => !o)} title={infoOpen ? "隐藏信息" : "显示信息"} aria-label={infoOpen ? "隐藏信息" : "显示信息"} aria-pressed={infoOpen}>i</button>
        <button className="lightbox__nav lightbox__nav--prev" onClick={() => onNavigate(Math.max(0, index - 1))}>‹</button>
        <button className="lightbox__nav lightbox__nav--next" onClick={() => onNavigate(Math.min(items.length - 1, index + 1))}>›</button>

        {isVideo ? (
          videoTranscoding ? <div className="lightbox__loading">转码中…</div> :
          <video key={videoSrc ?? current.path} className="lightbox__video" src={videoSrc ?? convertFileSrc(current.path)} controls autoPlay onError={handleVideoError} style={{ maxWidth: "90vw", maxHeight: "80vh" }} />
        ) : imageLoading ? (
          <div className="lightbox__loading">加载预览中...</div>
        ) : imageSrc ? (
          <img className="lightbox__image" src={imageSrc} alt={current.fileName} />
        ) : (
          <div className="lightbox__loading">预览加载失败</div>
        )}

        {infoOpen && (
          <div className="lightbox__info">
            <h3>{current.fileName}</h3>
            <p>{current.extension.toUpperCase()} · {formatBytes(current.sizeBytes)}</p>
            {isVideo && videoMeta ? <>
              {videoMeta.dateRecorded && <p>录制: {videoMeta.dateRecorded}</p>}
              {videoMeta.deviceModel && <p>设备: {videoMeta.deviceModel}</p>}
              {videoMeta.dimensions && <p>分辨率: {videoMeta.dimensions[0]}×{videoMeta.dimensions[1]}</p>}
              {videoMeta.durationSecs && <p>时长: {fmtDuration(videoMeta.durationSecs)}</p>}
              {videoMeta.codec && <p>编码: {videoMeta.codec}</p>}
              {videoMeta.frameRate && <p>帧率: {videoMeta.frameRate} fps</p>}
              {videoMeta.bitRate && <p>码率: {formatBytes(videoMeta.bitRate)}/s</p>}
            </> : exif ? <>
              {exif.dateTaken && <p>拍摄: {exif.dateTaken}</p>}
              {exif.cameraModel && <p>相机: {exif.cameraModel}</p>}
              {exif.dimensions && <p>分辨率: {exif.dimensions[0]}×{exif.dimensions[1]}</p>}
              {exif.iso && <p>ISO: {exif.iso}</p>}
              {exif.aperture && <p>光圈: f/{exif.aperture}</p>}
              {exif.shutterSpeed && <p>快门: {exif.shutterSpeed}</p>}
              {exif.focalLength && <p>焦距: {exif.focalLength}mm</p>}
            </> : <p>加载元数据中...</p>}
          </div>
        )}

        <div className="lightbox__counter">{index + 1} / {items.length}</div>
      </div>
    </div>
  );
}

function formatBytes(bytes: number): string { if (bytes > 1_000_000) return (bytes/1_000_000).toFixed(1)+" MB"; if (bytes > 1_000) return (bytes/1_000).toFixed(1)+" KB"; return bytes+" B"; }
function fmtDuration(secs: number): string { const m = Math.floor(secs/60); const s = Math.floor(secs%60); return `${m}:${s.toString().padStart(2,"0")}`; }
