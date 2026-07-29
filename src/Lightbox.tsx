import { useEffect, useState, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { readFile, writeFile } from "@tauri-apps/plugin-fs";
import type { HistoryItem } from "./Gallery";
import { RATIO_LABELS } from "./Gallery";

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
}

export default function Lightbox({
  items, currentIndex, thumbs, galleryDir,
  onClose, onNavigate, onToggleFavorite, onDelete,
  onEditWith, onGenerateVariant,
}: Props) {
  const item = items[currentIndex];
  const thumb = item ? thumbs[item.id] : undefined;
  const [zoomed, setZoomed] = useState(false);
  const [fullSrc, setFullSrc] = useState<string | null>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!item) return;
    let ignore = false;
    let objectUrl: string | null = null;
    setFullSrc(null);
    (async () => {
      try {
        const bytes = await readFile(`${galleryDir}/${item.filename}`);
        const blob = new Blob([bytes]);
        objectUrl = URL.createObjectURL(blob);
        if (!ignore) setFullSrc(objectUrl);
      } catch {
        if (!ignore) setFullSrc(thumb || null);
      }
    })();
    return () => {
      ignore = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [item, galleryDir, thumb]);

  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    closeRef.current?.focus();
    return () => previousFocus?.focus();
  }, []);

  const handleKey = useCallback((e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "ArrowLeft" && currentIndex > 0) {
      setZoomed(false);
      onNavigate(currentIndex - 1);
    } else if (e.key === "ArrowRight" && currentIndex < items.length - 1) {
      setZoomed(false);
      onNavigate(currentIndex + 1);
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
  }, [currentIndex, items.length, onClose, onNavigate]);

  useEffect(() => {
    document.addEventListener("keydown", handleKey);
    return () => document.removeEventListener("keydown", handleKey);
  }, [handleKey]);

  if (!item) return null;

  const navigateTo = (index: number) => {
    if (index < 0 || index >= items.length) return;
    setZoomed(false);
    onNavigate(index);
  };

  const handleSaveAs = async () => {
    const ext = item.params.format || "png";
    const downloadExt = ext === "jpeg" ? "jpg" : ext;
    const path = await save({ defaultPath: `${item.id}.${downloadExt}`, filters: [{ name: "Image", extensions: [downloadExt] }] });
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
    try {
      const bytes = await readFile(`${galleryDir}/${item.filename}`);
      const binary = Array.from(new Uint8Array(bytes));
      const base64 = btoa(binary.map(b => String.fromCharCode(b)).join(""));
      const dataUrl = `data:image/${item.params.format || "png"};base64,${base64}`;
      onEditWith(dataUrl);
      onClose();
    } catch (e) {
      alert("读取图片失败: " + String(e));
    }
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

        <div className={`lightbox-image-wrap ${zoomed ? "zoomed" : ""}`}>
          {fullSrc ? (
            <button
              type="button"
              className="lightbox-image-button"
              onClick={() => setZoomed(!zoomed)}
              aria-label={zoomed ? "缩小图片以适应窗口" : "查看图片原始尺寸"}
              aria-pressed={zoomed}
            >
              <img src={fullSrc} alt={item.prompt} className="lightbox-image" />
            </button>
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
