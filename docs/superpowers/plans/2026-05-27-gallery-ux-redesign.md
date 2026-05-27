# Gallery UX Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Transform the gallery tab into a full-featured image management experience with masonry layout, lightbox detail view, filtering, batch operations, and favorites.

**Architecture:** Backend-first approach — extend Rust gallery module with new fields and commands, then rewrite the React frontend as a multi-component gallery with filters sidebar, masonry grid, and lightbox overlay. All filtering is client-side on the loaded index.

**Tech Stack:** Rust (Tauri 2 commands, `arboard` for clipboard, `opener` for file manager), React 19 (no additional deps), CSS columns for masonry, existing design system variables.

---

## File Structure

### Backend (Rust)

| File | Action | Responsibility |
|------|--------|---------------|
| `src-tauri/Cargo.toml` | Modify | Add `arboard` and `opener` crates |
| `src-tauri/src/gallery.rs` | Modify | Add `favorite` field, `toggle_favorite`, `delete_batch` functions |
| `src-tauri/src/lib.rs` | Modify | Register new Tauri commands |
| `src-tauri/capabilities/default.json` | Modify | Add shell:open permission |

### Frontend (React + CSS)

| File | Action | Responsibility |
|------|--------|---------------|
| `src/Gallery.tsx` | Rewrite | Container with useGallery hook, filter state, selection state |
| `src/GalleryFilters.tsx` | Create | Sidebar filter controls |
| `src/GalleryGrid.tsx` | Create | Masonry grid with date groups and cards |
| `src/GalleryCard.tsx` | Create | Individual image card with hover overlay |
| `src/Lightbox.tsx` | Create | Full-screen detail view with navigation and actions |
| `src/BatchToolbar.tsx` | Create | Floating toolbar for batch operations |
| `src/style.css` | Modify | Add gallery-specific styles (filters, masonry, lightbox, batch bar) |

---

## Task 1: Add `arboard` and `opener` crates to Cargo.toml

**Files:**
- Modify: `src-tauri/Cargo.toml`

- [ ] **Step 1: Add dependencies**

Add to `[dependencies]` section in `src-tauri/Cargo.toml`:

```toml
arboard = "3"
opener = "0.7"
```

- [ ] **Step 2: Verify it compiles**

Run: `cd src-tauri && cargo check`
Expected: Compiles with no errors (downloads new crates)

- [ ] **Step 3: Commit**

```bash
git add src-tauri/Cargo.toml
git commit -m "deps: add arboard and opener crates for clipboard and file manager"
```

---

## Task 2: Extend gallery.rs with favorite field and new functions

**Files:**
- Modify: `src-tauri/src/gallery.rs`

- [ ] **Step 1: Add `favorite` field to HistoryItem**

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: String,
    pub filename: String,
    pub prompt: String,
    pub revised_prompt: Option<String>,
    pub mode: String,
    pub params: GalleryParams,
    pub created_at: String,
    #[serde(default)]
    pub favorite: bool,
}
```

- [ ] **Step 2: Add `toggle_favorite` function**

```rust
pub fn toggle_favorite(gallery_dir: &str, id: &str) -> Result<bool, String> {
    let mut index = read_index(gallery_dir)?;
    let item = index.items.iter_mut().find(|i| i.id == id)
        .ok_or_else(|| format!("未找到项目: {id}"))?;
    item.favorite = !item.favorite;
    let new_state = item.favorite;
    write_index(gallery_dir, &index)?;
    Ok(new_state)
}
```

- [ ] **Step 3: Add `delete_batch` function**

```rust
pub fn delete_batch(gallery_dir: &str, ids: &[String]) -> Result<u32, String> {
    let mut index = read_index(gallery_dir)?;
    let mut deleted = 0u32;
    for id in ids {
        if let Some(item) = index.items.iter().find(|i| &i.id == id).cloned() {
            let path = Path::new(gallery_dir).join(&item.filename);
            let _ = fs::remove_file(path);
            deleted += 1;
        }
    }
    index.items.retain(|i| !ids.contains(&i.id));
    write_index(gallery_dir, &index)?;
    Ok(deleted)
}
```

- [ ] **Step 4: Verify it compiles**

Run: `cd src-tauri && cargo check`
Expected: Compiles with no errors

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/gallery.rs
git commit -m "feat(gallery): add favorite field, toggle_favorite, delete_batch"
```

---

## Task 3: Add new Tauri commands in lib.rs

**Files:**
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Add the `gallery_toggle_favorite` command**

Add after the existing `delete_history_item` command:

```rust
#[tauri::command]
async fn gallery_toggle_favorite(id: String) -> Result<bool, String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    gallery::toggle_favorite(&dir, &id)
}
```

- [ ] **Step 2: Add the `gallery_delete_batch` command**

```rust
#[tauri::command]
async fn gallery_delete_batch(ids: Vec<String>) -> Result<u32, String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    gallery::delete_batch(&dir, &ids)
}
```

- [ ] **Step 3: Add the `gallery_open_in_explorer` command**

