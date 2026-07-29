import type { FilterState } from "./Gallery";
import { WORKFLOW_LABELS, type Workflow } from "./imageApi";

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
    <aside className="gallery-filters" aria-label="图库筛选">
      <div className="filter-group">
        <label className="filter-label" htmlFor="gallery-search">搜索</label>
        <input
          id="gallery-search"
          type="text"
          className="filter-search"
          placeholder="搜索提示词"
          value={filters.search}
          onChange={e => set("search", e.target.value)}
        />
      </div>

      <div className="filter-group">
        <label className="filter-label" htmlFor="gallery-sort">排序</label>
        <select
          id="gallery-sort"
          className="filter-select"
          value={filters.sort}
          onChange={e => set("sort", e.target.value as "newest" | "oldest")}
        >
          <option value="newest">最新优先</option>
          <option value="oldest">最早优先</option>
        </select>
      </div>

      <div className="filter-group">
        <span className="filter-label">模式</span>
        <div className="filter-segmented" role="group" aria-label="按创作模式筛选">
          {(["all", ...Object.keys(WORKFLOW_LABELS)] as ("all" | Workflow)[]).map(m => (
            <button
              type="button"
              key={m}
              className={filters.mode === m ? "active" : ""}
              aria-pressed={filters.mode === m}
              onClick={() => set("mode", m)}
            >
              {m === "all" ? "全部" : WORKFLOW_LABELS[m]}
            </button>
          ))}
        </div>
      </div>

      <div className="filter-group">
        <span className="filter-label">比例</span>
        <div className="filter-chips" role="group" aria-label="按图片比例筛选">
          {RATIO_OPTIONS.map(opt => (
            <button
              type="button"
              key={String(opt.value)}
              className={`filter-chip ${filters.ratio === opt.value ? "active" : ""}`}
              aria-pressed={filters.ratio === opt.value}
              onClick={() => set("ratio", opt.value)}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      <div className="filter-group">
        <button
          type="button"
          className={`filter-fav-toggle ${filters.favOnly ? "active" : ""}`}
          aria-pressed={filters.favOnly}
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
