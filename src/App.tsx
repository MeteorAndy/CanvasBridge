import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readFile } from "@tauri-apps/plugin-fs";
import Settings from "./Settings";
import Gallery, { type FilterState } from "./Gallery";
import GalleryFilters from "./GalleryFilters";
import InputPicker from "./InputPicker";
import {
  getConfig,
  IMAGE_PROTOCOLS,
  SIZE_OPTIONS,
  WORKFLOW_LABELS,
  type ImageJobRequest,
  type ImageJobResponse,
  type ImageProtocol,
  type JobProgress,
  type PublicConfig,
  type SavedResult,
  type Workflow,
} from "./imageApi";

type Tab = "create" | "gallery";

interface LogEntry {
  time: string;
  level: "info" | "error";
  message: string;
}

function nowTime() {
  return new Date().toLocaleTimeString("zh-CN", { hour12: false });
}

function shortText(value: string, max = 72) {
  const text = value.replace(/\s+/g, " ").trim();
  return text.length > max ? `${text.slice(0, max)}...` : text;
}

function formatDuration(milliseconds: number) {
  const totalSeconds = Math.max(0, Math.floor(milliseconds / 1000));
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  const paddedMinutes = String(minutes).padStart(2, "0");
  const paddedSeconds = String(seconds).padStart(2, "0");
  return hours > 0 ? `${hours}:${paddedMinutes}:${paddedSeconds}` : `${paddedMinutes}:${paddedSeconds}`;
}

function resolutionTier(size: string) {
  const dimensions = /^(\d+)x(\d+)$/i.exec(size);
  if (!dimensions) return null;
  const longest = Math.max(Number(dimensions[1]), Number(dimensions[2]));
  if (longest >= 3000) return 4;
  return longest >= 1600 ? 2 : 1;
}

function maximumResolutionTier(protocol: ImageProtocol, workflow: Workflow) {
  if (workflow === "batch_edit") return 1;
  if (protocol === "xai" || (protocol === "openai" && workflow !== "generate")) return 2;
  return 4;
}

