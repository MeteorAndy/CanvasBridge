interface Props {
  count: number;
  busy: boolean;
  onSelectAll: () => void;
  onClear: () => void;
  onDelete: () => void;
  onExport: () => void;
}

export default function BatchToolbar({ count, busy, onSelectAll, onClear, onDelete, onExport }: Props) {
  return (
    <div className="batch-toolbar" role="toolbar" aria-label="批量操作" aria-busy={busy}>
      <span className="batch-count" aria-live="polite">已选择 {count} 项</span>
      <button type="button" className="batch-btn" onClick={onSelectAll} disabled={busy}>全选</button>
      <button type="button" className="batch-btn" onClick={onExport} disabled={busy}>{busy ? "导出中..." : "导出"}</button>
      <button type="button" className="batch-btn batch-btn-danger" onClick={onDelete} disabled={busy}>删除</button>
      <button type="button" className="batch-btn" onClick={onClear} disabled={busy}>取消选择</button>
    </div>
  );
}
