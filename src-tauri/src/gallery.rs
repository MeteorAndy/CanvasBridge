use crate::image_protocol::ImageProtocol;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const INDEX_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryParams {
    #[serde(default)]
    pub ratio: i32,
    #[serde(default = "default_size")]
    pub size: String,
    #[serde(default = "default_auto")]
    pub quality: String,
    #[serde(default = "default_auto")]
    pub format: String,
    #[serde(default)]
    pub encoding_quality: u8,
    #[serde(default = "default_auto")]
    pub moderation: String,
}

impl Default for GalleryParams {
    fn default() -> Self {
        Self {
            ratio: 0,
            size: default_size(),
            quality: default_auto(),
            format: default_auto(),
            encoding_quality: 80,
            moderation: default_auto(),
        }
    }
}

fn default_size() -> String {
    "1024x1024".into()
}
fn default_auto() -> String {
    "auto".into()
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: String,
    pub filename: String,
    pub prompt: String,
    #[serde(default)]
    pub revised_prompt: Option<String>,
    pub mode: String,
    #[serde(default)]
    pub params: GalleryParams,
    pub created_at: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub job_id: String,
    #[serde(default = "default_image2")]
    pub channel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<ImageProtocol>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub requested_size: String,
    #[serde(default)]
    pub actual_size: Option<String>,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub used_fallback: bool,
    #[serde(default = "default_true")]
    pub size_honored: bool,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
}

