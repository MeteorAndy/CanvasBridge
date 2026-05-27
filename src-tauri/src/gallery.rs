use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GalleryParams {
    pub ratio: i32,
    pub quality: String,
    pub format: String,
    pub moderation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: String,
    pub filename: String,
    pub prompt: String,
    pub revised_prompt: Option<String>,
    pub mode: String,
    pub params: GalleryParams,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GalleryIndex {
    pub items: Vec<HistoryItem>,
}

fn index_path(gallery_dir: &str) -> PathBuf {
    Path::new(gallery_dir).join(".gpt-image-index.json")
}

pub fn read_index(gallery_dir: &str) -> Result<GalleryIndex, String> {
    let path = index_path(gallery_dir);
    if !path.exists() {
        return Ok(GalleryIndex::default());
    }
    let data = fs::read_to_string(&path).map_err(|e| format!("读取索引失败: {e}"))?;
    Ok(serde_json::from_str(&data).unwrap_or_default())
}

pub fn write_index(gallery_dir: &str, index: &GalleryIndex) -> Result<(), String> {
    let path = index_path(gallery_dir);
    let data =
        serde_json::to_string_pretty(index).map_err(|e| format!("序列化索引失败: {e}"))?;
    fs::write(&path, data).map_err(|e| format!("写入索引失败: {e}"))
}

pub fn generate_id() -> String {
    let now = chrono::Local::now();
    let hex: u16 = rand::random();
    format!("{}_{:04x}", now.format("%Y%m%d_%H%M%S"), hex)
}

pub fn save_image(
    gallery_dir: &str,
    image_bytes: &[u8],
    id: &str,
    format: &str,
) -> Result<String, String> {
    fs::create_dir_all(gallery_dir).map_err(|e| format!("创建图库目录失败: {e}"))?;
    let filename = format!("{id}.{format}");
    let path = Path::new(gallery_dir).join(&filename);
    fs::write(&path, image_bytes).map_err(|e| format!("保存图片失败: {e}"))?;
    Ok(filename)
}

pub fn delete_item(gallery_dir: &str, id: &str) -> Result<(), String> {
    let mut index = read_index(gallery_dir)?;
    let item = index.items.iter().find(|i| i.id == id).cloned();
    index.items.retain(|i| i.id != id);
    write_index(gallery_dir, &index)?;
    if let Some(item) = item {
        let path = Path::new(gallery_dir).join(&item.filename);
        let _ = fs::remove_file(path);
    }
    Ok(())
}
