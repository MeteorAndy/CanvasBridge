import { useEffect, useState, type FormEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  changeAccentPreference,
  changePreference,
  getAccentPreference,
  getPreference,
  type AccentPreference,
  type ThemePreference,
} from "./theme";
import type { Channel, PublicConfig } from "./imageApi";

const ACCENT_OPTIONS: { value: AccentPreference; label: string }[] = [
  { value: "teal", label: "青绿" },
  { value: "blue", label: "海蓝" },
  { value: "violet", label: "紫罗兰" },
  { value: "rose", label: "玫红" },
];

interface Props {
  isSetup: boolean;
  onClose: () => void;
  onSaved: () => void | Promise<void>;
}

interface ChannelTestResult {
  channel: Channel;
  status: string;
  models: string[];
  message: string;
}

const EMPTY_CONFIG: PublicConfig = {
  base_url: "https://www.micuapi.ai",
  image2_model: "gpt-image-2",
  grok_model: "grok-imagine-image-lite",
  grok_size_mode: "contain",
  gallery_dir: null,
  use_shell_proxy: false,
  response_format: "auto",
  allow_fallback: true,
  trusted_download_hosts: ["oss.filenest.top"],
  allow_fake_ip_download: true,
  image2_verification: "unverified",
  grok_verification: "unverified",
  image2_key_configured: false,
  grok_key_configured: false,
};

function verificationLabel(status: string, configured: boolean) {
  if (!configured) return "未配置";
  return status === "verified" ? "已验证" : "未验证";
}

