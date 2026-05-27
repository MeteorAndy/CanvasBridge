interface Props {
  count: number;
  onSelectAll: () => void;
  onClear: () => void;
  onDelete: () => void;
  onExport: () => void;
}

export default function BatchToolbar({ count, onSelectAll, onClear, onDelete, onExport }: Props) {
  return (
    <div className="batch-toolbar">
      <span className="batch-count">已选择 {count} 项</span>
      <button className="batch-btn" onClick={onSelectAll}>全选</button>
      <button className="batch-btn batch-btn-danger" onClick={onDelete}>删除</button>
      <button className="batch-btn" onClick={onExport}>导出</button>
      <button className="batch-btn" onClick={onClear}>取消</button>
    </div>
  );
}
