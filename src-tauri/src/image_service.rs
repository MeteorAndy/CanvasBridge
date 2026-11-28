use crate::{
    config::{self, AppConfig, Channel},
    gallery, image_io,
    image_protocol::{self, ImageProtocol},
};
use base64::Engine;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeSet, HashSet},
    fs::{File, OpenOptions},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

const CANCELLED: &str = "任务已取消";
const RETRYABLE: &[u16] = &[
    0, 408, 409, 425, 429, 500, 502, 503, 504, 520, 521, 522, 523, 524, 525, 527,
];
const FALLBACK: &[u16] = &[
    0, 408, 500, 502, 503, 504, 520, 521, 522, 523, 524, 525, 527,
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Workflow {
    Generate,
    Edit,
    BatchEdit,
    MultiReference,
}

impl Workflow {
    fn as_str(self) -> &'static str {
        match self {
            Self::Generate => "generate",
            Self::Edit => "edit",
            Self::BatchEdit => "batch_edit",
            Self::MultiReference => "multi_reference",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageJobRequest {
    pub workflow: Workflow,
    pub channel: Channel,
    pub prompt: String,
    #[serde(default)]
    pub input_paths: Vec<String>,
    #[serde(default)]
    pub mask_path: Option<String>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default = "default_count")]
    pub count: u8,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub model_quality: Option<String>,
    #[serde(default = "default_output_format")]
    pub output_format: String,
    #[serde(default = "default_encoding_quality")]
    pub encoding_quality: u8,
    #[serde(default)]
    pub moderation: Option<String>,
    #[serde(default)]
    pub input_fidelity: bool,
    #[serde(default)]
    pub allow_fallback: Option<bool>,
}

fn default_count() -> u8 {
    1
}
fn default_output_format() -> String {
    "auto".into()
}
fn default_encoding_quality() -> u8 {
    80
}

#[derive(Debug, Clone, Serialize)]
pub struct SavedResult {
    pub id: String,
    pub job_id: String,
    pub path: String,
    pub filename: String,
    pub format: String,
    pub requested_size: String,
    pub actual_size: String,
    pub size_bytes: u64,
    pub size_honored: bool,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobItemOutcome {
    pub index: usize,
    pub input_path: Option<String>,
    pub status: String,
    pub result: Option<SavedResult>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageJobResponse {
    pub job_id: String,
    pub status: String,
    pub workflow: Workflow,
    pub channel: Channel,
    pub model: String,
    pub requested_size: String,
    pub duration_ms: u64,
    pub items: Vec<JobItemOutcome>,
    pub notes: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JobProgress {
    pub job_id: String,
    pub completed: usize,
    pub total: usize,
    pub message: String,
}

struct ActiveJob {
    id: String,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct JobManager {
    active: Mutex<Option<ActiveJob>>,
}

impl JobManager {
    pub fn begin(&self, id: &str) -> Result<Arc<AtomicBool>, String> {
        let mut active = self.active.lock().map_err(|_| "任务状态锁已损坏")?;
        if active.is_some() {
            return Err("已有图像任务正在运行".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        *active = Some(ActiveJob {
            id: id.into(),
            cancelled: cancelled.clone(),
        });
        Ok(cancelled)
    }

    pub fn finish(&self, id: &str) {
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|job| job.id == id) {
                *active = None;
            }
        }
    }

    pub fn cancel(&self) -> Result<bool, String> {
        let active = self.active.lock().map_err(|_| "任务状态锁已损坏")?;
        if let Some(job) = active.as_ref() {
            job.cancelled.store(true, Ordering::SeqCst);
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

#[derive(Clone)]
struct PreparedJob {
    request: ImageJobRequest,
    config: AppConfig,
    client: reqwest::Client,
    key: String,
    job_id: String,
    gallery_dir: String,
    requested_size: String,
    requested_dimensions: (u32, u32),
    model: String,
    count: usize,
    notes: Vec<String>,
    cancelled: Arc<AtomicBool>,
}

#[derive(Clone)]
struct FilePart {
    field: String,
    filename: String,
    mime: String,
    bytes: Vec<u8>,
}

#[derive(Clone)]
enum RequestBody {
    Json(Value),
    Multipart {
        fields: Vec<(String, String)>,
        files: Vec<FilePart>,
    },
}

#[derive(Clone)]
struct ApiRequest {
    url: String,
    body: RequestBody,
}

struct ApiResponse {
    status: u16,
    text: String,
    retry_after: Option<f64>,
}

#[derive(Clone)]
enum ImagePayload {
    Base64(String),
    Url(String),
}

struct OperationResult {
    saved: Vec<image_io::SavedFile>,
    errors: Vec<String>,
    notes: Vec<String>,
    used_fallback: bool,
    revised_prompt: Option<String>,
}

fn parse_size(size: &str) -> Option<(u32, u32)> {
    let normalized = size.trim().to_lowercase();
    let (width, height) = normalized.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

fn size_tier((width, height): (u32, u32)) -> &'static str {
    match width.max(height) {
        0..=1023 => "small",
        1024..=1599 => "1k",
        1600..=2999 => "2k",
        _ => "4k",
    }
}

fn validate_size(size: &str) -> Result<(u32, u32), String> {
    let (width, height) = parse_size(size).ok_or("尺寸格式必须是 WxH，例如 1024x1024")?;
    if !(256..=4096).contains(&width) || !(256..=4096).contains(&height) {
        return Err("图片边长必须在 256–4096 之间".into());
    }
    if width % 8 != 0 || height % 8 != 0 {
        return Err("图片宽高必须是 8 的倍数".into());
    }
    Ok((width, height))
}

fn validate_gpt_image_2_size((width, height): (u32, u32)) -> Result<(), String> {
    if width % 16 != 0 || height % 16 != 0 {
        return Err("OpenAI GPT Image 2 的宽高必须是 16 的倍数".into());
    }
    if width.max(height) > 3840 || width.max(height) > width.min(height) * 3 {
        return Err("OpenAI GPT Image 2 的最长边为 3840，长短边比例最多为 3:1".into());
    }
    if !(655_360..=8_294_400).contains(&(width * height)) {
        return Err("OpenAI GPT Image 2 要求总像素数在 655,360 至 8,294,400 之间".into());
    }
    Ok(())
}

fn infer_size(prompt: &str) -> (String, String) {
    let lower = prompt.to_lowercase();
    let vertical = ["9:16", "竖屏", "竖版", "vertical", "portrait", "手机壁纸"]
        .iter()
        .any(|key| lower.contains(key));
    let horizontal = [
        "16:9",
        "横屏",
        "横版",
        "landscape",
        "widescreen",
        "壁纸",
        "banner",
        "封面",
    ]
    .iter()
    .any(|key| lower.contains(key));
    if let Some(size) = find_explicit_size(&lower) {
        return (size.clone(), format!("从提示词识别到尺寸 {size}"));
    }
    if ["4k", "uhd", "ultra hd", "超高清"]
        .iter()
        .any(|key| lower.contains(key))
    {
        return if vertical {
            ("2160x3840".into(), "从 4K 与竖屏关键词推断".into())
        } else {
            ("3840x2160".into(), "从 4K 关键词推断为横屏".into())
        };
    }
    if ["2k", "1080p", "full hd", "fhd"]
        .iter()
        .any(|key| lower.contains(key))
    {
        return if vertical {
            ("1152x2048".into(), "从 2K 与竖屏关键词推断".into())
        } else {
            ("2048x1152".into(), "从 2K 关键词推断为横屏".into())
        };
    }
    if ["正方形", "square", "avatar", "头像", "icon", "logo"]
        .iter()
        .any(|key| lower.contains(key))
    {
        return ("1024x1024".into(), "从正方形关键词推断".into());
    }
    if ["poster", "海报", "2:3"]
        .iter()
        .any(|key| lower.contains(key))
    {
        return ("1024x1536".into(), "从海报关键词推断".into());
    }
    if vertical {
        ("1024x1536".into(), "从竖屏关键词推断".into())
    } else if horizontal {
        ("1536x1024".into(), "从横屏关键词推断".into())
    } else {
        ("1024x1024".into(), "未识别尺寸关键词，使用默认值".into())
    }
}

fn find_explicit_size(prompt: &str) -> Option<String> {
    for token in prompt
        .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | ';' | '，' | '；' | '(' | ')'))
    {
        let normalized = token.replace('×', "x");
        let Some((width, height)) = normalized.split_once('x') else {
            continue;
        };
        let (Ok(width), Ok(height)): (Result<u32, _>, Result<u32, _>) =
            (width.parse(), height.parse())
        else {
            continue;
        };
        if (256..=4096).contains(&width) && (256..=4096).contains(&height) {
            let width = ((width + 4) / 8) * 8;
            let height = ((height + 4) / 8) * 8;
            return Some(format!("{width}x{height}"));
        }
    }
    None
}

fn build_client(config: &AppConfig) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("canvasbridge/{}", env!("CARGO_PKG_VERSION")));
    if !config.use_shell_proxy {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))
}

fn prepare(
    mut request: ImageJobRequest,
    config: AppConfig,
    job_id: String,
    cancelled: Arc<AtomicBool>,
) -> Result<PreparedJob, String> {
    request.prompt = request.prompt.trim().to_string();
    if request.prompt.is_empty() || request.prompt.chars().count() > 2000 {
        return Err("提示词长度必须为 1–2000 个字符".into());
    }
    if !matches!(
        request.output_format.as_str(),
        "auto" | "png" | "jpeg" | "webp"
    ) {
        return Err("输出格式无效".into());
    }
    let mut notes = Vec::new();
    let requested_size = match request
        .size
        .as_deref()
        .map(str::trim)
        .filter(|size| !size.is_empty())
    {
        Some(size) if size != "auto" => size.to_lowercase(),
        _ => {
            let (size, reason) = infer_size(&request.prompt);
            notes.push(format!("自动尺寸: {reason}"));
            size
        }
    };
    let dimensions = validate_size(&requested_size)?;
    let tier = size_tier(dimensions);
    let mut count = request.count as usize;
    if !(1..=10).contains(&count) {
        return Err("文生图数量必须为 1–10".into());
    }
    match request.workflow {
        Workflow::Generate => {
            if !request.input_paths.is_empty() || request.mask_path.is_some() {
                return Err("文生图不接受参考图片或蒙版".into());
            }
        }
        Workflow::Edit => {
            if request.input_paths.len() != 1 {
                return Err("单图编辑必须选择 1 张源图片".into());
            }
            count = 1;
        }
        Workflow::BatchEdit => {
            if request.input_paths.is_empty() || request.input_paths.len() > 20 {
                return Err("批量编辑必须选择 1–20 张图片".into());
            }
            if dimensions.0.max(dimensions.1) >= 1600 {
                return Err("批量编辑仅支持 1K；2K 请使用单图编辑".into());
            }
            if request.mask_path.is_some() {
                return Err("批量编辑不支持共享蒙版".into());
            }
            count = request.input_paths.len();
        }
        Workflow::MultiReference => {
            if !(2..=10).contains(&request.input_paths.len()) {
                return Err("多图参考必须选择 2–10 张图片".into());
            }
            if request.mask_path.is_some() {
                return Err("多图参考不支持编辑蒙版".into());
            }
            count = 1;
        }
    }
    let model = selected_model(&request, &config).to_owned();
    if config.protocol == ImageProtocol::OpenAi
        && openai_official(&config.base_url)
        && model.starts_with("gpt-image-2")
    {
        validate_gpt_image_2_size(dimensions)?;
    }
    if config.protocol != ImageProtocol::OpenAi && request.mask_path.is_some() {
        return Err("当前图像协议不支持编辑蒙版".into());
    }
    if config.protocol == ImageProtocol::Gemini
        && image_protocol::is_imagen(&model)
        && request.workflow != Workflow::Generate
    {
        return Err("Imagen 模型在此协议中仅支持文生图。编辑请选用 Gemini 图像模型".into());
    }
    if config.protocol == ImageProtocol::Xai
        && request.workflow == Workflow::MultiReference
        && request.input_paths.len() > image_protocol::XAI_MAX_IMAGES
    {
        return Err(format!(
            "xAI 多图参考最多支持 {} 张图片",
            image_protocol::XAI_MAX_IMAGES
        ));
    }
    if config.protocol == ImageProtocol::OpenAi
        && request.workflow != Workflow::Generate
        && tier == "4k"
    {
        return Err("OpenAI 兼容协议下，带参考图的任务最高支持 2K".into());
    }
    if request.workflow == Workflow::Generate && matches!(tier, "2k" | "4k") && count > 1 {
        notes.push(format!(
            "{tier} 文生图仅允许 1 张，已将数量从 {count} 调整为 1"
        ));
        count = 1;
    }
    request.model = Some(model.clone());
    request.size = Some(requested_size.clone());
    config::validate_base_url(&config.base_url)?;
    let key =
        config::read_credential(&config, request.channel)?.ok_or("尚未配置图像服务 API Key")?;
    let gallery_dir = config.gallery_dir.clone().unwrap_or_else(|| {
        config::default_gallery_path()
            .to_string_lossy()
            .into_owned()
    });
    Ok(PreparedJob {
        request,
        client: build_client(&config)?,
        config,
        key,
        job_id,
        gallery_dir,
        requested_size,
        requested_dimensions: dimensions,
        model,
        count,
        notes,
        cancelled,
    })
}

fn selected_model<'a>(request: &'a ImageJobRequest, config: &'a AppConfig) -> &'a str {
    request
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .unwrap_or(&config.image2_model)
}

async fn wait_for_cancel(cancelled: Arc<AtomicBool>) {
    while !cancelled.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn cancellable_sleep(duration: Duration, cancelled: Arc<AtomicBool>) -> Result<(), String> {
    tokio::select! {
        _ = tokio::time::sleep(duration) => Ok(()),
        _ = wait_for_cancel(cancelled) => Err(CANCELLED.into()),
    }
}

async fn acquire_high_res_lock(
    cancelled: Arc<AtomicBool>,
    notes: &mut Vec<String>,
) -> Result<File, String> {
    let path = std::env::temp_dir().join("gpt-image-2-pro.lock");
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("打开高分辨率锁失败: {e}"))?;
    let started = std::time::Instant::now();
    loop {
        match file.try_lock_exclusive() {
            Ok(()) => {
                if started.elapsed() > Duration::from_secs(2) {
                    notes.push(format!(
                        "等待高分辨率跨进程锁 {:.1}s",
                        started.elapsed().as_secs_f32()
                    ));
                }
                return Ok(file);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                cancellable_sleep(Duration::from_millis(250), cancelled.clone()).await?;
            }
            Err(e) => return Err(format!("获取高分辨率锁失败: {e}")),
        }
    }
}

async fn send_once(
    client: &reqwest::Client,
    protocol: ImageProtocol,
    key: &str,
    request: &ApiRequest,
    cancelled: Arc<AtomicBool>,
) -> Result<ApiResponse, String> {
    let mut builder = image_protocol::authenticate(protocol, client.post(&request.url), key);
    if matches!(&request.body, RequestBody::Json(body) if body.get("stream").and_then(Value::as_bool) == Some(true))
    {
        builder = builder.header(reqwest::header::ACCEPT, "text/event-stream");
    }
    builder = match &request.body {
        RequestBody::Json(body) => builder.json(body),
        RequestBody::Multipart { fields, files } => {
            let mut form = reqwest::multipart::Form::new();
            for (name, value) in fields {
                form = form.text(name.clone(), value.clone());
            }
            for file in files {
                let part = reqwest::multipart::Part::bytes(file.bytes.clone())
                    .file_name(file.filename.clone())
                    .mime_str(&file.mime)
                    .map_err(|e| format!("构造图片上传失败: {e}"))?;
                form = form.part(file.field.clone(), part);
            }
            builder.multipart(form)
        }
    };
    let mut response = tokio::select! {
        result = builder.send() => result.map_err(|e| format!("网络请求失败: {e}"))?,
        _ = wait_for_cancel(cancelled.clone()) => return Err(CANCELLED.into()),
    };
    let status = response.status().as_u16();
    let retry_after = parse_retry_after(response.headers().get(reqwest::header::RETRY_AFTER));
    let limit = image_io::MAX_RESPONSE_BYTES * 2;
    let mut bytes = Vec::new();
    loop {
        let chunk = tokio::select! {
            result = response.chunk() => result.map_err(|e| format!("读取 API 响应失败: {e}"))?,
            _ = wait_for_cancel(cancelled.clone()) => return Err(CANCELLED.into()),
        };
        let Some(chunk) = chunk else { break };
        if bytes.len().saturating_add(chunk.len()) > limit {
            return Err("API 响应体超过 50MB".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(ApiResponse {
        status,
        text: String::from_utf8_lossy(&bytes).into_owned(),
        retry_after,
    })
}

fn parse_retry_after(value: Option<&reqwest::header::HeaderValue>) -> Option<f64> {
    value
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite())
        .map(|seconds| seconds.clamp(0.0, 120.0))
}

fn error_detail(text: &str) -> String {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|value| {
            value
                .pointer("/error/message")
                .or_else(|| value.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| text.chars().take(400).collect())
}

fn effective_status(status: u16, text: &str) -> u16 {
    if status == 400 {
        let detail = error_detail(text).to_lowercase();
        if ["too many requests", "rate limit", "rate_limit", "ratelimit"]
            .iter()
            .any(|marker| detail.contains(marker))
        {
            return 429;
        }
    }
    status
}

async fn call_with_retry(
    prepared: &PreparedJob,
    request: &ApiRequest,
    retry_upstream: bool,
    high_res: bool,
    notes: &mut Vec<String>,
) -> Result<ApiResponse, String> {
    let _lock = if high_res {
        Some(acquire_high_res_lock(prepared.cancelled.clone(), notes).await?)
    } else {
        None
    };
    let mut network_retry_used = false;
    let mut upstream_attempt = 0usize;
    loop {
        if prepared.cancelled.load(Ordering::SeqCst) {
            return Err(CANCELLED.into());
        }
        let response = match send_once(
            &prepared.client,
            prepared.config.protocol,
            &prepared.key,
            request,
            prepared.cancelled.clone(),
        )
        .await
        {
            Ok(response) => response,
            Err(error) if error != CANCELLED && !network_retry_used => {
                network_retry_used = true;
                notes.push(format!("网络错误，2s 后重试: {error}"));
                cancellable_sleep(Duration::from_secs(2), prepared.cancelled.clone()).await?;
                continue;
            }
            Err(error) if error == CANCELLED => return Err(error),
            Err(error) => {
                notes.push(format!("网络重试仍失败: {error}"));
                return Ok(ApiResponse {
                    status: 0,
                    text: error,
                    retry_after: None,
                });
            }
        };
        if (200..300).contains(&response.status) || !retry_upstream {
            return Ok(response);
        }
        let status = effective_status(response.status, &response.text);
        if !RETRYABLE.contains(&status) || (high_res && status == 524) {
            return Ok(response);
        }
        let max_attempts = if high_res { 1 } else { 2 };
        if upstream_attempt >= max_attempts {
            return Ok(response);
        }
        let seconds = response.retry_after.unwrap_or_else(|| {
            if high_res {
                60.0
            } else {
                [4.0, 8.0][upstream_attempt]
            }
        });
        upstream_attempt += 1;
        notes.push(format!(
            "HTTP {status} 可重试，等待 {seconds:.0}s 后第 {} 次尝试",
            upstream_attempt + 1
        ));
        cancellable_sleep(Duration::from_secs_f64(seconds), prepared.cancelled.clone()).await?;
    }
}

fn collect_payloads(value: &Value) -> Vec<ImagePayload> {
    if let Some(data) = value.get("data").and_then(Value::as_array) {
        let payloads: Vec<_> = data
            .iter()
            .filter_map(|item| {
                item.get("b64_json")
                    .and_then(Value::as_str)
                    .map(|value| ImagePayload::Base64(value.into()))
                    .or_else(|| {
                        item.get("url")
                            .and_then(Value::as_str)
                            .map(|value| ImagePayload::Url(value.into()))
                    })
            })
            .collect();
        if !payloads.is_empty() {
            return payloads;
        }
    }
    let content = value
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .unwrap_or("");
    payload_from_text(content).into_iter().collect()
}

fn payload_from_text(content: &str) -> Option<ImagePayload> {
    if let Some(start) = content.find("data:image/") {
        let value = &content[start..];
        let end = value
            .find([')', '"', '\'', '\r', '\n'])
            .unwrap_or(value.len());
        return Some(ImagePayload::Url(value[..end].into()));
    }
    for scheme in ["https://", "http://"] {
        if let Some(start) = content.find(scheme) {
            let value = &content[start..];
            let end = value
                .find(|ch: char| ch.is_whitespace() || matches!(ch, ')' | '"' | '\''))
                .unwrap_or(value.len());
            return Some(ImagePayload::Url(value[..end].into()));
        }
    }
    None
}

fn parse_response(text: &str) -> Value {
    if let Ok(value) = serde_json::from_str(text) {
        return value;
    }
    let mut content = String::new();
    for line in text
        .lines()
        .filter_map(|line| line.strip_prefix("data:").map(str::trim_start))
    {
        if line == "[DONE]" {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(line) {
            if let Some(delta) = value
                .pointer("/choices/0/delta/content")
                .and_then(Value::as_str)
            {
                content.push_str(delta);
            }
        }
    }
    json!({"choices":[{"message":{"content":content}}]})
}

fn revised_prompt(value: &Value) -> Option<String> {
    value
        .pointer("/data/0/revised_prompt")
        .and_then(Value::as_str)
        .map(str::to_string)
}

async fn payload_bytes(prepared: &PreparedJob, payload: &ImagePayload) -> Result<Vec<u8>, String> {
    match payload {
        ImagePayload::Base64(value) => {
            if value.len() * 3 / 4 > image_io::MAX_RESPONSE_BYTES {
                return Err("base64 图片超过 25MB".into());
            }
            base64::engine::general_purpose::STANDARD
                .decode(value.trim())
                .map_err(|e| format!("base64 解码失败: {e}"))
        }
        ImagePayload::Url(url) if url.starts_with("data:image/") => {
            let (_, encoded) = url.split_once(";base64,").ok_or("无效的 data URL 图片")?;
            base64::engine::general_purpose::STANDARD
                .decode(encoded.trim())
                .map_err(|e| format!("data URL 解码失败: {e}"))
        }
        ImagePayload::Url(url) => tokio::select! {
            result = image_io::download_image(
                &prepared.client,
                url,
                &prepared.config.trusted_download_hosts,
                prepared.config.allow_fake_ip_download,
            ) => result,
            _ = wait_for_cancel(prepared.cancelled.clone()) => Err(CANCELLED.into()),
        },
    }
}

fn data_url(image: &image_io::ValidatedImage) -> String {
    format!(
        "data:{};base64,{}",
        image.mime,
        base64::engine::general_purpose::STANDARD.encode(&image.bytes)
    )
}

fn openai_official(base_url: &str) -> bool {
    reqwest::Url::parse(base_url).is_ok_and(|url| url.host_str() == Some("api.openai.com"))
}

fn openai_response_format(prepared: &PreparedJob) -> Option<&str> {
    let model = prepared.model.as_str();
    if openai_official(&prepared.config.base_url)
        && (model.starts_with("gpt-image-") || model == "chatgpt-image-latest")
    {
        return None;
    }
    match prepared.config.response_format.as_str() {
        format @ ("url" | "b64_json") => Some(format),
        _ => None,
    }
}

fn openai_endpoint(prepared: &PreparedJob, path: &str) -> String {
    image_protocol::endpoint(ImageProtocol::OpenAi, &prepared.config.base_url, path)
}

fn allow_openai_fallback(prepared: &PreparedJob) -> bool {
    !openai_official(&prepared.config.base_url)
        && prepared
            .request
            .allow_fallback
            .unwrap_or(prepared.config.allow_fallback)
}

fn common_json(prepared: &PreparedJob) -> Value {
    let mut body = json!({
        "model": prepared.model,
        "prompt": prepared.request.prompt,
    });
    if let Some(format) = openai_response_format(prepared) {
        body["response_format"] = Value::String(format.into());
    }
    if let Some(quality) = prepared
        .request
        .model_quality
        .as_deref()
        .filter(|value| !value.is_empty() && *value != "auto")
    {
        body["quality"] = Value::String(quality.into());
    }
    if let Some(moderation) = prepared
        .request
        .moderation
        .as_deref()
        .filter(|value| !value.is_empty() && *value != "auto")
    {
        body["moderation"] = Value::String(moderation.into());
    }
    body
}

fn common_fields(prepared: &PreparedJob, prompt: &str) -> Vec<(String, String)> {
    let mut fields = vec![
        ("model".into(), prepared.model.clone()),
        ("prompt".into(), prompt.into()),
        ("size".into(), prepared.requested_size.clone()),
    ];
    if let Some(format) = openai_response_format(prepared) {
        fields.push(("response_format".into(), format.into()));
    }
    if let Some(quality) = prepared
        .request
        .model_quality
        .as_deref()
        .filter(|value| !value.is_empty() && *value != "auto")
    {
        fields.push(("quality".into(), quality.into()));
    }
    if prepared.request.output_format != "auto" {
        fields.push((
            "output_format".into(),
            prepared.request.output_format.clone(),
        ));
    }
    if let Some(moderation) = prepared
        .request
        .moderation
        .as_deref()
        .filter(|value| !value.is_empty() && *value != "auto")
    {
        fields.push(("moderation".into(), moderation.into()));
    }
    // The official GPT Image 2 endpoint always uses high input fidelity.
    if prepared.request.input_fidelity
        && !(openai_official(&prepared.config.base_url)
            && (prepared.model == "gpt-image-2" || prepared.model.starts_with("gpt-image-2-")))
    {
        fields.push(("input_fidelity".into(), "high".into()));
    }
    fields
}

impl OperationResult {
    fn failed(error: String, notes: Vec<String>, used_fallback: bool) -> Self {
        Self {
            saved: vec![],
            errors: vec![error],
            notes,
            used_fallback,
            revised_prompt: None,
        }
    }
}

async fn save_response(
    prepared: &PreparedJob,
    response: Result<ApiResponse, String>,
    stem: &str,
    notes: Vec<String>,
    used_fallback: bool,
) -> OperationResult {
    let response = match response {
        Ok(response) => response,
        Err(error) => return OperationResult::failed(error, notes, used_fallback),
    };
    if !(200..300).contains(&response.status) {
        let detail = error_detail(&response.text).replace(&prepared.key, "[已隐藏]");
        let error = if response.status == 0 {
            detail
        } else {
            format!("HTTP {}: {detail}", response.status)
        };
        return OperationResult::failed(error, notes, used_fallback);
    }
    let value = parse_response(&response.text);
    let protocol = prepared.config.protocol;
    let payload = if protocol == ImageProtocol::Gemini {
        image_protocol::gemini_images(&value)
            .into_iter()
            .next()
            .map(ImagePayload::Base64)
    } else {
        collect_payloads(&value).into_iter().next()
    };
    let Some(payload) = payload else {
        let reason = value
            .pointer("/promptFeedback/blockReason")
            .or_else(|| value.pointer("/candidates/0/finishReason"))
            .and_then(Value::as_str)
            .filter(|reason| *reason != "STOP")
            .map(|reason| reason.replace(&prepared.key, "[已隐藏]"));
        let error = reason.map_or_else(
            || "服务响应中没有可保存的图片，请检查所选模型是否支持当前工作流".into(),
            |reason| format!("服务未返回图片（{reason}）"),
        );
        return OperationResult::failed(error, notes, used_fallback);
    };

    let file = match payload_bytes(prepared, &payload).await.and_then(|bytes| {
        image_io::save_result(
            &prepared.gallery_dir,
            &format!("{stem}_1"),
            &bytes,
            &prepared.request.output_format,
            prepared.request.encoding_quality,
            None,
        )
    }) {
        Ok(file) => file,
        Err(error) => return OperationResult::failed(error, notes, used_fallback),
    };
    OperationResult {
        saved: vec![file],
        errors: vec![],
        notes,
        used_fallback,
        revised_prompt: revised_prompt(&value),
    }
}

async fn native_one(
    prepared: &PreparedJob,
    prompt: &str,
    images: &[image_io::ValidatedImage],
    stem: &str,
) -> OperationResult {
    let protocol = prepared.config.protocol;
    let dimensions = prepared.requested_dimensions;
    let body = match protocol {
        ImageProtocol::Gemini => {
            image_protocol::gemini_request(&prepared.model, prompt, dimensions, images)
        }
        ImageProtocol::Xai => {
            let format = if prepared.config.response_format == "url" {
                "url"
            } else {
                "b64_json"
            };
            image_protocol::xai_request(&prepared.model, prompt, dimensions, images, format)
        }
        ImageProtocol::OpenAi => unreachable!("OpenAI uses its own request builders"),
    };
    let (path, body) = match body {
        Ok(body) => body,
        Err(error) => return OperationResult::failed(error, vec![], false),
    };
    let request = ApiRequest {
        url: image_protocol::endpoint(protocol, &prepared.config.base_url, &path),
        body: RequestBody::Json(body),
    };
    let high = matches!(size_tier(dimensions), "2k" | "4k");
    let mut notes = Vec::new();
    let response = call_with_retry(prepared, &request, true, high, &mut notes).await;
    save_response(prepared, response, stem, notes, false).await
}

fn fallback_status(response: &Result<ApiResponse, String>) -> Option<u16> {
    let response = response.as_ref().ok()?;
    FALLBACK
        .contains(&effective_status(response.status, &response.text))
        .then_some(response.status)
}

async fn generate_one(prepared: &PreparedJob, index: usize) -> OperationResult {
    let stem = format!("gen_{}_{}", prepared.job_id, index + 1);
    if prepared.config.protocol != ImageProtocol::OpenAi {
        return native_one(prepared, &prepared.request.prompt, &[], &stem).await;
    }

    let mut notes = Vec::new();
    let high = matches!(size_tier(prepared.requested_dimensions), "2k" | "4k");
    let mut body = common_json(prepared);
    body["n"] = json!(1);
    body["size"] = Value::String(prepared.requested_size.clone());
    if prepared.request.output_format != "auto" {
        body["output_format"] = Value::String(prepared.request.output_format.clone());
    }
    let request = ApiRequest {
        url: openai_endpoint(prepared, "/images/generations"),
        body: RequestBody::Json(body),
    };
    let response = call_with_retry(prepared, &request, high, high, &mut notes).await;
    if let Some(status) =
        fallback_status(&response).filter(|_| high && allow_openai_fallback(prepared))
    {
        notes.push(format!(
            "generations HTTP {status}，降级到 chat stream；请求尺寸可能无法兑现"
        ));
        let mut body = json!({
            "model": prepared.model,
            "messages": [{"role":"user","content":prepared.request.prompt}],
            "size": prepared.requested_size,
            "stream": true,
        });
        if let Some(quality) = prepared
            .request
            .model_quality
            .as_deref()
            .filter(|value| !value.is_empty() && *value != "auto")
        {
            body["quality"] = Value::String(quality.into());
        }
        let fallback = ApiRequest {
            url: openai_endpoint(prepared, "/chat/completions"),
            body: RequestBody::Json(body),
        };
        let response = call_with_retry(prepared, &fallback, true, high, &mut notes).await;
        return save_response(prepared, response, &stem, notes, true).await;
    }
    save_response(prepared, response, &stem, notes, false).await
}

fn upload_part(source: &image_io::ValidatedImage, field: &str, default_name: &str) -> FilePart {
    FilePart {
        field: field.into(),
        filename: source
            .path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(default_name)
            .into(),
        mime: source.mime.into(),
        bytes: source.bytes.clone(),
    }
}

async fn edit_one(prepared: &PreparedJob, path: &str, index: usize) -> OperationResult {
    let stem = format!("edit_{}_{}", prepared.job_id, index + 1);
    let source = match image_io::validate_image_path(path, &format!("源图片 #{}", index + 1)) {
        Ok(source) => source,
        Err(error) => return OperationResult::failed(error, vec![], false),
    };
    if prepared.config.protocol != ImageProtocol::OpenAi {
        return native_one(prepared, &prepared.request.prompt, &[source], &stem).await;
    }

    let mask = match prepared.request.mask_path.as_deref() {
        Some(mask_path) => match image_io::validate_mask(mask_path, source.dimensions) {
            Ok(mask) => Some(mask),
            Err(error) => return OperationResult::failed(error, vec![], false),
        },
        None => None,
    };
    let mut files = vec![upload_part(&source, "image", "image.png")];
    if let Some(mask) = &mask {
        files.push(upload_part(mask, "mask", "mask.png"));
    }
    let request = ApiRequest {
        url: openai_endpoint(prepared, "/images/edits"),
        body: RequestBody::Multipart {
            fields: common_fields(prepared, &prepared.request.prompt),
            files,
        },
    };
    let high = matches!(size_tier(prepared.requested_dimensions), "2k" | "4k");
    let mut notes = Vec::new();
    let response = call_with_retry(prepared, &request, high, high, &mut notes).await;
    if let Some(status) = fallback_status(&response).filter(|_| allow_openai_fallback(prepared)) {
        notes.push(format!(
            "edits HTTP {status}，降级到 chat stream；请求尺寸可能无法兑现"
        ));
        let mut content = vec![
            json!({"type":"text","text":format!("Edit the attached image. Output the full image at {}. Instruction:\n{}", prepared.requested_size, prepared.request.prompt)}),
            json!({"type":"image_url","image_url":{"url":data_url(&source)}}),
        ];
        if let Some(mask) = &mask {
            content.insert(0, json!({"type":"text","text":"The second image is an alpha mask. Only transparent pixels may change."}));
            content.push(json!({"type":"image_url","image_url":{"url":data_url(mask)}}));
        }
        let fallback = ApiRequest {
            url: openai_endpoint(prepared, "/chat/completions"),
            body: RequestBody::Json(
                json!({"model":prepared.model,"messages":[{"role":"user","content":content}],"stream":true}),
            ),
        };
        let response = call_with_retry(prepared, &fallback, high, high, &mut notes).await;
        return save_response(prepared, response, &stem, notes, true).await;
    }
    save_response(prepared, response, &stem, notes, false).await
}

async fn multi_reference(prepared: &PreparedJob) -> OperationResult {
    let mut sources = Vec::new();
    let mut total = 0usize;
    for (index, path) in prepared.request.input_paths.iter().enumerate() {
        match image_io::validate_image_path(path, &format!("参考图 #{}", index + 1)) {
            Ok(source) => {
                total += source.bytes.len();
                if total > image_io::MAX_TOTAL_INPUT_BYTES {
                    return OperationResult::failed("参考图总大小超过 8MB".into(), vec![], false);
                }
                sources.push(source);
            }
            Err(error) => return OperationResult::failed(error, vec![], false),
        }
    }
    let stem = format!("multiref_{}", prepared.job_id);
    let full_prompt = format!(
        "Reference images are provided. Synthesize their visual elements into ONE single new image. Do not create a collage unless explicitly requested.\n\nInstruction:\n{}",
        prepared.request.prompt
    );
    if prepared.config.protocol != ImageProtocol::OpenAi {
        return native_one(prepared, &full_prompt, &sources, &stem).await;
    }

    let request = ApiRequest {
        url: openai_endpoint(prepared, "/images/edits"),
        body: RequestBody::Multipart {
            fields: common_fields(prepared, &full_prompt),
            files: sources
                .iter()
                .map(|source| upload_part(source, "image[]", "reference.png"))
                .collect(),
        },
    };
    let high = size_tier(prepared.requested_dimensions) == "2k";
    let mut notes = Vec::new();
    let response = call_with_retry(prepared, &request, high, high, &mut notes).await;
    if let Some(status) = fallback_status(&response).filter(|_| allow_openai_fallback(prepared)) {
        notes.push(format!("多图 edits HTTP {status}，降级到 chat stream"));
        let image_urls: Vec<_> = sources.iter().map(data_url).collect();
        let fallback = ApiRequest {
            url: openai_endpoint(prepared, "/chat/completions"),
            body: RequestBody::Json(json!({
                "model":prepared.model,
                "messages":[{"role":"user","content":full_prompt}],
                "image_urls":image_urls,
                "size":prepared.requested_size,
                "stream":true,
            })),
        };
        let response = call_with_retry(prepared, &fallback, high, high, &mut notes).await;
        return save_response(prepared, response, &stem, notes, true).await;
    }
    save_response(prepared, response, &stem, notes, false).await
}

fn emit_progress(app: &AppHandle, job_id: &str, completed: usize, total: usize, message: &str) {
    let _ = app.emit(
        "image-job-progress",
        JobProgress {
            job_id: job_id.into(),
            completed,
            total,
            message: message.into(),
        },
    );
}

fn history_ratio(size: &str) -> i32 {
    match size {
        "1024x1024" | "2048x2048" => 1,
        "1536x1024" => 2,
        "1024x1536" => 3,
        "1280x720" | "2048x1152" | "3840x2160" => 4,
        "720x1280" | "1152x2048" | "2160x3840" => 5,
        _ => 0,
    }
}

fn persist_job_start(prepared: &PreparedJob) -> Result<gallery::JobRecord, String> {
    let now = chrono::Utc::now().to_rfc3339();
    let job = gallery::JobRecord {
        id: prepared.job_id.clone(),
        workflow: prepared.request.workflow.as_str().into(),
        prompt: prepared.request.prompt.clone(),
        channel: match prepared.request.channel {
            Channel::Image2 => "image2",
            Channel::Grok => "grok",
        }
        .into(),
        protocol: Some(prepared.config.protocol),
        api_base_url: Some(prepared.config.base_url.clone()),
        model: prepared.model.clone(),
        requested_size: prepared.requested_size.clone(),
        status: "running".into(),
        created_at: now.clone(),
        updated_at: now,
        duration_ms: None,
        source_paths: prepared.request.input_paths.clone(),
        mask_path: prepared.request.mask_path.clone(),
        request: serde_json::to_value(&prepared.request).unwrap_or(Value::Null),
        result_ids: Vec::new(),
        items: Vec::new(),
        notes: prepared.notes.clone(),
        errors: Vec::new(),
    };
    gallery::upsert_job(&prepared.gallery_dir, job.clone())?;
    Ok(job)
}

fn persist_result(
    prepared: &PreparedJob,
    saved: image_io::SavedFile,
    used_fallback: bool,
    revised: Option<String>,
    notes: &[String],
) -> Result<SavedResult, String> {
    let id = gallery::generate_id("img");
    let size_honored = saved.actual_size == prepared.requested_size;
    let result = SavedResult {
        id: id.clone(),
        job_id: prepared.job_id.clone(),
        path: saved.path.clone(),
        filename: saved.filename.clone(),
        format: saved.format.clone(),
        requested_size: prepared.requested_size.clone(),
        actual_size: saved.actual_size.clone(),
        size_bytes: saved.size_bytes,
        size_honored,
        used_fallback,
    };
    gallery::add_result(
        &prepared.gallery_dir,
        gallery::HistoryItem {
            id,
            filename: saved.filename,
            prompt: prepared.request.prompt.clone(),
            revised_prompt: revised,
            mode: prepared.request.workflow.as_str().into(),
            params: gallery::GalleryParams {
                ratio: history_ratio(&prepared.requested_size),
                size: prepared.requested_size.clone(),
                quality: prepared
                    .request
                    .model_quality
                    .clone()
                    .unwrap_or_else(|| "auto".into()),
                format: saved.format,
                encoding_quality: prepared.request.encoding_quality,
                moderation: prepared
                    .request
                    .moderation
                    .clone()
                    .unwrap_or_else(|| "auto".into()),
            },
            created_at: chrono::Utc::now().to_rfc3339(),
            favorite: false,
            job_id: prepared.job_id.clone(),
            channel: match prepared.request.channel {
                Channel::Image2 => "image2",
                Channel::Grok => "grok",
            }
            .into(),
            protocol: Some(prepared.config.protocol),
            model: prepared.model.clone(),
            requested_size: prepared.requested_size.clone(),
            actual_size: Some(saved.actual_size),
            size_bytes: saved.size_bytes,
            used_fallback,
            size_honored,
            notes: notes.to_vec(),
            errors: Vec::new(),
        },
    )?;
    Ok(result)
}

pub async fn run_job(
    request: ImageJobRequest,
    manager: &JobManager,
    app: &AppHandle,
) -> Result<ImageJobResponse, String> {
    run_job_with_config(request, config::read_config()?, manager, app).await
}

pub async fn retry_job(
    request: ImageJobRequest,
    protocol: Option<ImageProtocol>,
    api_base_url: Option<String>,
    manager: &JobManager,
    app: &AppHandle,
) -> Result<ImageJobResponse, String> {
    let config = config::read_config()?;
    let original_protocol = protocol.unwrap_or_default();
    if original_protocol != config.protocol
        || api_base_url.as_deref().is_some_and(|url| {
            !config::same_api_target(original_protocol, url, config.protocol, &config.base_url)
        })
    {
        return Err("当前 API 地址或协议与原任务不同，请切回原服务后重试".into());
    }
    run_job_with_config(request, config, manager, app).await
}

async fn run_job_with_config(
    request: ImageJobRequest,
    config: AppConfig,
    manager: &JobManager,
    app: &AppHandle,
) -> Result<ImageJobResponse, String> {
    let job_id = gallery::generate_id("job");
    let cancelled = manager.begin(&job_id)?;
    let result = run_job_inner(request, config, job_id.clone(), cancelled, app).await;
    manager.finish(&job_id);
    result
}

async fn run_job_inner(
    request: ImageJobRequest,
    config: AppConfig,
    job_id: String,
    cancelled: Arc<AtomicBool>,
    app: &AppHandle,
) -> Result<ImageJobResponse, String> {
    let started_at = Instant::now();
    let prepared = prepare(request, config, job_id.clone(), cancelled)?;
    let mut job_record = persist_job_start(&prepared)?;
    let total = prepared.count;
    emit_progress(app, &job_id, 0, total, "任务已开始");
    let mut operations: Vec<(usize, Option<String>, OperationResult)> = Vec::new();

    match prepared.request.workflow {
        Workflow::Generate => {
            let concurrent = prepared.count > 1
                && !prepared.model.to_lowercase().contains("pro")
                && matches!(size_tier(prepared.requested_dimensions), "small" | "1k");
            if concurrent {
                for chunk in (0..prepared.count).collect::<Vec<_>>().chunks(5) {
                    let mut handles = Vec::new();
                    for index in chunk {
                        let task = prepared.clone();
                        let index = *index;
                        handles.push((
                            index,
                            tauri::async_runtime::spawn(
                                async move { generate_one(&task, index).await },
                            ),
                        ));
                    }
                    for (index, handle) in handles {
                        let operation = handle.await.map_err(|e| format!("生成任务异常: {e}"))?;
                        operations.push((index, None, operation));
                        emit_progress(app, &job_id, operations.len(), total, "正在保存生成结果");
                    }
                }
            } else {
                for index in 0..prepared.count {
                    if prepared.cancelled.load(Ordering::SeqCst) {
                        break;
                    }
                    operations.push((index, None, generate_one(&prepared, index).await));
                    emit_progress(app, &job_id, operations.len(), total, "正在保存生成结果");
                }
            }
        }
        Workflow::Edit => {
            let path = prepared.request.input_paths[0].clone();
            operations.push((0, Some(path.clone()), edit_one(&prepared, &path, 0).await));
        }
        Workflow::BatchEdit => {
            let concurrency = if prepared.model.to_lowercase().contains("pro") {
                1
            } else {
                5
            };
            let indexed_paths: Vec<_> = prepared
                .request
                .input_paths
                .iter()
                .cloned()
                .enumerate()
                .collect();
            for chunk in indexed_paths.chunks(concurrency) {
                let mut handles = Vec::new();
                for (index, path) in chunk {
                    let task = prepared.clone();
                    let path = path.clone();
                    let index = *index;
                    handles.push((
                        index,
                        path.clone(),
                        tauri::async_runtime::spawn(
                            async move { edit_one(&task, &path, index).await },
                        ),
                    ));
                }
                for (index, path, handle) in handles {
                    let operation = handle.await.map_err(|e| format!("批量项异常: {e}"))?;
                    operations.push((index, Some(path), operation));
                    emit_progress(app, &job_id, operations.len(), total, "正在处理批量图片");
                }
                if prepared.cancelled.load(Ordering::SeqCst) {
                    break;
                }
            }
        }
        Workflow::MultiReference => {
            operations.push((0, None, multi_reference(&prepared).await));
        }
    }
    operations.sort_by_key(|operation| operation.0);

    let mut outcomes = Vec::new();
    let mut all_notes = prepared.notes.clone();
    let mut all_errors = Vec::new();
    for (index, input_path, operation) in operations {
        all_notes.extend(operation.notes.clone());
        all_errors.extend(operation.errors.clone());
        if operation.saved.is_empty() {
            let error = operation
                .errors
                .first()
                .cloned()
                .unwrap_or_else(|| "未返回图片".into());
            outcomes.push(JobItemOutcome {
                index,
                input_path,
                status: if error == CANCELLED {
                    "cancelled"
                } else {
                    "failed"
                }
                .into(),
                result: None,
                error: Some(error),
            });
        } else {
            for (offset, saved) in operation.saved.into_iter().enumerate() {
                let result = persist_result(
                    &prepared,
                    saved,
                    operation.used_fallback,
                    operation.revised_prompt.clone(),
                    &operation.notes,
                )?;
                outcomes.push(JobItemOutcome {
                    index: index + offset,
                    input_path: input_path.clone(),
                    status: if result.used_fallback {
                        "fallback"
                    } else {
                        "completed"
                    }
                    .into(),
                    result: Some(result),
                    error: operation.errors.first().cloned(),
                });
            }
        }
    }
    if outcomes.len() < total {
        for index in outcomes.len()..total {
            let cancelled = prepared.cancelled.load(Ordering::SeqCst);
            outcomes.push(JobItemOutcome {
                index,
                input_path: prepared.request.input_paths.get(index).cloned(),
                status: if cancelled { "cancelled" } else { "failed" }.into(),
                result: None,
                error: Some(if cancelled {
                    CANCELLED.into()
                } else {
                    "服务未返回请求数量的图片".into()
                }),
            });
        }
    }
    let succeeded = outcomes.iter().filter(|item| item.result.is_some()).count();
    let failed = outcomes.iter().filter(|item| item.result.is_none()).count();
    let status = if succeeded > 0 && failed > 0 {
        "partially_completed"
    } else if succeeded > 0 {
        "completed"
    } else if prepared.cancelled.load(Ordering::SeqCst) {
        "cancelled"
    } else {
        "failed"
    }
    .to_string();
    job_record.status = status.clone();
    job_record.updated_at = chrono::Utc::now().to_rfc3339();
    let duration_ms = u64::try_from(started_at.elapsed().as_millis()).unwrap_or(u64::MAX);
    job_record.duration_ms = Some(duration_ms);
    job_record.notes = all_notes.clone();
    job_record.errors = all_errors.clone();
    job_record.result_ids = outcomes
        .iter()
        .filter_map(|item| item.result.as_ref().map(|result| result.id.clone()))
        .collect();
    job_record.items = outcomes
        .iter()
        .map(|item| gallery::JobItemRecord {
            index: item.index,
            input_path: item.input_path.clone(),
            status: item.status.clone(),
            result_id: item.result.as_ref().map(|result| result.id.clone()),
            error: item.error.clone(),
        })
        .collect();
    gallery::upsert_job(&prepared.gallery_dir, job_record)?;
    emit_progress(app, &job_id, total, total, &format!("任务{status}"));
    Ok(ImageJobResponse {
        job_id,
        status,
        workflow: prepared.request.workflow,
        channel: prepared.request.channel,
        model: prepared.model,
        requested_size: prepared.requested_size,
        duration_ms,
        items: outcomes,
        notes: all_notes,
        errors: all_errors,
    })
}

#[derive(Debug, Serialize)]
pub struct ChannelTestResult {
    pub channel: Channel,
    pub status: String,
    pub models: Vec<String>,
    pub message: String,
}

fn normalize_test_key(key_override: Option<String>) -> Option<String> {
    key_override
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn credential_rejection_message(base_url: &str, status: u16) -> String {
    let service = reqwest::Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| base_url.to_string());
    match status {
        401 => format!(
            "当前服务 {service} 未接受该 API Key（HTTP 401）。请确认 Base URL 与 Key 来自同一服务"
        ),
        _ => {
            format!("当前服务 {service} 拒绝该 API Key 的访问权限（HTTP {status}）。请检查账号权限")
        }
    }
}

pub async fn test_channel(
    channel: Channel,
    key_override: Option<String>,
    base_url: Option<String>,
    protocol: Option<ImageProtocol>,
    use_shell_proxy: Option<bool>,
) -> Result<ChannelTestResult, String> {
    let mut config = config::read_config()?;
    let base_url = config::validate_base_url(base_url.as_deref().unwrap_or(&config.base_url))?;
    let protocol = protocol.unwrap_or(config.protocol);
    let key = match normalize_test_key(key_override) {
        Some(key) => key,
        None if !config::same_api_target(
            config.protocol,
            &config.base_url,
            protocol,
            &base_url,
        ) =>
        {
            return Err("检索新 API 地址或协议的模型前，请输入该服务的 API Key".into());
        }
        None => config::read_credential(&config, channel)?.ok_or("请先输入或保存 API Key")?,
    };
    config.use_shell_proxy = use_shell_proxy.unwrap_or(config.use_shell_proxy);
    let client = build_client(&config)?;
    let models = discover_models(&client, protocol, &base_url, &key).await?;
    let message = if models.is_empty() {
        "连接成功，服务没有列出图像模型。可以手动输入模型名称".into()
    } else {
        format!("检索到 {} 个模型，实际生图能力由所选模型决定", models.len())
    };
    Ok(ChannelTestResult {
        channel,
        status: "verified".into(),
        models,
        message,
    })
}

async fn discover_models(
    client: &reqwest::Client,
    protocol: ImageProtocol,
    base_url: &str,
    key: &str,
) -> Result<Vec<String>, String> {
    const MAX_MODEL_PAGES: usize = 20;
    const MAX_MODEL_PAGE_BYTES: usize = 4 * 1024 * 1024;

    let mut path = if protocol == ImageProtocol::Xai {
        "/image-generation-models"
    } else {
        "/models"
    };
    let mut token: Option<String> = None;
    let mut seen_tokens = HashSet::new();
    let mut models = BTreeSet::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    for _ in 0..MAX_MODEL_PAGES {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err("检索模型超时".into());
        }
        let url = image_protocol::endpoint(protocol, base_url, path);
        let mut builder = image_protocol::authenticate(protocol, client.get(url), key);
        if let Some(token) = &token {
            builder = builder.query(&[("pageToken", token)]);
        }
        let mut response = builder
            .timeout(remaining)
            .send()
            .await
            .map_err(|e| format!("连接模型列表失败: {}", e.without_url()))?;
        let status = response.status().as_u16();
        if matches!(status, 401 | 403) {
            return Err(credential_rejection_message(base_url, status));
        }
        if matches!(status, 404 | 405) && path == "/image-generation-models" {
            path = "/models";
            continue;
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| format!("读取模型列表失败: {}", e.without_url()))?
        {
            if bytes.len().saturating_add(chunk.len()) > MAX_MODEL_PAGE_BYTES {
                return Err("模型列表单页响应超过 4MB".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        if !(200..300).contains(&status) {
            let detail = error_detail(&String::from_utf8_lossy(&bytes)).replace(key, "[已隐藏]");
            return Err(format!("模型列表返回 HTTP {status}: {detail}"));
        }
        let value: Value =
            serde_json::from_slice(&bytes).map_err(|_| "服务未返回可识别的模型列表")?;
        let list_key = if protocol == ImageProtocol::Gemini || path == "/image-generation-models" {
            "models"
        } else {
            "data"
        };
        if !value.get(list_key).is_some_and(Value::is_array)
            && !(protocol == ImageProtocol::Gemini
                && value.as_object().is_some_and(|object| object.is_empty()))
        {
            return Err("服务未返回可识别的模型列表，可手动输入模型名称".into());
        }
        models.extend(image_protocol::parse_models(protocol, &value));
        token = value
            .get("nextPageToken")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .map(str::to_string);
        match &token {
            Some(token) if protocol == ImageProtocol::Gemini => {
                if !seen_tokens.insert(token.clone()) {
                    return Err("服务重复返回相同的模型列表分页标记".into());
                }
            }
            _ => {
                let mut models: Vec<_> = models.into_iter().collect();
                image_protocol::shortlist_models(protocol, base_url, &mut models);
                return Ok(models);
            }
        }
    }
    Err("模型列表分页过多，请手动输入模型名称".into())
}

#[derive(Debug, Serialize)]
pub struct Capabilities {
    pub workflows: Vec<&'static str>,
    pub protocols: [ImageProtocol; 3],
    pub recommended_sizes: Vec<&'static str>,
    pub max_generate_count: u8,
    pub max_batch_inputs: u8,
    pub max_references: u8,
}

pub fn capabilities() -> Capabilities {
    Capabilities {
        workflows: vec!["generate", "edit", "batch_edit", "multi_reference"],
        protocols: [
            ImageProtocol::OpenAi,
            ImageProtocol::Gemini,
            ImageProtocol::Xai,
        ],
        recommended_sizes: vec![
            "1024x1024",
            "1280x720",
            "720x1280",
            "1024x1536",
            "1536x1024",
            "2048x2048",
            "2048x1152",
            "1152x2048",
            "3840x2160",
            "2160x3840",
        ],
        max_generate_count: 10,
        max_batch_inputs: 20,
        max_references: 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_sizes_in_priority_order() {
        assert_eq!(infer_size("竖屏 4K 海报").0, "2160x3840");
        assert_eq!(infer_size("logo, square").0, "1024x1024");
        assert_eq!(infer_size("plain prompt").0, "1024x1024");
    }

    #[test]
    fn validates_size_alignment_and_bounds() {
        assert!(validate_size("1024x1024").is_ok());
        assert!(validate_size("1001x1000").is_err());
        assert!(validate_size("4096x4104").is_err());
    }

    #[test]
    fn official_gpt_image_2_rejects_incompatible_custom_sizes() {
        assert!(validate_gpt_image_2_size((3840, 2160)).is_ok());
        assert!(validate_gpt_image_2_size((1032, 1024)).is_err());
        assert!(validate_gpt_image_2_size((3072, 3072)).is_err());
        assert!(validate_gpt_image_2_size((256, 1024)).is_err());
        assert!(validate_gpt_image_2_size((512, 512)).is_err());
    }

    #[test]
    fn normalizes_base_urls_with_or_without_v1() {
        assert_eq!(
            image_protocol::endpoint(
                ImageProtocol::OpenAi,
                "https://example.test",
                "/images/generations"
            ),
            "https://example.test/v1/images/generations"
        );
        assert_eq!(
            image_protocol::endpoint(
                ImageProtocol::OpenAi,
                "https://example.test/v1",
                "/images/generations"
            ),
            "https://example.test/v1/images/generations"
        );
    }

    #[test]
    fn high_resolution_preserves_configured_and_explicit_models() {
        let mut request: ImageJobRequest = serde_json::from_value(json!({
            "channel": "image2", "workflow": "generate", "size": "3840x2160", "prompt": "a forest"
        }))
        .unwrap();
        let config = AppConfig::default();
        assert_eq!(selected_model(&request, &config), "gpt-image-2");
        request.model = Some("  custom/image-alias  ".into());
        assert_eq!(selected_model(&request, &config), "custom/image-alias");
    }

    #[test]
    fn retry_after_rejects_non_finite_numbers_and_caps_wait() {
        use reqwest::header::HeaderValue;
        assert_eq!(
            parse_retry_after(Some(&HeaderValue::from_static("NaN"))),
            None
        );
        assert_eq!(
            parse_retry_after(Some(&HeaderValue::from_static("10000"))),
            Some(120.0)
        );
    }

    #[test]
    fn discovers_gemini_models_across_pages_using_header_auth() {
        use std::{
            io::{BufRead, BufReader, Write},
            net::TcpListener,
            thread,
        };

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            for (path, body) in [
                (
                    "/v1beta/models",
                    r#"{"models":[{"name":"models/custom-image"}],"nextPageToken":"2+3"}"#,
                ),
                (
                    "/v1beta/models?pageToken=2%2B3",
                    r#"{"models":[{"name":"models/custom-image"},{"name":"models/second-image"}]}"#,
                ),
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let request: Vec<_> = BufReader::new(&mut stream)
                    .lines()
                    .map(Result::unwrap)
                    .take_while(|line| !line.is_empty())
                    .collect();
                assert_eq!(request[0], format!("GET {path} HTTP/1.1"));
                assert!(request
                    .iter()
                    .any(|line| line.eq_ignore_ascii_case("x-goog-api-key: fixture-key")));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
        });
        let client = build_client(&AppConfig::default()).unwrap();
        let models = tauri::async_runtime::block_on(discover_models(
            &client,
            ImageProtocol::Gemini,
            &base_url,
            "fixture-key",
        ))
        .unwrap();
        server.join().unwrap();
        assert_eq!(models, vec!["custom-image", "second-image"]);
    }

    #[test]
    fn trims_key_overrides_before_building_authorization_header() {
        assert_eq!(
            normalize_test_key(Some("  sk-test-key\r\n".into())),
            Some("sk-test-key".into())
        );
        assert_eq!(normalize_test_key(Some(" \t ".into())), None);
    }

    #[test]
    fn credential_rejection_names_the_configured_service() {
        let message = credential_rejection_message("https://api.example.test/v1", 401);
        assert!(message.contains("api.example.test"));
        assert!(message.contains("Base URL 与 Key 来自同一服务"));
    }

    #[test]
    fn preserves_landscape_and_portrait_ratio_labels() {
        assert_eq!(history_ratio("1536x1024"), 2);
        assert_eq!(history_ratio("1024x1536"), 3);
        assert_eq!(history_ratio("3840x2160"), 4);
        assert_eq!(history_ratio("2160x3840"), 5);
    }

    #[test]
    fn extracts_standard_and_markdown_payloads() {
        let value = json!({"data":[{"b64_json":"abc"}]});
        assert_eq!(collect_payloads(&value).len(), 1);
        assert!(payload_from_text("![image](https://cdn.example.test/a.png)").is_some());

        let sse = "data:{\"choices\":[{\"delta\":{\"content\":\"![image](https://cdn.example.test/b.png)\"}}]}\ndata: [DONE]";
        assert_eq!(collect_payloads(&parse_response(sse)).len(), 1);
    }
}
