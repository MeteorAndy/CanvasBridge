import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { writeFile } from "@tauri-apps/plugin-fs";

type Tab = "generate" | "edit";
interface ImageResult {
  base64: string;
  revised_prompt: string | null;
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

const RATIO_LABELS = ["自动", "1:1(1024²)", "3:2(1536×1024)", "2:3(1024×1536)", "16:9(3840×2160)", "9:16(2160×3840)"];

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
  const [tab, setTab] = useState<Tab>("generate");
  const [prompt, setPrompt] = useState("");
  const [ratio, setRatio] = useState(0);
  const [quality, setQuality] = useState("auto");
  const [outputFormat, setOutputFormat] = useState("png");
  const [outputCompression, setOutputCompression] = useState(0);
  const [moderation, setModeration] = useState("auto");
  const [loading, setLoading] = useState(false);
  const [loadingText, setLoadingText] = useState("");
  const [error, setError] = useState("");
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [result, setResult] = useState<ImageResult | null>(null);

  // edit tab state
  const [editImages, setEditImages] = useState<(string | null)[]>([null, null, null, null]);
  const [editPrompt, setEditPrompt] = useState("");
  const [editRatio, setEditRatio] = useState(0);
  const [editQuality, setEditQuality] = useState("auto");
  const [editOutputFormat, setEditOutputFormat] = useState("png");
  const [editOutputCompression, setEditOutputCompression] = useState(0);
  const [editModeration, setEditModeration] = useState("auto");
  const [editInputFidelity, setEditInputFidelity] = useState(false);

  function appendLog(level: LogEntry["level"], message: string) {
    setLogs((prev) => [{ time: nowTime(), level, message }, ...prev].slice(0, 100));
  }

  function clearLogs() {
    setLogs([]);
  }

  async function handleGenerate() {
    if (!prompt.trim()) return;
    const startedAt = performance.now();
    appendLog("info", `生成请求 | prompt=${shortText(prompt)} | ratio=${RATIO_LABELS[ratio]} | quality=${quality} | fmt=${outputFormat} | mod=${moderation}`);
    setLoading(true);
    setLoadingText("正在生成图片，通常需要几十秒，请耐心等待...");
    setError("");
    setResult(null);
    try {
      const res = await invoke<ImageResult>("generate_image", { prompt, ratio, quality, outputFormat, outputCompression, moderation });
      setResult(res);
      appendLog("info", `生成成功 | 耗时=${Math.round(performance.now() - startedAt)}ms | revised_prompt=${res.revised_prompt ? shortText(res.revised_prompt) : "无"}`);
    } catch (e: any) {
      const msg = String(e);
      setError(msg);
      appendLog("error", `生成失败 | 耗时=${Math.round(performance.now() - startedAt)}ms | ${msg}`);
    } finally {
      setLoading(false);
      setLoadingText("");
    }
  }

