import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { getPreference, changePreference, type ThemePreference } from "./theme";

interface Config {
  api_key: string;
  base_url: string;
  model: string;
  gallery_dir: string | null;
}

interface Props {
  isSetup: boolean;
  onClose: () => void;
  onSaved: () => void;
}

export default function Settings({ isSetup, onClose, onSaved }: Props) {
  const [apiKey, setApiKey] = useState("");
  const [baseUrl, setBaseUrl] = useState("");
  const [model, setModel] = useState("");
  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [origGalleryDir, setOrigGalleryDir] = useState<string | null>(null);
  const [themePref, setThemePref] = useState<ThemePreference>(() => getPreference());
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    invoke<Config>("get_config")
      .then((cfg) => {
        setApiKey(cfg.api_key);
        setBaseUrl(cfg.base_url);
        setModel(cfg.model);
        setGalleryDir(cfg.gallery_dir);
        setOrigGalleryDir(cfg.gallery_dir);
      })
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  async function pickDir() {
    const selected = await open({ directory: true });
    if (selected) setGalleryDir(selected as string);
  }

  async function handleSave() {
    if (!apiKey.trim()) {
      setError("API Key 不能为空");
      return;
    }
    setError("");
    try {
      await invoke("save_config", {
        apiKey: apiKey.trim(),
        baseUrl: baseUrl.trim(),
        model: model.trim(),
      });
      if (galleryDir && galleryDir !== origGalleryDir) {
        await invoke("set_gallery_dir", { path: galleryDir });
      }
      onSaved();
    } catch (e: any) {
      setError("保存失败: " + String(e));
    }
  }

  if (loading) return null;

  const content = (
    <div className={isSetup ? "settings-setup" : "settings-modal"}>
      {isSetup && <h2>欢迎使用 GPT Image 2</h2>}
      {!isSetup && <h2>设置</h2>}
      <div className="settings-form">
        <label>
          <span>API Key</span>
          <input type="password" value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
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
        <div className="theme-field">
          <span>主题</span>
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
        </div>
        {error && <div className="error">{error}</div>}
        <div className="settings-actions">
          {!isSetup && (
            <button className="settings-cancel" onClick={onClose}>取消</button>
          )}
          <button className="primary" onClick={handleSave}>保存</button>
        </div>
      </div>
    </div>
  );

  if (isSetup) {
    return <div className="settings-overlay">{content}</div>;
  }
  return (
    <div className="settings-modal-backdrop" onClick={onClose}>
      <div onClick={(e) => e.stopPropagation()}>{content}</div>
    </div>
  );
}
