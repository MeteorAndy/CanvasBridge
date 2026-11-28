import { useEffect, useState, type ClipboardEvent, type DragEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";

const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "webp"];

function filename(path: string) {
  return path.split(/[\\/]/).pop() || path;
}

function PathPreview({ path }: { path: string }) {
  const [src, setSrc] = useState<string | null>(null);

  useEffect(() => {
    let ignore = false;
    let objectUrl: string | null = null;
    readFile(path).then(bytes => {
      if (ignore) return;
      objectUrl = URL.createObjectURL(new Blob([bytes]));
      setSrc(objectUrl);
    }).catch(() => {});
    return () => {
      ignore = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [path]);

  return src ? <img src={src} alt={filename(path)} tabIndex={0} /> : <span className="input-thumb-loading" />;
}

interface Props {
  label: string;
  paths: string[];
  max: number;
  pngOnly?: boolean;
  disabled?: boolean;
  onChange: (paths: string[]) => void;
  onError: (message: string) => void;
}

export default function InputPicker({ label, paths, max, pngOnly = false, disabled = false, onChange, onError }: Props) {
  const acceptFiles = (next: string[]) => {
    const unique = [...new Set([...paths, ...next])];
    if (unique.length > max) onError(`${label}最多选择 ${max} 张`);
    onChange(unique.slice(0, max));
  };

  const choose = async () => {
    try {
      const selected = await open({
        multiple: max > 1,
        filters: [{ name: pngOnly ? "PNG" : "Image", extensions: pngOnly ? ["png"] : IMAGE_EXTENSIONS }],
      });
      if (!selected) return;
      acceptFiles(Array.isArray(selected) ? selected : [selected]);
    } catch (error) {
      onError(`选择图片失败: ${String(error)}`);
    }
  };

  const stageFiles = async (files: File[]) => {
    const remaining = max - paths.length;
    if (files.length > remaining) onError(`${label}最多选择 ${max} 张`);
    if (remaining <= 0) return;
    const staged: string[] = [];
    for (const file of files.slice(0, remaining)) {
      if (file.size > 4 * 1024 * 1024) {
        onError(`${file.name} 超过 4MB`);
        continue;
      }
      const extension = file.name.split(".").pop()?.toLowerCase();
      if (!extension || !(pngOnly ? extension === "png" : IMAGE_EXTENSIONS.includes(extension))) {
        onError(`${file.name} 格式不受支持`);
        continue;
      }
      try {
        const bytes = Array.from(new Uint8Array(await file.arrayBuffer()));
        staged.push(await invoke<string>("stage_image_input", { name: file.name, bytes }));
      } catch (error) {
        onError(String(error));
      }
    }
    acceptFiles(staged);
  };

  const handleDrop = (event: DragEvent<HTMLFieldSetElement>) => {
    event.preventDefault();
    if (!disabled) void stageFiles(Array.from(event.dataTransfer.files));
  };

  const handlePaste = (event: ClipboardEvent<HTMLFieldSetElement>) => {
    const files = Array.from(event.clipboardData.files);
    if (files.length && !disabled) {
      event.preventDefault();
      void stageFiles(files);
    }
  };

  return (
    <fieldset className="input-picker" onDragOver={event => event.preventDefault()} onDrop={handleDrop} onPaste={handlePaste}>
      <legend>{label}<span>{paths.length}/{max}</span></legend>
      <div className="input-file-grid">
        {paths.map((path, index) => (
          <div className="input-file" key={`${path}-${index}`} title={path} data-image-save-path={path}>
            <PathPreview path={path} />
            <span>{filename(path)}</span>
            <button
              type="button"
              aria-label={`移除 ${filename(path)}`}
              title="移除"
              disabled={disabled}
              onClick={() => onChange(paths.filter((_, itemIndex) => itemIndex !== index))}
            >×</button>
          </div>
        ))}
        {paths.length < max && (
          <button type="button" className="input-add" onClick={() => void choose()} disabled={disabled} aria-label={`添加${label}`}>
            <span aria-hidden="true">+</span>
            <small>添加图片</small>
          </button>
        )}
      </div>
    </fieldset>
  );
}
