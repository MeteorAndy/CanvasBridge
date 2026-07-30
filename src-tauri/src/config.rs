use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const STORAGE_ID: &str = "io.canvasbridge.desktop";
const LEGACY_STORAGE_ID: &str = "com.gptimage2.app";
const IMAGE2_CREDENTIAL: &str = "image2-api-key";
const GROK_CREDENTIAL: &str = "grok-api-key";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Image2,
    Grok,
}

impl Channel {
    fn credential_name(self) -> &'static str {
        match self {
            Self::Image2 => IMAGE2_CREDENTIAL,
            Self::Grok => GROK_CREDENTIAL,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default = "default_image2_model", alias = "model")]
    pub image2_model: String,
    #[serde(default = "default_grok_model")]
    pub grok_model: String,
    #[serde(default = "default_grok_size_mode")]
    pub grok_size_mode: String,
    #[serde(default = "default_gallery_dir")]
    pub gallery_dir: Option<String>,
    #[serde(default)]
    pub use_shell_proxy: bool,
    #[serde(default = "default_response_format")]
    pub response_format: String,
    #[serde(default = "default_true")]
    pub allow_fallback: bool,
    #[serde(default = "default_trusted_hosts")]
    pub trusted_download_hosts: Vec<String>,
    #[serde(default = "default_true")]
    pub allow_fake_ip_download: bool,
    #[serde(default = "default_verification")]
    pub image2_verification: String,
    #[serde(default = "default_verification")]
    pub grok_verification: String,
    #[serde(default, rename = "api_key", skip_serializing)]
    legacy_api_key: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            base_url: default_base_url(),
            image2_model: default_image2_model(),
            grok_model: default_grok_model(),
            grok_size_mode: default_grok_size_mode(),
            gallery_dir: default_gallery_dir(),
            use_shell_proxy: false,
            response_format: default_response_format(),
            allow_fallback: true,
            trusted_download_hosts: default_trusted_hosts(),
            allow_fake_ip_download: true,
            image2_verification: default_verification(),
            grok_verification: default_verification(),
            legacy_api_key: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicConfig {
    pub base_url: String,
    pub image2_model: String,
    pub grok_model: String,
    pub grok_size_mode: String,
    pub gallery_dir: Option<String>,
    pub use_shell_proxy: bool,
    pub response_format: String,
    pub allow_fallback: bool,
    pub trusted_download_hosts: Vec<String>,
    pub allow_fake_ip_download: bool,
    pub image2_verification: String,
    pub grok_verification: String,
    pub image2_key_configured: bool,
    pub grok_key_configured: bool,
}

#[derive(Debug, Deserialize)]
pub struct ConfigUpdate {
    pub base_url: String,
    pub image2_model: String,
    pub grok_model: String,
    pub grok_size_mode: String,
    pub gallery_dir: Option<String>,
    pub use_shell_proxy: bool,
    pub response_format: String,
    pub allow_fallback: bool,
    #[serde(default)]
    pub trusted_download_hosts: Vec<String>,
    pub allow_fake_ip_download: bool,
    pub image2_verification: String,
    pub grok_verification: String,
    pub image2_key: Option<String>,
    pub grok_key: Option<String>,
    #[serde(default)]
    pub delete_image2_key: bool,
    #[serde(default)]
    pub delete_grok_key: bool,
}

fn default_base_url() -> String {
    "https://www.micuapi.ai".into()
}

fn default_image2_model() -> String {
    "gpt-image-2".into()
}

fn default_grok_model() -> String {
    "grok-imagine-image-lite".into()
}

fn default_grok_size_mode() -> String {
    "contain".into()
}

fn default_response_format() -> String {
    "auto".into()
}

fn default_true() -> bool {
    true
}

fn default_verification() -> String {
    "unverified".into()
}

fn default_trusted_hosts() -> Vec<String> {
    vec!["oss.filenest.top".into()]
}

pub fn default_gallery_path() -> PathBuf {
    dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .unwrap_or_else(std::env::temp_dir)
        .join("CanvasBridge")
}

fn default_gallery_dir() -> Option<String> {
    Some(default_gallery_path().to_string_lossy().into_owned())
}

fn validate_base_url(value: &str) -> Result<String, String> {
    let value = value.trim().trim_end_matches('/');
    let parsed = reqwest::Url::parse(value).map_err(|_| "Base URL 格式无效")?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err("Base URL 必须是有效的 HTTP/HTTPS 地址".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Base URL 不得包含用户名或密码".into());
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err("Base URL 不得包含查询参数或片段".into());
    }
    Ok(value.into())
}

fn config_path() -> Result<PathBuf, String> {
    let root = dirs::config_dir().ok_or("无法定位系统配置目录")?;
    let dir = root.join(STORAGE_ID);
    fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {e}"))?;
    let path = dir.join("config.json");
    if !path.exists() {
        let legacy_path = root.join(LEGACY_STORAGE_ID).join("config.json");
        if legacy_path.exists() {
            fs::copy(legacy_path, &path).map_err(|e| format!("迁移旧版配置失败: {e}"))?;
        }
    }
    Ok(path)
}

fn credential_entry(service: &str, channel: Channel) -> Result<keyring::Entry, String> {
    keyring::Entry::new(service, channel.credential_name())
        .map_err(|e| format!("访问系统凭据库失败: {e}"))
}

pub fn read_credential(channel: Channel) -> Result<Option<String>, String> {
    match credential_entry(STORAGE_ID, channel)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) | Err(keyring::Error::NoEntry) => {
            match credential_entry(LEGACY_STORAGE_ID, channel)?.get_password() {
                Ok(value) if !value.trim().is_empty() => {
                    let _ = credential_entry(STORAGE_ID, channel)?.set_password(&value);
                    Ok(Some(value))
                }
                Ok(_) | Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(format!("读取旧版系统凭据失败: {e}")),
            }
        }
        Err(e) => Err(format!("读取系统凭据失败: {e}")),
    }
}

