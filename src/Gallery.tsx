import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";

interface GalleryParams {
  ratio: number;
  quality: string;
  format: string;
  moderation: string;
}

interface HistoryItem {
  id: string;
  filename: string;
  prompt: string;
  revised_prompt: string | null;
  mode: string;
  params: GalleryParams;
  created_at: string;
}

interface GalleryState {
  galleryDir: string | null;
  items: HistoryItem[];
  search: string;
  filteredItems: HistoryItem[];
  selectedItem: HistoryItem | null;
  thumbnails: Record<string, string>;
  loading: boolean;
  setSearch: (s: string) => void;
  selectItem: (item: HistoryItem | null) => void;
  pickDirectory: () => void;
  deleteItem: (id: string) => void;
  refresh: () => void;
}

export function useGallery(
  onReuse: (mode: "generate" | "edit", prompt: string, params: GalleryParams) => void
): GalleryState & { onReuse: typeof onReuse } {
  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [search, setSearch] = useState("");
  const [selectedItem, setSelectedItem] = useState<HistoryItem | null>(null);
  const [thumbnails, setThumbnails] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(true);

  const loadData = useCallback(async () => {
    setLoading(true);
    try {
      const cfg = await invoke<{ gallery_dir: string | null }>("get_config");
      setGalleryDir(cfg.gallery_dir);
      if (cfg.gallery_dir) {
        const history = await invoke<HistoryItem[]>("get_history");
        setItems(history);
      }
    } catch {
      // ignore
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { loadData(); }, [loadData]);

  // Load thumbnails when items or galleryDir change
  useEffect(() => {
    if (!galleryDir || items.length === 0) return;
    let cancelled = false;
    async function loadThumbs() {
      const newThumbs: Record<string, string> = {};
      for (const item of items) {
        if (cancelled) break;
        try {
          const bytes = await readFile(`${galleryDir}/${item.filename}`);
          const blob = new Blob([bytes]);
          newThumbs[item.id] = URL.createObjectURL(blob);
        } catch {
          newThumbs[item.id] = "";
        }
      }
      if (!cancelled) setThumbnails(newThumbs);
    }
    loadThumbs();
    return () => { cancelled = true; };
  }, [galleryDir, items]);

  const filteredItems = items.filter((item) =>
    item.prompt.toLowerCase().includes(search.toLowerCase())
  );

  const pickDirectory = useCallback(async () => {
    const dir = await open({ directory: true });
    if (dir) {
      await invoke("set_gallery_dir", { path: dir });
      setGalleryDir(dir);
      const history = await invoke<HistoryItem[]>("get_history");
      setItems(history);
    }
  }, []);

  const deleteItem = useCallback(async (id: string) => {
    await invoke("delete_history_item", { id });
    setSelectedItem(null);
    loadData();
  }, [loadData]);

  return {
    galleryDir, items, search, filteredItems, selectedItem, thumbnails, loading,
    setSearch, selectItem: setSelectedItem, pickDirectory, deleteItem,
    refresh: loadData, onReuse,
  };
}

export function GallerySidebar({ gallery }: { gallery: ReturnType<typeof useGallery> }) {
  const { galleryDir, search, setSearch, filteredItems, pickDirectory, loading } = gallery;

  if (loading) {
    return <div className="panel"><p style={{ color: "var(--text-dim)" }}>加载中...</p></div>;
  }

  if (!galleryDir) {
    return (
      <div className="panel">
        <p style={{ color: "var(--text-dim)", fontSize: 13 }}>
          选择一个目录来保存和浏览你的创作
        </p>
        <button className="primary" onClick={pickDirectory}>选择目录</button>
      </div>
    );
  }

  return (
    <div className="panel">
      <input
        className="gallery-search"
        type="text"
        placeholder="搜索提示词..."
        value={search}
        onChange={(e) => setSearch(e.target.value)}
      />
      <p className="gallery-count">{filteredItems.length} 张图片</p>
    </div>
  );
}

const RATIO_LABELS = ["Auto", "1:1", "3:2", "2:3", "16:9", "9:16"];

export function GalleryPreview({ gallery }: { gallery: ReturnType<typeof useGallery> }) {
  const { galleryDir, filteredItems, selectedItem, selectItem, thumbnails,
    deleteItem, onReuse, pickDirectory, loading } = gallery;

  if (loading) {
    return (
      <div className="loading-state">
        <div className="loading-spinner" />
        <p>加载图库...</p>
      </div>
    );
  }

  if (!galleryDir) {
    return (
      <div className="empty-state">
        <div className="empty-state-icon">🖼</div>
        <p>选择一个目录来保存和浏览你的创作</p>
        <button className="primary" onClick={pickDirectory}>选择目录</button>
      </div>
    );
  }

  // Detail view
  if (selectedItem) {
    const imgUrl = thumbnails[selectedItem.id];
    return (
      <div className="gallery-detail">
        {imgUrl ? (
          <img src={imgUrl} alt={selectedItem.prompt} />
        ) : (
          <div className="empty-state"><p>图片不可用</p></div>
        )}
        <div className="gallery-meta">
          <p className="gallery-prompt">{selectedItem.prompt}</p>
          {selectedItem.revised_prompt && (
            <p className="gallery-revised">优化: {selectedItem.revised_prompt}</p>
          )}
          <p className="gallery-params">
            {selectedItem.mode === "generate" ? "生成" : "编辑"} ·{" "}
            {RATIO_LABELS[selectedItem.params.ratio]} ·{" "}
            {selectedItem.params.quality} · {selectedItem.params.format}
          </p>
          <p className="gallery-params" style={{ fontSize: 11 }}>
            {new Date(selectedItem.created_at).toLocaleString("zh-CN")}
          </p>
        </div>
        <div className="gallery-actions">
          <button className="download-btn" onClick={() => selectItem(null)}>
            返回图库
          </button>
          <button className="download-btn" onClick={() => {
            onReuse(
              selectedItem.mode as "generate" | "edit",
              selectedItem.prompt,
              selectedItem.params
            );
          }}>重新使用参数</button>
          <button className="download-btn" style={{ borderColor: "var(--danger)", color: "var(--danger)" }}
            onClick={() => deleteItem(selectedItem.id)}>删除</button>
        </div>
      </div>
    );
  }

  // Grid view
  if (filteredItems.length === 0) {
    return (
      <div className="empty-state">
        <div className="empty-state-icon">✦</div>
        <p>图库为空，生成图片后将在此处显示</p>
      </div>
    );
  }

  return (
    <div className="gallery-grid">
      {filteredItems.map((item) => (
        <div key={item.id} className="gallery-thumb" onClick={() => selectItem(item)}>
          {thumbnails[item.id] ? (
            <img src={thumbnails[item.id]} alt={item.prompt} />
          ) : (
            <span style={{ color: "var(--text-dim)", fontSize: 11 }}>...</span>
          )}
        </div>
      ))}
    </div>
  );
}