export default function Settings({ isSetup, onClose, onSaved }: Props) {
  const [loaded, setLoaded] = useState<PublicConfig>(EMPTY_CONFIG);
  const [baseUrl, setBaseUrl] = useState(EMPTY_CONFIG.base_url);
  const [image2Model, setImage2Model] = useState(EMPTY_CONFIG.image2_model);
  const [grokModel, setGrokModel] = useState(EMPTY_CONFIG.grok_model);
  const [grokSizeMode, setGrokSizeMode] = useState<PublicConfig["grok_size_mode"]>("contain");
  const [galleryDir, setGalleryDir] = useState<string | null>(null);
  const [image2Key, setImage2Key] = useState("");
  const [grokKey, setGrokKey] = useState("");
  const [deleteImage2Key, setDeleteImage2Key] = useState(false);
  const [deleteGrokKey, setDeleteGrokKey] = useState(false);
  const [image2Verification, setImage2Verification] = useState("unverified");
  const [grokVerification, setGrokVerification] = useState("unverified");
  const [useShellProxy, setUseShellProxy] = useState(false);
  const [responseFormat, setResponseFormat] = useState<PublicConfig["response_format"]>("auto");
  const [allowFallback, setAllowFallback] = useState(true);
  const [trustedHosts, setTrustedHosts] = useState("oss.filenest.top");
  const [allowFakeIp, setAllowFakeIp] = useState(true);
  const [themePreference, setThemePreference] = useState<ThemePreference>(() => getPreference());
  const [accentPreference, setAccentPreference] = useState<AccentPreference>(() => getAccentPreference());
  const [testing, setTesting] = useState<Channel | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    let ignore = false;
    invoke<PublicConfig>("get_config")
      .then(config => {
        if (ignore) return;
        setLoaded(config);
        setBaseUrl(config.base_url);
        setImage2Model(config.image2_model);
        setGrokModel(config.grok_model);
        setGrokSizeMode(config.grok_size_mode);
        setGalleryDir(config.gallery_dir);
        setImage2Verification(config.image2_verification);
        setGrokVerification(config.grok_verification);
        setUseShellProxy(config.use_shell_proxy);
        setResponseFormat(config.response_format);
        setAllowFallback(config.allow_fallback);
        setTrustedHosts(config.trusted_download_hosts.join(", "));
        setAllowFakeIp(config.allow_fake_ip_download);
      })
      .catch(fetchError => { if (!ignore) setError(`读取设置失败: ${String(fetchError)}`); })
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

  const chooseGallery = async () => {
    try {
      const selected = await open({ directory: true });
      if (selected && !Array.isArray(selected)) setGalleryDir(selected);
    } catch (pickError) {
      setError(`选择目录失败: ${String(pickError)}`);
    }
  };

  const testConnection = async (channel: Channel, quiet = false) => {
    setTesting(channel);
    setError("");
    setMessage("");
    try {
      const result = await invoke<ChannelTestResult>("test_channel", {
        channel,
        keyOverride: channel === "image2" ? image2Key || null : grokKey || null,
        baseUrl,
      });
      if (channel === "image2") setImage2Verification("verified");
      else setGrokVerification("verified");
      if (!quiet) setMessage(`${channel === "image2" ? "Image2" : "Grok"}: ${result.message}`);
      return true;
    } catch (testError) {
      const detail = String(testError);
      if (!quiet) setError(detail);
      throw new Error(detail);
    } finally {
      setTesting(null);
    }
  };

  const acceptUnverified = (detail: string) => confirm(`${detail}\n\n仍要保存为未验证配置吗？`);

  const validateChangedCredentials = async () => {
    let nextImage2Verification = image2Verification;
    let nextGrokVerification = grokVerification;
    const image2Changed = Boolean(image2Key) || baseUrl !== loaded.base_url;
    if (!deleteImage2Key && image2Changed) {
      try {
        await testConnection("image2", true);
        nextImage2Verification = "verified";
      } catch (testError) {
        const detail = String(testError);
        if (/凭据无效|分组|看不到/.test(detail) || !acceptUnverified(detail)) throw testError;
        setImage2Verification("unverified");
        nextImage2Verification = "unverified";
      }
    }
    const grokConfigured = Boolean(grokKey) || loaded.grok_key_configured;
    const grokChanged = Boolean(grokKey) || (baseUrl !== loaded.base_url && grokConfigured);
    if (!deleteGrokKey && grokChanged) {
      try {
        await testConnection("grok", true);
        nextGrokVerification = "verified";
      } catch (testError) {
        const detail = String(testError);
        if (/凭据无效|分组|看不到/.test(detail) || !acceptUnverified(detail)) throw testError;
        setGrokVerification("unverified");
        nextGrokVerification = "unverified";
      }
    }
    return { image2: nextImage2Verification, grok: nextGrokVerification };
  };

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault();
    if (!baseUrl.trim()) return setError("Base URL 不能为空");
    if (!deleteImage2Key && !loaded.image2_key_configured && !image2Key.trim()) return setError("首次设置必须填写 Image2 Key");
    setSaving(true);
    setError("");
    setMessage("");
    try {
      const verification = await validateChangedCredentials();
      await invoke<PublicConfig>("save_config", {
        request: {
          base_url: baseUrl.trim(),
          image2_model: image2Model.trim(),
          grok_model: grokModel.trim(),
          grok_size_mode: grokSizeMode,
          gallery_dir: galleryDir,
          use_shell_proxy: useShellProxy,
          response_format: responseFormat,
          allow_fallback: allowFallback,
          trusted_download_hosts: trustedHosts.split(",").map(host => host.trim()).filter(Boolean),
          allow_fake_ip_download: allowFakeIp,
          image2_verification: verification.image2,
          grok_verification: verification.grok,
          image2_key: image2Key.trim() || null,
          grok_key: grokKey.trim() || null,
          delete_image2_key: deleteImage2Key,
          delete_grok_key: deleteGrokKey,
        },
      });
      await onSaved();
    } catch (saveError) {
      setError(`保存失败: ${String(saveError)}`);
    } finally {
      setSaving(false);
    }
  };

  const setTheme = (next: ThemePreference) => {
    setThemePreference(next);
    changePreference(next);
  };

  const setAccent = (next: AccentPreference) => {
    setAccentPreference(next);
    changeAccentPreference(next);
  };

  const content = (
    <section className={isSetup ? "settings-setup" : "settings-modal"} role="dialog" aria-modal="true" aria-labelledby="settings-title">
      <header className="settings-header">
        <div><h2 id="settings-title">{isSetup ? "连接图像服务" : "设置"}</h2>{isSetup && <p>Image2 通道</p>}</div>
        {!isSetup && <button type="button" className="settings-close" onClick={onClose} aria-label="关闭设置" title="关闭">×</button>}
      </header>

      {loading ? <div className="settings-status"><span className="loading-spinner loading-spinner-small" /><p>正在读取设置...</p></div> : (
        <form className="settings-form" onSubmit={event => void handleSubmit(event)}>
          <div className="settings-grid">
            <div className="settings-column">
          <fieldset className="settings-section">
            <legend>服务</legend>
            <label><span>Base URL</span><input value={baseUrl} onChange={event => { setBaseUrl(event.target.value); setImage2Verification("unverified"); setGrokVerification("unverified"); }} placeholder="https://www.micuapi.ai" /></label>
            <label><span>Image2 模型</span><input value={image2Model} onChange={event => setImage2Model(event.target.value)} /></label>
            <label><span>Grok 模型</span><input value={grokModel} onChange={event => setGrokModel(event.target.value)} /></label>
          </fieldset>

          <fieldset className="settings-section credential-section">
            <legend>凭据</legend>
            <label>
              <span>Image2 Key <small className={`verification ${image2Verification}`}>{verificationLabel(image2Verification, loaded.image2_key_configured || Boolean(image2Key))}</small></span>
              <div className="credential-row"><input type="password" value={image2Key} onChange={event => { setImage2Key(event.target.value); setDeleteImage2Key(false); setImage2Verification("unverified"); }} placeholder={loaded.image2_key_configured ? "留空则不修改" : "sk-..."} autoComplete="new-password" autoFocus={isSetup} /><button type="button" onClick={() => void testConnection("image2")} disabled={testing !== null || deleteImage2Key}>{testing === "image2" ? "测试中" : "测试"}</button>{loaded.image2_key_configured && <button type="button" className="danger-text" onClick={() => { setDeleteImage2Key(!deleteImage2Key); setImage2Key(""); }}>{deleteImage2Key ? "撤销删除" : "删除"}</button>}</div>
            </label>
            <label>
              <span>Grok Key <small className={`verification ${grokVerification}`}>{verificationLabel(grokVerification, loaded.grok_key_configured || Boolean(grokKey))}</small></span>
              <div className="credential-row"><input type="password" value={grokKey} onChange={event => { setGrokKey(event.target.value); setDeleteGrokKey(false); setGrokVerification("unverified"); }} placeholder={loaded.grok_key_configured ? "留空则不修改" : "sk-..."} autoComplete="new-password" /><button type="button" onClick={() => void testConnection("grok")} disabled={testing !== null || (!grokKey && !loaded.grok_key_configured) || deleteGrokKey}>{testing === "grok" ? "测试中" : "测试"}</button>{loaded.grok_key_configured && <button type="button" className="danger-text" onClick={() => { setDeleteGrokKey(!deleteGrokKey); setGrokKey(""); }}>{deleteGrokKey ? "撤销删除" : "删除"}</button>}</div>
            </label>
          </fieldset>
            </div>

            <div className="settings-column">
          <fieldset className="settings-section">
            <legend>文件与网络</legend>
            <label><span>图库目录</span><div className="dir-picker"><span className="dir-path">{galleryDir || "未设置"}</span><button type="button" onClick={() => void chooseGallery()}>选择</button></div></label>
            <label><span>Grok 尺寸处理</span><select value={grokSizeMode} onChange={event => setGrokSizeMode(event.target.value as PublicConfig["grok_size_mode"])}><option value="contain">完整适配</option><option value="cover">居中裁切</option><option value="stretch">拉伸</option><option value="backend">保留后端尺寸</option></select></label>
            <label><span>响应策略</span><select value={responseFormat} onChange={event => setResponseFormat(event.target.value as PublicConfig["response_format"])}><option value="auto">URL 优先</option><option value="url">仅 URL</option><option value="b64_json">仅 base64</option></select></label>
            <label><span>可信 CDN</span><input value={trustedHosts} onChange={event => setTrustedHosts(event.target.value)} placeholder="oss.filenest.top" /></label>
            <label className="checkbox-label"><input type="checkbox" checked={useShellProxy} onChange={event => setUseShellProxy(event.target.checked)} />使用系统或环境代理</label>
            <label className="checkbox-label"><input type="checkbox" checked={allowFakeIp} onChange={event => setAllowFakeIp(event.target.checked)} />可信 CDN 允许 fake-ip</label>
            <label className="checkbox-label"><input type="checkbox" checked={allowFallback} onChange={event => setAllowFallback(event.target.checked)} />失败时允许降级</label>
          </fieldset>
            </div>

            <div className="settings-column settings-appearance-column">
          <fieldset className="theme-field"><legend>主题 <span>立即生效</span></legend><div className="theme-options">{(["light", "dark", "auto"] as ThemePreference[]).map(item => <label className="theme-option" key={item}><input type="radio" name="theme" checked={themePreference === item} onChange={() => setTheme(item)} /><span>{item === "light" ? "浅色" : item === "dark" ? "深色" : "跟随系统"}</span></label>)}</div></fieldset>

          <fieldset className="accent-field">
            <legend>主色调 <span>立即生效</span></legend>
            <div className="accent-options">
              {ACCENT_OPTIONS.map(option => (
                <label className="accent-option" key={option.value}>
                  <input
                    className="sr-only"
                    type="radio"
                    name="accent"
                    checked={accentPreference === option.value}
                    onChange={() => setAccent(option.value)}
                  />
                  <span className={`accent-swatch accent-swatch-${option.value}`} aria-hidden="true" />
                  <span>{option.label}</span>
                </label>
              ))}
            </div>
          </fieldset>
            </div>
          </div>

          {message && <div className="settings-message" role="status">{message}</div>}
          {error && <div className="error" role="alert">{error}</div>}
          <div className="settings-actions">{!isSetup && <button type="button" className="settings-cancel" onClick={onClose} disabled={saving}>关闭</button>}<button type="submit" className="primary" disabled={saving}>{saving ? "正在保存..." : "保存设置"}</button></div>
        </form>
      )}
    </section>
  );

  if (isSetup) return <div className="settings-overlay">{content}</div>;
  return <div className="settings-modal-backdrop" onMouseDown={event => { if (event.target === event.currentTarget && !saving) onClose(); }}>{content}</div>;
}