pub fn write_credential(channel: Channel, value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty() {
        return Err("API Key 不能为空".into());
    }
    credential_entry(STORAGE_ID, channel)?
        .set_password(value)
        .map_err(|e| format!("保存系统凭据失败: {e}"))
}

pub fn delete_credential(channel: Channel) -> Result<(), String> {
    for service in [STORAGE_ID, LEGACY_STORAGE_ID] {
        match credential_entry(service, channel)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(format!("删除系统凭据失败: {e}")),
        }
    }
    Ok(())
}

pub fn read_config() -> Result<AppConfig, String> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(AppConfig::default());
    }

    let data = fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {e}"))?;
    let data = data.trim_start_matches('\u{feff}');
    if data.trim().is_empty() {
        return Ok(AppConfig::default());
    }

    let mut config: AppConfig =
        serde_json::from_str(data).map_err(|e| format!("解析配置失败: {e}"))?;
    if !config.legacy_api_key.trim().is_empty() {
        if read_credential(Channel::Image2)?.is_none() {
            write_credential(Channel::Image2, &config.legacy_api_key)?;
        }
        config.legacy_api_key.clear();
        write_config(&config)?;
    }
    Ok(config)
}

pub fn write_config(config: &AppConfig) -> Result<(), String> {
    let path = config_path()?;
    let data = serde_json::to_string_pretty(config).map_err(|e| format!("序列化配置失败: {e}"))?;
    fs::write(path, data).map_err(|e| format!("写入配置失败: {e}"))
}

pub fn public_config(config: AppConfig) -> Result<PublicConfig, String> {
    Ok(PublicConfig {
        base_url: config.base_url,
        image2_model: config.image2_model,
        grok_model: config.grok_model,
        grok_size_mode: config.grok_size_mode,
        gallery_dir: config.gallery_dir,
        use_shell_proxy: config.use_shell_proxy,
        response_format: config.response_format,
        allow_fallback: config.allow_fallback,
        trusted_download_hosts: config.trusted_download_hosts,
        allow_fake_ip_download: config.allow_fake_ip_download,
        image2_verification: config.image2_verification,
        grok_verification: config.grok_verification,
        image2_key_configured: read_credential(Channel::Image2)?.is_some(),
        grok_key_configured: read_credential(Channel::Grok)?.is_some(),
    })
}

pub fn apply_update(update: ConfigUpdate) -> Result<PublicConfig, String> {
    if !matches!(
        update.grok_size_mode.as_str(),
        "contain" | "cover" | "stretch" | "backend"
    ) {
        return Err("Grok 尺寸策略无效".into());
    }
    if !matches!(update.response_format.as_str(), "auto" | "url" | "b64_json") {
        return Err("响应格式策略无效".into());
    }
    let base_url = validate_base_url(&update.base_url)?;
    let image2_model = update.image2_model.trim();
    let grok_model = update.grok_model.trim();
    if image2_model.is_empty() || grok_model.is_empty() {
        return Err("Image2 与 Grok 模型名不能为空".into());
    }

    if update.delete_image2_key {
        delete_credential(Channel::Image2)?;
    } else if let Some(value) = update
        .image2_key
        .as_deref()
        .filter(|v| !v.trim().is_empty())
    {
        write_credential(Channel::Image2, value)?;
    }
    if update.delete_grok_key {
        delete_credential(Channel::Grok)?;
    } else if let Some(value) = update.grok_key.as_deref().filter(|v| !v.trim().is_empty()) {
        write_credential(Channel::Grok, value)?;
    }

    let config = AppConfig {
        base_url,
        image2_model: image2_model.into(),
        grok_model: grok_model.into(),
        grok_size_mode: update.grok_size_mode,
        gallery_dir: update
            .gallery_dir
            .filter(|path| !path.trim().is_empty())
            .or_else(default_gallery_dir),
        use_shell_proxy: update.use_shell_proxy,
        response_format: update.response_format,
        allow_fallback: update.allow_fallback,
        trusted_download_hosts: update
            .trusted_download_hosts
            .into_iter()
            .map(|host| host.trim().to_lowercase())
            .filter(|host| !host.is_empty())
            .collect(),
        allow_fake_ip_download: update.allow_fake_ip_download,
        image2_verification: update.image2_verification,
        grok_verification: update.grok_verification,
        legacy_api_key: String::new(),
    };
    write_config(&config)?;
    public_config(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_model_alias_migrates() {
        let cfg: AppConfig =
            serde_json::from_str(r#"{"base_url":"https://example.test/v1","model":"old-model"}"#)
                .unwrap();
        assert_eq!(cfg.image2_model, "old-model");
        assert_eq!(cfg.grok_model, "grok-imagine-image-lite");
        assert!(cfg.allow_fallback);
    }

    #[test]
    fn secrets_are_never_serialized() {
        let cfg = AppConfig {
            legacy_api_key: "sk-secret".into(),
            ..AppConfig::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(!json.contains("sk-secret"));
        assert!(!json.contains("legacy_api_key"));
    }

    #[test]
    fn validates_structured_base_urls() {
        assert_eq!(
            validate_base_url("https://example.test/openai/v1/").unwrap(),
            "https://example.test/openai/v1"
        );
        assert!(validate_base_url("ftp://example.test").is_err());
        assert!(validate_base_url("https://user@example.test").is_err());
        assert!(validate_base_url("https://example.test?token=secret").is_err());
    }
}
