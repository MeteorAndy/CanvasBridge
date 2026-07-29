import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  getPreference,
  changePreference,
  getAccentPreference,
  changeAccentPreference,
  type ThemePreference,
  type AccentPreference,
} from "./theme";

const ACCENT_OPTIONS: { value: AccentPreference; label: string }[] = [
  { value: "teal", label: "青绿" },
  { value: "blue", label: "海蓝" },
  { value: "violet", label: "紫罗兰" },
  { value: "rose", label: "玫红" },
];

interface Config {
  api_key: string;
  base_url: string;
  model: string;
  gallery_dir: string | null;
}

interface Props {
  isSetup: boolean;
  onClose: () => void;
  onSaved: () => void | Promise<void>;
}

export default function Settings({ isSetup, onClose, onSaved }: Props) {
  const [apiKey, setApiKey] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [origGalleryDir, setOrigGalleryDir] = useState<string | null>(null);
  const [themePref, setThemePref] = useState<ThemePreference>(() => getPreference());
  const [accentPref, setAccentPref] = useState<AccentPreference>(() => getAccentPreference());
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const closeRef = useRef<HTMLButtonElement>(null);
  const apiKeyRef = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLElement>(null);

  useEffect(() => {
    let ignore = false;
    invoke<Config>("get_config")
      .then((cfg) => {
        if (ignore) return;
        setApiKey(cfg.api_key);
        setBaseUrl(cfg.base_url);
        setModel(cfg.model);
        setGalleryDir(cfg.gallery_dir);
        setOrigGalleryDir(cfg.gallery_dir);
      })
      .catch((e) => {
        if (!ignore) setError(`读取设置失败：${String(e)}`);
      })
      .finally(() => {
        if (!ignore) setLoading(false);
      });
    return () => { ignore = true; };
  }, []);

  useEffect(() => {
    const handleDialogKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !isSetup && !saving) {
        onClose();
        return;
      }
      if (event.key !== "Tab") return;
      const focusable = dialogRef.current?.querySelectorAll<HTMLElement>(
        'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [href], [tabindex]:not([tabindex="-1"])',
      );
      if (!focusable?.length) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", handleDialogKey);
    return () => document.removeEventListener("keydown", handleDialogKey);
  }, [isSetup, onClose, saving]);

  useEffect(() => {
    if (isSetup && loading) return;
    const previousFocus = document.activeElement as HTMLElement | null;
    (isSetup ? apiKeyRef.current : closeRef.current)?.focus();
    return () => previousFocus?.focus();
  }, [isSetup, loading]);

  async function pickDir() {
    try {
      const selected = await open({ directory: true });
      if (selected) setGalleryDir(selected as string);
    } catch (e) {
      setError(`选择目录失败：${String(e)}`);
    }
  }

  async function handleSave() {
    if (!apiKey.trim()) {
      setError("API Key 不能为空");
      return;
    }
    setError("");
    setSaving(true);
    try {
      await invoke("save_config", {
        apiKey: apiKey.trim(),
        baseUrl: baseUrl.trim(),
        model: model.trim(),
      });
      if (galleryDir && galleryDir !== origGalleryDir) {
        await invoke("set_gallery_dir", { path: galleryDir });
      }
      await onSaved();
    } catch (e: any) {
      setError("保存失败: " + String(e));
    } finally {
      setSaving(false);
    }
  }

  const content = (
    <section
      ref={dialogRef}
      className={isSetup ? "settings-setup" : "settings-modal"}
      role="dialog"
      aria-modal="true"
      aria-labelledby="settings-title"
      aria-describedby={isSetup ? "settings-description" : undefined}
    >
      <header className="settings-header">
        <div>
          <h2 id="settings-title">{isSetup ? "欢迎使用 GPT Image 2" : "设置"}</h2>
          {isSetup && <p id="settings-description">连接图片服务</p>}
        </div>
        {!isSetup && (
          <button ref={closeRef} type="button" className="settings-close" onClick={onClose} aria-label="关闭设置">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12" /></svg>
          </button>
        )}
      </header>

      {loading ? (
        <div className="settings-status" role="status" aria-live="polite">
          <span className="loading-spinner loading-spinner-small" aria-hidden="true" />
          <p>正在读取设置...</p>
        </div>
      ) : (
      <form className="settings-form" onSubmit={(event) => { event.preventDefault(); void handleSave(); }}>
        <label>
          <span>API Key</span>
          <input ref={apiKeyRef} type="password" value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            autoComplete="off"
            placeholder="sk-..." />
        </label>
        <label>
          <span>Base URL</span>
          <input type="text" value={baseUrl}
            onChange={(e) => setBaseUrl(e.target.value)}
            placeholder="https://api.openai.com/v1" />
        </label>
        <label>
          <span>模型</span>
          <input type="text" value={model}
            onChange={(e) => setModel(e.target.value)}
            placeholder="gpt-image-1" />
        </label>
        <label>
          <span>图库目录</span>
          <div className="dir-picker">
            <span className="dir-path">{galleryDir || "未设置"}</span>
            <button type="button" onClick={pickDir}>选择</button>
          </div>
        </label>
        <fieldset className="theme-field">
          <legend>主题 <span>立即生效</span></legend>
          <div className="theme-options">
            <label className="theme-option">
              <input type="radio" name="theme" value="light"
                checked={themePref === "light"}
                onChange={() => {
                  setThemePref("light");
                  changePreference("light");
                }} />
              <span>浅色</span>
            </label>
            <label className="theme-option">
              <input type="radio" name="theme" value="dark"
                checked={themePref === "dark"}
                onChange={() => {
                  setThemePref("dark");
                  changePreference("dark");
                }} />
              <span>深色</span>
            </label>
            <label className="theme-option">
              <input type="radio" name="theme" value="auto"
                checked={themePref === "auto"}
                onChange={() => {
                  setThemePref("auto");
                  changePreference("auto");
                }} />
              <span>跟随系统</span>
            </label>
          </div>
        </fieldset>
        <fieldset className="accent-field">
          <legend>主色调 <span>立即生效</span></legend>
          <div className="accent-options">
            {ACCENT_OPTIONS.map((option) => (
              <label key={option.value} className="accent-option">
                <input
                  className="sr-only"
                  type="radio"
                  name="accent"
                  value={option.value}
                  checked={accentPref === option.value}
                  onChange={() => {
                    setAccentPref(option.value);
                    changeAccentPreference(option.value);
                  }}
                />
                <span className={`accent-swatch accent-swatch-${option.value}`} aria-hidden="true" />
                <span>{option.label}</span>
              </label>
            ))}
          </div>
        </fieldset>
        {error && <div className="error" role="alert">{error}</div>}
        <div className="settings-actions">
          {!isSetup && (
            <button type="button" className="settings-cancel" onClick={onClose} disabled={saving}>关闭</button>
          )}
          <button type="submit" className="primary" disabled={saving}>
            {saving ? "正在保存..." : "保存设置"}
          </button>
        </div>
      </form>
      )}
      {loading && error && <div className="error" role="alert">{error}</div>}
    </section>
  );

  if (isSetup) {
    return <div className="settings-overlay">{content}</div>;
  }
  return (
    <div className="settings-modal-backdrop" onClick={() => { if (!saving) onClose(); }}>
      <div onClick={(e) => e.stopPropagation()}>{content}</div>
    </div>
  );
}
