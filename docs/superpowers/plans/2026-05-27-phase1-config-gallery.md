# Phase 1: API Config + History Gallery — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add persistent API configuration (key, URL, model) with first-launch setup, and a local image gallery with auto-save and browsing.

**Architecture:** Rust backend manages all persistence (config file in AppData, gallery index in user-chosen directory). Frontend communicates exclusively via `invoke()`. New "图库" tab shows history grid in the preview area.

**Tech Stack:** Rust (serde, serde_json, tauri, dirs), React (useState/useEffect), existing Tauri FS + Dialog plugins.

---

## File Structure

### New Files
- `src-tauri/src/config.rs` — Config struct, read/write/has_config logic
- `src-tauri/src/gallery.rs` — Gallery index struct, CRUD operations, auto-save logic
- `src/Settings.tsx` — Settings modal + first-launch setup overlay
- `src/Gallery.tsx` — Gallery tab content (grid view + detail view)

### Modified Files
- `src-tauri/src/lib.rs` — Register new commands, refactor generate/edit to use config
- `src-tauri/Cargo.toml` — Add `dirs` crate dependency
- `src-tauri/capabilities/default.json` — Add read permissions
- `src/App.tsx` — Add gallery tab, settings gear, first-launch gate
- `src/style.css` — Styles for settings, gallery grid, detail view

---

## Task 1: Config Module (Rust)

**Files:**
- Create: `src-tauri/src/config.rs`
- Modify: `src-tauri/Cargo.toml`

- [ ] **Step 1: Add `dirs` dependency**

In `src-tauri/Cargo.toml`, add to `[dependencies]`:
```toml
dirs = "6"
```

- [ ] **Step 2: Create config module**

Create `src-tauri/src/config.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default = "default_model")]
    pub model: String,
    #[serde(default)]
    pub gallery_dir: Option<String>,
}

fn default_base_url() -> String { "https://api.openai.com/v1".into() }
fn default_model() -> String { "gpt-image-2".into() }

fn config_path() -> Result<PathBuf, String> {
    let dir = dirs::config_dir()
        .ok_or("无法获取配置目录")?
        .join("com.gptimage2.app");
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
    Ok(dir.join("config.json"))
}

pub fn read_config() -> Result<AppConfig, String> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let data = fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {e}"))?;
    serde_json::from_str(&data).map_err(|e| format!("解析配置失败: {e}"))
}

pub fn write_config(config: &AppConfig) -> Result<(), String> {
    let path = config_path()?;
    let data = serde_json::to_string_pretty(config).map_err(|e| format!("序列化失败: {e}"))?;
    fs::write(&path, data).map_err(|e| format!("写入配置失败: {e}"))
}

pub fn has_api_key() -> Result<bool, String> {
    let config = read_config()?;
    Ok(!config.api_key.is_empty())
}
```

