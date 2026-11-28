import { useState, useEffect, useCallback, useMemo, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { open } from "@tauri-apps/plugin-dialog";
import GalleryGrid from "./GalleryGrid";
import Lightbox from "./Lightbox";
import BatchToolbar from "./BatchToolbar";
import { IMAGE_PROTOCOLS, type Channel, type ImageProtocol, type Workflow } from "./imageApi";

export interface GalleryParams {
  ratio: number;
  size: string;
  quality: string;
  format: string;
  encoding_quality: number;
  moderation: string;
}

export interface HistoryItem {
  id: string;
  filename: string;
  prompt: string;
  revised_prompt: string | null;
  mode: Workflow;
  params: GalleryParams;
  created_at: string;
  favorite: boolean;
  job_id: string;
  channel: Channel;
  protocol?: ImageProtocol | null;
  model: string;
  requested_size: string;
  actual_size: string | null;
  size_bytes: number;
  used_fallback: boolean;
  size_honored: boolean;
  notes: string[];
  errors: string[];
}

export interface FilterState {
  search: string;
  sort: "newest" | "oldest";
  mode: "all" | Workflow;
  ratio: "all" | number;
  favOnly: boolean;
}

export interface DateGroup {
  label: string;
  items: HistoryItem[];
}

export const RATIO_LABELS: Record<number, string> = {
  0: "Auto",
  1: "1:1",
  2: "3:2",
  3: "2:3",
  4: "16:9",
  5: "9:16",
};

export function historyItemPath(galleryDir: string, item: HistoryItem) {
  const separator = galleryDir.includes("\\") ? "\\" : "/";
  return `${galleryDir.replace(/[\\/]$/, "")}${separator}${item.filename}`;
}

export function historyProtocolLabel(item: HistoryItem) {
  if (item.protocol) return IMAGE_PROTOCOLS[item.protocol].label;
  return item.channel === "grok" ? "Grok" : IMAGE_PROTOCOLS.openai.label;
}

interface Props {
  galleryDir: string | null;
  filters: FilterState;
  onEditWith: (imagePath: string) => void;
  onGenerateVariant: (prompt: string) => void;
  onOpenSettings: () => void;
  onClearFilters: () => void;
}

export default function Gallery({
  galleryDir, filters, onEditWith, onGenerateVariant, onOpenSettings, onClearFilters,
}: Props) {
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [lightboxIndex, setLightboxIndex] = useState<number | null>(null);
  const [loading, setLoading] = useState(Boolean(galleryDir));
  const [loadError, setLoadError] = useState("");
  const [exporting, setExporting] = useState(false);
  const [actionStatus, setActionStatus] = useState<{
    kind: "info" | "success" | "error";
    message: string;
  } | null>(null);
  const [refreshKey, setRefreshKey] = useState(0);
  const objectUrls = useRef(new Set<string>());
  const thumbLoadGeneration = useRef(0);
  const pendingThumbLoads = useRef(new Map<string, number>());

  const releaseObjectUrls = useCallback(() => {
    objectUrls.current.forEach(url => URL.revokeObjectURL(url));
    objectUrls.current.clear();
  }, []);

  useEffect(() => () => {
    thumbLoadGeneration.current += 1;
    pendingThumbLoads.current.clear();
    releaseObjectUrls();
  }, [releaseObjectUrls]);

  useEffect(() => {
    const generation = thumbLoadGeneration.current + 1;
    thumbLoadGeneration.current = generation;
    pendingThumbLoads.current.clear();
    let ignore = false;
    if (!galleryDir) {
      releaseObjectUrls();
      setItems([]);
      setThumbs({});
      setLoadError("");
      setLoading(false);
      return () => { ignore = true; };
    }
    setLoading(true);
    setLoadError("");

    (async () => {
      try {
        const list = await invoke<HistoryItem[]>("get_history");
        if (ignore) return;
        releaseObjectUrls();
        setItems(list);
        setThumbs({});
        const newThumbs: Record<string, string> = {};
        await Promise.all(list.slice(0, 50).map(async item => {
          pendingThumbLoads.current.set(item.id, generation);
          try {
            const bytes = await readFile(historyItemPath(galleryDir, item));
            const url = URL.createObjectURL(new Blob([bytes]));
            if (ignore || generation !== thumbLoadGeneration.current) {
              URL.revokeObjectURL(url);
            } else {
              objectUrls.current.add(url);
              newThumbs[item.id] = url;
            }
          } catch { /* A missing image keeps its placeholder. */ }
          finally {
            if (pendingThumbLoads.current.get(item.id) === generation) {
              pendingThumbLoads.current.delete(item.id);
            }
          }
        }));
        if (!ignore && generation === thumbLoadGeneration.current) {
          setThumbs(prev => ({ ...prev, ...newThumbs }));
        }
      } catch (e) {
        if (!ignore) setLoadError(`加载图库失败：${String(e)}`);
      } finally {
        if (!ignore) setLoading(false);
      }
    })();

    return () => {
      ignore = true;
      if (thumbLoadGeneration.current === generation) {
        thumbLoadGeneration.current += 1;
      }
      pendingThumbLoads.current.clear();
    };
  }, [galleryDir, refreshKey, releaseObjectUrls]);

  const loadThumb = useCallback(async (item: HistoryItem) => {
    if (thumbs[item.id] || !galleryDir || pendingThumbLoads.current.has(item.id)) return;
    const generation = thumbLoadGeneration.current;
    pendingThumbLoads.current.set(item.id, generation);
    try {
      const bytes = await readFile(historyItemPath(galleryDir, item));
      const blob = new Blob([bytes]);
      const url = URL.createObjectURL(blob);
      const cancelled = generation !== thumbLoadGeneration.current;
      if (cancelled) {
        URL.revokeObjectURL(url);
        return;
      }
      objectUrls.current.add(url);
      setThumbs(prev => ({ ...prev, [item.id]: url }));
    } catch { /* file missing */ }
    finally {
      if (pendingThumbLoads.current.get(item.id) === generation) {
        pendingThumbLoads.current.delete(item.id);
      }
    }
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

  const filteredIds = useMemo(() => new Set(filtered.map(item => item.id)), [filtered]);
  const visibleSelected = useMemo(
    () => new Set([...selected].filter(id => filteredIds.has(id))),
    [selected, filteredIds],
  );

  const groups = useMemo((): DateGroup[] => {
    const now = new Date();
    const todayStart = new Date(now.getFullYear(), now.getMonth(), now.getDate());
    const weekStart = new Date(todayStart);
    weekStart.setDate(weekStart.getDate() - 6);
    const today: HistoryItem[] = [];
    const week: HistoryItem[] = [];
    const older: HistoryItem[] = [];
    for (const item of filtered) {
      const created = new Date(item.created_at);
      if (created >= todayStart) today.push(item);
      else if (created >= weekStart) week.push(item);
      else older.push(item);
    }
    const g: DateGroup[] = [];
    if (today.length) g.push({ label: "今天", items: today });
    if (week.length) g.push({ label: "本周", items: week });
    if (older.length) g.push({ label: "更早", items: older });
    return g;
  }, [filtered]);

  const refresh = useCallback(() => setRefreshKey(key => key + 1), []);

  const toggleSelect = (id: string) => {
    setSelected(prev => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const selectAll = () => setSelected(new Set(filteredIds));
  const clearSelection = () => setSelected(new Set());
  const hasActiveFilters = Boolean(
    filters.search || filters.mode !== "all" || filters.ratio !== "all" || filters.favOnly,
  );

  return (
    <div className="gallery-main">
      {actionStatus && (
        <div
          className={`gallery-action-status gallery-action-status-${actionStatus.kind}`}
          role={actionStatus.kind === "error" ? "alert" : "status"}
          aria-live={actionStatus.kind === "error" ? "assertive" : "polite"}
        >
          {actionStatus.message}
        </div>
      )}
      {!galleryDir ? (
        <div className="gallery-status">
          <h2>尚未设置图库目录</h2>
          <button type="button" onClick={onOpenSettings}>打开设置</button>
        </div>
      ) : loading && items.length === 0 ? (
        <div className="gallery-status" role="status" aria-live="polite">
          <span className="loading-spinner loading-spinner-small" aria-hidden="true" />
          <p>正在加载图库...</p>
        </div>
      ) : loadError ? (
        <div className="gallery-status" role="alert">
          <h2>图库暂时无法加载</h2>
          <p>{loadError}</p>
          <button type="button" onClick={refresh}>重试</button>
        </div>
      ) : items.length === 0 ? (
        <div className="gallery-status">
          <h2>图库还是空的</h2>
        </div>
      ) : filtered.length === 0 ? (
        <div className="gallery-status">
          <h2>没有匹配的图片</h2>
          {hasActiveFilters && <button type="button" onClick={onClearFilters}>清除筛选</button>}
        </div>
      ) : (
        <>
          {loading && <div className="gallery-refreshing" role="status">正在刷新图库...</div>}
          <GalleryGrid
            groups={groups}
            galleryDir={galleryDir}
            thumbs={thumbs}
            selected={visibleSelected}
            onSelect={toggleSelect}
            onOpen={(item) => setLightboxIndex(filtered.indexOf(item))}
            onLoadThumb={loadThumb}
          />
        </>
      )}
      {visibleSelected.size > 0 && (
        <BatchToolbar
          count={visibleSelected.size}
          busy={exporting}
          onSelectAll={selectAll}
          onClear={clearSelection}
          onDelete={async () => {
            if (!confirm(`确定删除 ${visibleSelected.size} 张图片？`)) return;
            try {
              await invoke("gallery_delete_batch", { ids: [...visibleSelected] });
              clearSelection();
              refresh();
            } catch (e) {
              setLoadError(`删除失败：${String(e)}`);
            }
          }}
          onExport={async () => {
            const selectedIds = [...visibleSelected];
            setExporting(true);
            setActionStatus({ kind: "info", message: `正在导出 ${selectedIds.length} 张图片...` });
            try {
              const dir = await open({ directory: true, title: "选择导出目录" });
              if (!dir || !galleryDir) {
                setActionStatus(null);
                return;
              }

              const failedIds = new Set<string>();
              let successCount = 0;
              for (const id of selectedIds) {
                const item = items.find(i => i.id === id);
                if (!item) {
                  failedIds.add(id);
                  continue;
                }
                try {
                  const bytes = await readFile(historyItemPath(galleryDir, item));
                  await writeFile(`${dir}/${item.filename}`, bytes);
                  successCount += 1;
                } catch {
                  failedIds.add(id);
                }
              }

              if (failedIds.size > 0) {
                setSelected(failedIds);
                setActionStatus({
                  kind: "error",
                  message: `已导出 ${successCount} 张，${failedIds.size} 张失败。失败项已保留，可重新导出。`,
                });
              } else {
                clearSelection();
                setActionStatus({ kind: "success", message: `已导出 ${successCount} 张图片。` });
              }
            } catch (e) {
              setActionStatus({ kind: "error", message: `导出失败：${String(e)}` });
            } finally {
              setExporting(false);
            }
          }}
        />
      )}
      {galleryDir && lightboxIndex !== null && (
        <Lightbox
          key={filtered[lightboxIndex]?.id ?? lightboxIndex}
          items={filtered}
          currentIndex={lightboxIndex}
          thumbs={thumbs}
          galleryDir={galleryDir}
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
