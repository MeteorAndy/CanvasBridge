use crate::{
    config::{self, AppConfig, Channel},
    gallery, image_io,
};
use base64::Engine;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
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

fn validate_size(channel: Channel, size: &str) -> Result<(u32, u32), String> {
    let (width, height) = parse_size(size).ok_or("尺寸格式必须是 WxH，例如 1024x1024")?;
    if width == 0 || height == 0 {
        return Err("尺寸必须为正整数".into());
    }
    if channel == Channel::Image2 {
        if !(256..=4096).contains(&width) || !(256..=4096).contains(&height) {
            return Err("Image2 边长必须在 256–4096 之间".into());
        }
        if width % 8 != 0 || height % 8 != 0 {
            return Err("Image2 宽高必须是 8 的倍数".into());
        }
    } else if width as u64 * height as u64 > 64 * 1024 * 1024 {
        return Err("Grok 请求尺寸超过 64MP 本地处理上限".into());
    }
    Ok((width, height))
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

fn endpoint(base_url: &str, path: &str) -> String {
    let base = base_url.trim_end_matches('/');
    if base.ends_with("/v1") {
        format!("{base}{}", path.strip_prefix("/v1").unwrap_or(path))
    } else {
        format!("{base}{path}")
    }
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
    let dimensions = validate_size(request.channel, &requested_size)?;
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
            if request.channel == Channel::Grok {
                return Err("Grok 不支持批量编辑，请改用 Image2".into());
            }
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
    if request.channel == Channel::Grok && request.mask_path.is_some() {
        return Err("Grok 不支持编辑蒙版".into());
    }
    if request.workflow != Workflow::Generate && request.channel == Channel::Image2 && tier == "4k"
    {
        return Err("带参考图的 4K 已禁用；请先生成 1K/2K 结果，再使用文生图升至 4K".into());
    }
    if request.workflow == Workflow::Generate
        && request.channel == Channel::Image2
        && matches!(tier, "2k" | "4k")
        && count > 1
    {
        notes.push(format!(
            "{tier} 文生图仅允许 1 张，已将数量从 {count} 调整为 1"
        ));
        count = 1;
    }
    let model = request
        .model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| match request.channel {
            Channel::Image2 => config.image2_model.clone(),
            Channel::Grok => config.grok_model.clone(),
        });
    let model = if request.channel == Channel::Image2
        && matches!(tier, "2k" | "4k")
        && !model.to_lowercase().contains("pro")
    {
        notes.push(format!("尺寸 {requested_size} 自动切换到 gpt-image-2-pro"));
        "gpt-image-2-pro".into()
    } else {
        model
    };
    if request.channel == Channel::Grok && !model.to_lowercase().starts_with("grok-") {
        return Err("Grok 通道必须使用 grok-imagine-image-* 模型".into());
    }
    if request.channel == Channel::Image2 && model.to_lowercase().starts_with("grok-") {
        return Err("Image2 通道不能使用 Grok 模型".into());
    }
    let key = config::read_credential(request.channel)?.ok_or_else(|| match request.channel {
        Channel::Image2 => "尚未配置 Image2 Key".to_string(),
        Channel::Grok => "尚未配置 Grok Key".to_string(),
    })?;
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
    key: &str,
    request: &ApiRequest,
    cancelled: Arc<AtomicBool>,
) -> Result<ApiResponse, String> {
    let mut builder = client.post(&request.url).bearer_auth(key);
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
    let retry_after = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<f64>().ok())
        .map(|seconds| seconds.clamp(0.0, 120.0));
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

fn response_formats(config: &AppConfig) -> Vec<&'static str> {
    match config.response_format.as_str() {
        "url" => vec!["url"],
        "b64_json" => vec!["b64_json"],
        _ => vec!["url", "b64_json"],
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

fn grok_resolution(dimensions: (u32, u32)) -> &'static str {
    if dimensions.0.max(dimensions.1) >= 1600 {
        "2k"
    } else {
        "1k"
    }
}

