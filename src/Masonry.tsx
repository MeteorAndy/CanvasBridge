import {
  Children,
  isValidElement,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";

/**
 * Shortest-column masonry. Items are placed into the currently shortest
 * column (by measured height) so reading order runs left-to-right, top-to
 * bottom — unlike CSS `columns`, which fills one column top-to-bottom
 * before starting the next. Heights come from a ResizeObserver, so lazy
 * thumbnails that load late and grow do not cause jumps: every item is
 * repositioned in one layout pass.
 */
export default function Masonry({
  children,
  gap = 12,
}: {
  children: ReactNode;
  gap?: number;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const [columnCount, setColumnCount] = useState(3);
  const [positions, setPositions] = useState<Record<string, { col: number; y: number }>>({});

  // Track each item's measured height so re-layout is cheap and runs on
  // late-loading thumbnails. Keyed by react key.
  const heights = useRef<Record<string, number>>({});
  const itemRefs = useRef<Record<string, HTMLElement | null>>({});

  const items = useMemo(
    () => Children.toArray(children).filter(isValidElement),
    [children],
  );
  const keys = useMemo(
    () =>
      items.map(c => {
        const k = (c as { key?: React.Key }).key;
        return k == null ? "" : String(k);
      }),
    [items],
  );

  // Recompute column count from container width via CSS var, so the
  // responsive min-column-width lives entirely in CSS.
  useLayoutEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const measure = () => {
      const w = el.clientWidth;
      const min =
        Number.parseFloat(
          getComputedStyle(el).getPropertyValue("--masonry-min"),
        ) || 240;
      setColumnCount(Math.max(1, Math.floor((w + gap) / (min + gap))));
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [gap]);

  // Assign each item to the shortest column; rerun whenever heights,
  // count, or item set change.
  useLayoutEffect(() => {
    const colHeights = new Array(columnCount).fill(0);
    const next: Record<string, { col: number; y: number }> = {};
    for (const key of keys) {
      const h = heights.current[key] ?? 0;
      let col = 0;
      for (let c = 1; c < columnCount; c++) {
        if (colHeights[c] < colHeights[col]) col = c;
      }
      next[key] = { col, y: colHeights[col] };
      colHeights[col] += h + gap;
    }
    setPositions(next);
    containerRef.current?.style.setProperty(
      "--masonry-height",
      `${Math.max(0, ...colHeights) - gap}px`,
    );
  }, [columnCount, keys, gap]);

  // Observe item heights for changes (lazy thumb load-in).
  useEffect(() => {
    const observed = new Map<string, HTMLElement>();
    const ro = new ResizeObserver(entries => {
      let changed = false;
      for (const e of entries) {
        const key = e.target.getAttribute("data-masonry-key") ?? "";
        const h = e.borderBoxSize[0]?.blockSize ?? e.contentRect.height;
        if (heights.current[key] !== h) {
          heights.current[key] = h;
          changed = true;
        }
      }
      if (changed) {
        const colHeights = new Array(columnCount).fill(0);
        const next: Record<string, { col: number; y: number }> = {};
        for (const key of keys) {
          const h = heights.current[key] ?? 0;
          let col = 0;
          for (let c = 1; c < columnCount; c++) {
            if (colHeights[c] < colHeights[col]) col = c;
          }
          next[key] = { col, y: colHeights[col] };
          colHeights[col] += h + gap;
        }
        setPositions(next);
        containerRef.current?.style.setProperty(
          "--masonry-height",
          `${Math.max(0, ...colHeights) - gap}px`,
        );
      }
    });
    for (const [key, el] of Object.entries(itemRefs.current)) {
      if (el) {
        observed.set(key, el);
        ro.observe(el);
      }
    }
    return () => ro.disconnect();
  }, [keys, columnCount, gap]);

  return (
    <div ref={containerRef} className="masonry">
      {items.map((child, i) => {
        const key = keys[i];
        const pos = positions[key];
        const style: React.CSSProperties =
          pos && columnCount > 0
            ? {
                position: "absolute",
                width: `calc(${100 / columnCount}% - ${(gap * (columnCount - 1)) / columnCount}px)`,
                left: `calc(${(pos.col * 100) / columnCount}% + ${(pos.col * gap) / columnCount}px)`,
                transform: `translateY(${pos.y}px)`,
              }
            : { visibility: "hidden" };
        return (
          <div
            key={key}
            data-masonry-key={key}
            ref={el => {
              itemRefs.current[key] = el;
            }}
            className="masonry-item"
            style={style}
          >
            {child}
          </div>
        );
      })}
    </div>
  );
}