```rust
#[tauri::command]
async fn gallery_open_in_explorer(id: String) -> Result<(), String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    let index = gallery::read_index(&dir)?;
    let item = index.items.iter().find(|i| i.id == id)
        .ok_or("未找到项目")?;
    let path = std::path::Path::new(&dir).join(&item.filename);
    opener::reveal(path).map_err(|e| format!("打开文件位置失败: {e}"))
}
```

- [ ] **Step 4: Add the `gallery_copy_to_clipboard` command**

```rust
#[tauri::command]
async fn gallery_copy_to_clipboard(id: String) -> Result<(), String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    let index = gallery::read_index(&dir)?;
    let item = index.items.iter().find(|i| i.id == id)
        .ok_or("未找到项目")?;
    let path = std::path::Path::new(&dir).join(&item.filename);
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("读取图片失败: {e}"))?;
    let img = arboard::ImageData {
        width: 0, height: 0, bytes: std::borrow::Cow::Borrowed(&[]),
    };
    // Decode image to get dimensions and RGBA data
    // arboard requires raw RGBA pixels — use image crate or read PNG directly
    // For simplicity, use the opener crate to copy file path instead
    // Actually, we'll use a platform-specific approach
    copy_image_to_clipboard(&bytes, &item.filename)
}

fn copy_image_to_clipboard(bytes: &[u8], filename: &str) -> Result<(), String> {
    use arboard::Clipboard;
    let mut clipboard = Clipboard::new()
        .map_err(|e| format!("无法访问剪贴板: {e}"))?;
    // arboard supports setting image from RGBA bytes
    // We need to decode the image first — add `image` crate
    let img = image::load_from_memory(bytes)
        .map_err(|e| format!("解码图片失败: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let img_data = arboard::ImageData {
        width: w as usize,
        height: h as usize,
        bytes: std::borrow::Cow::Owned(rgba.into_raw()),
    };
    clipboard.set_image(img_data)
        .map_err(|e| format!("复制到剪贴板失败: {e}"))
}
```

- [ ] **Step 5: Add `image` crate to Cargo.toml**

Add to `[dependencies]` in `src-tauri/Cargo.toml`:

```toml
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }
```

- [ ] **Step 6: Register all new commands in the invoke_handler**

Update the `.invoke_handler()` call:

```rust
.invoke_handler(tauri::generate_handler![
    generate_image, edit_image,
    get_config, save_config, has_config,
    get_history, delete_history_item, set_gallery_dir,
    gallery_toggle_favorite, gallery_delete_batch,
    gallery_open_in_explorer, gallery_copy_to_clipboard
])
```

- [ ] **Step 7: Verify it compiles**

Run: `cd src-tauri && cargo check`
Expected: Compiles with no errors