fn grok_aspect_ratio((width, height): (u32, u32)) -> &'static str {
    const RATIOS: &[(&str, f64)] = &[
        ("1:1", 1.0),
        ("16:9", 16.0 / 9.0),
        ("9:16", 9.0 / 16.0),
        ("4:3", 4.0 / 3.0),
        ("3:4", 3.0 / 4.0),
        ("3:2", 1.5),
        ("2:3", 2.0 / 3.0),
        ("2:1", 2.0),
        ("1:2", 0.5),
    ];
    let ratio = width as f64 / height as f64;
    RATIOS
        .iter()
        .min_by(|a, b| (a.1 - ratio).abs().total_cmp(&(b.1 - ratio).abs()))
        .map(|entry| entry.0)
        .unwrap_or("1:1")
}

fn common_json(prepared: &PreparedJob, format: &str) -> Value {
    let mut body = json!({
        "model": prepared.model,
        "prompt": prepared.request.prompt,
        "response_format": format,
    });
    if let Some(quality) = prepared
        .request
        .model_quality
        .as_deref()
        .filter(|value| !value.is_empty() && *value != "auto")
    {
        body["quality"] = Value::String(quality.into());
    }
    if prepared.request.channel == Channel::Image2 {
        if let Some(moderation) = prepared
            .request
            .moderation
            .as_deref()
            .filter(|value| !value.is_empty() && *value != "auto")
        {
            body["moderation"] = Value::String(moderation.into());
        }
    }
    body
}

fn common_fields(prepared: &PreparedJob, format: &str, prompt: &str) -> Vec<(String, String)> {
    let mut fields = vec![
        ("model".into(), prepared.model.clone()),
        ("prompt".into(), prompt.into()),
        ("size".into(), prepared.requested_size.clone()),
        ("response_format".into(), format.into()),
    ];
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
    if prepared.request.input_fidelity {
        fields.push(("input_fidelity".into(), "high".into()));
    }
    fields
}

async fn save_payloads(
    prepared: &PreparedJob,
    payloads: &[ImagePayload],
    stem: &str,
    normalize_grok: bool,
) -> (Vec<image_io::SavedFile>, Vec<String>) {
    let mut saved = Vec::new();
    let mut errors = Vec::new();
    for (index, payload) in payloads.iter().enumerate() {
        match payload_bytes(prepared, payload).await.and_then(|bytes| {
            let normalize = normalize_grok.then_some((
                prepared.requested_dimensions,
                prepared.config.grok_size_mode.as_str(),
            ));
            image_io::save_result(
                &prepared.gallery_dir,
                &format!("{stem}_{}", index + 1),
                &bytes,
                &prepared.request.output_format,
                prepared.request.encoding_quality,
                normalize,
            )
        }) {
            Ok(file) => saved.push(file),
            Err(error) => errors.push(format!("#{} {error}", index + 1)),
        }
    }
    (saved, errors)
}

