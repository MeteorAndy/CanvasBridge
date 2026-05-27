import type { FilterState } from "./Gallery";

interface Props {
  filters: FilterState;
  onChange: (filters: FilterState) => void;
}

const RATIO_OPTIONS = [
  { label: "全部", value: "all" as const },
  { label: "1:1", value: 1 },
  { label: "3:2", value: 2 },
  { label: "2:3", value: 3 },
  { label: "16:9", value: 4 },
  { label: "9:16", value: 5 },
];

export default function GalleryFilters({ filters, onChange }: Props) {
  const set = <K extends keyof FilterState>(key: K, val: FilterState[K]) =>
    onChange({ ...filters, [key]: val });

  return (
    <aside className="gallery-filters">
      <div className="filter-group">
        <input
          type="text"
          className="filter-search"
          placeholder="搜索 prompt..."
          value={filters.search}
          onChange={e => set("search", e.target.value)}
        />
      </div>

      <div className="filter-group">
        <label className="filter-label">排序</label>
        <select
          className="filter-select"
          value={filters.sort}
          onChange={e => set("sort", e.target.value as "newest" | "oldest")}
        >
          <option value="newest">最新优先</option>
          <option value="oldest">最早优先</option>
        </select>
      </div>

      <div className="filter-group">
        <label className="filter-label">模式</label>
        <div className="filter-segmented">
          {(["all", "generate", "edit"] as const).map(m => (
            <button
              key={m}
              className={filters.mode === m ? "active" : ""}
              onClick={() => set("mode", m)}
            >
              {m === "all" ? "全部" : m === "generate" ? "生成" : "编辑"}
            </button>
          ))}
        </div>
      </div>

      <div className="filter-group">
        <label className="filter-label">比例</label>
        <div className="filter-chips">
          {RATIO_OPTIONS.map(opt => (
            <button
              key={String(opt.value)}
              className={`filter-chip ${filters.ratio === opt.value ? "active" : ""}`}
              onClick={() => set("ratio", opt.value)}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <div className="filter-group">
        <button
          className={`filter-fav-toggle ${filters.favOnly ? "active" : ""}`}
          onClick={() => set("favOnly", !filters.favOnly)}
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill={filters.favOnly ? "currentColor" : "none"} stroke="currentColor" strokeWidth="2">
            <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>
          </svg>
          仅收藏
        </button>
      </div>
    </aside>
  );
}