fn default_image2() -> String {
    "image2".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobItemRecord {
    pub index: usize,
    #[serde(default)]
    pub input_path: Option<String>,
    pub status: String,
    #[serde(default)]
    pub result_id: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRecord {
    pub id: String,
    pub workflow: String,
    pub prompt: String,
    pub channel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<ImageProtocol>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_base_url: Option<String>,
    pub model: String,
    pub requested_size: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub source_paths: Vec<String>,
    #[serde(default)]
    pub mask_path: Option<String>,
    #[serde(default)]
    pub request: serde_json::Value,
    #[serde(default)]
    pub result_ids: Vec<String>,
    #[serde(default)]
    pub items: Vec<JobItemRecord>,
    #[serde(default)]
    pub notes: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryIndex {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub jobs: Vec<JobRecord>,
    #[serde(default)]
    pub items: Vec<HistoryItem>,
}

impl Default for GalleryIndex {
    fn default() -> Self {
        Self {
            version: INDEX_VERSION,
            jobs: Vec::new(),
            items: Vec::new(),
        }
    }
}

fn index_path(gallery_dir: &str) -> PathBuf {
    Path::new(gallery_dir).join(".gpt-image-index.json")
}

pub fn read_index(gallery_dir: &str) -> Result<GalleryIndex, String> {
    let path = index_path(gallery_dir);
    if !path.exists() {
        return Ok(GalleryIndex::default());
    }
    let data = fs::read_to_string(&path).map_err(|e| format!("读取图库索引失败: {e}"))?;
    let mut index: GalleryIndex = serde_json::from_str(&data).unwrap_or_default();
    if index.version < INDEX_VERSION {
        migrate_legacy(&mut index);
        write_index(gallery_dir, &index)?;
    }
    Ok(index)
}

fn migrate_legacy(index: &mut GalleryIndex) {
    let now = chrono::Utc::now().to_rfc3339();
    for item in &mut index.items {
        if item.job_id.is_empty() {
            item.job_id = format!("legacy_{}", item.id);
        }
        if item.requested_size.is_empty() {
            item.requested_size = item.params.size.clone();
        }
        if item.model.is_empty() {
            item.model = "gpt-image-2".into();
        }
        if !index.jobs.iter().any(|job| job.id == item.job_id) {
            index.jobs.push(JobRecord {
                id: item.job_id.clone(),
                workflow: item.mode.clone(),
                prompt: item.prompt.clone(),
                channel: item.channel.clone(),
                protocol: item.protocol,
                api_base_url: None,
                model: item.model.clone(),
                requested_size: item.requested_size.clone(),
                status: "completed".into(),
                created_at: item.created_at.clone(),
                updated_at: now.clone(),
                duration_ms: None,
                source_paths: Vec::new(),
                mask_path: None,
                request: serde_json::Value::Null,
                result_ids: vec![item.id.clone()],
                items: vec![JobItemRecord {
                    index: 0,
                    input_path: None,
                    status: "completed".into(),
                    result_id: Some(item.id.clone()),
                    error: None,
                }],
                notes: Vec::new(),
                errors: Vec::new(),
            });
        }
    }
    index.version = INDEX_VERSION;
}

pub fn write_index(gallery_dir: &str, index: &GalleryIndex) -> Result<(), String> {
    fs::create_dir_all(gallery_dir).map_err(|e| format!("创建图库目录失败: {e}"))?;
    let path = index_path(gallery_dir);
    let data =
        serde_json::to_string_pretty(index).map_err(|e| format!("序列化图库索引失败: {e}"))?;
    fs::write(path, data).map_err(|e| format!("写入图库索引失败: {e}"))
}

pub fn generate_id(prefix: &str) -> String {
    let now = chrono::Local::now();
    let suffix: u32 = rand::random();
    format!("{prefix}_{}_{suffix:08x}", now.format("%Y%m%d_%H%M%S"))
}

pub fn upsert_job(gallery_dir: &str, job: JobRecord) -> Result<(), String> {
    let mut index = read_index(gallery_dir)?;
    if let Some(existing) = index.jobs.iter_mut().find(|existing| existing.id == job.id) {
        *existing = job;
    } else {
        index.jobs.insert(0, job);
    }
    write_index(gallery_dir, &index)
}

pub fn add_result(gallery_dir: &str, item: HistoryItem) -> Result<(), String> {
    let mut index = read_index(gallery_dir)?;
    if let Some(job) = index.jobs.iter_mut().find(|job| job.id == item.job_id) {
        if !job.result_ids.contains(&item.id) {
            job.result_ids.push(item.id.clone());
        }
    }
    index.items.insert(0, item);
    write_index(gallery_dir, &index)
}

pub fn get_job(gallery_dir: &str, job_id: &str) -> Result<JobRecord, String> {
    read_index(gallery_dir)?
        .jobs
        .into_iter()
        .find(|job| job.id == job_id)
        .ok_or_else(|| "未找到图像任务".into())
}

fn safe_item_path(gallery_dir: &str, filename: &str) -> Result<PathBuf, String> {
    if Path::new(filename)
        .file_name()
        .and_then(|name| name.to_str())
        != Some(filename)
    {
        return Err("图库索引包含非法文件名".into());
    }
    Ok(Path::new(gallery_dir).join(filename))
}

pub fn item_path(gallery_dir: &str, id: &str) -> Result<PathBuf, String> {
    let index = read_index(gallery_dir)?;
    let item = index
        .items
        .iter()
        .find(|item| item.id == id)
        .ok_or("未找到项目")?;
    safe_item_path(gallery_dir, &item.filename)
}

pub fn delete_item(gallery_dir: &str, id: &str) -> Result<(), String> {
    let mut index = read_index(gallery_dir)?;
    let item = index.items.iter().find(|item| item.id == id).cloned();
    index.items.retain(|item| item.id != id);
    for job in &mut index.jobs {
        job.result_ids.retain(|result_id| result_id != id);
        for outcome in &mut job.items {
            if outcome.result_id.as_deref() == Some(id) {
                outcome.result_id = None;
            }
        }
    }
    write_index(gallery_dir, &index)?;
    if let Some(item) = item {
        let path = safe_item_path(gallery_dir, &item.filename)?;
        if path.exists() {
            fs::remove_file(path).map_err(|e| format!("删除图片失败: {e}"))?;
        }
    }
    Ok(())
}

pub fn toggle_favorite(gallery_dir: &str, id: &str) -> Result<bool, String> {
    let mut index = read_index(gallery_dir)?;
    let item = index
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or("未找到项目")?;
    item.favorite = !item.favorite;
    let favorite = item.favorite;
    write_index(gallery_dir, &index)?;
    Ok(favorite)
}

pub fn delete_batch(gallery_dir: &str, ids: &[String]) -> Result<u32, String> {
    let mut deleted = 0;
    for id in ids {
        if delete_item(gallery_dir, id).is_ok() {
            deleted += 1;
        }
    }
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy_item() -> HistoryItem {
        serde_json::from_str(
            r#"{
          "id":"old","filename":"old.png","prompt":"p","mode":"generate",
          "params":{"ratio":1,"quality":"auto","format":"png","moderation":"auto"},
          "created_at":"2026-01-01T00:00:00Z"
        }"#,
        )
        .unwrap()
    }

    #[test]
    fn legacy_item_gets_job_and_defaults() {
        let mut index = GalleryIndex {
            version: 0,
            jobs: vec![],
            items: vec![legacy_item()],
        };
        migrate_legacy(&mut index);
        assert_eq!(index.version, 2);
        assert_eq!(index.jobs.len(), 1);
        assert_eq!(index.items[0].job_id, "legacy_old");
        assert!(!index.items[0].favorite);
        assert_eq!(index.jobs[0].duration_ms, None);
    }

    #[test]
    fn rejects_nested_index_filename() {
        assert!(safe_item_path("C:/gallery", "../secret.png").is_err());
        assert!(safe_item_path("C:/gallery", "ok.png").is_ok());
    }
}