function ResultImage({ result }: { result: SavedResult }) {
  const [src, setSrc] = useState<string | null>(null);

  useEffect(() => {
    let ignore = false;
    let objectUrl: string | null = null;
    readFile(result.path).then(bytes => {
      if (ignore) return;
      objectUrl = URL.createObjectURL(new Blob([bytes]));
      setSrc(objectUrl);
    }).catch(() => {});
    return () => {
      ignore = true;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [result.path]);

  return src ? <img src={src} alt="生成结果" tabIndex={0} /> : <span className="result-image-loading" />;
}

export default function App() {
  const [config, setConfig] = useState<PublicConfig | null>(null);
  const [configReady, setConfigReady] = useState<boolean | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [tab, setTab] = useState<Tab>("create");
  const [workflow, setWorkflow] = useState<Workflow>("generate");
  const [prompt, setPrompt] = useState("");
  const [inputPaths, setInputPaths] = useState<string[]>([]);
  const [maskPaths, setMaskPaths] = useState<string[]>([]);
  const [sizeChoice, setSizeChoice] = useState("auto");
  const [customSize, setCustomSize] = useState("1024x1024");
  const [count, setCount] = useState(1);
  const [modelOverride, setModelOverride] = useState("");
  const [modelQuality, setModelQuality] = useState("auto");
  const [outputFormat, setOutputFormat] = useState<ImageJobRequest["outputFormat"]>("auto");
  const [encodingQuality, setEncodingQuality] = useState(80);
  const [moderation, setModeration] = useState("auto");
  const [inputFidelity, setInputFidelity] = useState(false);
  const [allowFallback, setAllowFallback] = useState(true);
  const [loading, setLoading] = useState(false);
  const [progress, setProgress] = useState<JobProgress | null>(null);
  const [response, setResponse] = useState<ImageJobResponse | null>(null);
  const [activeStartedAt, setActiveStartedAt] = useState<number | null>(null);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [lastAttemptDurationMs, setLastAttemptDurationMs] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [galleryKey, setGalleryKey] = useState(0);
  const [galleryFilters, setGalleryFilters] = useState<FilterState>({
    search: "", sort: "newest", mode: "all", ratio: "all", favOnly: false,
  });

  const appendLog = useCallback((level: LogEntry["level"], message: string) => {
    setLogs(previous => [{ time: nowTime(), level, message }, ...previous].slice(0, 100));
  }, []);

  const protocol = config?.protocol ?? "openai";
  const allowsOpenAiOptions = protocol === "openai";
  const maxReferenceImages = protocol === "xai" ? 5 : 10;
  const selectedModel = modelOverride.trim() || config?.image2_model;
  const requestedSize = sizeChoice === "custom" ? customSize.trim() : sizeChoice;
  const requestedTier = resolutionTier(requestedSize);
  const maxTier = maximumResolutionTier(protocol, workflow);
  const singleImage = requestedTier !== null && requestedTier > 1;
  const requestedCount = workflow === "generate" && !singleImage ? count : 1;

  useEffect(() => {
    let ignore = false;
    getConfig()
      .then(loaded => {
        if (ignore) return;
        setConfig(loaded);
        setAllowFallback(loaded.allow_fallback);
        setConfigReady(loaded.image2_key_configured);
      })
      .catch(error => {
        if (ignore) return;
        setConfigReady(false);
        appendLog("error", `读取配置失败: ${String(error)}`);
      });
    return () => { ignore = true; };
  }, [appendLog]);

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    listen<JobProgress>("image-job-progress", event => {
      if (!disposed) setProgress(event.payload);
    }).then(stop => {
      if (disposed) stop();
      else unlisten = stop;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (activeStartedAt === null) return;
    const updateElapsed = () => setElapsedMs(performance.now() - activeStartedAt);
    updateElapsed();
    const timer = window.setInterval(updateElapsed, 250);
    return () => window.clearInterval(timer);
  }, [activeStartedAt]);

  const autoResize = useCallback((element: HTMLTextAreaElement | null) => {
    if (!element) return;
    element.style.height = "auto";
    const max = window.innerHeight * 0.42;
    element.style.height = `${Math.min(element.scrollHeight, max)}px`;
    element.style.overflowY = element.scrollHeight > max ? "auto" : "hidden";
  }, []);

  const selectWorkflow = (next: Workflow) => {
    setWorkflow(next);
    setError("");
    setMaskPaths([]);
    if (next === "generate") setInputPaths([]);
    else if (next === "edit") setInputPaths(previous => previous.slice(0, 1));
    else if (next === "multi_reference") setInputPaths(previous => previous.slice(0, maxReferenceImages));
  };

  const validateForm = () => {
    if (!prompt.trim()) return "请输入提示词";
    if (!Number.isInteger(requestedCount) || requestedCount < 1 || requestedCount > 10) return "文生图数量必须为 1–10";
    if (workflow !== "generate" && protocol === "gemini" && selectedModel?.replace(/^models\//, "").startsWith("imagen-")) {
      return "当前 Imagen 模型仅支持文生图。请在输出设置中输入支持编辑的 Gemini 图像模型。";
    }
    if (workflow === "edit" && inputPaths.length !== 1) return "单图编辑需要 1 张源图片";
    if (workflow === "batch_edit" && (inputPaths.length < 1 || inputPaths.length > 20)) return "批量编辑需要 1–20 张图片";
    if (workflow === "multi_reference" && (inputPaths.length < 2 || inputPaths.length > maxReferenceImages)) return `多图参考需要 2–${maxReferenceImages} 张图片`;
    if (sizeChoice === "custom" && requestedTier === null) return "自定义尺寸格式应为 WxH";
    if (requestedTier !== null && requestedTier > maxTier) return `当前工作流最高支持 ${maxTier}K，请调整尺寸。`;
    return "";
  };

  const buildRequest = (): ImageJobRequest => ({
    workflow,
    channel: "image2",
    prompt: prompt.trim(),
    inputPaths,
    maskPath: allowsOpenAiOptions ? maskPaths[0] ?? null : null,
    size: requestedSize,
    count: requestedCount,
    model: modelOverride.trim() || null,
    modelQuality: allowsOpenAiOptions && modelQuality !== "auto" ? modelQuality : null,
    outputFormat,
    encodingQuality,
    moderation: allowsOpenAiOptions && moderation !== "auto" ? moderation : null,
    inputFidelity: allowsOpenAiOptions && inputFidelity,
    allowFallback: allowsOpenAiOptions ? allowFallback : null,
  });

  const beginTiming = () => {
    const startedAt = performance.now();
    setActiveStartedAt(startedAt);
    setElapsedMs(0);
    setLastAttemptDurationMs(null);
    return startedAt;
  };

  const finishTiming = (startedAt: number, reportedDurationMs?: number) => {
    const durationMs = reportedDurationMs ?? Math.max(0, performance.now() - startedAt);
    setActiveStartedAt(null);
    setElapsedMs(durationMs);
    setLastAttemptDurationMs(durationMs);
  };

  const runJob = async () => {
    const validationError = validateForm();
    if (validationError) {
      setLastAttemptDurationMs(null);
      setError(validationError);
      return;
    }
    setLoading(true);
    setError("");
    setResponse(null);
    setProgress(null);
    const startedAt = beginTiming();
    let reportedDurationMs: number | undefined;
    appendLog("info", `${WORKFLOW_LABELS[workflow]} | ${IMAGE_PROTOCOLS[protocol].label} | ${shortText(prompt)}`);
    try {
      const result = await invoke<ImageJobResponse>("start_image_job", { request: buildRequest() });
      reportedDurationMs = result.duration_ms;
      setResponse(result);
      setGalleryKey(key => key + 1);
      appendLog("info", `${result.status} | ${result.duration_ms}ms | ${result.model}`);
      for (const itemError of result.errors) appendLog("error", itemError);
    } catch (jobError) {
      const message = String(jobError);
      setError(message);
      appendLog("error", message);
    } finally {
      finishTiming(startedAt, reportedDurationMs);
      setLoading(false);
    }
  };

  const cancelJob = async () => {
    try {
      await invoke("cancel_image_job");
      appendLog("info", "正在取消任务");
    } catch (cancelError) {
      setError(String(cancelError));
    }
  };

  const retryFailed = async () => {
    if (!response) return;
    setLoading(true);
    setError("");
    setProgress(null);
    const startedAt = beginTiming();
    let reportedDurationMs: number | undefined;
    try {
      const retried = await invoke<ImageJobResponse>("retry_image_job", { jobId: response.job_id });
      reportedDurationMs = retried.duration_ms;
      setResponse(retried);
      setGalleryKey(key => key + 1);
    } catch (retryError) {
      setError(String(retryError));
    } finally {
      finishTiming(startedAt, reportedDurationMs);
      setLoading(false);
    }
  };

  const handleSettingsSaved = (loaded: PublicConfig) => {
    if (config?.protocol !== loaded.protocol || config.base_url !== loaded.base_url || config.image2_model !== loaded.image2_model) {
      setModelOverride("");
    }
    if (config?.protocol !== loaded.protocol) setMaskPaths([]);
    setConfig(loaded);
    setAllowFallback(loaded.allow_fallback);
    setConfigReady(loaded.image2_key_configured);
    setShowSettings(false);
  };

  const openEditWith = (path: string) => {
    setTab("create");
    selectWorkflow("edit");
    setInputPaths([path]);
  };

  const openGenerateVariant = (nextPrompt: string) => {
    setTab("create");
    selectWorkflow("generate");
    setPrompt(nextPrompt);
  };

  if (configReady === null) {
    return <main className="startup-state" role="status"><span className="loading-spinner" /><p>正在准备工作台...</p></main>;
  }
  if (!configReady) {
    return <Settings isSetup onClose={() => {}} onSaved={handleSettingsSaved} />;
  }

  const inputLimit = workflow === "edit" ? 1 : workflow === "batch_edit" ? 20 : maxReferenceImages;
  const selectedSize = requestedSize === "auto" ? "自动尺寸" : requestedSize;
  const resultItems = response?.items.filter(item => item.result) ?? [];

  return (
    <main className="workspace">
      <aside className="sidebar" aria-label="创作控制台">
        <header className="sidebar-header">
          <div className="brand-row">
            <div className="brand"><h1>CanvasBridge</h1><p>AIGC 图像工作台</p></div>
            <div className="header-actions">
              {loading && <time className="task-status" aria-label={`任务已进行 ${formatDuration(elapsedMs)}`}>{formatDuration(elapsedMs)}</time>}
              <button type="button" className="gear-btn" onClick={() => setShowSettings(true)} aria-label="设置" title="设置">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .34 1.88l.06.06-2.83 2.83-.06-.06A1.7 1.7 0 0 0 15 19.4a1.7 1.7 0 0 0-1 .6 1.7 1.7 0 0 0-.4 1V21h-4v-.09A1.7 1.7 0 0 0 8.6 19.4a1.7 1.7 0 0 0-1.88.34l-.06.06-2.83-2.83.06-.06A1.7 1.7 0 0 0 4.6 15a1.7 1.7 0 0 0-.6-1 1.7 1.7 0 0 0-1-.4H3v-4h.09A1.7 1.7 0 0 0 4.6 8.6a1.7 1.7 0 0 0-.34-1.88l-.06-.06 2.83-2.83.06.06A1.7 1.7 0 0 0 9 4.6a1.7 1.7 0 0 0 1-.6 1.7 1.7 0 0 0 .4-1V3h4v.09A1.7 1.7 0 0 0 15.4 4.6a1.7 1.7 0 0 0 1.88-.34l.06-.06 2.83 2.83-.06.06A1.7 1.7 0 0 0 19.4 9c.14.36.36.7.6 1 .27.28.62.43 1 .4h.09v4H21a1.7 1.7 0 0 0-1.6.6Z"/></svg>
                <span>设置</span>
              </button>
            </div>
          </div>
          <div className="tabs" role="tablist" aria-label="工作区">
            {(["create", "gallery"] as const).map(next => (
              <button key={next} type="button" role="tab" aria-selected={tab === next} className={tab === next ? "active" : ""} onClick={() => { setTab(next); setError(""); }}>
                {next === "create" ? "创作" : "图库"}
              </button>
            ))}
          </div>
        </header>

        <div className="sidebar-content">
          {tab === "create" ? (
            <section className="panel" aria-label="创作参数">
              <div className="workflow-switch" role="group" aria-label="工作流">
                {(Object.keys(WORKFLOW_LABELS) as Workflow[]).map(item => (
                  <button type="button" key={item} className={workflow === item ? "active" : ""} aria-pressed={workflow === item} onClick={() => selectWorkflow(item)}>
                    {WORKFLOW_LABELS[item]}
                  </button>
                ))}
              </div>

              {workflow !== "generate" && (
                <InputPicker label={workflow === "multi_reference" ? "参考图片" : "源图片"} paths={inputPaths} max={inputLimit} disabled={loading} onChange={setInputPaths} onError={setError} />
              )}
              {workflow === "edit" && allowsOpenAiOptions && (
                <InputPicker label="编辑蒙版" paths={maskPaths} max={1} pngOnly disabled={loading} onChange={setMaskPaths} onError={setError} />
              )}

              <div className="field-group">
                <label className="field-label" htmlFor="job-prompt">{workflow === "generate" ? "画面描述" : "处理要求"}</label>
                <textarea id="job-prompt" value={prompt} placeholder={workflow === "generate" ? "例如：清晨薄雾中的现代玻璃温室，纪实摄影" : "说明需要保留、改变或融合的内容"} onChange={event => { setPrompt(event.target.value); autoResize(event.target); }} ref={autoResize} />
              </div>

              <button type="button" className="primary" onClick={() => void runJob()} disabled={loading || !prompt.trim()}>
                {loading ? "正在处理..." : WORKFLOW_LABELS[workflow]}
              </button>
              {loading && (
                <div className="job-progress" role="status">
                  <div><span className="job-progress-message">{progress?.message || "正在连接图像服务"}</span><span className="job-progress-meta">{progress && <strong>{progress.completed}/{progress.total}</strong>}<time>已等待 {formatDuration(elapsedMs)}</time></span></div>
                  <progress max={progress?.total || 1} value={progress?.completed || 0} />
                  <button type="button" onClick={() => void cancelJob()}>取消任务</button>
                </div>
              )}

              <details className="advanced-options">
                <summary>输出设置 <span>{selectedSize} · {selectedModel}</span></summary>
                <div className="advanced-options-body">
                  <div className="options">
                    <label htmlFor="size-choice">尺寸
                      <select id="size-choice" value={sizeChoice} onChange={event => setSizeChoice(event.target.value)}>
                        {SIZE_OPTIONS.map(([value, label]) => <option key={value} value={value} disabled={(resolutionTier(value) ?? 1) > maxTier}>{label}</option>)}
                      </select>
                    </label>
                    {sizeChoice === "custom" && <label htmlFor="custom-size">自定义尺寸<input id="custom-size" value={customSize} onChange={event => setCustomSize(event.target.value)} /></label>}
                    {workflow === "generate" && (
                      <label htmlFor="image-count">数量<input id="image-count" type="number" min={1} max={10} value={requestedCount} onChange={event => setCount(Number(event.target.value))} disabled={singleImage} /></label>
                    )}
                  </div>
                  <div className="options">
                    <label htmlFor="job-model" className={allowsOpenAiOptions ? undefined : "full-width-option"}>模型 · {IMAGE_PROTOCOLS[protocol].label}
                      <input id="job-model" value={modelOverride} placeholder={config?.image2_model} onChange={event => setModelOverride(event.target.value)} spellCheck={false} />
                    </label>
                    {allowsOpenAiOptions && (
                      <label htmlFor="model-quality">模型质量
                        <select id="model-quality" value={modelQuality} onChange={event => setModelQuality(event.target.value)}><option value="auto">自动</option><option value="low">低</option><option value="medium">中</option><option value="high">高</option></select>
                      </label>
                    )}
                  </div>
                  <div className="options">
                    <label htmlFor="output-format">输出格式
                      <select id="output-format" value={outputFormat} onChange={event => setOutputFormat(event.target.value as ImageJobRequest["outputFormat"])}><option value="auto">自动</option><option value="png">PNG</option><option value="jpeg">JPEG</option><option value="webp">WebP</option></select>
                    </label>
                    {(outputFormat === "jpeg" || outputFormat === "webp") && (
                      <label className="range-field" htmlFor="encoding-quality">编码质量 <span>{encodingQuality}</span><input id="encoding-quality" type="range" min={10} max={100} step={5} value={encodingQuality} onChange={event => setEncodingQuality(Number(event.target.value))} /></label>
                    )}
                  </div>
                  {allowsOpenAiOptions && (
                    <>
                      <div className="options">
                        <label htmlFor="moderation">内容审核<select id="moderation" value={moderation} onChange={event => setModeration(event.target.value)}><option value="auto">自动</option><option value="low">宽松</option></select></label>
                        {workflow === "edit" && <label className="checkbox-label"><input type="checkbox" checked={inputFidelity} onChange={event => setInputFidelity(event.target.checked)} />高保真输入</label>}
                      </div>
                      <label className="checkbox-label"><input type="checkbox" checked={allowFallback} onChange={event => setAllowFallback(event.target.checked)} />失败时允许兼容接口回退</label>
                    </>
                  )}
                  {maskPaths.length > 0 && outputFormat === "jpeg" && <div className="option-warning">JPEG 不保留透明通道</div>}
                </div>
              </details>
              {error && <div className="error" role="alert"><span>{error}</span>{!loading && lastAttemptDurationMs !== null && <time>本次等待 {formatDuration(lastAttemptDurationMs)}</time>}</div>}
            </section>
          ) : (
            <GalleryFilters filters={galleryFilters} onChange={setGalleryFilters} />
          )}
        </div>

        <details className="log-panel">
          <summary><span>诊断日志</span><span className="log-count">{logs.length}</span></summary>
          <div className="log-toolbar"><button type="button" className="clear-btn" onClick={() => setLogs([])} disabled={!logs.length}>清空日志</button></div>
          <div className="log-list" role="log">
            {logs.map((log, index) => <div className={`log-entry ${log.level}`} key={`${log.time}-${index}`}><time>{log.time}</time><span>{log.message}</span></div>)}
          </div>
        </details>
      </aside>

      <section className="preview-area" aria-label={tab === "gallery" ? "图库内容" : "任务结果"} aria-busy={loading}>
        {tab === "gallery" ? (
          <Gallery
            key={galleryKey}
            galleryDir={config?.gallery_dir ?? null}
            filters={galleryFilters}
            onEditWith={openEditWith}
            onGenerateVariant={openGenerateVariant}
            onOpenSettings={() => setShowSettings(true)}
            onClearFilters={() => setGalleryFilters({ search: "", sort: "newest", mode: "all", ratio: "all", favOnly: false })}
          />
        ) : response ? (
          <div className="job-result-view">
            <header className="job-result-header">
              <div><span className={`job-status ${response.status}`}>{response.status === "completed" ? "已完成" : response.status === "partially_completed" ? "部分完成" : response.status === "cancelled" ? "已取消" : "失败"}</span><h2>{WORKFLOW_LABELS[response.workflow]}</h2><p>{response.model} · 请求 {response.requested_size} · 用时 {formatDuration(response.duration_ms)}</p></div>
              {(response.status === "partially_completed" || response.status === "failed") && <button type="button" onClick={() => void retryFailed()} disabled={loading}>重试失败项</button>}
            </header>
            {resultItems.length > 0 && (
              <div className="result-grid">
                {resultItems.map(item => item.result && (
                  <article className={`result-card ${item.result.used_fallback ? "fallback" : ""}`} key={item.result.id} data-image-save-path={item.result.path}>
                    <ResultImage result={item.result} />
                    <footer><strong>{item.result.actual_size}</strong><span>{item.result.format.toUpperCase()} · {(item.result.size_bytes / 1024 / 1024).toFixed(2)}MB</span>{!item.result.size_honored && <em>尺寸未兑现</em>}</footer>
                  </article>
                ))}
              </div>
            )}
            {response.items.some(item => item.error) && <div className="job-item-errors">{response.items.filter(item => item.error).map(item => <p key={item.index}><strong>#{item.index + 1}</strong>{item.error}</p>)}</div>}
            {response.notes.length > 0 && <details className="result-notes"><summary>处理备注 <span>{response.notes.length}</span></summary>{response.notes.map((note, index) => <p key={index}>{note}</p>)}</details>}
          </div>
        ) : (
          <div className="empty-state"><div className="empty-mark" aria-hidden="true">+</div><h2>开始一次图片创作</h2><p>{WORKFLOW_LABELS[workflow]}</p></div>
        )}
      </section>

      {showSettings && <Settings isSetup={false} onClose={() => setShowSettings(false)} onSaved={handleSettingsSaved} />}
    </main>
  );
}
