mod config;
mod gallery;
mod image_io;
mod image_protocol;
mod image_service;

use config::Channel;
use image_protocol::ImageProtocol;
use image_service::{ImageJobRequest, ImageJobResponse, JobManager};
use tauri::{AppHandle, State};

const GROK_ENABLED: bool = false;

fn ensure_channel_enabled(channel: Channel) -> Result<(), String> {
    if !GROK_ENABLED && channel == Channel::Grok {
        return Err("该图像通道当前不可用".into());
    }
    Ok(())
}

fn gallery_dir() -> Result<String, String> {
    Ok(config::read_config()?.gallery_dir.unwrap_or_else(|| {
        config::default_gallery_path()
            .to_string_lossy()
            .into_owned()
    }))
}

#[tauri::command]
async fn get_config() -> Result<config::PublicConfig, String> {
    config::public_config(config::read_config()?)
}

#[tauri::command]
async fn save_config(request: config::ConfigUpdate) -> Result<config::PublicConfig, String> {
    config::apply_update(request)
}

#[tauri::command]
async fn has_config() -> Result<bool, String> {
    let config = config::read_config()?;
    Ok(config::read_credential(&config, Channel::Image2)?.is_some())
}

#[tauri::command]
async fn test_channel(
    channel: Channel,
    key_override: Option<String>,
    base_url: Option<String>,
    protocol: Option<ImageProtocol>,
    use_shell_proxy: Option<bool>,
) -> Result<image_service::ChannelTestResult, String> {
    ensure_channel_enabled(channel)?;
    image_service::test_channel(channel, key_override, base_url, protocol, use_shell_proxy).await
}

#[tauri::command]
fn get_capabilities() -> image_service::Capabilities {
    image_service::capabilities()
}

#[tauri::command]
async fn start_image_job(
    request: ImageJobRequest,
    manager: State<'_, JobManager>,
    app: AppHandle,
) -> Result<ImageJobResponse, String> {
    ensure_channel_enabled(request.channel)?;
    image_service::run_job(request, &manager, &app).await
}

#[tauri::command]
fn cancel_image_job(manager: State<'_, JobManager>) -> Result<bool, String> {
    manager.cancel()
}

#[tauri::command]
async fn retry_image_job(
    job_id: String,
    manager: State<'_, JobManager>,
    app: AppHandle,
) -> Result<ImageJobResponse, String> {
    let dir = gallery_dir()?;
    let job = gallery::get_job(&dir, &job_id)?;
    let mut request: ImageJobRequest = serde_json::from_value(job.request)
        .map_err(|_| "该历史任务来自旧版，缺少可重试参数".to_string())?;
    ensure_channel_enabled(request.channel)?;
    let failed: Vec<_> = job
        .items
        .iter()
        .filter(|item| !matches!(item.status.as_str(), "completed" | "fallback"))
        .collect();
    if failed.is_empty() {
        return Err("该任务没有失败项".into());
    }
    match request.workflow {
        image_service::Workflow::Generate => request.count = failed.len().min(10) as u8,
        image_service::Workflow::BatchEdit => {
            request.input_paths = failed
                .iter()
                .filter_map(|item| item.input_path.clone())
                .collect();
            if request.input_paths.is_empty() {
                return Err("失败项缺少源文件路径".into());
            }
        }
        image_service::Workflow::Edit | image_service::Workflow::MultiReference => {}
    }
    image_service::retry_job(request, job.protocol, job.api_base_url, &manager, &app).await
}

#[tauri::command]
fn stage_image_input(name: String, bytes: Vec<u8>) -> Result<String, String> {
    image_io::stage_input(&name, &bytes)
}

#[tauri::command]
async fn get_history() -> Result<Vec<gallery::HistoryItem>, String> {
    gallery::read_index(&gallery_dir()?).map(|index| index.items)
}

#[tauri::command]
async fn get_job_history() -> Result<Vec<gallery::JobRecord>, String> {
    gallery::read_index(&gallery_dir()?).map(|index| index.jobs)
}

#[tauri::command]
async fn delete_history_item(id: String) -> Result<(), String> {
    gallery::delete_item(&gallery_dir()?, &id)
}

#[tauri::command]
async fn set_gallery_dir(path: String) -> Result<(), String> {
    let mut current = config::read_config()?;
    current.gallery_dir = Some(path);
    config::write_config(&current)
}

#[tauri::command]
async fn gallery_toggle_favorite(id: String) -> Result<bool, String> {
    gallery::toggle_favorite(&gallery_dir()?, &id)
}

#[tauri::command]
async fn gallery_delete_batch(ids: Vec<String>) -> Result<u32, String> {
    gallery::delete_batch(&gallery_dir()?, &ids)
}

#[tauri::command]
async fn gallery_open_in_explorer(id: String) -> Result<(), String> {
    let path = gallery::item_path(&gallery_dir()?, &id)?;
    opener::reveal(&path).map_err(|e| format!("打开文件位置失败: {e}"))
}

#[tauri::command]
async fn gallery_copy_to_clipboard(id: String) -> Result<(), String> {
    let path = gallery::item_path(&gallery_dir()?, &id)?;
    let bytes = std::fs::read(path).map_err(|e| format!("读取图片失败: {e}"))?;
    let image = image::load_from_memory(&bytes).map_err(|e| format!("解码图片失败: {e}"))?;
    let rgba = image.to_rgba8();
    let data = arboard::ImageData {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        bytes: std::borrow::Cow::Owned(rgba.into_raw()),
    };
    arboard::Clipboard::new()
        .map_err(|e| format!("无法访问剪贴板: {e}"))?
        .set_image(data)
        .map_err(|e| format!("复制到剪贴板失败: {e}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(JobManager::default())
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            has_config,
            test_channel,
            get_capabilities,
            start_image_job,
            cancel_image_job,
            retry_image_job,
            stage_image_input,
            get_history,
            get_job_history,
            delete_history_item,
            set_gallery_dir,
            gallery_toggle_favorite,
            gallery_delete_batch,
            gallery_open_in_explorer,
            gallery_copy_to_clipboard,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grok_channel_is_disabled() {
        assert_eq!(
            ensure_channel_enabled(Channel::Grok),
            Err("该图像通道当前不可用".into())
        );
        assert_eq!(ensure_channel_enabled(Channel::Image2), Ok(()));
    }
}
