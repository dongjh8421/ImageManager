/**
 * 分类向导（§2.2.3 操作流程）。
 *
 * 步骤：选规则 → 配置选项 → 预览清单 → 确认执行。
 */

import { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";

import {
  listRules,
  previewClassification,
  executeClassification,
} from "../api/client";
import type {
  ClassifyOptions,
  ConflictPolicy,
  DateGranularity,
  Operation,
  PlannedAction,
  RuleInfo,
} from "../api/types";

interface ClassifyDialogProps {
  onClose: () => void;
  initialSourceDir?: string;
}

export function ClassifyDialog({ onClose, initialSourceDir = "" }: ClassifyDialogProps) {
  const [rules, setRules] = useState<RuleInfo[]>([]);
  const [ruleId, setRuleId] = useState("date");
  const [sourceDir, setSourceDir] = useState(initialSourceDir);
  const [targetRoot, setTargetRoot] = useState("");
  const [operation, setOperation] = useState<Operation>("move");
  const [conflictPolicy, setConflictPolicy] = useState<ConflictPolicy>("rename");
  const [splitRaw, setSplitRaw] = useState(true);
  const [dateGranularity, setDateGranularity] = useState<DateGranularity>("day");
  const [preview, setPreview] = useState<PlannedAction[] | null>(null);
  const [result, setResult] = useState<string>("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    listRules().then(setRules).catch(console.error);
  }, []);

  const pickSource = async () => {
    const s = await open({ directory: true, multiple: false });
    if (s && typeof s === "string") setSourceDir(s);
  };

  const pickTarget = async () => {
    const s = await open({ directory: true, multiple: false });
    if (s && typeof s === "string") setTargetRoot(s);
  };

  const doPreview = useCallback(async () => {
    if (!sourceDir || !targetRoot || !ruleId) return;
    setLoading(true);
    try {
      const options: ClassifyOptions = {
        splitRaw,
        dateGranularity,
        extra: null,
      };
      const actions = await previewClassification(sourceDir, ruleId, options, {
        targetRoot,
        operation,
        conflictPolicy,
      });
      setPreview(actions);
    } catch (e) {
      setResult(String(e));
    } finally {
      setLoading(false);
    }
  }, [sourceDir, targetRoot, ruleId, splitRaw, dateGranularity, operation, conflictPolicy]);

  const doExecute = async () => {
    if (!preview) return;
    setLoading(true);
    try {
      const res = await executeClassification(preview, {
        targetRoot,
        operation,
        conflictPolicy,
      });
      setResult(
        `完成! 成功: ${res.succeeded}, 跳过: ${res.skipped}, 失败: ${res.failed}`
      );
      setPreview(null);
    } catch (e) {
      setResult(String(e));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="dialog">
      <div className="dialog__panel" style={{ maxWidth: 700, maxHeight: "80vh", overflow: "auto" }}>
        <h2>一键分类</h2>

        {/* 步骤 1: 选择源/目标 */}
        <label>源目录</label>
        <div style={{ display: "flex", gap: 8 }}>
          <input
            value={sourceDir}
            readOnly
            placeholder="选择要整理的目录..."
            style={{ flex: 1 }}
          />
          <button onClick={pickSource}>浏览</button>
        </div>

        <label>目标根目录</label>
        <div style={{ display: "flex", gap: 8 }}>
          <input
            value={targetRoot}
            readOnly
            placeholder="选择整理后的存放位置..."
            style={{ flex: 1 }}
          />
          <button onClick={pickTarget}>浏览</button>
        </div>

        {/* 步骤 2: 规则 + 选项 */}
        <label>分类规则</label>
        <select value={ruleId} onChange={(e) => setRuleId(e.target.value)}>
          {rules.map((r) => (
            <option key={r.id} value={r.id}>
              {r.name}
            </option>
          ))}
        </select>

        <label>
          <input
            type="checkbox"
            checked={splitRaw}
            onChange={(e) => setSplitRaw(e.target.checked)}
          />
          分离 RAW / 非RAW / 视频 大文件夹
        </label>

        <label>日期粒度</label>
        <select
          value={dateGranularity}
          onChange={(e) =>
            setDateGranularity(e.target.value as DateGranularity)
          }
        >
          <option value="year">按年</option>
          <option value="month">按月</option>
          <option value="day">按日</option>
          <option value="flat_day">按日单层</option>
        </select>

        <label>操作方式</label>
        <select
          value={operation}
          onChange={(e) => setOperation(e.target.value as Operation)}
        >
          <option value="move">移动</option>
          <option value="copy">复制</option>
        </select>

        <label>文件名冲突</label>
        <select
          value={conflictPolicy}
          onChange={(e) =>
            setConflictPolicy(e.target.value as ConflictPolicy)
          }
        >
          <option value="rename">自动重命名</option>
          <option value="skip">跳过</option>
          <option value="overwrite">覆盖</option>
        </select>

        {/* 步骤 3: 预览 */}
        <div style={{ marginTop: 12 }}>
          <button onClick={doPreview} disabled={loading}>
            {loading ? "分析中..." : "预览分类结果"}
          </button>
        </div>

        {preview && (
          <div style={{ marginTop: 12 }}>
            <h3>预览清单 ({preview.length} 个文件)</h3>
            <div
              style={{
                maxHeight: 200,
                overflow: "auto",
                fontSize: 12,
                background: "#1a1a1a",
                padding: 8,
                borderRadius: 4,
              }}
            >
              {preview.map((a, i) => (
                <div key={i} style={{ marginBottom: 2 }}>
                  {a.source.split("/").pop()} → {relativeDestination(a.destination, targetRoot)}
                  {a.conflictResolved && (
                    <span style={{ color: "#ffaa00" }}> (冲突已处理)</span>
                  )}
                </div>
              ))}
            </div>
            <button onClick={doExecute} style={{ marginTop: 8 }}>
              确认执行
            </button>
          </div>
        )}

        {result && (
          <p style={{ marginTop: 12, color: "#4a9eff" }}>{result}</p>
        )}

        <div style={{ marginTop: 16 }}>
          <button onClick={onClose}>关闭</button>
        </div>
      </div>
    </div>
  );
}

function relativeDestination(destination: string, targetRoot: string): string {
  if (!targetRoot) return destination;
  const normalizedRoot = targetRoot.endsWith("/") ? targetRoot : `${targetRoot}/`;
  return destination.startsWith(normalizedRoot)
    ? destination.slice(normalizedRoot.length)
    : destination;
}