- [ ] **Step 3: Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/config.rs
git commit -m "feat: add config module with read/write/has_api_key"
```

---

## Task 2: Gallery Module (Rust)

**Files:**
- Create: `src-tauri/src/gallery.rs`

- [ ] **Step 1: Create gallery module**

Create `src-tauri/src/gallery.rs`:

```rust
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryParams {
    pub ratio: i32,
    pub quality: String,
    pub format: String,
    pub moderation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: String,
    pub filename: String,
    pub prompt: String,
    pub revised_prompt: Option<String>,
    pub mode: String,
    pub params: GalleryParams,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GalleryIndex {
    pub items: Vec<HistoryItem>,
}

fn index_path(gallery_dir: &str) -> PathBuf {
    Path::new(gallery_dir).join(".gpt-image-index.json")
}

pub fn read_index(gallery_dir: &str) -> Result<GalleryIndex, String> {
    let path = index_path(gallery_dir);
    if !path.exists() {
        return Ok(GalleryIndex::default());
    }
    let data = fs::read_to_string(&path).map_err(|e| format!("读取索引失败: {e}"))?;
    serde_json::from_str(&data).map_err(|_| {
        // Corrupt index — return empty, will be rebuilt
        GalleryIndex::default()
    }.to_string()).or_else(|_| Ok(GalleryIndex::default()))
}

pub fn write_index(gallery_dir: &str, index: &GalleryIndex) -> Result<(), String> {
    let path = index_path(gallery_dir);
    let data = serde_json::to_string_pretty(index).map_err(|e| format!("序列化索引失败: {e}"))?;
    fs::write(&path, data).map_err(|e| format!("写入索引失败: {e}"))
}

pub fn generate_id() -> String {
    let now = chrono::Local::now();
    let hex: u16 = rand::random();
    format!("{}_{:04x}", now.format("%Y%m%d_%H%M%S"), hex)
}

pub fn save_image(
    gallery_dir: &str,
    image_bytes: &[u8],
    id: &str,
    format: &str,
) -> Result<String, String> {
    fs::create_dir_all(gallery_dir).map_err(|e| format!("创建图库目录失败: {e}"))?;
    let filename = format!("{id}.{format}");
    let path = Path::new(gallery_dir).join(&filename);
    fs::write(&path, image_bytes).map_err(|e| format!("保存图片失败: {e}"))?;
    Ok(filename)
}

pub fn delete_item(gallery_dir: &str, id: &str) -> Result<(), String> {
    let mut index = read_index(gallery_dir)?;
    let item = index.items.iter().find(|i| i.id == id).cloned();
    index.items.retain(|i| i.id != id);
    write_index(gallery_dir, &index)?;
    if let Some(item) = item {
        let path = Path::new(gallery_dir).join(&item.filename);
        let _ = fs::remove_file(path); // best-effort delete
    }
    Ok(())
}
```

- [ ] **Step 2: Add chrono and rand dependencies**

In `src-tauri/Cargo.toml`, add:
```toml
chrono = "0.4"
rand = "0.8"
```

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/gallery.rs src-tauri/Cargo.toml
git commit -m "feat: add gallery module with index CRUD and image save"
```

---

## Task 3: Register Tauri Commands (Rust)

**Files:**
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Add module declarations and refactor lib.rs**

At the top of `src-tauri/src/lib.rs`, add:
```rust
mod config;
mod gallery;
```

Remove the hardcoded constants:
```rust
// DELETE these lines:
// const API_KEY: &str = "sk-...";
// const BASE_URL: &str = "https://www.packyapi.com/v1";
```

- [ ] **Step 2: Add new Tauri commands**

Add these commands to `src-tauri/src/lib.rs`:

```rust
#[tauri::command]
async fn get_config() -> Result<config::AppConfig, String> {
    config::read_config()
}

#[tauri::command]
async fn save_config(api_key: String, base_url: String, model: String) -> Result<(), String> {
    let mut cfg = config::read_config()?;
    cfg.api_key = api_key;
    cfg.base_url = base_url;
    cfg.model = model;
    config::write_config(&cfg)
}

#[tauri::command]
async fn has_config() -> Result<bool, String> {
    config::has_api_key()
}

#[tauri::command]
async fn get_history() -> Result<Vec<gallery::HistoryItem>, String> {
    let cfg = config::read_config()?;
    match cfg.gallery_dir {
        Some(dir) => gallery::read_index(&dir).map(|idx| idx.items),
        None => Ok(vec![]),
    }
}

#[tauri::command]
async fn delete_history_item(id: String) -> Result<(), String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    gallery::delete_item(&dir, &id)
}

#[tauri::command]
async fn set_gallery_dir(path: String) -> Result<(), String> {
    let mut cfg = config::read_config()?;
    cfg.gallery_dir = Some(path);
    config::write_config(&cfg)
}
```

- [ ] **Step 3: Refactor generate_image to use config**

Replace the hardcoded key/url in `generate_image`:

```rust
#[tauri::command]
async fn generate_image(
    prompt: String,
    ratio: i32,
    quality: String,
    output_format: String,
    output_compression: i32,
    moderation: String,
) -> Result<ImageResult, String> {
    let cfg = config::read_config()?;
    if cfg.api_key.is_empty() {
        return Err("请先配置 API Key".into());
    }
    let client = http_client()?;
    let mut body = serde_json::json!({
        "model": cfg.model,
        "prompt": prompt,
        "response_format": "b64_json",
        "output_format": output_format
    });
    // ... rest stays the same but use cfg.base_url and cfg.api_key:
    let resp = client
        .post(format!("{}/images/generations", cfg.base_url))
        .header("Authorization", format!("Bearer {}", cfg.api_key))
        .json(&body)
        .send()
        .await
        .map_err(|e| classify_error(None, &e.to_string()))?;

    // ... parse response same as before ...
    let result = parse_image_response(&text)?;

    // Auto-save to gallery
    if let Some(ref dir) = cfg.gallery_dir {
        let _ = auto_save_to_gallery(dir, &result, &prompt, "generate", &gallery::GalleryParams {
            ratio, quality: quality.clone(), format: output_format.clone(), moderation: moderation.clone(),
        });
    }

    Ok(result)
}
```

- [ ] **Step 4: Refactor edit_image similarly**

Same pattern: read config, use `cfg.api_key`, `cfg.base_url`, `cfg.model`, auto-save on success.

- [ ] **Step 5: Add auto_save_to_gallery helper**

```rust
fn auto_save_to_gallery(
    dir: &str,
    result: &ImageResult,
    prompt: &str,
    mode: &str,
    params: &gallery::GalleryParams,
) -> Result<(), String> {
    let id = gallery::generate_id();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&result.base64)
        .map_err(|e| format!("base64解码失败: {e}"))?;
    let filename = gallery::save_image(dir, &bytes, &id, &params.format)?;
    let mut index = gallery::read_index(dir)?;
    index.items.insert(0, gallery::HistoryItem {
        id,
        filename,
        prompt: prompt.to_string(),
        revised_prompt: result.revised_prompt.clone(),
        mode: mode.to_string(),
        params: params.clone(),
        created_at: chrono::Utc::now().to_rfc3339(),
    });
    gallery::write_index(dir, &index)
}
```

- [ ] **Step 6: Register all commands in the handler**

Update the `invoke_handler` in `run()`:
```rust
.invoke_handler(tauri::generate_handler![
    generate_image, edit_image,
    get_config, save_config, has_config,
    get_history, delete_history_item, set_gallery_dir
])
```

- [ ] **Step 7: Update capabilities**

In `src-tauri/capabilities/default.json`, add to permissions array:
```json
{
  "identifier": "fs:allow-read-file",
  "allow": [{ "path": "**" }]
},
{
  "identifier": "fs:allow-read-dir",
  "allow": [{ "path": "**" }]
}
```

- [ ] **Step 8: Verify compilation**

```bash
cd src-tauri && cargo check
```
Expected: compiles with no errors.

- [ ] **Step 9: Commit**

```bash
git add src-tauri/
git commit -m "feat: register config/gallery commands, refactor to use config"
```

---

## Task 4: Settings UI (Frontend)

**Files:**
- Create: `src/Settings.tsx`
- Modify: `src/App.tsx`
- Modify: `src/style.css`

- [ ] **Step 1: Create Settings component**

Create `src/Settings.tsx`:

```tsx
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

interface Config {
  api_key: string;
  base_url: string;
  model: string;
  gallery_dir: string | null;
}

interface Props {
  isSetup: boolean; // true = first-launch full-screen, false = modal
  onClose: () => void;
  onSaved: () => void;
}

export default function Settings({ isSetup, onClose, onSaved }: Props) {
  const [apiKey, setApiKey] = useState("");
  const [baseUrl, setBaseUrl] = useState("https://api.openai.com/v1");
  const [model, setModel] = useState("gpt-image-2");
  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<Config>("get_config").then((cfg) => {
      if (cfg.api_key) setApiKey(cfg.api_key);
      if (cfg.base_url) setBaseUrl(cfg.base_url);
      if (cfg.model) setModel(cfg.model);
      if (cfg.gallery_dir) setGalleryDir(cfg.gallery_dir);
    });
  }, []);

  async function handleSave() {
    if (!apiKey.trim()) { setError("API Key 不能为空"); return; }
    setSaving(true);
    setError("");
    try {
      await invoke("save_config", { apiKey: apiKey.trim(), baseUrl: baseUrl.trim(), model: model.trim() });
      if (galleryDir) await invoke("set_gallery_dir", { path: galleryDir });
      onSaved();
    } catch (e: any) {
      setError(String(e));
    } finally {
      setSaving(false);
    }
  }

  async function handlePickDir() {
    const dir = await open({ directory: true, title: "选择图库保存目录" });
    if (dir) {
      setGalleryDir(dir as string);
    }
  }

  return (
    <div className={isSetup ? "settings-overlay" : "settings-modal-backdrop"}>
      <div className={isSetup ? "settings-setup" : "settings-modal"}>
        <h2>{isSetup ? "欢迎使用 GPT Image 2" : "设置"}</h2>
        {isSetup && <p className="settings-hint">请先配置 API 信息</p>}
        <div className="settings-form">
          <label>API Key<input type="password" value={apiKey} onChange={(e) => setApiKey(e.target.value)} placeholder="sk-..." /></label>
          <label>Base URL<input value={baseUrl} onChange={(e) => setBaseUrl(e.target.value)} /></label>
          <label>Model<input value={model} onChange={(e) => setModel(e.target.value)} /></label>
          <label>图库目录
            <div className="dir-picker">
              <span className="dir-path">{galleryDir || "未设置"}</span>
              <button onClick={handlePickDir}>选择目录</button>
            </div>
          </label>
        </div>
        {error && <div className="error">{error}</div>}
        <div className="settings-actions">
          <button className="primary" onClick={handleSave} disabled={saving}>
            {isSetup ? "开始使用" : "保存"}
          </button>
          {!isSetup && <button className="settings-cancel" onClick={onClose}>取消</button>}
        </div>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Add settings styles to style.css**

Append to `src/style.css`:

```css
/* ===== SETTINGS ===== */
.settings-overlay, .settings-modal-backdrop {
  position: fixed;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 200;
  background: rgba(0, 0, 0, 0.8);
}

.settings-setup, .settings-modal {
  background: var(--bg-subtle);
  border: 1px solid var(--border);
  border-radius: var(--radius-lg);
  padding: 32px;
  width: 400px;
  max-width: 90vw;
  display: flex;
  flex-direction: column;
  gap: 20px;
}

.settings-setup h2, .settings-modal h2 {
  font-family: 'Maple Mono', monospace;
  font-size: 18px;
  font-weight: 600;
}

.settings-hint {
  color: var(--text-dim);
  font-size: 13px;
}

.settings-form {
  display: flex;
  flex-direction: column;
  gap: 14px;
}

.settings-form label {
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
  font-weight: 500;
  color: var(--text-secondary);
  text-transform: uppercase;
  letter-spacing: 0.04em;
}

.settings-form input {
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  font: inherit;
  font-size: 13px;
  text-transform: none;
  letter-spacing: 0;
}

.settings-form input:focus {
  outline: none;
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--accent-glow);
}