- [ ] **Step 8: Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/Cargo.toml
git commit -m "feat(gallery): add toggle_favorite, delete_batch, open_in_explorer, copy_to_clipboard commands"
```

---

## Task 4: Rewrite Gallery.tsx as container with useGallery hook

**Files:**
- Rewrite: `src/Gallery.tsx`

- [ ] **Step 1: Write the new Gallery.tsx with hook and state management**

This file becomes the container that manages all gallery state and delegates rendering to child components. Key responsibilities:
- Load gallery index via `invoke("get_history")`
- Manage filter state (search, sort, mode, ratio, favOnly)
- Manage selection state (Set of selected IDs)
- Manage lightbox state (open/closed, current index)
- Apply client-side filtering and date grouping
- Pass callbacks down to child components

```tsx
import { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { readFile } from "@tauri-apps/plugin-fs";
import GalleryFilters from "./GalleryFilters";
import GalleryGrid from "./GalleryGrid";
import Lightbox from "./Lightbox";
import BatchToolbar from "./BatchToolbar";

export interface GalleryParams {
  ratio: number;
  quality: string;
  format: string;
  moderation: string;
}

export interface HistoryItem {
  id: string;
  filename: string;
  prompt: string;
  revised_prompt: string | null;
  mode: string;
  params: GalleryParams;
  created_at: string;
  favorite: boolean;
}

export interface FilterState {
  search: string;
  sort: "newest" | "oldest";
  mode: "all" | "generate" | "edit";
  ratio: "all" | number;
  favOnly: boolean;
}

export interface DateGroup {
  label: string;
  items: HistoryItem[];
}

interface Props {
  galleryDir: string | null;
  onEditWith: (imageBase64: string) => void;
  onGenerateVariant: (prompt: string) => void;
}

export default function Gallery({ galleryDir, onEditWith, onGenerateVariant }: Props) {
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [filters, setFilters] = useState<FilterState>({
    search: "", sort: "newest", mode: "all", ratio: "all", favOnly: false,
  });
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [lightboxIndex, setLightboxIndex] = useState<number | null>(null);
  const [loading, setLoading] = useState(false);

  const loadData = useCallback(async () => {
    if (!galleryDir) return;
    setLoading(true);
    try {
      const list = await invoke<HistoryItem[]>("get_history");
      setItems(list);
      // Load thumbnails for visible items
      const newThumbs: Record<string, string> = {};
      for (const item of list.slice(0, 50)) {
        try {
          const bytes = await readFile(`${galleryDir}/${item.filename}`);
          const blob = new Blob([bytes]);
          newThumbs[item.id] = URL.createObjectURL(blob);
        } catch { /* file missing */ }
      }
      setThumbs(prev => ({ ...prev, ...newThumbs }));
    } catch (e) {
      console.error("加载图库失败:", e);
    } finally {
      setLoading(false);
    }
  }, [galleryDir]);

  useEffect(() => { loadData(); }, [loadData]);

  // Lazy-load thumbnails for items not yet loaded
  const loadThumb = useCallback(async (item: HistoryItem) => {
    if (thumbs[item.id] || !galleryDir) return;
    try {
      const bytes = await readFile(`${galleryDir}/${item.filename}`);
      const blob = new Blob([bytes]);
      setThumbs(prev => ({ ...prev, [item.id]: URL.createObjectURL(blob) }));
    } catch { /* file missing */ }
  }, [thumbs, galleryDir]);

  // Client-side filtering
  const filtered = useMemo(() => {
    let result = items
      .filter(i => !filters.search || i.prompt.toLowerCase().includes(filters.search.toLowerCase()))
      .filter(i => filters.mode === "all" || i.mode === filters.mode)
      .filter(i => filters.ratio === "all" || i.params.ratio === filters.ratio)
      .filter(i => !filters.favOnly || i.favorite);
    result.sort((a, b) => filters.sort === "newest"
      ? b.created_at.localeCompare(a.created_at)
      : a.created_at.localeCompare(b.created_at));
    return result;
  }, [items, filters]);

  // Date grouping
  const groups = useMemo((): DateGroup[] => {
    const now = new Date();
    const todayStr = now.toISOString().slice(0, 10);
    const weekAgo = new Date(now.getTime() - 7 * 86400000);
    const today: HistoryItem[] = [];
    const week: HistoryItem[] = [];
    const older: HistoryItem[] = [];
    for (const item of filtered) {
      const d = item.created_at.slice(0, 10);
      if (d === todayStr) today.push(item);
      else if (new Date(item.created_at) >= weekAgo) week.push(item);
      else older.push(item);
    }
    const groups: DateGroup[] = [];
    if (today.length) groups.push({ label: "今天", items: today });
    if (week.length) groups.push({ label: "本周", items: week });
    if (older.length) groups.push({ label: "更早", items: older });
    return groups;
  }, [filtered]);

  const refresh = useCallback(() => { loadData(); }, [loadData]);

  const toggleSelect = (id: string, shift?: boolean) => {
    setSelected(prev => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const selectAll = () => setSelected(new Set(filtered.map(i => i.id)));
  const clearSelection = () => setSelected(new Set());

  return (
    <div className="gallery-container">
      <GalleryFilters filters={filters} onChange={setFilters} />
      <div className="gallery-main">
        {loading && items.length === 0 ? (
          <div className="gallery-empty">加载中...</div>
        ) : filtered.length === 0 ? (
          <div className="gallery-empty">
            {items.length === 0 ? "图库为空，生成图片后将自动保存到这里" : "没有匹配的图片"}
          </div>
        ) : (
          <GalleryGrid
            groups={groups}
            thumbs={thumbs}
            selected={selected}
            onSelect={toggleSelect}
            onOpen={(item) => setLightboxIndex(filtered.indexOf(item))}
            onLoadThumb={loadThumb}
          />
        )}
      </div>
      {selected.size > 0 && (
        <BatchToolbar
          count={selected.size}
          onSelectAll={selectAll}
          onClear={clearSelection}
          onDelete={async () => {
            if (!confirm(`确定删除 ${selected.size} 张图片？`)) return;
            await invoke("gallery_delete_batch", { ids: [...selected] });
            clearSelection();
            refresh();
          }}
          onExport={async () => {
            const { open } = await import("@tauri-apps/plugin-dialog");
            const dir = await open({ directory: true, title: "选择导出目录" });
            if (!dir) return;
            const { copyFile } = await import("@tauri-apps/plugin-fs");
            for (const id of selected) {
              const item = items.find(i => i.id === id);
              if (item && galleryDir) {
                try {
                  const src = `${galleryDir}/${item.filename}`;
                  const bytes = await readFile(src);
                  const { writeFile } = await import("@tauri-apps/plugin-fs");
                  await writeFile(`${dir}/${item.filename}`, bytes);
                } catch { /* skip failed items */ }
              }
            }
            clearSelection();
          }}
        />
      )}
      {lightboxIndex !== null && (
        <Lightbox
          items={filtered}
          currentIndex={lightboxIndex}
          thumbs={thumbs}
          galleryDir={galleryDir!}
          onClose={() => setLightboxIndex(null)}
          onNavigate={setLightboxIndex}
          onToggleFavorite={async (id) => {
            await invoke("gallery_toggle_favorite", { id });
            refresh();
          }}
          onDelete={async (id) => {
            if (!confirm("确定删除这张图片？")) return;
            await invoke("delete_history_item", { id });
            setLightboxIndex(null);
            refresh();
          }}
          onEditWith={onEditWith}
          onGenerateVariant={onGenerateVariant}
          onLoadThumb={loadThumb}
        />
      )}
    </div>
  );
}

// Export refresh handle for parent
export function useGalleryRef() {
  const [refreshFn, setRefreshFn] = useState<(() => void) | null>(null);
  return { refresh: refreshFn, setRefresh: setRefreshFn };
}
```

- [ ] **Step 2: Verify TypeScript compiles**

Run: `cd Z:/projects/GPT-image-2-tauri && npx tsc --noEmit`
Expected: May have errors for missing child components — that's expected at this stage.

- [ ] **Step 3: Commit**

```bash
git add src/Gallery.tsx
git commit -m "feat(gallery): rewrite container with filter state, selection, lightbox management"
```

---

## Task 5: Create GalleryFilters.tsx

**Files:**
- Create: `src/GalleryFilters.tsx`

- [ ] **Step 1: Write the filter sidebar component**

```tsx
import { FilterState } from "./Gallery";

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
```

- [ ] **Step 2: Commit**

```bash
git add src/GalleryFilters.tsx
git commit -m "feat(gallery): add GalleryFilters sidebar component"
```

---

## Task 6: Create GalleryCard.tsx

**Files:**
- Create: `src/GalleryCard.tsx`

- [ ] **Step 1: Write the card component**

```tsx
import { useEffect, useRef } from "react";
import { HistoryItem } from "./Gallery";

interface Props {
  item: HistoryItem;
  thumb: string | undefined;
  isSelected: boolean;
  onSelect: (id: string, shift?: boolean) => void;
  onOpen: (item: HistoryItem) => void;
  onLoadThumb: (item: HistoryItem) => void;
}

const RATIO_LABELS: Record<number, string> = {
  1: "1:1", 2: "3:2", 3: "2:3", 4: "16:9", 5: "9:16",
};

export default function GalleryCard({ item, thumb, isSelected, onSelect, onOpen, onLoadThumb }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (thumb || !ref.current) return;
    const observer = new IntersectionObserver(([entry]) => {
      if (entry.isIntersecting) {
        onLoadThumb(item);
        observer.disconnect();
      }
    }, { threshold: 0.1 });
    observer.observe(ref.current);
    return () => observer.disconnect();
  }, [thumb, item, onLoadThumb]);

  return (
    <div
      ref={ref}
      className={`gallery-card ${isSelected ? "selected" : ""}`}
      onClick={() => onOpen(item)}
    >
      <div className="gallery-card-img">
        {thumb ? (
          <img src={thumb} alt={item.prompt} loading="lazy" />
        ) : (
          <div className="gallery-card-placeholder" />
        )}
        <div className="gallery-card-overlay">
          <button
            className="gallery-card-check"
            onClick={e => { e.stopPropagation(); onSelect(item.id); }}
            aria-label="选择"
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              {isSelected
                ? <><rect x="3" y="3" width="18" height="18" rx="3" fill="var(--accent)"/><path d="M9 12l2 2 4-4" stroke="var(--bg)"/></>
                : <rect x="3" y="3" width="18" height="18" rx="3"/>
              }
            </svg>
          </button>
          {item.favorite && (
            <span className="gallery-card-fav">
              <svg width="12" height="12" viewBox="0 0 24 24" fill="var(--accent)" stroke="none">
                <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>
              </svg>
            </span>
          )}
        </div>
      </div>
      <div className="gallery-card-info">
        <p className="gallery-card-prompt">{item.prompt}</p>
        <div className="gallery-card-tags">
          <span className="tag tag-mode">{item.mode === "generate" ? "生成" : "编辑"}</span>
          {item.params.ratio > 0 && (
            <span className="tag tag-ratio">{RATIO_LABELS[item.params.ratio] || "auto"}</span>
          )}
        </div>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Commit**

```bash
git add src/GalleryCard.tsx
git commit -m "feat(gallery): add GalleryCard component with lazy thumbnail loading"
```

---

## Task 7: Create GalleryGrid.tsx

**Files:**
- Create: `src/GalleryGrid.tsx`

- [ ] **Step 1: Write the masonry grid component with date groups**

```tsx
import { DateGroup, HistoryItem } from "./Gallery";
import GalleryCard from "./GalleryCard";

interface Props {
  groups: DateGroup[];
  thumbs: Record<string, string>;
  selected: Set<string>;
  onSelect: (id: string, shift?: boolean) => void;
  onOpen: (item: HistoryItem) => void;
  onLoadThumb: (item: HistoryItem) => void;
}

export default function GalleryGrid({ groups, thumbs, selected, onSelect, onOpen, onLoadThumb }: Props) {
  return (
    <div className="gallery-grid-scroll">
      {groups.map(group => (
        <section key={group.label} className="gallery-date-group">
          <h3 className="gallery-date-label">{group.label}</h3>
          <div className="gallery-masonry">
            {group.items.map(item => (
              <GalleryCard
                key={item.id}
                item={item}
                thumb={thumbs[item.id]}
                isSelected={selected.has(item.id)}
                onSelect={onSelect}
                onOpen={onOpen}
                onLoadThumb={onLoadThumb}
              />
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}
```

- [ ] **Step 2: Commit**

```bash
git add src/GalleryGrid.tsx
git commit -m "feat(gallery): add GalleryGrid with masonry layout and date grouping"
```

---

## Task 8: Create Lightbox.tsx

**Files:**
- Create: `src/Lightbox.tsx`

- [ ] **Step 1: Write the lightbox component**

```tsx
import { useEffect, useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import { readFile } from "@tauri-apps/plugin-fs";
import { HistoryItem } from "./Gallery";

interface Props {
  items: HistoryItem[];
  currentIndex: number;
  thumbs: Record<string, string>;
  galleryDir: string;
  onClose: () => void;
  onNavigate: (index: number) => void;
  onToggleFavorite: (id: string) => void;
  onDelete: (id: string) => void;
  onEditWith: (imageBase64: string) => void;
  onGenerateVariant: (prompt: string) => void;
  onLoadThumb: (item: HistoryItem) => void;
}

const RATIO_LABELS: Record<number, string> = {
  1: "1:1", 2: "3:2", 3: "2:3", 4: "16:9", 5: "9:16",
};

export default function Lightbox({
  items, currentIndex, thumbs, galleryDir,
  onClose, onNavigate, onToggleFavorite, onDelete,
  onEditWith, onGenerateVariant, onLoadThumb,
}: Props) {
  const item = items[currentIndex];
  const [zoomed, setZoomed] = useState(false);
  const [fullSrc, setFullSrc] = useState<string | null>(null);

  // Load full-res image
  useEffect(() => {
    if (!item) return;
    setZoomed(false);
    setFullSrc(null);
    (async () => {
      try {
        const bytes = await readFile(`${galleryDir}/${item.filename}`);
        const blob = new Blob([bytes]);
        setFullSrc(URL.createObjectURL(blob));
      } catch {
        setFullSrc(thumbs[item.id] || null);
      }
    })();
  }, [item, galleryDir, thumbs]);

  // Keyboard navigation
  const handleKey = useCallback((e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowLeft" && currentIndex > 0) onNavigate(currentIndex - 1);
    else if (e.key === "ArrowRight" && currentIndex < items.length - 1) onNavigate(currentIndex + 1);
  }, [currentIndex, items.length, onClose, onNavigate]);

  useEffect(() => {
    document.addEventListener("keydown", handleKey);
    return () => document.removeEventListener("keydown", handleKey);
  }, [handleKey]);

  if (!item) return null;

  const handleSaveAs = async () => {
    const ext = item.params.format || "png";
    const path = await save({ defaultPath: `${item.id}.${ext}`, filters: [{ name: "Image", extensions: [ext] }] });
    if (!path) return;
    const bytes = await readFile(`${galleryDir}/${item.filename}`);
    await writeFile(path, bytes);
  };

  const handleCopy = async () => {
    try {
      await invoke("gallery_copy_to_clipboard", { id: item.id });
    } catch (e) {
      alert("复制失败: " + String(e));
    }
  };

  const handleOpenExplorer = async () => {
    try {
      await invoke("gallery_open_in_explorer", { id: item.id });
    } catch (e) {
      alert("打开失败: " + String(e));
    }
  };

  const handleEditWith = async () => {
    const bytes = await readFile(`${galleryDir}/${item.filename}`);
    const base64 = btoa(String.fromCharCode(...bytes));
    const dataUrl = `data:image/${item.params.format || "png"};base64,${base64}`;
    onEditWith(dataUrl);
    onClose();
  };

  const handleVariant = () => {
    onGenerateVariant(item.prompt);
    onClose();
  };

  return (
    <div className="lightbox-backdrop" onClick={onClose}>
      <div className="lightbox-content" onClick={e => e.stopPropagation()}>
        {/* Close button */}
        <button className="lightbox-close" onClick={onClose} aria-label="关闭">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M18 6L6 18M6 6l12 12"/>
          </svg>
        </button>

        {/* Navigation arrows */}
        {currentIndex > 0 && (
          <button className="lightbox-nav lightbox-prev" onClick={() => onNavigate(currentIndex - 1)} aria-label="上一张">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M15 18l-6-6 6-6"/>
            </svg>
          </button>
        )}
        {currentIndex < items.length - 1 && (
          <button className="lightbox-nav lightbox-next" onClick={() => onNavigate(currentIndex + 1)} aria-label="下一张">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M9 18l6-6-6-6"/>
            </svg>
          </button>
        )}

        {/* Image */}
        <div className={`lightbox-image-wrap ${zoomed ? "zoomed" : ""}`}>
          {fullSrc ? (
            <img
              src={fullSrc}
              alt={item.prompt}
              className="lightbox-image"
              onClick={() => setZoomed(!zoomed)}
            />
          ) : (
            <div className="lightbox-loading">加载中...</div>
          )}
        </div>

        {/* Actions strip */}
        <div className="lightbox-actions">
          <button onClick={handleOpenExplorer} aria-label="打开文件位置" title="打开文件位置">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
            </svg>
          </button>
          <button onClick={handleCopy} aria-label="复制到剪贴板" title="复制到剪贴板">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
            </svg>
          </button>
          <button onClick={handleSaveAs} aria-label="另存为" title="另存为">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
            </svg>
          </button>
          <button onClick={handleEditWith} aria-label="基于此图编辑" title="基于此图编辑">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>
            </svg>
          </button>
          <button onClick={handleVariant} aria-label="生成变体" title="生成变体">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M12 3v3m0 12v3m-7.5-10.5h3m12 0h3m-2.636-6.364l-2.121 2.121m-8.486 8.486l-2.121 2.121m0-12.728l2.121 2.121m8.486 8.486l2.121 2.121"/>
            </svg>
          </button>
          <button
            onClick={() => onToggleFavorite(item.id)}
            aria-label={item.favorite ? "取消收藏" : "收藏"}
            title={item.favorite ? "取消收藏" : "收藏"}
            className={item.favorite ? "active" : ""}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill={item.favorite ? "currentColor" : "none"} stroke="currentColor" strokeWidth="2">
              <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>
            </svg>
          </button>
          <button onClick={() => onDelete(item.id)} aria-label="删除" title="删除" className="danger">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
            </svg>
          </button>
        </div>

        {/* Metadata bar */}
        <div className="lightbox-meta">
          <p className="lightbox-meta-prompt">{item.prompt}</p>
          {item.revised_prompt && item.revised_prompt !== item.prompt && (
            <p className="lightbox-meta-revised">修订: {item.revised_prompt}</p>
          )}
          <div className="lightbox-meta-params">
            <span>{item.mode === "generate" ? "生成" : "编辑"}</span>
            {item.params.ratio > 0 && <span>{RATIO_LABELS[item.params.ratio]}</span>}
            <span>{item.params.quality}</span>
            <span>{item.params.format}</span>
            <span>{new Date(item.created_at).toLocaleString("zh-CN")}</span>
          </div>
        </div>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Commit**

```bash
git add src/Lightbox.tsx
git commit -m "feat(gallery): add Lightbox detail view with navigation and actions"
```

---

## Task 9: Create BatchToolbar.tsx

**Files:**
- Create: `src/BatchToolbar.tsx`

- [ ] **Step 1: Write the batch toolbar component**

```tsx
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
```

- [ ] **Step 2: Commit**

```bash
git add src/BatchToolbar.tsx
git commit -m "feat(gallery): add BatchToolbar for multi-select operations"
```

---

## Task 10: Update App.tsx to integrate new Gallery props

**Files:**
- Modify: `src/App.tsx`

- [ ] **Step 1: Update Gallery import and add callback props**

The Gallery component now needs `galleryDir`, `onEditWith`, and `onGenerateVariant` props. Update the Gallery usage in App.tsx:

1. Track `galleryDir` from config (already available via `get_config`)
2. Add `onEditWith` callback that switches to Edit tab and pre-loads the image
3. Add `onGenerateVariant` callback that switches to Generate tab and pre-fills prompt

In the App component, find where Gallery is rendered and update:

```tsx
// Add state for galleryDir (load from config on mount)
const [galleryDir, setGalleryDir] = useState<string | null>(null);

// In the useEffect that loads config:
invoke<Config>("get_config").then(cfg => {
  setGalleryDir(cfg.gallery_dir);
});

// Gallery callbacks
const handleEditWith = (imageBase64: string) => {
  setTab("edit");
  // Set the image in edit tab's state
  setEditImages([imageBase64]);
};

const handleGenerateVariant = (prompt: string) => {
  setTab("generate");
  setPrompt(prompt);
};

// In JSX where Gallery is rendered:
<Gallery
  galleryDir={galleryDir}
  onEditWith={handleEditWith}
  onGenerateVariant={handleGenerateVariant}
/>
```

- [ ] **Step 2: Remove old useGallery hook usage**

Remove the old `gallery.refresh()` calls and replace with a ref-based approach or simply let Gallery manage its own refresh internally (it already does via `loadData` on mount).

For the post-generation refresh, add a key prop or use a refresh counter:

```tsx
const [galleryKey, setGalleryKey] = useState(0);

// After successful generation/edit:
setGalleryKey(k => k + 1);

// In JSX:
<Gallery key={galleryKey} galleryDir={galleryDir} ... />
```

- [ ] **Step 3: Verify TypeScript compiles**

Run: `npx tsc --noEmit`
Expected: No errors

- [ ] **Step 4: Commit**

```bash
git add src/App.tsx
git commit -m "feat(gallery): integrate new Gallery component with edit/variant callbacks"
```

---

## Task 11: Add gallery CSS styles to style.css

**Files:**
- Modify: `src/style.css`

- [ ] **Step 1: Add gallery container and filters styles**

Append to `src/style.css`:

```css
/* ===== GALLERY ===== */
.gallery-container {
  display: grid;
  grid-template-columns: 220px 1fr;
  height: 100%;
  position: relative;
}

.gallery-filters {
  padding: 16px;
  border-right: 1px solid var(--border-subtle);
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 16px;
}

.filter-group { display: flex; flex-direction: column; gap: 6px; }
.filter-label { font-size: 11px; color: var(--text-dim); text-transform: uppercase; letter-spacing: 0.05em; }

.filter-search {
  width: 100%;
  padding: 8px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  font: inherit;
  font-size: 13px;
  transition: border-color var(--duration) var(--ease-out);
}
.filter-search:focus { border-color: var(--accent); }

.filter-select {
  width: 100%;
  padding: 6px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  font: inherit;
  font-size: 13px;
}

.filter-segmented {
  display: flex;
  gap: 2px;
  background: var(--surface);
  border-radius: var(--radius);
  padding: 2px;
  border: 1px solid var(--border-subtle);
}
.filter-segmented button {
  flex: 1;
  padding: 5px 8px;
  border: none;
  border-radius: 7px;
  background: transparent;
  color: var(--text-dim);
  font-size: 12px;
  cursor: pointer;
  transition: all var(--duration) var(--ease-out);
}
.filter-segmented button.active {
  background: var(--accent);
  color: var(--bg);
  font-weight: 600;
}

.filter-chips { display: flex; flex-wrap: wrap; gap: 4px; }
.filter-chip {
  padding: 4px 8px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: transparent;
  color: var(--text-secondary);
  font-size: 11px;
  cursor: pointer;
  transition: all var(--duration) var(--ease-out);
}
.filter-chip.active {
  background: var(--accent);
  color: var(--bg);
  border-color: var(--accent);
}

.filter-fav-toggle {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
  transition: all var(--duration) var(--ease-out);
}
.filter-fav-toggle.active {
  border-color: var(--accent);
  color: var(--accent);
}
```

- [ ] **Step 2: Add masonry grid and card styles**

```css
/* Gallery main area */
.gallery-main {
  overflow-y: auto;
  padding: 16px;
}

.gallery-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100%;
  color: var(--text-dim);
  font-size: 14px;
}

.gallery-grid-scroll { display: flex; flex-direction: column; gap: 24px; }

.gallery-date-group {}
.gallery-date-label {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-dim);
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin-bottom: 12px;
  padding-bottom: 6px;
  border-bottom: 1px solid var(--border-subtle);
}

.gallery-masonry {
  columns: 3;
  column-gap: 12px;
}

.gallery-card {
  break-inside: avoid;
  margin-bottom: 12px;
  border-radius: var(--radius);
  background: var(--surface);
  border: 1px solid var(--border-subtle);
  overflow: hidden;
  cursor: pointer;
  transition: transform var(--duration) var(--ease-out),
              box-shadow var(--duration) var(--ease-out),
              border-color var(--duration) var(--ease-out);
}
.gallery-card:hover {
  transform: translateY(-2px);
  box-shadow: var(--shadow);
  border-color: var(--border);
}
.gallery-card.selected {
  border-color: var(--accent);
  box-shadow: 0 0 0 1px var(--accent);
}

.gallery-card-img {
  position: relative;
  width: 100%;
}
.gallery-card-img img {
  width: 100%;
  display: block;
  border-radius: var(--radius) var(--radius) 0 0;
}
.gallery-card-placeholder {
  width: 100%;
  aspect-ratio: 1;
  background: var(--surface-hover);
  animation: pulse-glow 2s infinite;
}

.gallery-card-overlay {
  position: absolute;
  inset: 0;
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  padding: 8px;
  opacity: 0;
  transition: opacity var(--duration-fast) var(--ease-out);
}
.gallery-card:hover .gallery-card-overlay { opacity: 1; }
.gallery-card.selected .gallery-card-overlay { opacity: 1; }

.gallery-card-check {
  width: 24px; height: 24px;
  border: none;
  background: rgba(0,0,0,0.5);
  border-radius: 6px;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  color: var(--text);
}

.gallery-card-fav {
  color: var(--accent);
}

.gallery-card-info { padding: 8px 10px; }
.gallery-card-prompt {
  font-size: 12px;
  color: var(--text-secondary);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  margin-bottom: 6px;
}
.gallery-card-tags { display: flex; gap: 4px; }
.tag {
  font-size: 10px;
  padding: 2px 6px;
  border-radius: 8px;
  background: var(--surface-hover);
  color: var(--text-dim);
}
.tag-mode { background: var(--accent-glow); color: var(--accent); }
```

- [ ] **Step 3: Add lightbox styles**

```css
/* ===== LIGHTBOX ===== */
.lightbox-backdrop {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.85);
  z-index: 1000;
  display: flex;
  align-items: center;
  justify-content: center;
  animation: fade-in var(--duration) var(--ease-out);
}

