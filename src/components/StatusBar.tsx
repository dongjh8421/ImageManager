/**
 * 状态栏（§3）：总数 / 已选数。
 */
interface StatusBarProps {
  total: number;
  selectedCount: number;
}

export function StatusBar({ total, selectedCount }: StatusBarProps) {
  return (
    <div className="status-bar">
      共 {total} 张 | 已选 {selectedCount} 张
    </div>
  );
}
