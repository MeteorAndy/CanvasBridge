mod config;
mod gallery;

use base64::Engine;
use reqwest::multipart;
use serde::Serialize;
use std::time::Duration;

fn ratio_to_size(idx: i32) -> Option<&'static str> {
    match idx {
        1 => Some("2880x2880"),
        2 => Some("1536x1024"),
        3 => Some("1024x1536"),
        4 => Some("3840x2160"),
        5 => Some("2160x3840"),
        _ => None,
    }
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(300))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())
}

fn classify_error(status: Option<u16>, body: &str) -> String {
    if status == Some(524) {
        return "提示词被拦截（HTTP 524），请修改后重试".into();
    }
    let lower = body.to_lowercase();
    if lower.contains("timeout") || lower.contains("timed out") {
        format!("生成超时，请稍后重试\n原始错误: {}", body)
    } else if lower.contains("rate_limit") || lower.contains("429") {
        format!("请求太频繁，请稍等片刻再试\n原始错误: {}", body)
    } else if lower.contains("content_policy") || lower.contains("safety") {
        format!("提示词包含不允许的内容，请修改后重试\n原始错误: {}", body)
    } else if let Some(code) = status {
        format!("API错误({}): {}", code, body)
    } else {
        format!("请求失败: {}", body)
    }
}

#[derive(Serialize, Clone)]
pub struct ImageResult {
    pub base64: String,
    pub revised_prompt: Option<String>,
    pub gallery_warning: Option<String>,
}

#[tauri::command]
async fn get_config() -> Result<config::AppConfig, String> {
    config::read_config()
}

#[tauri::command]
async fn save_config(api_key: String, base_url: String, model: String) -> Result<(), String> {
    let mut cfg = config::read_config().unwrap_or_default();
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

#[tauri::command]
async fn gallery_toggle_favorite(id: String) -> Result<bool, String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    gallery::toggle_favorite(&dir, &id)
}

#[tauri::command]
async fn gallery_delete_batch(ids: Vec<String>) -> Result<u32, String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    gallery::delete_batch(&dir, &ids)
}

#[tauri::command]
async fn gallery_open_in_explorer(id: String) -> Result<(), String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    let index = gallery::read_index(&dir)?;
    let item = index.items.iter().find(|i| i.id == id)
        .ok_or("未找到项目")?;
    let path = std::path::Path::new(&dir).join(&item.filename);
    opener::reveal(&path).map_err(|e| format!("打开文件位置失败: {e}"))
}

#[tauri::command]
async fn gallery_copy_to_clipboard(id: String) -> Result<(), String> {
    let cfg = config::read_config()?;
    let dir = cfg.gallery_dir.ok_or("图库目录未设置")?;
    let index = gallery::read_index(&dir)?;
    let item = index.items.iter().find(|i| i.id == id)
        .ok_or("未找到项目")?;
    let path = std::path::Path::new(&dir).join(&item.filename);
    let bytes = std::fs::read(&path)
        .map_err(|e| format!("读取图片失败: {e}"))?;
    let img = image::load_from_memory(&bytes)
        .map_err(|e| format!("解码图片失败: {e}"))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    let img_data = arboard::ImageData {
        width: w,
        height: h,
        bytes: std::borrow::Cow::Owned(rgba.into_raw()),
    };
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|e| format!("无法访问剪贴板: {e}"))?;
    clipboard.set_image(img_data)
        .map_err(|e| format!("复制到剪贴板失败: {e}"))
}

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
        favorite: false,
    });
    gallery::write_index(dir, &index)
}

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
    if let Some(size) = ratio_to_size(ratio) {
        body["size"] = serde_json::Value::String(size.to_string());
    }
    if quality != "auto" {
        body["quality"] = serde_json::Value::String(quality.clone());
    }
    if output_format == "jpeg" && output_compression > 0 {
        body["output_compression"] = serde_json::Value::Number(output_compression.into());
    }
    if moderation != "auto" {
        body["moderation"] = serde_json::Value::String(moderation.clone());
    }

    let resp = client
        .post(format!("{}/images/generations", cfg.base_url))
        .header("Authorization", format!("Bearer {}", cfg.api_key))
        .json(&body)
        .send()
        .await
        .map_err(|e| classify_error(None, &e.to_string()))?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| classify_error(None, &e.to_string()))?;
    if !status.is_success() {
        return Err(classify_error(Some(status.as_u16()), &text));
    }

    let mut result = parse_image_response(&text)?;

    result.gallery_warning = match cfg.gallery_dir {
        Some(ref dir) => {
            let params = gallery::GalleryParams {
                ratio,
                quality: quality.clone(),
                format: output_format.clone(),
                moderation: moderation.clone(),
            };
            auto_save_to_gallery(dir, &result, &prompt, "generate", &params).err()
        }
        None => Some("图库目录未设置，图片未保存到图库".into()),
    };

    Ok(result)
}

