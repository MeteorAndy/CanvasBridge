import { useEffect, useRef } from "react";
import type { HistoryItem } from "./Gallery";

interface Props {
  item: HistoryItem;
  thumb: string | undefined;
  isSelected: boolean;
  onSelect: (id: string) => void;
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
