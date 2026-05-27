# Gallery UX Redesign — Design Spec

## Overview

Redesign the gallery tab from a basic grid into a full-featured image management experience with masonry layout, lightbox detail view, filtering/search, batch operations, and quick actions.

## Architecture

### Data Model Changes (Rust backend)

Extend `HistoryItem` in `gallery.rs`:

```rust
pub struct HistoryItem {
    // existing fields...
    pub favorite: bool,  // NEW: user can star items
}
```

Add new Tauri commands:

| Command | Purpose |
|---------|---------|
| `gallery_list` | Return full index with filtering/sorting params |
| `gallery_delete_batch` | Delete multiple items by ID |
| `gallery_toggle_favorite` | Toggle favorite flag on an item |
| `gallery_export` | Copy image(s) to user-chosen directory |
| `gallery_open_in_explorer` | Open file location in system file manager |
| `gallery_copy_to_clipboard` | Copy image bytes to system clipboard |

### Frontend Components

```
Gallery.tsx (container)
├── GalleryFilters (sidebar)
│   ├── SearchInput
│   ├── SortSelect (newest/oldest)
│   ├── ModeFilter (all/generate/edit)
│   ├── RatioFilter (all/1:1/3:2/2:3/16:9/9:16)
│   └── FavoriteToggle
├── GalleryGrid (main area)
│   ├── DateGroup ("今天" / "本周" / "更早")
│   │   └── GalleryCard[] (masonry items)
│   └── BatchToolbar (appears when items selected)
└── Lightbox (modal overlay)
    ├── LightboxImage (centered, zoomable)
    ├── LightboxNav (prev/next arrows)
    ├── LightboxMeta (prompt, params, timestamps)
    └── LightboxActions (action buttons)
```

## Layout — Main View

### Filter Sidebar (left, 220px)

- **Search**: text input filtering by prompt content (client-side fuzzy match)
- **Sort**: dropdown — 最新优先 / 最早优先
- **Mode**: segmented control — 全部 / 生成 / 编辑
- **Ratio**: chip group — 全部, 1:1, 3:2, 2:3, 16:9, 9:16
- **Favorites**: toggle button — show only starred items
- Collapsible on narrow viewports (< 900px becomes top filter bar)

### Masonry Grid (right, flex)

- CSS columns masonry (2-4 columns depending on panel width)
- Each card:
  - Thumbnail image (object-fit: cover, rounded corners)
  - Below image: prompt text (1-2 lines, ellipsis overflow)
  - Tag row: mode badge (生成/编辑) + ratio badge
  - Hover overlay: checkbox (top-left), favorite star (top-right)
- Date group headers: sticky, subtle divider with label

### Batch Toolbar

- Appears as floating bar at bottom when ≥1 item selected
- Shows: selected count + "全选" + "删除" + "导出" + "取消"
- Destructive actions (delete) require confirmation dialog

## Layout — Lightbox Detail View

Triggered by clicking any gallery card.

### Structure

- Full-viewport overlay with dark backdrop (rgba(0,0,0,0.85))
- Large image centered, max 85vh / 85vw, with subtle shadow
- Click image to toggle between fit-to-view and 100% native resolution (scroll to pan when zoomed)
- Left/right arrow buttons for navigation (+ keyboard ←→)
- Close button top-right (+ Escape key)
- Bottom metadata bar (glass panel):
  - Full prompt text (scrollable if long)
  - Revised prompt (if different)
  - Params: mode, ratio, quality, format
  - Timestamp

### Action Buttons (right side vertical strip or bottom bar)

| Action | Icon | Behavior |
|--------|------|----------|
| 打开文件位置 | FolderOpen | `gallery_open_in_explorer` — opens system file manager at file |
| 复制到剪贴板 | Clipboard | `gallery_copy_to_clipboard` — copies image to system clipboard |
| 另存为 | Download | Native save dialog, write to chosen path |
| 基于此图编辑 | Pencil | Switch to Edit tab with this image pre-loaded as reference |
| 生成变体 | Sparkles | Switch to Generate tab with this prompt pre-filled |
| 收藏 | Heart | Toggle favorite status |
| 删除 | Trash | Confirm dialog → delete from gallery |

## Interactions

### Keyboard

- `←` / `→`: navigate lightbox
- `Escape`: close lightbox / deselect all
- `Ctrl+A`: select all visible items
- `Delete`: delete selected (with confirmation)

### Gestures

- Click card → open lightbox
- Shift+click → range select
- Ctrl+click → toggle select individual

### Transitions

- Lightbox open: fade backdrop + scale-up image from thumbnail position (shared element feel)
- Lightbox close: reverse
- Card hover: subtle translateY(-2px) + shadow increase
- Filter changes: fade-in new results (150ms)

## Filtering Logic

All filters are AND-combined, applied client-side on the loaded index:

```typescript
filteredItems = items
  .filter(i => !search || i.prompt.includes(search))
  .filter(i => mode === 'all' || i.mode === mode)
  .filter(i => ratio === 'all' || i.params.ratio === ratioValue)
  .filter(i => !favOnly || i.favorite)
  .sort((a, b) => sortDir === 'newest'
    ? b.created_at.localeCompare(a.created_at)
    : a.created_at.localeCompare(b.created_at))
```

Date grouping computed from `created_at`:
- 今天: same calendar day
- 本周: within last 7 days
- 更早: everything else

## Error Handling

- Clipboard copy failure → toast with error message
- File not found (deleted externally) → show placeholder + offer to remove from index
- Batch delete → confirmation dialog showing count
- Export failure → toast with specific error

## Performance

- Thumbnails: load via `readFile` + `createObjectURL` (existing pattern)
- Lazy load: only render visible cards (intersection observer or virtual scroll if >200 items)
- Index loaded once on tab switch, cached in React state
- Debounce search input (300ms)

## Accessibility

- All interactive elements have focus-visible rings
- Lightbox traps focus while open
- Action buttons have aria-labels
- Keyboard navigation fully supported
- Color contrast meets 4.5:1 minimum