.dir-picker {
  display: flex;
  gap: 8px;
  align-items: center;
}

.dir-path {
  flex: 1;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text-dim);
  font-size: 12px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  text-transform: none;
  letter-spacing: 0;
}

.dir-picker button {
  padding: 8px 12px;
  border: 1px solid var(--accent);
  border-radius: var(--radius);
  background: transparent;
  color: var(--accent);
  font-size: 12px;
  cursor: pointer;
  white-space: nowrap;
  transition: all var(--transition);
}

.dir-picker button:hover {
  background: var(--accent);
  color: #0f0f14;
}

.settings-actions {
  display: flex;
  gap: 10px;
}

.settings-cancel {
  padding: 10px 20px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-secondary);
  font-size: 13px;
  cursor: pointer;
}

.gear-btn {
  background: none;
  border: none;
  color: var(--text-dim);
  cursor: pointer;
  font-size: 16px;
  padding: 4px;
  transition: color var(--transition);
}

.gear-btn:hover {
  color: var(--accent);
}
```

- [ ] **Step 3: Integrate into App.tsx**

Add to imports in `src/App.tsx`:
```tsx
import Settings from "./Settings";
```

Add state:
```tsx
const [configReady, setConfigReady] = useState<boolean | null>(null); // null = loading
const [showSettings, setShowSettings] = useState(false);
```

Add useEffect to check config on mount:
```tsx
useEffect(() => {
  invoke<boolean>("has_config").then(setConfigReady);
}, []);
```

Add to `useEffect` import:
```tsx
import { useState, useCallback, useEffect } from "react";
```

In the render, before the workspace div:
```tsx
if (configReady === null) return null; // loading
if (configReady === false) {
  return <Settings isSetup={true} onClose={() => {}} onSaved={() => setConfigReady(true)} />;
}
```

Add gear button in sidebar-header, next to h1:
```tsx
<div className="sidebar-header">
  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
    <h1>GPT Image 2</h1>
    <button className="gear-btn" onClick={() => setShowSettings(true)}>⚙</button>
  </div>
  ...
