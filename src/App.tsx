import { useState, useCallback, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import Settings from "./Settings";
import Gallery from "./Gallery";
import GalleryFilters from "./GalleryFilters";
import type { FilterState } from "./Gallery";

type Tab = "generate" | "edit" | "gallery";
type ImageMode = "generate" | "edit";
interface ImageResult {
  base64: string;
  revised_prompt: string | null;
  gallery_warning: string | null;
}
interface LogEntry {
  time: string;
  level: "info" | "error";
  message: string;
}

function b64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const arr = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
  return arr;
}

const RATIO_LABELS = ["Auto", "1:1", "3:2", "2:3", "16:9", "9:16"];

function createEmptyEditImages(): (string | null)[] {
  return [null, null, null, null];
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result as string);
    r.onerror = reject;
    r.readAsDataURL(file);
  });
}

function nowTime() {
  return new Date().toLocaleTimeString("zh-CN", { hour12: false });
}

function shortText(text: string, max = 80) {
  const trimmed = text.replace(/\s+/g, " ").trim();
  return trimmed.length <= max ? trimmed : `${trimmed.slice(0, max)}...`;
}

export default function App() {
  const [configReady, setConfigReady] = useState<boolean | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [tab, setTab] = useState<Tab>("generate");
  const [prompt, setPrompt] = useState("");
  const [ratio, setRatio] = useState(0);
  const [quality, setQuality] = useState("auto");
  const [outputFormat, setOutputFormat] = useState("png");
  const [outputCompression, setOutputCompression] = useState(0);
  const [moderation, setModeration] = useState("auto");
  const [loading, setLoading] = useState(false);
  const [loadingMode, setLoadingMode] = useState<ImageMode | null>(null);
  const [loadingText, setLoadingText] = useState("");
  const [error, setError] = useState("");
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [logsExpanded, setLogsExpanded] = useState(false);
  const [result, setResult] = useState<ImageResult | null>(null);
  const [resultFormat, setResultFormat] = useState("png");

  const [editImages, setEditImages] = useState<(string | null)[]>(createEmptyEditImages);
  const [editPrompt, setEditPrompt] = useState("");
  const [editRatio, setEditRatio] = useState(0);
  const [editQuality, setEditQuality] = useState("auto");
  const [editOutputFormat, setEditOutputFormat] = useState("png");
  const [editOutputCompression, setEditOutputCompression] = useState(0);
  const [editModeration, setEditModeration] = useState("auto");
  const [editInputFidelity, setEditInputFidelity] = useState(false);

  const autoResize = useCallback((el: HTMLTextAreaElement | null) => {
    if (!el) return;
    el.style.height = "auto";
    const max = window.innerHeight * 0.5;
    const next = Math.min(el.scrollHeight, max);
    el.style.height = next + "px";
    el.style.overflowY = el.scrollHeight > max ? "auto" : "hidden";
  }, []);

  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [galleryKey, setGalleryKey] = useState(0);
  const [galleryFilters, setGalleryFilters] = useState<FilterState>({
    search: "", sort: "newest", mode: "all", ratio: "all", favOnly: false,
  });

  useEffect(() => {
    invoke<boolean>("has_config")
      .then(setConfigReady)
      .catch(() => setConfigReady(false));
    invoke<{ gallery_dir: string | null }>("get_config").then(cfg => {
      setGalleryDir(cfg.gallery_dir);
    }).catch(() => {});
  }, []);

  function appendLog(level: LogEntry["level"], message: string) {
    setLogs((prev) => [{ time: nowTime(), level, message }, ...prev].slice(0, 100));
  }

  function clearLogs() { setLogs([]); }

  function switchTab(nextTab: Tab) {
    if (loading) return;
    setTab(nextTab);
    setError("");
    setResult(null);
  }

  function openEditWithImage(imageBase64: string) {
    if (loading) return;
    setEditImages([imageBase64, null, null, null]);
    setError("");
    setResult(null);
    setTab("edit");
  }

  function openGenerateWithPrompt(nextPrompt: string) {
    if (loading) return;
    setPrompt(nextPrompt);
    setError("");
    setResult(null);
    setTab("generate");
  }

  async function handleGenerate() {
    if (tab !== "generate") return;
    if (!prompt.trim()) return;
    const startedAt = performance.now();
    appendLog("info", `生成 | ${shortText(prompt)} | ${RATIO_LABELS[ratio]} | ${quality}`);
    setLoading(true);
    setLoadingMode("generate");
    setResultFormat(outputFormat);
    setLoadingText("正在生成图片，通常需要几十秒...");
    setError("");
    setResult(null);
    try {
      const res = await invoke<ImageResult>("generate_image", {
        prompt, ratio, quality, outputFormat, outputCompression, moderation,
      });
      setResult(res);
      const elapsed = Math.round(performance.now() - startedAt);
      appendLog("info", `完成 | ${elapsed}ms`);
      if (res.gallery_warning) {
        appendLog("error", res.gallery_warning);
      } else {
        setGalleryKey(k => k + 1);
      }
    } catch (e: any) {
      const msg = String(e);
      setError(msg);
      appendLog("error", msg);
    } finally {
      setLoading(false);
      setLoadingMode(null);
      setLoadingText("");
    }
  }

  async function handleEdit() {
    if (tab !== "edit") return;
    const imgs = editImages.filter((x): x is string => x !== null);
    if (imgs.length === 0) { setError("请至少上传一张图片"); return; }
    if (!editPrompt.trim()) { setError("请输入编辑描述"); return; }
    const startedAt = performance.now();
    appendLog("info", `编辑 | ${imgs.length}张 | ${shortText(editPrompt)}`);
    setLoading(true);
    setLoadingMode("edit");
    setResultFormat(editOutputFormat);
    setLoadingText("正在编辑图片，请耐心等待...");
    setError("");
    setResult(null);
    try {
      const res = await invoke<ImageResult>("edit_image", {
        images: imgs, prompt: editPrompt,
        ratio: editRatio, quality: editQuality,
        outputFormat: editOutputFormat, outputCompression: editOutputCompression,
        moderation: editModeration, inputFidelity: editInputFidelity,
      });
      setResult(res);
      const elapsed = Math.round(performance.now() - startedAt);
      appendLog("info", `完成 | ${elapsed}ms`);
      if (res.gallery_warning) {
        appendLog("error", res.gallery_warning);
      } else {
        setGalleryKey(k => k + 1);
      }
    } catch (e: any) {
      const msg = String(e);
      setError(msg);
      appendLog("error", msg);
    } finally {
      setLoading(false);
      setLoadingMode(null);
      setLoadingText("");
    }
  }

  function handleImageUpload(index: number, file: File | null) {
    if (!file) return;
    fileToBase64(file).then((b64) => {
      setEditImages((prev) => { const next = [...prev]; next[index] = b64; return next; });
    });
  }

  function removeImage(index: number) {
    setEditImages((prev) => { const next = [...prev]; next[index] = null; return next; });
  }

  function makeFileName(): string {
    const text = (tab === "generate" ? prompt : editPrompt).trim();
    const slug = text.replace(/[^\w一-鿿]+/g, "_").slice(0, 30).replace(/_$/, "");
    const ts = new Date().toISOString().replace(/[-:T]/g, "").slice(0, 14);
    return `${slug}_${ts}.png`;
  }

  async function handleDownload() {
    if (!result) return;
    try {
      const path = await save({
        defaultPath: makeFileName(),
        filters: [{ name: "Image", extensions: [resultFormat === "jpeg" ? "jpg" : "png"] }],
      });
      if (path) {
        await writeFile(path, b64ToBytes(result.base64));
        appendLog("info", `已保存 → ${path}`);
      }
    } catch (e: any) {
      setError("保存失败: " + String(e));
    }
  }

  const ratioSlider = (val: number, setter: (v: number) => void) => (
    <div className="slider-row">
      <label>比例 <span className="ratio-label">{RATIO_LABELS[val]}</span></label>
      <input type="range" min={0} max={5} step={1} value={val}
        onChange={(e) => setter(Number(e.target.value))} className="ratio-slider" />
    </div>
  );

  const qualitySelect = (val: string, setter: (v: string) => void) => (
    <label>质量
      <select value={val} onChange={(e) => setter(e.target.value)}>
        <option value="auto">自动</option>
        <option value="low">低</option>
        <option value="medium">中</option>
        <option value="high">高</option>
      </select>
    </label>
  );

  const fmtOptions = (val: string, setter: (v: string) => void, comp: number, compSetter: (v: number) => void) => (
    <>
      <label>格式
        <select value={val} onChange={(e) => setter(e.target.value)}>
          <option value="png">PNG</option>
          <option value="jpeg">JPEG</option>
        </select>
      </label>
      {val === "jpeg" && (
        <div className="slider-row">
          <label>压缩 <span className="ratio-label">{comp}</span></label>
          <input type="range" min={0} max={100} step={5} value={comp}
            onChange={(e) => compSetter(Number(e.target.value))} className="ratio-slider" />
        </div>
      )}
    </>
  );

  const hasEditImage = editImages.some(Boolean);

  return (
    <>
    {configReady === null && null}
    {configReady === false && (
      <Settings isSetup={true} onClose={() => {}} onSaved={() => setConfigReady(true)} />
    )}
    {configReady && (
    <div className="workspace">
      {/* LEFT SIDEBAR */}
      <div className="sidebar">
        <div className="sidebar-header">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
            <h1>GPT Image 2</h1>
            <button className="gear-btn" onClick={() => setShowSettings(true)}>
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>
            </button>
          </div>
          <div className="tabs">
            <button className={tab === "generate" ? "active" : ""}
              disabled={loading}
              onClick={() => switchTab("generate")}>
              生成
            </button>
            <button className={tab === "edit" ? "active" : ""}
              disabled={loading}
              onClick={() => switchTab("edit")}>
              编辑
            </button>
            <button className={tab === "gallery" ? "active" : ""}
              disabled={loading}
              onClick={() => switchTab("gallery")}>
              图库
            </button>
          </div>
        </div>

        <div className="sidebar-content">
          {tab === "generate" && (
            <div className="panel">
              <textarea placeholder="描述你想要的图片..."
                value={prompt} onChange={(e) => { setPrompt(e.target.value); autoResize(e.target); }}
                ref={(el) => { if (el) autoResize(el); }} />
              <div className="options">
                {ratioSlider(ratio, setRatio)}
              </div>
              <div className="options">
                {qualitySelect(quality, setQuality)}
                {fmtOptions(outputFormat, setOutputFormat, outputCompression, setOutputCompression)}
              </div>
              <div className="options">
                <label>审核
                  <select value={moderation} onChange={(e) => setModeration(e.target.value)}>
                    <option value="auto">自动</option>
                    <option value="low">宽松</option>
                  </select>
                </label>
              </div>
              <button className="primary" onClick={handleGenerate}
                disabled={loading || !prompt.trim()}>
                {loadingMode === "generate" ? "生成中..." : "生成图片"}
              </button>
            </div>
          )}

          {tab === "edit" && (
            <div className="panel">
              <p className="hint">上传 1-4 张参考图，描述修改效果</p>
              <div className="image-grid">
                {editImages.map((img, i) => (
                  <div key={i} className="upload-slot">
                    {img ? (
                      <div className="preview-wrap">
                        <img src={img} alt={`参考图${i + 1}`} />
                        <button className="remove-btn" onClick={() => removeImage(i)}>×</button>
                      </div>
                    ) : (
                      <label className="upload-label">
                        <span>{i === 0 ? "必填" : "可选"}</span>
                        <input type="file" accept="image/*"
                          onChange={(e) => handleImageUpload(i, e.target.files?.[0] ?? null)} />
                      </label>
                    )}
                  </div>
                ))}
              </div>
              <div className="options">
                {ratioSlider(editRatio, setEditRatio)}
              </div>
              <div className="options">
                {qualitySelect(editQuality, setEditQuality)}
                {fmtOptions(editOutputFormat, setEditOutputFormat, editOutputCompression, setEditOutputCompression)}
              </div>
              <div className="options">
                <label>审核
                  <select value={editModeration} onChange={(e) => setEditModeration(e.target.value)}>
                    <option value="auto">自动</option>
                    <option value="low">宽松</option>
                  </select>
                </label>
              </div>
              <label className="checkbox-label">
                <input type="checkbox" checked={editInputFidelity}
                  onChange={(e) => setEditInputFidelity(e.target.checked)} />
                高保真模式
              </label>
              <textarea placeholder="描述你想要的修改..."
                value={editPrompt} onChange={(e) => { setEditPrompt(e.target.value); autoResize(e.target); }}
                ref={(el) => { if (el) autoResize(el); }} />
              <button className="primary" onClick={handleEdit}
                disabled={loading || !editPrompt.trim() || !hasEditImage}>
                {loadingMode === "edit" ? "编辑中..." : "编辑图片"}
              </button>
            </div>
          )}

          {tab === "gallery" && (
            <div className="panel">
              <GalleryFilters filters={galleryFilters} onChange={setGalleryFilters} />
            </div>
          )}

          {error && <div className="error">{error}</div>}
        </div>

        {/* LOG PANEL */}
        <div className="log-panel">
          <div className="log-header" onClick={() => setLogsExpanded(!logsExpanded)}>
            <h2>日志 ({logs.length})</h2>
            <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
              {logsExpanded && <button className="clear-btn" onClick={(e) => { e.stopPropagation(); clearLogs(); }}>清空</button>}
              <span className={`log-toggle ${logsExpanded ? "expanded" : ""}`}>▼</span>
            </div>
          </div>
          {logsExpanded && (
            <div className="log-list">
              {logs.length === 0 ? (
                <div className="log-empty">暂无日志</div>
              ) : (
                logs.map((log, i) => (
                  <div key={`${log.time}-${i}`} className={`log-entry ${log.level}`}>
                    <span className="log-time">[{log.time}]</span>
                    <span className="log-message">{log.message}</span>
                  </div>
                ))
              )}
            </div>
          )}
        </div>
      </div>

      {/* RIGHT PREVIEW AREA */}
      <div className="preview-area">
        {tab === "gallery" ? (
          <Gallery
            key={galleryKey}
            galleryDir={galleryDir}
            filters={galleryFilters}
            onEditWith={(imageBase64) => {
              openEditWithImage(imageBase64);
            }}
            onGenerateVariant={(p) => {
              openGenerateWithPrompt(p);
            }}
          />
        ) : (
          <>
            {loading && (
              <div className="loading-state">
                <div className="loading-spinner" />
                <p>{loadingText}</p>
              </div>
            )}

            {!loading && !result && (
              <div className="empty-state">
                <div className="empty-state-icon">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/></svg>
                </div>
                <p>输入提示词并点击生成，图片将在此处显示</p>
              </div>
            )}

            {!loading && result && (
              <div className="result">
                <img src={`data:image/${resultFormat};base64,${result.base64}`} alt="生成结果" />
                <div className="result-actions">
                  <button className="download-btn" onClick={handleDownload}>下载图片</button>
                </div>
                {result.revised_prompt && (
                  <p className="revised">优化提示词: {result.revised_prompt}</p>
                )}
              </div>
            )}
          </>
        )}
      </div>
      {showSettings && <Settings isSetup={false} onClose={() => setShowSettings(false)} onSaved={() => setShowSettings(false)} />}
    </div>
    )}
    </>
  );
}
