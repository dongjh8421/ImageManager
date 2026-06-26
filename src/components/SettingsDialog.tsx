/**
 * 设置面板（§2.1.4 缓存设置 + §4.2 偏好）。
 */

import { useCallback, useEffect, useState } from "react";

import {
  getCacheStats,
  clearCache,
  setCacheLimit,
  loadPreferences,
  savePreferences,
} from "../api/client";
import type { CacheStats, Preferences } from "../api/types";

interface SettingsDialogProps {
  onClose: () => void;
}

export function SettingsDialog({ onClose }: SettingsDialogProps) {
  const [stats, setStats] = useState<CacheStats | null>(null);
  const [prefs, setPrefs] = useState<Preferences | null>(null);
  const [limitMB, setLimitMB] = useState(2048);
  const [msg, setMsg] = useState("");

  const load = useCallback(async () => {
    try {
      const [s, p] = await Promise.all([getCacheStats(), loadPreferences()]);
      setStats(s);
      setPrefs(p);
      setLimitMB(Math.round(s.limitBytes / (1024 * 1024)));
    } catch (e) {
      console.error(e);
    }
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const doClearCache = async () => {
    await clearCache();
    setMsg("缓存已清空");
    load();
  };

  const doSetLimit = async () => {
    await setCacheLimit(limitMB * 1024 * 1024);
    setMsg("缓存上限已更新");
    load();
  };

  const doSavePrefs = async () => {
    if (!prefs) return;
    await savePreferences({
      ...prefs,
      cacheLimitBytes: limitMB * 1024 * 1024,
    });
    setMsg("设置已保存");
  };

  if (!stats || !prefs) {
    return (
      <div className="dialog">
        <div className="dialog__panel">
          <h2>设置</h2>
          <p>加载中...</p>
          <button onClick={onClose}>关闭</button>
        </div>
      </div>
    );
  }

  return (
    <div className="dialog">
      <div className="dialog__panel">
        <h2>设置</h2>

        <h3>缩略图缓存</h3>
        <p>
          占用: {formatBytes(stats.usedBytes)} / {formatBytes(stats.limitBytes)}{" "}
          ({stats.entryCount} 个)
        </p>
        <button onClick={doClearCache}>一键清空缓存</button>

        <label>
          容量上限 (MB):
          <input
            type="number"
            value={limitMB}
            onChange={(e) => setLimitMB(Number(e.target.value))}
            min={100}
            step={100}
          />
        </label>
        <button onClick={doSetLimit}>应用上限</button>

        <h3 style={{ marginTop: 20 }}>显示偏好</h3>
        <label>
          <input
            type="checkbox"
            checked={prefs.showExifOverlay}
            onChange={(e) =>
              setPrefs({ ...prefs, showExifOverlay: e.target.checked })
            }
          />
          显示 EXIF 信息叠加
        </label>

        <div style={{ marginTop: 16 }}>
          <button onClick={doSavePrefs}>保存设置</button>
          <button onClick={onClose}>关闭</button>
        </div>

        {msg && <p style={{ color: "#4a9eff", marginTop: 8 }}>{msg}</p>}
      </div>
    </div>
  );
}

function formatBytes(bytes: number): string {
  if (bytes > 1_000_000_000) return (bytes / 1_000_000_000).toFixed(1) + " GB";
  if (bytes > 1_000_000) return (bytes / 1_000_000).toFixed(1) + " MB";
  if (bytes > 1_000) return (bytes / 1_000).toFixed(1) + " KB";
  return bytes + " B";
}