async fn generate_image2_one(prepared: &PreparedJob, index: usize) -> OperationResult {
    let mut notes = Vec::new();
    let mut errors = Vec::new();
    let mut used_fallback = false;
    let high = matches!(size_tier(prepared.requested_dimensions), "2k" | "4k");
    let allow_fallback = prepared
        .request
        .allow_fallback
        .unwrap_or(prepared.config.allow_fallback);
    for format in response_formats(&prepared.config) {
        let mut body = common_json(prepared, format);
        body["n"] = json!(1);
        body["size"] = Value::String(prepared.requested_size.clone());
        if prepared.request.output_format != "auto" {
            body["output_format"] = Value::String(prepared.request.output_format.clone());
        }
        let request = ApiRequest {
            url: endpoint(&prepared.config.base_url, "/v1/images/generations"),
            body: RequestBody::Json(body),
        };
        let mut response = match call_with_retry(prepared, &request, high, high, &mut notes).await {
            Ok(response) => response,
            Err(error) => {
                return OperationResult {
                    saved: vec![],
                    errors: vec![error],
                    notes,
                    used_fallback,
                    revised_prompt: None,
                }
            }
        };
        if !(200..300).contains(&response.status)
            && high
            && allow_fallback
            && FALLBACK.contains(&effective_status(response.status, &response.text))
        {
            used_fallback = true;
            notes.push(format!(
                "generations HTTP {}，降级到 chat stream；请求尺寸可能无法兑现",
                response.status
            ));
            let mut fallback_body = json!({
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
                fallback_body["quality"] = Value::String(quality.into());
            }
            let fallback = ApiRequest {
                url: endpoint(&prepared.config.base_url, "/v1/chat/completions"),
                body: RequestBody::Json(fallback_body),
            };
            response = match call_with_retry(prepared, &fallback, true, high, &mut notes).await {
                Ok(response) => response,
                Err(error) => {
                    return OperationResult {
                        saved: vec![],
                        errors: vec![error],
                        notes,
                        used_fallback,
                        revised_prompt: None,
                    }
                }
            };
        }
        if !(200..300).contains(&response.status) {
            errors.push(format!(
                "HTTP {}: {}",
                response.status,
                error_detail(&response.text)
            ));
            break;
        }
        let value = parse_response(&response.text);
        let revised = revised_prompt(&value);
        let payloads = collect_payloads(&value);
        let (saved, save_errors) = save_payloads(
            prepared,
            &payloads[..payloads.len().min(1)],
            &format!("gen_{}_{}", prepared.job_id, index + 1),
            false,
        )
        .await;
        if !saved.is_empty() {
            if format == "b64_json" {
                notes.push("URL 结果不可用，已通过 b64_json 落盘".into());
            }
            return OperationResult {
                saved,
                errors: save_errors,
                notes,
                used_fallback,
                revised_prompt: revised,
            };
        }
        errors.extend(save_errors);
    }
    OperationResult {
        saved: vec![],
        errors,
        notes,
        used_fallback,
        revised_prompt: None,
    }
}

async fn generate_grok(prepared: &PreparedJob) -> OperationResult {
    let mut notes = vec![format!(
        "Grok 映射为 resolution={}、aspect_ratio={}",
        grok_resolution(prepared.requested_dimensions),
        grok_aspect_ratio(prepared.requested_dimensions)
    )];
    let mut errors = Vec::new();
    for format in response_formats(&prepared.config) {
        let mut body = common_json(prepared, format);
        body["n"] = json!(prepared.count);
        body["resolution"] = json!(grok_resolution(prepared.requested_dimensions));
        body["aspect_ratio"] = json!(grok_aspect_ratio(prepared.requested_dimensions));
        let request = ApiRequest {
            url: endpoint(&prepared.config.base_url, "/v1/images/generations"),
            body: RequestBody::Json(body),
        };
        let response = match call_with_retry(prepared, &request, true, false, &mut notes).await {
            Ok(response) => response,
            Err(error) => {
                return OperationResult {
                    saved: vec![],
                    errors: vec![error],
                    notes,
                    used_fallback: false,
                    revised_prompt: None,
                }
            }
        };
        if !(200..300).contains(&response.status) {
            errors.push(format!(
                "HTTP {}: {}",
                response.status,
                error_detail(&response.text)
            ));
            break;
        }
        let value = parse_response(&response.text);
        let payloads = collect_payloads(&value);
        let limit = payloads.len().min(prepared.count);
        let (saved, save_errors) = save_payloads(
            prepared,
            &payloads[..limit],
            &format!("grok_{}", prepared.job_id),
            true,
        )
        .await;
        if !saved.is_empty() {
            if saved.len() < prepared.count {
                notes.push(format!(
                    "Grok 返回 {} 张，少于请求的 {} 张",
                    saved.len(),
                    prepared.count
                ));
            }
            return OperationResult {
                saved,
                errors: save_errors,
                notes,
                used_fallback: false,
                revised_prompt: revised_prompt(&value),
            };
        }
        errors.extend(save_errors);
    }
    OperationResult {
        saved: vec![],
        errors,
        notes,
        used_fallback: false,
        revised_prompt: None,
    }
}

async fn edit_one(prepared: &PreparedJob, path: &str, index: usize) -> OperationResult {
    let mut notes = Vec::new();
    let mut errors = Vec::new();
    let source = match image_io::validate_image_path(path, &format!("源图片 #{}", index + 1)) {
        Ok(source) => source,
        Err(error) => {
            return OperationResult {
                saved: vec![],
                errors: vec![error],
                notes,
                used_fallback: false,
                revised_prompt: None,
            }
        }
    };
    if prepared.request.channel == Channel::Grok {
        let mut body = common_json(prepared, "url");
        body["n"] = json!(1);
        body["resolution"] = json!(grok_resolution(prepared.requested_dimensions));
        body["aspect_ratio"] = json!(grok_aspect_ratio(prepared.requested_dimensions));
        body["reference_image"] = Value::String(data_url(&source));
        for format in response_formats(&prepared.config) {
            body["response_format"] = Value::String(format.into());
            let request = ApiRequest {
                url: endpoint(&prepared.config.base_url, "/v1/images/generations"),
                body: RequestBody::Json(body.clone()),
            };
            let response = match call_with_retry(prepared, &request, true, false, &mut notes).await
            {
                Ok(response) => response,
                Err(error) => {
                    return OperationResult {
                        saved: vec![],
                        errors: vec![error],
                        notes,
                        used_fallback: false,
                        revised_prompt: None,
                    }
                }
            };
            if !(200..300).contains(&response.status) {
                errors.push(format!(
                    "HTTP {}: {}",
                    response.status,
                    error_detail(&response.text)
                ));
                break;
            }
            let value = parse_response(&response.text);
            let payloads = collect_payloads(&value);
            let (saved, save_errors) = save_payloads(
                prepared,
                &payloads[..payloads.len().min(1)],
                &format!("edit_{}_{}", prepared.job_id, index + 1),
                true,
            )
            .await;
            if !saved.is_empty() {
                return OperationResult {
                    saved,
                    errors: save_errors,
                    notes,
                    used_fallback: false,
                    revised_prompt: revised_prompt(&value),
                };
            }
            errors.extend(save_errors);
        }
        return OperationResult {
            saved: vec![],
            errors,
            notes,
            used_fallback: false,
            revised_prompt: None,
        };
    }

    let mask = match prepared.request.mask_path.as_deref() {
        Some(mask_path) => match image_io::validate_mask(mask_path, source.dimensions) {
            Ok(mask) => Some(mask),
            Err(error) => {
                return OperationResult {
                    saved: vec![],
                    errors: vec![error],
                    notes,
                    used_fallback: false,
                    revised_prompt: None,
                }
            }
        },
        None => None,
    };
    let high = matches!(size_tier(prepared.requested_dimensions), "2k" | "4k");
    let allow_fallback = prepared
        .request
        .allow_fallback
        .unwrap_or(prepared.config.allow_fallback);
    let mut used_fallback = false;
    for format in response_formats(&prepared.config) {
        let mut files = vec![FilePart {
            field: "image".into(),
            filename: source
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("image.png")
                .into(),
            mime: source.mime.into(),
            bytes: source.bytes.clone(),
        }];
        if let Some(mask) = &mask {
            files.push(FilePart {
                field: "mask".into(),
                filename: "mask.png".into(),
                mime: "image/png".into(),
                bytes: mask.bytes.clone(),
            });
        }
        let request = ApiRequest {
            url: endpoint(&prepared.config.base_url, "/v1/images/edits"),
            body: RequestBody::Multipart {
                fields: common_fields(prepared, format, &prepared.request.prompt),
                files,
            },
        };
        let mut response = match call_with_retry(prepared, &request, high, high, &mut notes).await {
            Ok(response) => response,
            Err(error) => {
                return OperationResult {
                    saved: vec![],
                    errors: vec![error],
                    notes,
                    used_fallback,
                    revised_prompt: None,
                }
            }
        };
        if !(200..300).contains(&response.status)
            && allow_fallback
            && FALLBACK.contains(&effective_status(response.status, &response.text))
        {
            used_fallback = true;
            notes.push(format!(
                "edits HTTP {}，降级到 chat stream；请求尺寸可能无法兑现",
                response.status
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
                url: endpoint(&prepared.config.base_url, "/v1/chat/completions"),
                body: RequestBody::Json(
                    json!({"model":prepared.model,"messages":[{"role":"user","content":content}],"stream":true}),
                ),
            };
            response = match call_with_retry(prepared, &fallback, high, high, &mut notes).await {
                Ok(response) => response,
                Err(error) => {
                    return OperationResult {
                        saved: vec![],
                        errors: vec![error],
                        notes,
                        used_fallback,
                        revised_prompt: None,
                    }
                }
            };
        }
        if !(200..300).contains(&response.status) {
            errors.push(format!(
                "HTTP {}: {}",
                response.status,
                error_detail(&response.text)
            ));
            break;
        }
        let value = parse_response(&response.text);
        let payloads = collect_payloads(&value);
        let (saved, save_errors) = save_payloads(
            prepared,
            &payloads[..payloads.len().min(1)],
            &format!("edit_{}_{}", prepared.job_id, index + 1),
            false,
        )
        .await;
        if !saved.is_empty() {
            return OperationResult {
                saved,
                errors: save_errors,
                notes,
                used_fallback,
                revised_prompt: revised_prompt(&value),
            };
        }
        errors.extend(save_errors);
    }
    OperationResult {
        saved: vec![],
        errors,
        notes,
        used_fallback,
        revised_prompt: None,
    }
}

async fn multi_reference(prepared: &PreparedJob) -> OperationResult {
    let mut notes = Vec::new();
    let mut errors = Vec::new();
    let mut sources = Vec::new();
    let mut total = 0usize;
    for (index, path) in prepared.request.input_paths.iter().enumerate() {
        match image_io::validate_image_path(path, &format!("参考图 #{}", index + 1)) {
            Ok(source) => {
                total += source.bytes.len();
                if total > image_io::MAX_TOTAL_INPUT_BYTES {
                    return OperationResult {
                        saved: vec![],
                        errors: vec!["参考图总大小超过 8MB".into()],
                        notes,
                        used_fallback: false,
                        revised_prompt: None,
                    };
                }
                sources.push(source);
            }
            Err(error) => {
                return OperationResult {
                    saved: vec![],
                    errors: vec![error],
                    notes,
                    used_fallback: false,
                    revised_prompt: None,
                }
            }
        }
    }
    let full_prompt = format!(
        "Reference images are provided. Synthesize their visual elements into ONE single new image. Do not create a collage unless explicitly requested.\n\nInstruction:\n{}",
        prepared.request.prompt
    );
    if prepared.request.channel == Channel::Grok {
        let image_urls: Vec<_> = sources.iter().map(data_url).collect();
        for format in response_formats(&prepared.config) {
            let mut body = common_json(prepared, format);
            body["prompt"] = Value::String(full_prompt.clone());
            body["n"] = json!(1);
            body["resolution"] = json!(grok_resolution(prepared.requested_dimensions));
            body["aspect_ratio"] = json!(grok_aspect_ratio(prepared.requested_dimensions));
            body["image_urls"] = json!(image_urls);
            let request = ApiRequest {
                url: endpoint(&prepared.config.base_url, "/v1/images/generations"),
                body: RequestBody::Json(body),
            };
            let response = match call_with_retry(prepared, &request, true, false, &mut notes).await
            {
                Ok(response) => response,
                Err(error) => {
                    return OperationResult {
                        saved: vec![],
                        errors: vec![error],
                        notes,
                        used_fallback: false,
                        revised_prompt: None,
                    }
                }
            };
            if !(200..300).contains(&response.status) {
                errors.push(format!(
                    "HTTP {}: {}",
                    response.status,
                    error_detail(&response.text)
                ));
                break;
            }
            let value = parse_response(&response.text);
            let payloads = collect_payloads(&value);
            let (saved, save_errors) = save_payloads(
                prepared,
                &payloads[..payloads.len().min(1)],
                &format!("multiref_{}", prepared.job_id),
                true,
            )
            .await;
            if !saved.is_empty() {
                return OperationResult {
                    saved,
                    errors: save_errors,
                    notes,
                    used_fallback: false,
                    revised_prompt: revised_prompt(&value),
                };
            }
            errors.extend(save_errors);
        }
        return OperationResult {
            saved: vec![],
            errors,
            notes,
            used_fallback: false,
            revised_prompt: None,
        };
    }

    let high = size_tier(prepared.requested_dimensions) == "2k";
    let allow_fallback = prepared
        .request
        .allow_fallback
        .unwrap_or(prepared.config.allow_fallback);
    let image_urls: Vec<_> = sources.iter().map(data_url).collect();
    let mut used_fallback = false;
    for format in response_formats(&prepared.config) {
        let files = sources
            .iter()
            .map(|source| FilePart {
                field: "image[]".into(),
                filename: source
                    .path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("reference.png")
                    .into(),
                mime: source.mime.into(),
                bytes: source.bytes.clone(),
            })
            .collect();
        let request = ApiRequest {
            url: endpoint(&prepared.config.base_url, "/v1/images/edits"),
            body: RequestBody::Multipart {
                fields: common_fields(prepared, format, &full_prompt),
                files,
            },
        };
        let mut response = match call_with_retry(prepared, &request, high, high, &mut notes).await {
            Ok(response) => response,
            Err(error) => {
                return OperationResult {
                    saved: vec![],
                    errors: vec![error],
                    notes,
                    used_fallback,
                    revised_prompt: None,
                }
            }
        };
        if !(200..300).contains(&response.status)
            && allow_fallback
            && FALLBACK.contains(&effective_status(response.status, &response.text))
        {
            used_fallback = true;
            notes.push(format!(
                "多图 edits HTTP {}，降级到 chat stream",
                response.status
            ));
            let fallback = ApiRequest {
                url: endpoint(&prepared.config.base_url, "/v1/chat/completions"),
                body: RequestBody::Json(json!({
                    "model":prepared.model,
                    "messages":[{"role":"user","content":full_prompt}],
                    "image_urls":image_urls,
                    "size":prepared.requested_size,
                    "stream":true,
                })),
            };
            response = match call_with_retry(prepared, &fallback, high, high, &mut notes).await {
                Ok(response) => response,
                Err(error) => {
                    return OperationResult {
                        saved: vec![],
                        errors: vec![error],
                        notes,
                        used_fallback,
                        revised_prompt: None,
                    }
                }
            };
        }
        if !(200..300).contains(&response.status) {
            errors.push(format!(
                "HTTP {}: {}",
                response.status,
                error_detail(&response.text)
            ));
            break;
        }
        let value = parse_response(&response.text);
        let payloads = collect_payloads(&value);
        let (saved, save_errors) = save_payloads(
            prepared,
            &payloads[..payloads.len().min(1)],
            &format!("multiref_{}", prepared.job_id),
            false,
        )
        .await;
        if !saved.is_empty() {
            return OperationResult {
                saved,
                errors: save_errors,
                notes,
                used_fallback,
                revised_prompt: revised_prompt(&value),
            };
        }
        errors.extend(save_errors);
    }
    OperationResult {
        saved: vec![],
        errors,
        notes,
        used_fallback,
        revised_prompt: None,
    }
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
    let job_id = gallery::generate_id("job");
    let cancelled = manager.begin(&job_id)?;
    let result = run_job_inner(request, job_id.clone(), cancelled, app).await;
    manager.finish(&job_id);
    result
}

async fn run_job_inner(
    request: ImageJobRequest,
    job_id: String,
    cancelled: Arc<AtomicBool>,
    app: &AppHandle,
) -> Result<ImageJobResponse, String> {
    let started_at = Instant::now();
    let config = config::read_config()?;
    let prepared = prepare(request, config, job_id.clone(), cancelled)?;
    let mut job_record = persist_job_start(&prepared)?;
    let total = prepared.count;
    emit_progress(app, &job_id, 0, total, "任务已开始");
    let mut operations: Vec<(usize, Option<String>, OperationResult)> = Vec::new();

    match prepared.request.workflow {
        Workflow::Generate if prepared.request.channel == Channel::Grok => {
            operations.push((0, None, generate_grok(&prepared).await));
        }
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
                            tauri::async_runtime::spawn(async move {
                                generate_image2_one(&task, index).await
                            }),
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
                    operations.push((index, None, generate_image2_one(&prepared, index).await));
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
) -> Result<ChannelTestResult, String> {
    let mut config = config::read_config()?;
    if let Some(base_url) = base_url.filter(|value| !value.trim().is_empty()) {
        config.base_url = base_url.trim().trim_end_matches('/').into();
    }
    let key = match normalize_test_key(key_override) {
        Some(key) => key,
        None => config::read_credential(channel)?.ok_or("请先输入或保存 API Key")?,
    };
    let client = build_client(&config)?;
    let response = client
        .get(endpoint(&config.base_url, "/v1/models"))
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| format!("连接失败: {e}"))?;
    let status = response.status().as_u16();
    let text = response
        .text()
        .await
        .map_err(|e| format!("读取模型列表失败: {e}"))?;
    if matches!(status, 401 | 403) {
        return Err(credential_rejection_message(&config.base_url, status));
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "模型列表返回 HTTP {status}: {}",
            error_detail(&text)
        ));
    }
    let value: Value = serde_json::from_str(&text).map_err(|_| "服务未返回可识别的模型列表")?;
    let models: Vec<String> = value
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let valid = match channel {
        Channel::Image2 => models.iter().any(|model| model.starts_with("gpt-image-2")),
        Channel::Grok => models
            .iter()
            .any(|model| model.starts_with("grok-imagine-image-")),
    };
    if !valid {
        return Err(match channel {
            Channel::Image2 => "该 Key 所在分组看不到 gpt-image-2 系列模型".into(),
            Channel::Grok => "该 Key 所在分组看不到 grok-imagine-image-* 模型".into(),
        });
    }
    Ok(ChannelTestResult {
        channel,
        status: "verified".into(),
        models,
        message: "连接与模型分组验证通过".into(),
    })
}

