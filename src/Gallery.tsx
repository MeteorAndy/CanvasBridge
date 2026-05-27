import { useState, useEffect, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { readFile } from "@tauri-apps/plugin-fs";
import { open } from "@tauri-apps/plugin-dialog";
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

  const loadThumb = useCallback(async (item: HistoryItem) => {
    if (thumbs[item.id] || !galleryDir) return;
    try {
      const bytes = await readFile(`${galleryDir}/${item.filename}`);
      const blob = new Blob([bytes]);
      setThumbs(prev => ({ ...prev, [item.id]: URL.createObjectURL(blob) }));
    } catch { /* file missing */ }
  }, [thumbs, galleryDir]);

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
    const g: DateGroup[] = [];
    if (today.length) g.push({ label: "今天", items: today });
    if (week.length) g.push({ label: "本周", items: week });
    if (older.length) g.push({ label: "更早", items: older });
    return g;
  }, [filtered]);

  const refresh = useCallback(() => { loadData(); }, [loadData]);

  const toggleSelect = (id: string) => {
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
            const dir = await open({ directory: true, title: "选择导出目录" });
            if (!dir || !galleryDir) return;
            for (const id of selected) {
              const item = items.find(i => i.id === id);
              if (item) {
                try {
                  const bytes = await readFile(`${galleryDir}/${item.filename}`);
                  const { writeFile } = await import("@tauri-apps/plugin-fs");
                  await writeFile(`${dir}/${item.filename}`, bytes);
                } catch { /* skip */ }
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
        />
      )}
    </div>
  );
}