  async function handleEdit() {
    const imgs = editImages.filter((x): x is string => x !== null);
    if (imgs.length === 0) { setError("请至少上传一张图片"); return; }
    if (!editPrompt.trim()) { setError("请输入编辑描述"); return; }
    const startedAt = performance.now();
    appendLog("info", `编辑请求 | 图片数=${imgs.length} | prompt=${shortText(editPrompt)} | ratio=${RATIO_LABELS[editRatio]} | fidelity=${editInputFidelity}`);
    setLoading(true);
    setLoadingText("正在编辑图片，参考图越多通常耗时越长，请耐心等待...");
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
      appendLog("info", `编辑成功 | 耗时=${Math.round(performance.now() - startedAt)}ms | revised_prompt=${res.revised_prompt ? shortText(res.revised_prompt) : "无"}`);
    } catch (e: any) {
      const msg = String(e);
      setError(msg);
      appendLog("error", `编辑失败 | 耗时=${Math.round(performance.now() - startedAt)}ms | ${msg}`);
    } finally {
      setLoading(false);
      setLoadingText("");
    }
  }

  function handleImageUpload(index: number, file: File | null) {
    if (!file) return;
    appendLog("info", `选择参考图${index + 1} | name=${file.name} | size=${file.size}B`);
    fileToBase64(file).then((b64) => {
      setEditImages((prev) => {
        const next = [...prev];
        next[index] = b64;
        return next;
      });
    });
  }

  function removeImage(index: number) {
    appendLog("info", `移除参考图${index + 1}`);
    setEditImages((prev) => {
      const next = [...prev];
      next[index] = null;
      return next;
    });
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
        filters: [{ name: "PNG Image", extensions: ["png"] }],
      });
      if (path) {
        await writeFile(path, b64ToBytes(result.base64));
        appendLog("info", `下载成功 | path=${path}`);
      }
    } catch (e: any) {
      const msg = "保存失败: " + String(e);
      setError(msg);
      appendLog("error", msg);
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

  return (
    <div className="container">
      <h1>GPT Image 2</h1>
      <div className="tabs">
        <button className={tab === "generate" ? "active" : ""} onClick={() => { setTab("generate"); setError(""); }}>
          生成图像
        </button>
        <button className={tab === "edit" ? "active" : ""} onClick={() => { setTab("edit"); setError(""); }}>
          编辑图像
        </button>
      </div>

      {tab === "generate" && (
        <div className="panel">
          <textarea
            rows={4}
            placeholder="输入提示词，例：一只橘猫趴在书桌上晒太阳，水彩画风格"
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
          />
          <div className="options">
            {ratioSlider(ratio, setRatio)}
            {qualitySelect(quality, setQuality)}
          </div>
          <div className="options">
            {fmtOptions(outputFormat, setOutputFormat, outputCompression, setOutputCompression)}
            <label>审核
              <select value={moderation} onChange={(e) => setModeration(e.target.value)}>
                <option value="auto">自动</option>
                <option value="low">宽松</option>
              </select>
            </label>
          </div>
          <button className="primary" onClick={handleGenerate} disabled={loading || !prompt.trim()}>
            {loading ? "生成中..." : "生成图片"}
          </button>
        </div>
      )}

      {tab === "edit" && (
        <div className="panel">
          <p className="hint">上传 1-4 张参考图片，描述你想要的修改效果</p>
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
                    <span>{i === 0 ? "图片1(必填)" : `图片${i + 1}(可选)`}</span>
                    <input type="file" accept="image/*" onChange={(e) => handleImageUpload(i, e.target.files?.[0] ?? null)} />
                  </label>
                )}
              </div>
            ))}
          </div>
          <div className="options">
            {ratioSlider(editRatio, setEditRatio)}
            {qualitySelect(editQuality, setEditQuality)}
          </div>
          <div className="options">
            {fmtOptions(editOutputFormat, setEditOutputFormat, editOutputCompression, setEditOutputCompression)}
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
            高保真 (尽量保留原图主体)
          </label>
          <textarea
            rows={3}
            placeholder="输入编辑描述，例：把背景换成星空"
            value={editPrompt}
            onChange={(e) => setEditPrompt(e.target.value)}
          />
          <button className="primary" onClick={handleEdit} disabled={loading || !editPrompt.trim()}>
            {loading ? "编辑中..." : "编辑图片"}
          </button>
        </div>
      )}

      {error && <div className="error">{error}</div>}

      {result && (
        <div className="result">
          <img src={`data:image/png;base64,${result.base64}`} alt="结果" />
          {result.revised_prompt && <p className="revised">优化后的提示词: {result.revised_prompt}</p>}
          <button className="download-btn" onClick={handleDownload}>下载图片</button>
        </div>
      )}

      <div className="log-panel">
        <div className="log-header">
          <h2>调试日志</h2>
          <button className="clear-btn" onClick={clearLogs}>清空</button>
        </div>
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
      </div>

      {loading && <div className="loading-overlay"><div className="loading-box"><div className="spinner" /><p>{loadingText}</p></div></div>}
    </div>
  );
}
