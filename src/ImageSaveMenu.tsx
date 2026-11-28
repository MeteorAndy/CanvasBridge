import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { saveImageAs } from "./saveImageAs";

interface MenuPosition {
  source: string;
  x: number;
  y: number;
  previousFocus: HTMLElement | null;
}

const textInputTypes = ["text", "search", "email", "url", "password", "tel", "number"];

export default function ImageSaveMenu() {
  const [menu, setMenu] = useState<MenuPosition | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const saving = useRef(false);

  useEffect(() => {
    const onContextMenu = (event: MouseEvent) => {
      const target = event.target;
      if (!(target instanceof Element)) return;
      const source = target.closest<HTMLElement>("[data-image-save-path]")?.dataset.imageSavePath;
      const editable = target.closest<HTMLElement>("textarea, input, [contenteditable]");
      if (!source && (editable?.isContentEditable || editable instanceof HTMLTextAreaElement ||
          (editable instanceof HTMLInputElement && textInputTypes.includes(editable.type)))) {
        setMenu(null);
        return;
      }
      // The default WebView page menu offers saving the page as HTML.
      event.preventDefault();
      if (!source || saving.current) {
        setMenu(null);
        return;
      }
      const bounds = target.getBoundingClientRect();
      setMenu({
        source,
        x: event.clientX || bounds.left,
        y: event.clientY || bounds.bottom,
        previousFocus: document.activeElement instanceof HTMLElement ? document.activeElement : null,
      });
    };
    document.addEventListener("contextmenu", onContextMenu);
    return () => document.removeEventListener("contextmenu", onContextMenu);
  }, []);

  useEffect(() => {
    if (!menu) return;
    const dismiss = () => setMenu(null);
    const onPointerDown = (event: PointerEvent) => {
      if (event.target instanceof Node && !menuRef.current?.contains(event.target)) dismiss();
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("blur", dismiss);
    window.addEventListener("resize", dismiss);
    window.addEventListener("scroll", dismiss, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      window.removeEventListener("blur", dismiss);
      window.removeEventListener("resize", dismiss);
      window.removeEventListener("scroll", dismiss, true);
    };
  }, [menu]);

  useLayoutEffect(() => {
    const element = menuRef.current;
    if (!menu || !element) return;
    const margin = 4;
    element.style.left = `${Math.max(margin, Math.min(menu.x, window.innerWidth - element.offsetWidth - margin))}px`;
    element.style.top = `${Math.max(margin, Math.min(menu.y, window.innerHeight - element.offsetHeight - margin))}px`;
    element.querySelector("button")?.focus({ preventScroll: true });
  }, [menu]);

  if (!menu) return null;

  const close = () => {
    setMenu(null);
    menu.previousFocus?.focus({ preventScroll: true });
  };

  const exportImage = async () => {
    if (saving.current) return;
    saving.current = true;
    close();
    try {
      await saveImageAs(menu.source);
    } catch (error) {
      alert("另存为失败: " + String(error));
    } finally {
      saving.current = false;
    }
  };

  return (
    <div
      ref={menuRef}
      className="image-save-menu"
      role="menu"
      aria-label="图片操作"
      onKeyDown={event => {
        if (event.key !== "Escape" && event.key !== "Tab") return;
        event.stopPropagation();
        if (event.key === "Escape") event.preventDefault();
        close();
      }}
    >
      <button type="button" role="menuitem" onClick={() => void exportImage()}>图片另存为…</button>
    </div>
  );
}