</div>
```

Add modal at end of workspace div:
```tsx
{showSettings && <Settings isSetup={false} onClose={() => setShowSettings(false)} onSaved={() => setShowSettings(false)} />}
```

- [ ] **Step 4: Verify TypeScript compiles**

```bash
npx tsc --noEmit
```

- [ ] **Step 5: Commit**

```bash
git add src/Settings.tsx src/App.tsx src/style.css
git commit -m "feat: add settings UI with first-launch setup and gear icon"
```

---

## Task 5: Gallery UI (Frontend)

**Files:**
- Create: `src/Gallery.tsx`
- Modify: `src/App.tsx`
- Modify: `src/style.css`

- [ ] **Step 1: Create Gallery component**

Create `src/Gallery.tsx`:

```tsx
import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { readFile } from "@tauri-apps/plugin-fs";

interface GalleryParams {
  ratio: number;
  quality: string;
  format: string;
  moderation: string;
}

interface HistoryItem {
  id: string;
  filename: string;
  prompt: string;
  revised_prompt: string | null;
  mode: string;
  params: GalleryParams;
  created_at: string;
}

interface Props {
  onReuse: (mode: "generate" | "edit", prompt: string, params: GalleryParams) => void;
}

const RATIO_LABELS = ["Auto", "1:1", "3:2", "2:3", "16:9", "9:16"];

