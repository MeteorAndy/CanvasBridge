import { useState, useCallback, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";
import Settings from "./Settings";
import Gallery from "./Gallery";
import GalleryFilters from "./GalleryFilters";
import { RATIO_LABELS } from "./Gallery";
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
  const [outputCompression, setOutputCompression] = useState(80);
  const [moderation, setModeration] = useState("auto");
  const [loading, setLoading] = useState(false);
  const [loadingMode, setLoadingMode] = useState<ImageMode | null>(null);
  const [loadingText, setLoadingText] = useState("");
  const [error, setError] = useState("");
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [result, setResult] = useState<ImageResult | null>(null);
  const [resultFormat, setResultFormat] = useState("png");
  const [resultPrompt, setResultPrompt] = useState("");

  const [editImages, setEditImages] = useState<(string | null)[]>([null, null, null, null]);
  const [editPrompt, setEditPrompt] = useState("");
  const [editRatio, setEditRatio] = useState(0);
  const [editQuality, setEditQuality] = useState("auto");
  const [editOutputFormat, setEditOutputFormat] = useState("png");
  const [editOutputCompression, setEditOutputCompression] = useState(80);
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
    let ignore = false;
    invoke<boolean>("has_config")
      .then(ready => { if (!ignore) setConfigReady(ready); })
      .catch(() => { if (!ignore) setConfigReady(false); });
    invoke<{ gallery_dir: string | null }>("get_config").then(cfg => {
      if (!ignore) setGalleryDir(cfg.gallery_dir);
    }).catch(() => {});
    return () => { ignore = true; };
  }, []);

  function appendLog(level: LogEntry["level"], message: string) {
    setLogs((prev) => [{ time: nowTime(), level, message }, ...prev].slice(0, 100));
  }

  function clearLogs() { setLogs([]); }

  function switchTab(nextTab: Tab) {
    setTab(nextTab);
    setError("");
  }

  function openEditWithImage(imageBase64: string) {
    setEditImages([imageBase64, null, null, null]);
    setError("");
    setTab("edit");
  }

  function openGenerateWithPrompt(nextPrompt: string) {
    setPrompt(nextPrompt);
    setError("");
    setTab("generate");
  }

  async function handleSettingsSaved() {
    try {
      const cfg = await invoke<{ gallery_dir: string | null }>("get_config");
      setGalleryDir(cfg.gallery_dir);
    } catch (e) {
      appendLog("error", `刷新图库设置失败：${String(e)}`);
    }
    setConfigReady(true);
    setShowSettings(false);
  }

  // 共享的图片生成/编辑执行器：负责加载状态、调用后端、记录日志、刷新图库
  async function runImage(
    mode: ImageMode,
    loadingText: string,
    logStart: string,
    invokeArgs: { command: "generate_image" | "edit_image"; args: Record<string, unknown> },
    resultFormat: string,
    resultPrompt: string,
  ) {
    const startedAt = performance.now();
    appendLog("info", logStart);
    setLoading(true);
    setLoadingMode(mode);
    setLoadingText(loadingText);
    setError("");
    try {
      const res = await invoke<ImageResult>(invokeArgs.command, invokeArgs.args);
      setResult(res);
      setResultFormat(resultFormat);
      setResultPrompt(resultPrompt);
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

  async function handleGenerate() {
    if (tab !== "generate") return;
    if (loading) return;
    if (!prompt.trim()) return;
    await runImage(
      "generate",
      "正在生成图片，通常需要几十秒...",
      `生成 | ${shortText(prompt)} | ${RATIO_LABELS[ratio]} | ${quality}`,
      {
        command: "generate_image",
        args: { prompt, ratio, quality, outputFormat, outputCompression, moderation },
      },
      outputFormat,
      prompt,
    );
  }

  async function handleEdit() {
    if (tab !== "edit") return;
    if (loading) return;
    const imgs = editImages.filter((x): x is string => x !== null);
    if (imgs.length === 0) { setError("请至少上传一张图片"); return; }
    if (!editPrompt.trim()) { setError("请输入编辑描述"); return; }
    await runImage(
      "edit",
      "正在编辑图片，请耐心等待...",
      `编辑 | ${imgs.length}张 | ${shortText(editPrompt)}`,
      {
        command: "edit_image",
        args: {
          images: imgs, prompt: editPrompt,
          ratio: editRatio, quality: editQuality,
          outputFormat: editOutputFormat, outputCompression: editOutputCompression,
          moderation: editModeration, inputFidelity: editInputFidelity,
        },
      },
      editOutputFormat,
      editPrompt,
    );
  }

  function handleImageUpload(index: number, file: File | null) {
    if (!file) return;
    if (file.type !== "image/png") {
      setError("参考图片仅支持 PNG 格式");
      return;
    }
    setError("");
    fileToBase64(file).then((b64) => {
      setEditImages((prev) => { const next = [...prev]; next[index] = b64; return next; });
    }).catch((e) => setError(`读取图片失败：${String(e)}`));
  }

  function removeImage(index: number) {
    setEditImages((prev) => { const next = [...prev]; next[index] = null; return next; });
  }

  function makeFileName(): string {
    const text = resultPrompt.trim();
    const slug = text.replace(/[^\w一-鿿]+/g, "_").slice(0, 30).replace(/_$/, "");
    const ts = new Date().toISOString().replace(/[-:T]/g, "").slice(0, 14);
    const ext = resultFormat === "jpeg" ? "jpg" : "png";
    return `${slug || "image"}_${ts}.${ext}`;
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

  const ratioSlider = (val: number, setter: (v: number) => void, id: string) => (
    <div className="slider-row">
      <label htmlFor={id}>比例 <span className="ratio-label">{RATIO_LABELS[val]}</span></label>
      <input id={id} type="range" min={0} max={5} step={1} value={val}
        aria-valuetext={RATIO_LABELS[val]}
        onChange={(e) => setter(Number(e.target.value))} className="ratio-slider" />
    </div>
  );

  const qualitySelect = (val: string, setter: (v: string) => void, id: string) => (
    <label htmlFor={id}>质量
      <select id={id} value={val} onChange={(e) => setter(e.target.value)}>
        <option value="auto">自动</option>
        <option value="low">低</option>
        <option value="medium">中</option>
        <option value="high">高</option>
      </select>
    </label>
  );

  const fmtOptions = (
    val: string,
    setter: (v: string) => void,
    comp: number,
    compSetter: (v: number) => void,
    idPrefix: string,
  ) => (
    <>
      <label htmlFor={`${idPrefix}-format`}>格式
        <select id={`${idPrefix}-format`} value={val} onChange={(e) => setter(e.target.value)}>
          <option value="png">PNG</option>
          <option value="jpeg">JPEG</option>
        </select>
      </label>
      {val === "jpeg" && (
        <div className="slider-row">
          <label htmlFor={`${idPrefix}-compression`}>压缩 <span className="ratio-label">{comp}</span></label>
          <input id={`${idPrefix}-compression`} type="range" min={10} max={100} step={5} value={comp}
            aria-valuetext={`${comp}%`}
            onChange={(e) => compSetter(Number(e.target.value))} className="ratio-slider" />
        </div>
      )}
    </>
  );

  const hasEditImage = editImages.some(Boolean);

  if (configReady === null) {
    return (
      <main className="startup-state" role="status" aria-live="polite">
        <span className="loading-spinner" aria-hidden="true" />
        <p>正在准备工作台...</p>
      </main>
    );
  }

  if (!configReady) {
    return <Settings isSetup={true} onClose={() => {}} onSaved={handleSettingsSaved} />;
  }

  return (
    <main className="workspace">
      <aside className="sidebar" aria-label="创作控制台">
        <header className="sidebar-header">
          <div className="brand-row">
            <div className="brand">
              <h1>GPT Image 2</h1>
              <p>图像工作台</p>
            </div>
            <div className="header-actions">
              {loading && <span className="task-status" role="status">任务进行中</span>}
              <button type="button" className="gear-btn" onClick={() => setShowSettings(true)} aria-label="设置" title="设置">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/></svg>
                <span>设置</span>
              </button>
            </div>
          </div>
          <div className="tabs" role="tablist" aria-label="工作区">
            {(["generate", "edit", "gallery"] as const).map(nextTab => (
              <button
                key={nextTab}
                type="button"
                id={`${nextTab}-tab`}
                role="tab"
                aria-selected={tab === nextTab}
                aria-controls={`${nextTab}-panel`}
                tabIndex={tab === nextTab ? 0 : -1}
                className={tab === nextTab ? "active" : ""}
                onClick={() => switchTab(nextTab)}
                onKeyDown={(event) => {
                  if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
                  event.preventDefault();
                  const tabs: Tab[] = ["generate", "edit", "gallery"];
                  const offset = event.key === "ArrowRight" ? 1 : -1;
                  const index = (tabs.indexOf(nextTab) + offset + tabs.length) % tabs.length;
                  const next = tabs[index];
                  switchTab(next);
                  document.getElementById(`${next}-tab`)?.focus();
                }}
              >
                {nextTab === "generate" ? "生成" : nextTab === "edit" ? "编辑" : "图库"}
              </button>
            ))}
          </div>
        </header>

        <div className="sidebar-content">
          <section
            className="panel"
            id={`${tab}-panel`}
            role="tabpanel"
            aria-labelledby={`${tab}-tab`}
          >
            {tab === "generate" && (
              <>
                <div className="field-group">
                  <label className="field-label" htmlFor="generate-prompt">画面描述</label>
                  <textarea
                    id="generate-prompt"
                    placeholder="例如：清晨薄雾中的现代玻璃温室，纪实摄影"
                    value={prompt}
                    onChange={(e) => { setPrompt(e.target.value); autoResize(e.target); }}
                    ref={(el) => { if (el) autoResize(el); }}
                  />
                </div>
                <button type="button" className="primary" onClick={handleGenerate} disabled={loading || !prompt.trim()}>
                  {loadingMode === "generate" ? "正在生成..." : "生成图片"}
                </button>
                <details className="advanced-options">
                  <summary>输出设置 <span>{RATIO_LABELS[ratio]} · {quality} · {outputFormat.toUpperCase()}</span></summary>
                  <div className="advanced-options-body">
                    <div className="options">{ratioSlider(ratio, setRatio, "generate-ratio")}</div>
                    <div className="options">
                      {qualitySelect(quality, setQuality, "generate-quality")}
                      {fmtOptions(outputFormat, setOutputFormat, outputCompression, setOutputCompression, "generate")}
                    </div>
                    <div className="options">
                      <label htmlFor="generate-moderation">内容审核
                        <select id="generate-moderation" value={moderation} onChange={(e) => setModeration(e.target.value)}>
                          <option value="auto">自动</option>
                          <option value="low">宽松</option>
                        </select>
                      </label>
                    </div>
                  </div>
                </details>
              </>
            )}

            {tab === "edit" && (
              <>
                <fieldset className="image-fieldset">
                  <legend>参考图片 <span>1-4 张</span></legend>
                  <div className="image-grid">
                    {editImages.map((img, i) => (
                      <div key={i} className="upload-slot">
                        {img ? (
                          <div className="preview-wrap">
                            <img src={img} alt={`参考图片 ${i + 1}`} />
                            <button type="button" className="remove-btn" onClick={() => removeImage(i)} aria-label={`移除参考图片 ${i + 1}`}>×</button>
                          </div>
                        ) : (
                          <label className="upload-label">
                            <span className="upload-plus" aria-hidden="true">+</span>
                            <span>{i === 0 ? "添加图片" : `图片 ${i + 1}`}</span>
                            <input type="file" accept="image/png,.png" aria-label={`选择参考图片 ${i + 1}`}
                              onChange={(e) => handleImageUpload(i, e.target.files?.[0] ?? null)} />
                          </label>
                        )}
                      </div>
                    ))}
                  </div>
                </fieldset>
                <div className="field-group">
                  <label className="field-label" htmlFor="edit-prompt">编辑要求</label>
                  <textarea
                    id="edit-prompt"
                    placeholder="说明要保留、移除或改变的内容"
                    value={editPrompt}
                    onChange={(e) => { setEditPrompt(e.target.value); autoResize(e.target); }}
                    ref={(el) => { if (el) autoResize(el); }}
                  />
                </div>
                <button type="button" className="primary" onClick={handleEdit} disabled={loading || !editPrompt.trim() || !hasEditImage}>
                  {loadingMode === "edit" ? "正在编辑..." : "编辑图片"}
                </button>
                <details className="advanced-options">
                  <summary>编辑与输出设置 <span>{RATIO_LABELS[editRatio]} · {editQuality} · {editOutputFormat.toUpperCase()}</span></summary>
                  <div className="advanced-options-body">
                    <div className="options">{ratioSlider(editRatio, setEditRatio, "edit-ratio")}</div>
                    <div className="options">
                      {qualitySelect(editQuality, setEditQuality, "edit-quality")}
                      {fmtOptions(editOutputFormat, setEditOutputFormat, editOutputCompression, setEditOutputCompression, "edit")}
                    </div>
                    <div className="options">
                      <label htmlFor="edit-moderation">内容审核
                        <select id="edit-moderation" value={editModeration} onChange={(e) => setEditModeration(e.target.value)}>
                          <option value="auto">自动</option>
                          <option value="low">宽松</option>
                        </select>
                      </label>
                    </div>
                    <label className="checkbox-label">
                      <input type="checkbox" checked={editInputFidelity} onChange={(e) => setEditInputFidelity(e.target.checked)} />
                      高保真模式
                    </label>
                  </div>
                </details>
              </>
            )}

            {tab === "gallery" && <GalleryFilters filters={galleryFilters} onChange={setGalleryFilters} />}
            {error && <div className="error" role="alert">{error}</div>}
          </section>
        </div>

        <details className="log-panel">
          <summary>
            <span>诊断日志</span>
            <span className="log-count">{logs.length}</span>
          </summary>
          <div className="log-toolbar">
            <button type="button" className="clear-btn" onClick={clearLogs} disabled={logs.length === 0}>清空日志</button>
          </div>
          <div className="log-list" role="log" aria-live="polite" aria-label="运行日志">
            {logs.length === 0 ? (
              <p className="log-empty">暂无日志</p>
            ) : logs.map((log, i) => (
              <div key={`${log.time}-${i}`} className={`log-entry ${log.level}`}>
                <span className="log-time">[{log.time}]</span>
                <span className="log-message">{log.message}</span>
              </div>
            ))}
          </div>
        </details>
      </aside>

      <section className="preview-area" aria-label={tab === "gallery" ? "图库内容" : "图片预览"} aria-busy={loading && tab !== "gallery"}>
        {tab === "gallery" ? (
          <Gallery
            key={galleryKey}
            galleryDir={galleryDir}
            filters={galleryFilters}
            onEditWith={openEditWithImage}
            onGenerateVariant={openGenerateWithPrompt}
            onOpenSettings={() => setShowSettings(true)}
            onClearFilters={() => setGalleryFilters({ search: "", sort: "newest", mode: "all", ratio: "all", favOnly: false })}
          />
        ) : (
          <div className="preview-stage">
            {result ? (
              <figure className="result" aria-live="polite">
                <img src={`data:image/${resultFormat};base64,${result.base64}`} alt="最近完成的图片结果" />
                <div className="result-actions">
                  <button type="button" className="download-btn" onClick={handleDownload}>
                    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v12m0 0 5-5m-5 5-5-5M5 21h14" /></svg>
                    下载图片
                  </button>
                </div>
                {result.revised_prompt && <figcaption className="revised">优化提示词：{result.revised_prompt}</figcaption>}
              </figure>
            ) : loading ? (
              <div className="loading-state" role="status" aria-live="polite">
                <span className="loading-spinner" aria-hidden="true" />
                <p>{loadingText}</p>
              </div>
            ) : (
              <div className="empty-state">
                <span className="empty-state-icon" aria-hidden="true">
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2"/><path d="m21 15-5-5L5 20"/></svg>
                </span>
                <h2>{tab === "edit" ? "准备编辑图片" : "开始一次图片创作"}</h2>
                <p>{tab === "edit" ? "暂无编辑结果" : "暂无生成结果"}</p>
              </div>
            )}
            {loading && result && (
              <div className="generation-status" role="status" aria-live="polite">
                <span className="loading-spinner loading-spinner-small" aria-hidden="true" />
                <span>{loadingText}</span>
              </div>
            )}
          </div>
        )}
      </section>
      {showSettings && <Settings isSetup={false} onClose={() => setShowSettings(false)} onSaved={handleSettingsSaved} />}
    </main>
  );
}