#[derive(Debug, Serialize)]
pub struct Capabilities {
    pub workflows: Vec<&'static str>,
    pub image2_models: Vec<&'static str>,
    pub grok_models: Vec<&'static str>,
    pub recommended_sizes: Vec<&'static str>,
    pub max_generate_count: u8,
    pub max_batch_inputs: u8,
    pub max_references: u8,
}

pub fn capabilities() -> Capabilities {
    Capabilities {
        workflows: vec!["generate", "edit", "batch_edit", "multi_reference"],
        image2_models: vec!["gpt-image-2", "gpt-image-2-pro"],
        grok_models: vec![
            "grok-imagine-image-lite",
            "grok-imagine-image",
            "grok-imagine-image-pro",
            "grok-imagine-image-edit",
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
    fn validates_image2_alignment() {
        assert!(validate_size(Channel::Image2, "1024x1024").is_ok());
        assert!(validate_size(Channel::Image2, "1001x1000").is_err());
        assert!(validate_size(Channel::Grok, "1001x1000").is_ok());
    }

    #[test]
    fn normalizes_base_urls_with_or_without_v1() {
        assert_eq!(
            endpoint("https://example.test", "/v1/images/generations"),
            "https://example.test/v1/images/generations"
        );
        assert_eq!(
            endpoint("https://example.test/v1", "/v1/images/generations"),
            "https://example.test/v1/images/generations"
        );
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
