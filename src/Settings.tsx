import { useEffect, useState, type FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  discoverModels,
  getConfig,
  IMAGE_PROTOCOLS,
  saveConfig,
  type ImageProtocol,
  type PublicConfig,
} from "./imageApi";
import {
  changePreference,
  getPreference,
  type ThemePreference,
} from "./theme";

interface Props {
  isSetup: boolean;
  onClose: () => void;
  onSaved: (config: PublicConfig) => void;
}

const EMPTY_CONFIG: PublicConfig = {
  protocol: "openai",
  base_url: IMAGE_PROTOCOLS.openai.baseUrl,
  image2_model: "",
  grok_model: "",
  grok_size_mode: "contain",
  gallery_dir: null,
  use_shell_proxy: false,
  response_format: "auto",
  allow_fallback: true,
  trusted_download_hosts: [],
  allow_fake_ip_download: true,
  image2_verification: "unverified",
  grok_verification: "unverified",
  image2_key_configured: false,
  grok_key_configured: false,
};

function normalizeBaseUrl(value: string) {
  return value.trim().replace(/\/+$/, "");
}

function sameBaseUrl(left: string, right: string) {
  try {
    return new URL(normalizeBaseUrl(left)).href === new URL(normalizeBaseUrl(right)).href;
  } catch {
    return false;
  }
}