export default function Gallery({ onReuse }: Props) {
  const [items, setItems] = useState<HistoryItem[]>([]);
  const [selected, setSelected] = useState<HistoryItem | null>(null);
  const [search, setSearch] = useState("");
  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [imageData, setImageData] = useState<string | null>(null);

  useEffect(() => {
    invoke<{ gallery_dir: string | null }>("get_config").then((cfg) => {
      setGalleryDir(cfg.gallery_dir);
    });
    loadHistory();
  }, []);

  async function loadHistory() {
    const history = await invoke<HistoryItem[]>("get_history");
    setItems(history);
  }

  async function handleSetDir() {
    const dir = await open({ directory: true, title: "选择图库目录" });
    if (dir) {
      await invoke("set_gallery_dir", { path: dir as string });
      setGalleryDir(dir as string);
      loadHistory();
    }
  }

  async function handleSelect(item: HistoryItem) {
    setSelected(item);
    if (galleryDir) {
      try {
        const bytes = await readFile(`${galleryDir}/${item.filename}`);
        const b64 = btoa(String.fromCharCode(...bytes));
        setImageData(`data:image/${item.params.format};base64,${b64}`);
      } catch {
        setImageData(null);
      }
    }
  }

  async function handleDelete(id: string) {
    await invoke("delete_history_item", { id });
    setSelected(null);
    setImageData(null);
    loadHistory();
  }

  function handleReuse(item: HistoryItem) {
    onReuse(item.mode as "generate" | "edit", item.prompt, item.params);
  }

  const filtered = items.filter((i) =>
    i.prompt.toLowerCase().includes(search.toLowerCase())
  );

  if (!galleryDir) {
    return { sidebar: null, preview: (
      <div className="empty-state">
        <div className="empty-state-icon">📁</div>
        <p>选择一个目录来保存和浏览你的创作</p>
        <button className="primary" onClick={handleSetDir}>选择目录</button>
      </div>
    )};
  }

  const sidebar = (
    <div className="gallery-sidebar">
      <input className="gallery-search" placeholder="搜索 prompt..."
        value={search} onChange={(e) => setSearch(e.target.value)} />
      <div className="gallery-count">{filtered.length} 张图片</div>
    </div>
  );

  const preview = selected ? (
    <div className="gallery-detail">
      {imageData && <img src={imageData} alt={selected.prompt} />}
      <div className="gallery-meta">
        <p className="gallery-prompt">{selected.prompt}</p>
        {selected.revised_prompt && <p className="gallery-revised">优化: {selected.revised_prompt}</p>}
        <div className="gallery-params">
          <span>比例: {RATIO_LABELS[selected.params.ratio]}</span>
          <span>质量: {selected.params.quality}</span>
          <span>格式: {selected.params.format}</span>
          <span>{new Date(selected.created_at).toLocaleString("zh-CN")}</span>
        </div>
        <div className="gallery-actions">
          <button className="primary" onClick={() => handleReuse(selected)}>重新使用参数</button>
          <button className="download-btn" onClick={() => handleDelete(selected.id)}>删除</button>
        </div>
      </div>
      <button className="settings-cancel" onClick={() => { setSelected(null); setImageData(null); }}>返回图库</button>
    </div>
  ) : (
    <div className="gallery-grid">
      {filtered.map((item) => (
        <div key={item.id} className="gallery-thumb" onClick={() => handleSelect(item)}>
          <div className="gallery-thumb-label">{item.prompt.slice(0, 20)}</div>
        </div>
      ))}
      {filtered.length === 0 && <div className="empty-state"><p>暂无图片</p></div>}
    </div>
  );

  return { sidebar, preview };
}
```

Note: This component returns `{ sidebar, preview }` — the parent App.tsx will place them in the correct layout positions.

- [ ] **Step 2: Add gallery styles to style.css**

Append to `src/style.css`:

```css
/* ===== GALLERY ===== */
.gallery-sidebar {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.gallery-search {
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--surface);
  color: var(--text);
  font: inherit;
  font-size: 13px;
}