#[tauri::command]
async fn edit_image(
    images: Vec<String>,
    prompt: String,
    ratio: i32,
    quality: String,
    output_format: String,
    output_compression: i32,
    moderation: String,
    input_fidelity: bool,
) -> Result<ImageResult, String> {
    if images.is_empty() {
        return Err("请至少上传一张图片".into());
    }
    let cfg = config::read_config()?;
    if cfg.api_key.is_empty() {
        return Err("请先配置 API Key".into());
    }
    let client = http_client()?;

    let fmt = output_format;
    let mut form = multipart::Form::new()
        .text("model", cfg.model.clone())
        .text("prompt", prompt.clone())
        .text("response_format", "b64_json")
        .text("output_format", fmt.clone());

    if let Some(size) = ratio_to_size(ratio) {
        form = form.text("size", size.to_string());
    }
    if quality != "auto" {
        form = form.text("quality", quality.clone());
    }
    if fmt == "jpeg" && output_compression > 0 {
        form = form.text("output_compression", output_compression.to_string());
    }
    if moderation != "auto" {
        form = form.text("moderation", moderation.clone());
    }
    if input_fidelity {
        form = form.text("input_fidelity", "high");
    }

    for (i, img_b64) in images.iter().enumerate() {
        let raw = img_b64.split(',').last().unwrap_or(img_b64);
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(raw)
            .map_err(|e| format!("图片{}解码失败: {}", i + 1, e))?;
        let part = multipart::Part::bytes(bytes)
            .file_name(format!("image{}.png", i))
            .mime_str("image/png")
            .unwrap();
        form = form.part("image", part);
    }

    let resp = client
        .post(format!("{}/images/edits", cfg.base_url))
        .header("Authorization", format!("Bearer {}", cfg.api_key))
        .multipart(form)
        .send()
        .await
        .map_err(|e| classify_error(None, &e.to_string()))?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| classify_error(None, &e.to_string()))?;
    if !status.is_success() {
        return Err(classify_error(Some(status.as_u16()), &text));
    }

    let mut result = parse_image_response(&text)?;

    result.gallery_warning = match cfg.gallery_dir {
        Some(ref dir) => {
            let params = gallery::GalleryParams {
                ratio,
                quality: quality.clone(),
                format: fmt.clone(),
                moderation: moderation.clone(),
            };
            auto_save_to_gallery(dir, &result, &prompt, "edit", &params).err()
        }
        None => Some("图库目录未设置，图片未保存到图库".into()),
    };

    Ok(result)
}

fn parse_image_response(text: &str) -> Result<ImageResult, String> {
    let json: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("解析失败: {}", e))?;
    let data = json["data"][0].as_object().ok_or("响应格式异常")?;
    let b64 = data
        .get("b64_json")
        .and_then(|v| v.as_str())
        .ok_or("未找到图片数据")?;
    let revised = data.get("revised_prompt").and_then(|v| v.as_str()).map(String::from);
    Ok(ImageResult {
        base64: b64.to_string(),
        revised_prompt: revised,
        gallery_warning: None,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            generate_image, edit_image,
            get_config, save_config, has_config,
            get_history, delete_history_item, set_gallery_dir,
            gallery_toggle_favorite, gallery_delete_batch,
            gallery_open_in_explorer, gallery_copy_to_clipboard
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
