mod config;
mod gallery;

use base64::Engine;
use reqwest::multipart;
use serde::Serialize;
use std::time::Duration;

const API_KEY: &str = "sk-uzyRSGDC8WXO0bmQads4tSOX2SWuCRUCbdf3pVcWrGC8GZFb";
const BASE_URL: &str = "https://www.packyapi.com/v1";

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
    let client = http_client()?;
    let mut body = serde_json::json!({
        "model": "gpt-image-2",
        "prompt": prompt,
        "response_format": "b64_json",
        "output_format": output_format
    });
    if let Some(size) = ratio_to_size(ratio) {
        body["size"] = serde_json::Value::String(size.to_string());
    }
    if quality != "auto" {
        body["quality"] = serde_json::Value::String(quality);
    }
    if output_format == "jpeg" && output_compression > 0 {
        body["output_compression"] = serde_json::Value::Number(output_compression.into());
    }
    if moderation != "auto" {
        body["moderation"] = serde_json::Value::String(moderation);
    }

    let resp = client
        .post(format!("{}/images/generations", BASE_URL))
        .header("Authorization", format!("Bearer {}", API_KEY))
        .json(&body)
        .send()
        .await
        .map_err(|e| classify_error(None, &e.to_string()))?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| classify_error(None, &e.to_string()))?;
    if !status.is_success() {
        return Err(classify_error(Some(status.as_u16()), &text));
    }

    parse_image_response(&text)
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
    let client = http_client()?;

    let fmt = output_format;
    let mut form = multipart::Form::new()
        .text("model", "gpt-image-2")
        .text("prompt", prompt)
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
        .post(format!("{}/images/edits", BASE_URL))
        .header("Authorization", format!("Bearer {}", API_KEY))
        .multipart(form)
        .send()
        .await
        .map_err(|e| classify_error(None, &e.to_string()))?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| classify_error(None, &e.to_string()))?;
    if !status.is_success() {
        return Err(classify_error(Some(status.as_u16()), &text));
    }

    parse_image_response(&text)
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
        .invoke_handler(tauri::generate_handler![generate_image, edit_image])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