export default function Settings({ isSetup, onClose, onSaved }: Props) {
  const [loaded, setLoaded] = useState<PublicConfig | null>(null);
  const [draft, setDraft] = useState<PublicConfig>(EMPTY_CONFIG);
  const [apiKey, setApiKey] = useState("");
  const [deleteApiKey, setDeleteApiKey] = useState(false);
  const [models, setModels] = useState<string[]>([]);
  const [draftVerified, setDraftVerified] = useState<boolean | null>(null);
  const [trustedHosts, setTrustedHosts] = useState("");
  const [themePreference, setThemePreference] = useState<ThemePreference>(() => getPreference());
  const [testing, setTesting] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const connectionChanged = loaded !== null && (
    !sameBaseUrl(draft.base_url, loaded.base_url) ||
    draft.protocol !== loaded.protocol
  );
  const hasKey = !deleteApiKey && (Boolean(apiKey.trim()) || (Boolean(loaded?.image2_key_configured) && !connectionChanged));
  const verified = hasKey && (draftVerified ?? (
    !connectionChanged &&
    !apiKey.trim() &&
    loaded?.image2_verification === "verified"
  ));
  const busy = testing || saving;
  const modelPlaceholder = draft.protocol === "gemini" && sameBaseUrl(draft.base_url, IMAGE_PROTOCOLS.gemini.baseUrl)
    ? "例如 gemini-nano-banana-2.1"
    : "输入模型名称";

  useEffect(() => {
    let ignore = false;
    getConfig()
      .then(config => {
        if (ignore) return;
        setLoaded(config);
        setDraft(config);
        setTrustedHosts(config.trusted_download_hosts.join(", "));
      })
      .catch(fetchError => { if (!ignore) setError(`读取设置失败：${String(fetchError)}`); })
      .finally(() => { if (!ignore) setLoading(false); });
    return () => { ignore = true; };
  }, []);

  useEffect(() => {
    if (isSetup) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !saving) onClose();
    };
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [isSetup, onClose, saving]);

  const updateDraft = (change: Partial<PublicConfig>) => {
    setDraft(current => ({ ...current, ...change }));
  };

  const resetDiscovery = () => {
    setModels([]);
    setDraftVerified(null);
    setMessage("");
    setError("");
  };

  const selectProtocol = (protocol: ImageProtocol) => {
    const baseUrl = normalizeBaseUrl(draft.base_url);
    const usingDefault = !baseUrl || baseUrl === IMAGE_PROTOCOLS[draft.protocol].baseUrl;
    updateDraft({
      protocol,
      base_url: usingDefault ? IMAGE_PROTOCOLS[protocol].baseUrl : draft.base_url,
      image2_model: protocol === loaded?.protocol ? loaded.image2_model : "",
    });
    setApiKey("");
    resetDiscovery();
  };

  const chooseGallery = async () => {
    try {
      const selected = await open({ directory: true });
      if (selected && !Array.isArray(selected)) updateDraft({ gallery_dir: selected });
    } catch (pickError) {
      setError(`选择目录失败：${String(pickError)}`);
    }
  };

  const loadModels = async () => {
    const baseUrl = normalizeBaseUrl(draft.base_url);
    if (!baseUrl || !hasKey) return;
    setTesting(true);
    resetDiscovery();
    try {
      const result = await discoverModels({
        protocol: draft.protocol,
        baseUrl,
        keyOverride: apiKey.trim() || null,
        useShellProxy: draft.use_shell_proxy,
      });
      setModels(result.models);
      setDraftVerified(true);
      setMessage(result.message);
    } catch (testError) {
      setDraftVerified(false);
      setError(`${String(testError)}。也可以手动填写模型名称后保存。`);
    } finally {
      setTesting(false);
    }
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (!loaded || busy) return;
    const baseUrl = normalizeBaseUrl(draft.base_url);
    const model = draft.image2_model.trim();
    if (!baseUrl) return setError("Base URL 不能为空");
    if (!model) return setError("请填写默认模型名称");
    if (!deleteApiKey && !hasKey) return setError("请填写当前服务对应的 API Key");
    setSaving(true);
    setError("");
    setMessage("");
    try {
      const {
        image2_key_configured: _image2KeyConfigured,
        grok_key_configured: _grokKeyConfigured,
        ...config
      } = draft;
      const saved = await saveConfig({
        ...config,
        base_url: baseUrl,
        image2_model: model,
        trusted_download_hosts: trustedHosts.split(",").map(host => host.trim()).filter(Boolean),
        image2_verification: verified ? "verified" : "unverified",
        image2_key: apiKey.trim() || null,
        delete_image2_key: deleteApiKey,
      });
      onSaved(saved);
    } catch (saveError) {
      setError(`保存失败：${String(saveError)}`);
    } finally {
      setSaving(false);
    }
  };

  const setTheme = (next: ThemePreference) => {
    setThemePreference(next);
    changePreference(next);
  };

  const content = (
    <section className={isSetup ? "settings-setup" : "settings-modal"} role="dialog" aria-modal="true" aria-labelledby="settings-title">
      <header className="settings-header">
        <h2 id="settings-title">{isSetup ? "连接图像服务" : "设置"}</h2>
        {!isSetup && <button type="button" className="settings-close" onClick={onClose} disabled={saving} aria-label="关闭设置" title="关闭"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6 6 18M6 6l12 12" /></svg></button>}
      </header>

      {loading ? (
        <div className="settings-status"><span className="loading-spinner loading-spinner-small" /><p>正在读取设置...</p></div>
      ) : !loaded ? (
        <div className="settings-status"><p role="alert">{error}</p></div>
      ) : (
        <form className="settings-form" onSubmit={event => void handleSubmit(event)}>
          <div className="settings-grid">
            <div className="settings-column">
              <fieldset className="settings-section" disabled={busy}>
                <legend>图像服务</legend>
                <label>
                  <span>API 协议</span>
                  <select value={draft.protocol} onChange={event => selectProtocol(event.target.value as ImageProtocol)}>
                    {(Object.keys(IMAGE_PROTOCOLS) as ImageProtocol[]).map(protocol => (
                      <option value={protocol} key={protocol}>{IMAGE_PROTOCOLS[protocol].label}</option>
                    ))}
                  </select>
                </label>
                <label>
                  <span>Base URL</span>
                  <input value={draft.base_url} onChange={event => { updateDraft({ base_url: event.target.value }); resetDiscovery(); }} placeholder={IMAGE_PROTOCOLS[draft.protocol].baseUrl} spellCheck={false} />
                </label>
                <div className="settings-field">
                  <label htmlFor="settings-api-key">
                    API Key <small className={`verification ${verified ? "verified" : ""}`}>{deleteApiKey ? "待删除" : verified ? "已验证" : hasKey ? "未验证" : "未配置"}</small>
                  </label>
                  <div className="credential-row">
                    <input id="settings-api-key" type="password" value={apiKey} onChange={event => { setApiKey(event.target.value); setDeleteApiKey(false); resetDiscovery(); }} placeholder={connectionChanged ? "请输入当前服务的 Key" : loaded.image2_key_configured ? "留空则沿用已保存的 Key" : "请输入 API Key"} autoComplete="new-password" />
                    {loaded.image2_key_configured && <button type="button" className="danger-text" onClick={() => { setDeleteApiKey(!deleteApiKey); setApiKey(""); resetDiscovery(); }}>{deleteApiKey ? "撤销删除" : "删除"}</button>}
                  </div>
                </div>
                <div className="settings-field">
                  <label htmlFor="settings-model">默认模型</label>
                  <div className="credential-row">
                    <input id="settings-model" value={draft.image2_model} onChange={event => updateDraft({ image2_model: event.target.value })} placeholder={modelPlaceholder} spellCheck={false} />
                    <button type="button" onClick={() => void loadModels()} disabled={!normalizeBaseUrl(draft.base_url) || !hasKey}>{testing ? "检索中..." : "检索模型"}</button>
                  </div>
                </div>
                {models.length > 0 && (
                  <label>
                    <span>服务返回的模型</span>
                    <select value={models.includes(draft.image2_model) ? draft.image2_model : ""} onChange={event => updateDraft({ image2_model: event.target.value })}>
                      <option value="" disabled>从 {models.length} 个模型中选择</option>
                      {models.map(model => <option value={model} key={model}>{model}</option>)}
                    </select>
                  </label>
                )}
              </fieldset>
            </div>

            <div className="settings-column">
              <fieldset className="settings-section" disabled={busy}>
                <legend>文件与网络</legend>
                <label><span>图库目录</span><div className="dir-picker"><span className="dir-path">{draft.gallery_dir || "未设置"}</span><button type="button" onClick={() => void chooseGallery()}>选择</button></div></label>
                {draft.protocol !== "gemini" && (
                  <label><span>响应策略</span><select value={draft.response_format} onChange={event => updateDraft({ response_format: event.target.value as PublicConfig["response_format"] })}><option value="auto">{draft.protocol === "xai" ? "默认 base64" : "服务默认"}</option><option value="url">仅 URL</option><option value="b64_json">仅 base64</option></select></label>
                )}
                {draft.protocol !== "gemini" && (
                  <label><span>可信 CDN</span><input value={trustedHosts} onChange={event => setTrustedHosts(event.target.value)} placeholder="oss.filenest.top" /></label>
                )}
                <label className="checkbox-label"><input type="checkbox" checked={draft.use_shell_proxy} onChange={event => { updateDraft({ use_shell_proxy: event.target.checked }); resetDiscovery(); }} />使用系统或环境代理</label>
                {draft.protocol !== "gemini" && <label className="checkbox-label"><input type="checkbox" checked={draft.allow_fake_ip_download} onChange={event => updateDraft({ allow_fake_ip_download: event.target.checked })} />可信 CDN 允许 fake-ip</label>}
                {draft.protocol === "openai" && <label className="checkbox-label"><input type="checkbox" checked={draft.allow_fallback} onChange={event => updateDraft({ allow_fallback: event.target.checked })} />失败时允许兼容接口回退</label>}
              </fieldset>
            </div>

            <div className="settings-column settings-appearance-column">
              <fieldset className="theme-field"><legend>主题 <span>立即生效</span></legend><div className="theme-options">{(["light", "dark", "auto"] as ThemePreference[]).map(item => <label className="theme-option" key={item}><input type="radio" name="theme" checked={themePreference === item} onChange={() => setTheme(item)} /><span>{item === "light" ? "浅色" : item === "dark" ? "深色" : "跟随系统"}</span></label>)}</div></fieldset>
            </div>
          </div>

          <div className="settings-actions">
            {(message || error) && <div className={`settings-feedback ${error ? "error" : "settings-message"}`} role={error ? "alert" : "status"}>{error || message}</div>}
            {!isSetup && <button type="button" className="settings-cancel" onClick={onClose} disabled={saving}>关闭</button>}
            <button type="submit" className="primary" disabled={busy}>{saving ? "正在保存..." : "保存设置"}</button>
          </div>
        </form>
      )}
    </section>
  );

  if (isSetup) return <div className="settings-overlay">{content}</div>;
  return <div className="settings-modal-backdrop" onMouseDown={event => { if (event.target === event.currentTarget && !saving) onClose(); }}>{content}</div>;
}