.gallery-search:focus {
  outline: none;
  border-color: var(--accent);
}

.gallery-count {
  font-size: 11px;
  color: var(--text-dim);
}

.gallery-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
  gap: 12px;
  padding: 8px;
  overflow-y: auto;
  max-height: 100%;
}

.gallery-thumb {
  aspect-ratio: 1;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  cursor: pointer;
  display: flex;
  align-items: flex-end;
  padding: 8px;
  transition: border-color var(--transition);
  overflow: hidden;
}

.gallery-thumb:hover {
  border-color: var(--accent);
}

.gallery-thumb-label {
  font-size: 10px;
  color: var(--text-dim);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  width: 100%;
}

.gallery-detail {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  max-height: 100%;
  overflow-y: auto;
  width: 100%;
}

.gallery-detail img {
  max-width: 100%;
  max-height: calc(100vh - 280px);
  object-fit: contain;
  border-radius: var(--radius-lg);
  box-shadow: 0 8px 40px rgba(0, 0, 0, 0.5);
}

.gallery-meta {
  display: flex;
  flex-direction: column;
  gap: 8px;
  text-align: center;
  max-width: 500px;
}

.gallery-prompt {
  font-size: 13px;
  color: var(--text);
}

.gallery-revised {
  font-size: 11px;
  color: var(--text-dim);
}

