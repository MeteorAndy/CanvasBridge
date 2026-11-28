import { useEffect, useRef } from "react";
import type { HistoryItem } from "./Gallery";
import { historyProtocolLabel, RATIO_LABELS } from "./Gallery";
import { WORKFLOW_LABELS } from "./imageApi";

interface Props {
  item: HistoryItem;
  sourcePath: string;
  thumb: string | undefined;
  isSelected: boolean;
  onSelect: (id: string) => void;
  onOpen: (item: HistoryItem) => void;
  onLoadThumb: (item: HistoryItem) => void;
}

export default function GalleryCard({ item, sourcePath, thumb, isSelected, onSelect, onOpen, onLoadThumb }: Props) {
  const ref = useRef<HTMLElement>(null);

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
    <article
      ref={ref}
      className={`gallery-card ${isSelected ? "selected" : ""}`}
      data-image-save-path={sourcePath}
    >
      <button
        type="button"
        className="gallery-card-open"
        onClick={() => onOpen(item)}
        aria-label={`查看图片：${item.prompt}`}
      >
        <div className="gallery-card-img">
          {thumb ? (
            <img src={thumb} alt="" loading="lazy" />
          ) : (
            <div className="gallery-card-placeholder" aria-hidden="true" />
          )}
          {item.favorite && (
            <span className="gallery-card-fav" aria-label="已收藏" title="已收藏">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" stroke="none" aria-hidden="true">
                <path d="M20.84 4.61a5.5 5.5 0 0 0-7.78 0L12 5.67l-1.06-1.06a5.5 5.5 0 0 0-7.78 7.78l1.06 1.06L12 21.23l7.78-7.78 1.06-1.06a5.5 5.5 0 0 0 0-7.78z"/>
              </svg>
            </span>
          )}
        </div>
        <div className="gallery-card-info">
          <p className="gallery-card-prompt">{item.prompt}</p>
          <div className="gallery-card-tags">
            <span className="tag tag-mode">{WORKFLOW_LABELS[item.mode] ?? item.mode}</span>
            <span className="tag">{historyProtocolLabel(item)}</span>
            {item.params.ratio > 0 && (
              <span className="tag tag-ratio">{RATIO_LABELS[item.params.ratio]}</span>
            )}
            {item.used_fallback && <span className="tag tag-fallback">已降级</span>}
          </div>
        </div>
      </button>
      <button
        type="button"
        className="gallery-card-check"
        onClick={() => onSelect(item.id)}
        aria-label={isSelected ? "取消选择这张图片" : "选择这张图片"}
        aria-pressed={isSelected}
      >
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
          {isSelected
            ? <><rect x="3" y="3" width="18" height="18" rx="3" fill="var(--accent)"/><path d="M9 12l2 2 4-4" stroke="var(--accent-contrast)"/></>
            : <rect x="3" y="3" width="18" height="18" rx="3"/>
          }
        </svg>
      </button>
    </article>
  );
}
