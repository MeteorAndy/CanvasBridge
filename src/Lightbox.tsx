import {
  useEffect,
  useState,
  useCallback,
  useRef,
  type PointerEvent as ReactPointerEvent,
  type WheelEvent as ReactWheelEvent,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import { historyItemPath, RATIO_LABELS, type HistoryItem } from "./Gallery";
import { GROK_ENABLED, WORKFLOW_LABELS } from "./imageApi";

interface Props {
  items: HistoryItem[];
  currentIndex: number;
  thumbs: Record<string, string>;
  galleryDir: string;
  onClose: () => void;
  onNavigate: (index: number) => void;
  onToggleFavorite: (id: string) => void;
  onDelete: (id: string) => void;
  onEditWith: (imagePath: string) => void;
  onGenerateVariant: (prompt: string) => void;
}

const MIN_ZOOM = 0.5;
const MAX_ZOOM = 8;
const ZOOM_STEP = 0.25;

export default function Lightbox({
  items, currentIndex, thumbs, galleryDir,
  onClose, onNavigate, onToggleFavorite, onDelete,
  onEditWith, onGenerateVariant,
}: Props) {
  const item = items[currentIndex];
  const thumb = item ? thumbs[item.id] : undefined;
  const imagePath = item ? historyItemPath(galleryDir, item) : null;
  const [zoom, setZoom] = useState(1);
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const [fullSrc, setFullSrc] = useState<string | null>(null);
  const imageSrc = fullSrc ?? thumb;
  const contentRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const imageStageRef = useRef<HTMLDivElement>(null);
  const imageRef = useRef<HTMLImageElement>(null);
  const zoomRef = useRef(1);
  const offsetRef = useRef({ x: 0, y: 0 });
  const didDragRef = useRef(false);
  const dragRef = useRef<{
    pointerId: number;
    startX: number;
    startY: number;
    originX: number;
    originY: number;
  } | null>(null);

  const resetView = useCallback(() => {
    zoomRef.current = 1;
    offsetRef.current = { x: 0, y: 0 };
    setZoom(1);
    setOffset(offsetRef.current);
    setDragging(false);
    dragRef.current = null;
    didDragRef.current = false;
  }, []);

  const clampOffset = useCallback((next: { x: number; y: number }, nextZoom: number) => {
    const stage = imageStageRef.current;
    const image = imageRef.current;
    if (!stage || !image?.clientWidth || !image.clientHeight || nextZoom <= 1) {
      return { x: 0, y: 0 };
    }

    const maxX = Math.max(0, (image.clientWidth * nextZoom - stage.clientWidth) / 2);
    const maxY = Math.max(0, (image.clientHeight * nextZoom - stage.clientHeight) / 2);
    return {
      x: Math.max(-maxX, Math.min(maxX, next.x)),
      y: Math.max(-maxY, Math.min(maxY, next.y)),
    };
  }, []);

  const applyZoom = useCallback((next: number) => {
    const image = imageRef.current;
    const actualZoom = image?.clientWidth && image.clientHeight
      ? Math.max(
          1,
          image.naturalWidth / image.clientWidth,
          image.naturalHeight / image.clientHeight,
        )
      : 1;
    const clamped = Math.max(MIN_ZOOM, Math.min(Math.max(MAX_ZOOM, actualZoom), next));
    const ratio = clamped / zoomRef.current;
    const nextOffset = clamped <= 1
      ? { x: 0, y: 0 }
      : clampOffset({
          x: offsetRef.current.x * ratio,
          y: offsetRef.current.y * ratio,
        }, clamped);
    zoomRef.current = clamped;
    offsetRef.current = nextOffset;
    setZoom(clamped);
    setOffset(nextOffset);
  }, [clampOffset]);

  const actualSizeZoom = useCallback(() => {
    const image = imageRef.current;
    if (!image?.clientWidth || !image.clientHeight) return 1;
    return Math.max(
      1,
      image.naturalWidth / image.clientWidth,
      image.naturalHeight / image.clientHeight,
    );
  }, []);

  useEffect(() => {
    if (!imagePath) return;
    let ignore = false;
    let objectUrl: string | null = null;
    setFullSrc(null);
    (async () => {
      try {
        const bytes = await readFile(imagePath);
        const blob = new Blob([bytes]);
        const nextUrl = URL.createObjectURL(blob);
        if (ignore) {
          URL.revokeObjectURL(nextUrl);
          return;
        }
        objectUrl = nextUrl;
        setFullSrc(nextUrl);
      } catch {
        if (!ignore) setFullSrc(null);
      }
    })();
    return () => {
      ignore = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [imagePath]);

  useEffect(() => {
    const stage = imageStageRef.current;
    if (!stage || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(() => {
      const next = clampOffset(offsetRef.current, zoomRef.current);
      if (next.x === offsetRef.current.x && next.y === offsetRef.current.y) return;
      offsetRef.current = next;
      setOffset(next);
    });
    observer.observe(stage);
    return () => observer.disconnect();
  }, [clampOffset, fullSrc, thumb]);

  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();
    return () => previousFocus?.focus();
  }, []);

  const handleKey = useCallback((e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowLeft" && currentIndex > 0) {
      onNavigate(currentIndex - 1);
    } else if (e.key === "ArrowRight" && currentIndex < items.length - 1) {
      onNavigate(currentIndex + 1);
    } else if (e.key === "+" || e.key === "=") {
      e.preventDefault();
      applyZoom(zoomRef.current + ZOOM_STEP);
    } else if (e.key === "-") {
      e.preventDefault();
      applyZoom(zoomRef.current - ZOOM_STEP);
    } else if (e.key === "0") {
      e.preventDefault();
      resetView();
    } else if (e.key === "Tab") {
      const focusable = contentRef.current?.querySelectorAll<HTMLElement>(
        'button:not(:disabled), [href], input:not(:disabled), [tabindex]:not([tabindex="-1"])',
      );
      if (!focusable?.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (!contentRef.current?.contains(document.activeElement)) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
      } else if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  }, [applyZoom, currentIndex, items.length, onClose, onNavigate, resetView]);

  useEffect(() => {
    document.addEventListener("keydown", handleKey);
    return () => document.removeEventListener("keydown", handleKey);
  }, [handleKey]);

  if (!item) return null;

  const navigateTo = (index: number) => {
    if (index < 0 || index >= items.length) return;
    onNavigate(index);
  };

  const handleWheel = (event: ReactWheelEvent<HTMLDivElement>) => {
    if (event.deltaY === 0) return;
    event.preventDefault();
    const factor = Math.exp(-event.deltaY * 0.002);
    applyZoom(zoomRef.current * factor);
  };

  const handlePointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    didDragRef.current = false;
    if (zoomRef.current <= 1) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      originX: offsetRef.current.x,
      originY: offsetRef.current.y,
    };
    setDragging(true);
  };

  const handlePointerMove = (event: ReactPointerEvent<HTMLDivElement>) => {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) return;
    if (Math.abs(event.clientX - drag.startX) > 3 || Math.abs(event.clientY - drag.startY) > 3) {
      didDragRef.current = true;
    }
    const next = clampOffset({
      x: drag.originX + event.clientX - drag.startX,
      y: drag.originY + event.clientY - drag.startY,
    }, zoomRef.current);
    offsetRef.current = next;
    setOffset(next);
  };

  const handlePointerEnd = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (dragRef.current?.pointerId !== event.pointerId) return;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
    dragRef.current = null;
    setDragging(false);
  };

  const handleImageClick = () => {
    if (didDragRef.current) {
      didDragRef.current = false;
      return;
    }
    if (zoomRef.current === 1) applyZoom(actualSizeZoom());
    else resetView();
  };

  const handleSaveAs = async () => {
    const ext = item.params.format || "png";
    const downloadExt = ext === "jpeg" ? "jpg" : ext;
    const path = await save({ defaultPath: `${item.id}.${downloadExt}`, filters: [{ name: "Image", extensions: [downloadExt] }] });
    if (!path) return;
    const bytes = await readFile(historyItemPath(galleryDir, item));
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

  const handleEditWith = () => {
    onEditWith(historyItemPath(galleryDir, item));
    onClose();
  };

  const handleVariant = () => {
    onGenerateVariant(item.prompt);
    onClose();
  };

  return (
    <div className="lightbox-backdrop" onClick={onClose}>
      <div
        ref={contentRef}
        className="lightbox-content"
        role="dialog"
        aria-modal="true"
        aria-labelledby="lightbox-title"
        onClick={e => e.stopPropagation()}
      >
        <h2 id="lightbox-title" className="sr-only">图片详情</h2>
        <button ref={closeRef} type="button" className="lightbox-close" onClick={onClose} aria-label="关闭图片详情">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
            <path d="M18 6L6 18M6 6l12 12"/>
          </svg>
        </button>

        {currentIndex > 0 && (
          <button type="button" className="lightbox-nav lightbox-prev" onClick={() => navigateTo(currentIndex - 1)} aria-label="上一张">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M15 18l-6-6 6-6"/>
            </svg>
          </button>
        )}
        {currentIndex < items.length - 1 && (
          <button type="button" className="lightbox-nav lightbox-next" onClick={() => navigateTo(currentIndex + 1)} aria-label="下一张">
            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M9 18l6-6-6-6"/>
            </svg>
          </button>
        )}

        <div className="lightbox-image-wrap">
          {imageSrc ? (
            <>
              <div
                ref={imageStageRef}
                className={`lightbox-image-stage ${zoom > 1 ? "pannable" : ""} ${dragging ? "dragging" : ""}`}
                onWheel={handleWheel}
                onPointerDown={handlePointerDown}
                onPointerMove={handlePointerMove}
                onPointerUp={handlePointerEnd}
                onPointerCancel={handlePointerEnd}
                onClick={handleImageClick}
              >
                <img
                  ref={imageRef}
                  src={imageSrc}
                  alt={item.prompt}
                  className="lightbox-image"
                  draggable={false}
                  onLoad={() => {
                    const next = clampOffset(offsetRef.current, zoomRef.current);
                    offsetRef.current = next;
                    setOffset(next);
                  }}
                  style={{ transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom})` }}
                />
              </div>
              <div className="lightbox-zoom-controls" role="group" aria-label="图片缩放">
                <button type="button" onClick={() => applyZoom(zoomRef.current - ZOOM_STEP)} disabled={zoom <= MIN_ZOOM} aria-label="缩小" title="缩小">−</button>
                <button type="button" className="lightbox-fit" onClick={resetView} disabled={zoom === 1 && offset.x === 0 && offset.y === 0}>适应</button>
                <span aria-live="polite" title="相对于适应窗口尺寸">{Math.round(zoom * 100)}%</span>
                <button type="button" className="lightbox-actual" onClick={() => applyZoom(actualSizeZoom())} aria-label="按原始尺寸显示" title="原始尺寸">1:1</button>
                <button type="button" onClick={() => applyZoom(zoomRef.current + ZOOM_STEP)} disabled={zoom >= Math.max(MAX_ZOOM, actualSizeZoom())} aria-label="放大" title="放大">+</button>
              </div>
            </>
          ) : (
            <div className="lightbox-loading">加载中...</div>
          )}
        </div>

        <div className="lightbox-actions" role="toolbar" aria-label="图片操作">
          <button type="button" onClick={handleOpenExplorer} aria-label="打开文件位置" title="打开文件位置">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
            </svg>
          </button>
          <button type="button" onClick={handleCopy} aria-label="复制到剪贴板" title="复制到剪贴板">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>
            </svg>
          </button>
          <button type="button" onClick={handleSaveAs} aria-label="另存为" title="另存为">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>
            </svg>
          </button>
          <button type="button" onClick={handleEditWith} aria-label="基于此图编辑" title="基于此图编辑">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z"/>
            </svg>
          </button>
          <button type="button" onClick={handleVariant} aria-label="生成变体" title="生成变体">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M12 3v3m0 12v3m-7.5-10.5h3m12 0h3m-2.636-6.364l-2.121 2.121m-8.486 8.486l-2.121 2.121m0-12.728l2.121 2.121m8.486 8.486l2.121 2.121"/>
            </svg>
          </button>
          <button
            type="button"
            onClick={() => onToggleFavorite(item.id)}
            aria-label={item.favorite ? "取消收藏" : "收藏"}
            aria-pressed={item.favorite}
            title={item.favorite ? "取消收藏" : "收藏"}
            className={item.favorite ? "active" : ""}
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill={item.favorite ? "currentColor" : "none"} stroke="currentColor" strokeWidth="2">
              <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>
            </svg>
          </button>
          <button type="button" onClick={() => onDelete(item.id)} aria-label="删除" title="删除" className="danger">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
            </svg>
          </button>
        </div>

        <div className="lightbox-meta">
          <p className="lightbox-meta-prompt">{item.prompt}</p>
          {item.revised_prompt && item.revised_prompt !== item.prompt && (
            <p className="lightbox-meta-revised">修订: {item.revised_prompt}</p>
          )}
          <div className="lightbox-meta-params">
            <span>{WORKFLOW_LABELS[item.mode] ?? item.mode}</span>
            <span>{item.channel === "image2" ? "Image2" : GROK_ENABLED ? "Grok" : "已停用通道"}</span>
            {(item.channel === "image2" || GROK_ENABLED) && <span>{item.model}</span>}
            {item.params.ratio > 0 && <span>{RATIO_LABELS[item.params.ratio]}</span>}
            <span>{item.requested_size || item.params.size}</span>
            {item.actual_size && item.actual_size !== item.requested_size && <span>实际 {item.actual_size}</span>}
            <span>{item.params.quality}</span>
            <span>{item.params.format}</span>
            {item.used_fallback && <span className="fallback-meta">已降级</span>}
            <span>{new Date(item.created_at).toLocaleString("zh-CN")}</span>
          </div>
        </div>
      </div>
    </div>
  );
}
