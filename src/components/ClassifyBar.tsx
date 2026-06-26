/**
 * 底部分类操作条（§3）：源/目标目录显示 + 一键分类入口。
 */
interface ClassifyBarProps {
  onStartClassify: () => void;
}

export function ClassifyBar({ onStartClassify }: ClassifyBarProps) {
  return (
    <div className="classify-bar">
      <button className="classify-bar__start" onClick={onStartClassify}>
        一键分类 ▼
      </button>
      {/* TODO: 显示当前源目录 / 目标目录（可点击用 dialog 重选） */}
    </div>
  );
}
