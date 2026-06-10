use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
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

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: default_base_url(),
            model: default_model(),
            gallery_dir: None,
        }
    }
}

fn default_base_url() -> String {
    "https://api.openai.com/v1".into()
}

fn default_model() -> String {
    "gpt-image-2".into()
}

fn config_path() -> Result<PathBuf, String> {
    let dir = dirs::config_dir()
        .ok_or("Unable to locate config directory")?
        .join("com.gptimage2.app");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config directory: {e}"))?;
    Ok(dir.join("config.json"))
}

pub fn read_config() -> Result<AppConfig, String> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(AppConfig::default());
    }

    let data = fs::read_to_string(&path).map_err(|e| format!("Failed to read config: {e}"))?;
    let data = data.trim_start_matches('\u{feff}');
    if data.trim().is_empty() {
        return Ok(AppConfig::default());
    }

    serde_json::from_str(data).map_err(|e| format!("Failed to parse config: {e}"))
}

pub fn write_config(config: &AppConfig) -> Result<(), String> {
    let path = config_path()?;
    let data =
        serde_json::to_string_pretty(config).map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(&path, data).map_err(|e| format!("Failed to write config: {e}"))
}

pub fn has_api_key() -> Result<bool, String> {
    let config = read_config()?;
    Ok(!config.api_key.is_empty())
}