.lightbox-content {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  max-width: 90vw;
  max-height: 90vh;
}

.lightbox-close {
  position: absolute;
  top: -40px;
  right: 0;
  background: none;
  border: none;
  color: var(--text-secondary);
  cursor: pointer;
  padding: 8px;
  border-radius: var(--radius);
  transition: color var(--duration-fast);
}
.lightbox-close:hover { color: var(--text); }

.lightbox-nav {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  background: rgba(0, 0, 0, 0.5);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  color: var(--text);
  cursor: pointer;
  padding: 12px 8px;
  transition: background var(--duration-fast);
  z-index: 10;
}
.lightbox-nav:hover { background: rgba(0, 0, 0, 0.8); }
.lightbox-prev { left: -60px; }
.lightbox-next { right: -60px; }

.lightbox-image-wrap {
  max-width: 85vw;
  max-height: 70vh;
  overflow: hidden;
  border-radius: var(--radius-lg);
  box-shadow: var(--shadow-lg);
  transition: all var(--duration-slow) var(--ease-out);
}
.lightbox-image-wrap.zoomed {
  max-height: 85vh;
  overflow: auto;
  cursor: zoom-out;
}
.lightbox-image-wrap:not(.zoomed) { cursor: zoom-in; }

.lightbox-image {
  display: block;
  max-width: 100%;
  max-height: 70vh;
  object-fit: contain;
}
.lightbox-image-wrap.zoomed .lightbox-image {
  max-width: none;
  max-height: none;
}