.gallery-params {
  display: flex;
  gap: 12px;
  justify-content: center;
  flex-wrap: wrap;
  font-size: 11px;
  color: var(--text-secondary);
}

.gallery-actions {
  display: flex;
  gap: 10px;
  justify-content: center;
}
```

- [ ] **Step 3: Integrate Gallery into App.tsx**

Update Tab type:
```tsx
type Tab = "generate" | "edit" | "gallery";
```

Add import:
```tsx
import Gallery from "./Gallery";
```

Add gallery reuse handler:
```tsx
function handleGalleryReuse(mode: "generate" | "edit", prompt: string, params: any) {
  if (mode === "generate") {
    setPrompt(prompt);
    setRatio(params.ratio);
    setQuality(params.quality);
    setOutputFormat(params.format);
    setModeration(params.moderation);
    setTab("generate");
  } else {
    setEditPrompt(prompt);
    setEditRatio(params.ratio);
    setEditQuality(params.quality);
    setEditOutputFormat(params.format);
    setEditModeration(params.moderation);
    setTab("edit");
  }
}
```

Add "图库" tab button:
```tsx
<button className={tab === "gallery" ? "active" : ""}
  onClick={() => { setTab("gallery"); setError(""); }}>
  图库
</button>
```

In sidebar-content, add gallery sidebar when tab is "gallery":
```tsx
{tab === "gallery" && galleryResult?.sidebar}
```

In preview-area, when tab is "gallery" show gallery preview instead of normal result:
```tsx
{tab === "gallery" ? (
  galleryResult?.preview
) : (
  // existing loading/empty/result logic
)}
```

Use Gallery component with a variable:
```tsx
const galleryResult = tab === "gallery" ? Gallery({ onReuse: handleGalleryReuse }) : null;
```

Note: Since Gallery returns `{ sidebar, preview }`, call it as a function (or refactor to use render props). The simplest approach is to make it a hook-like pattern or split into two components. For simplicity, use it as a function component that returns the two pieces.

- [ ] **Step 4: Verify TypeScript compiles**

```bash
npx tsc --noEmit
```

- [ ] **Step 5: Commit**

```bash
git add src/Gallery.tsx src/App.tsx src/style.css
git commit -m "feat: add gallery tab with grid view, detail view, and reuse"
```

---

## Task 6: Final Integration & Build

**Files:**
- All modified files

- [ ] **Step 1: Full TypeScript check**

```bash
npx tsc --noEmit
```

- [ ] **Step 2: Cargo check**

```bash
cd src-tauri && cargo check
```

- [ ] **Step 3: Build production binary**

```bash
pnpm tauri build
```

- [ ] **Step 4: Manual verification**

1. Launch exe → setup screen appears (no prior config)
2. Enter API key, base URL, model → click "开始使用"
3. Click gear icon → modal shows saved values
4. Set gallery directory via settings
5. Generate an image → check it auto-saves to gallery dir
6. Switch to 图库 tab → see the image in grid
7. Click image → detail view with params
8. Click "重新使用参数" → switches to generate tab with params filled
9. Click "删除" on a gallery item → removed from grid and filesystem

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat: Phase 1 complete — API config + history gallery"
```