.lightbox-loading {
  width: 400px;
  height: 300px;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--text-dim);
}

.lightbox-actions {
  display: flex;
  gap: 4px;
  margin-top: 12px;
  padding: 6px;
  background: var(--surface-glass);
  backdrop-filter: blur(8px);
  border-radius: var(--radius);
  border: 1px solid var(--border-subtle);
}
.lightbox-actions button {
  width: 36px; height: 36px;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--text-secondary);
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  transition: all var(--duration-fast) var(--ease-out);
}
.lightbox-actions button:hover { background: var(--surface-hover); color: var(--text); }
.lightbox-actions button.active { color: var(--accent); }
.lightbox-actions button.danger:hover { color: var(--danger); background: var(--danger-bg); }

.lightbox-meta {
  margin-top: 12px;
  padding: 12px 16px;
  background: var(--surface-glass);
  backdrop-filter: blur(8px);
  border-radius: var(--radius);
  border: 1px solid var(--border-subtle);
  max-width: 600px;
  width: 100%;
}
.lightbox-meta-prompt {
  font-size: 13px;
  color: var(--text);
  margin-bottom: 4px;
  max-height: 60px;
  overflow-y: auto;
}
.lightbox-meta-revised {
  font-size: 12px;
  color: var(--text-dim);
  margin-bottom: 8px;
  font-style: italic;
}
.lightbox-meta-params {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.lightbox-meta-params span {
  font-size: 11px;
  padding: 2px 8px;
  background: var(--surface-hover);
  border-radius: 8px;
  color: var(--text-secondary);
}
```

- [ ] **Step 4: Add batch toolbar styles**

```css
/* ===== BATCH TOOLBAR ===== */
.batch-toolbar {
  position: absolute;
  bottom: 16px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 16px;
  background: var(--surface-glass);
  backdrop-filter: blur(12px);
  border-radius: var(--radius-lg);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-lg);
  z-index: 100;
  animation: fade-in var(--duration) var(--ease-out);
}
.batch-count {
  font-size: 13px;
  color: var(--text);
  font-weight: 500;
  margin-right: 8px;
}
.batch-btn {
  padding: 6px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text-secondary);
  font-size: 12px;
  cursor: pointer;
  transition: all var(--duration-fast) var(--ease-out);
}
.batch-btn:hover { background: var(--surface-hover); color: var(--text); }
.batch-btn-danger:hover { color: var(--danger); border-color: var(--danger); background: var(--danger-bg); }
```

- [ ] **Step 5: Verify styles don't break existing layout**

Run: `pnpm dev` and check both Generate/Edit tabs still work.

- [ ] **Step 6: Commit**

```bash
git add src/style.css
git commit -m "feat(gallery): add CSS for filters, masonry grid, lightbox, batch toolbar"
```

---

## Task 12: Integration test — full flow verification

**Files:** None (testing only)

- [ ] **Step 1: Build and run**

Run: `pnpm tauri dev`
Expected: App launches without errors

- [ ] **Step 2: Verify gallery tab renders**

- Switch to Gallery tab
- If gallery_dir is set and has images, verify masonry grid appears with date groups
- If empty, verify empty state message shows

- [ ] **Step 3: Test filter controls**

- Type in search box → grid filters by prompt text
- Change sort → order reverses
- Click mode buttons → filters by generate/edit
- Click ratio chips → filters by ratio
- Toggle favorites → shows only starred items

- [ ] **Step 4: Test lightbox**

- Click any card → lightbox opens with full image
- Press ← → arrows → navigates between images
- Press Escape → closes lightbox
- Click zoom → image toggles between fit and full-size
- Test action buttons: open in explorer, copy, save-as, favorite toggle, delete

- [ ] **Step 5: Test batch operations**

- Click checkbox on cards → selection state shows
- Batch toolbar appears at bottom
- Click "全选" → all visible items selected
- Click "删除" → confirmation dialog → items removed
- Click "取消" → selection cleared

- [ ] **Step 6: Test cross-tab integration**

- In lightbox, click "基于此图编辑" → switches to Edit tab with image loaded
- In lightbox, click "生成变体" → switches to Generate tab with prompt filled

- [ ] **Step 7: Commit any fixes found during testing**

```bash
git add -A
git commit -m "fix(gallery): integration fixes from manual testing"
```

---

## Summary

| Task | Component | Estimated Effort |
|------|-----------|-----------------|
| 1 | Cargo deps | 2 min |
| 2 | gallery.rs extensions | 5 min |
| 3 | New Tauri commands | 10 min |
| 4 | Gallery.tsx container | 10 min |
| 5 | GalleryFilters.tsx | 5 min |
| 6 | GalleryCard.tsx | 5 min |
| 7 | GalleryGrid.tsx | 3 min |
| 8 | Lightbox.tsx | 10 min |
| 9 | BatchToolbar.tsx | 3 min |
| 10 | App.tsx integration | 5 min |
| 11 | CSS styles | 10 min |
| 12 | Integration test | 10 min |

