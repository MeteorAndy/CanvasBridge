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
    #[serde(default)]
    pub favorite: bool,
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

pub fn toggle_favorite(gallery_dir: &str, id: &str) -> Result<bool, String> {
    let mut index = read_index(gallery_dir)?;
    let item = index
        .items
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("未找到项目: {id}"))?;
    item.favorite = !item.favorite;
    let new_state = item.favorite;
    write_index(gallery_dir, &index)?;
    Ok(new_state)
}

pub fn delete_batch(gallery_dir: &str, ids: &[String]) -> Result<u32, String> {
    let mut index = read_index(gallery_dir)?;
    let mut deleted = 0u32;
    for id in ids {
        if let Some(item) = index.items.iter().find(|i| &i.id == id).cloned()
        {
            let path = Path::new(gallery_dir).join(&item.filename);
            let _ = fs::remove_file(path);
            deleted += 1;
        }
    }
    index.items.retain(|i| !ids.contains(&i.id));
    write_index(gallery_dir, &index)?;
    Ok(deleted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir() -> String {
        let dir = std::env::temp_dir()
            .join(format!("gallery_test_{}", rand::random::<u32>()));
        fs::create_dir_all(&dir).unwrap();
        dir.to_string_lossy().to_string()
    }

    fn make_item(id: &str, favorite: bool) -> HistoryItem {
        HistoryItem {
            id: id.to_string(),
            filename: format!("{id}.png"),
            prompt: "test prompt".to_string(),
            revised_prompt: None,
            mode: "generate".to_string(),
            params: GalleryParams {
                ratio: 1,
                quality: "auto".to_string(),
                format: "png".to_string(),
                moderation: "auto".to_string(),
            },
            created_at: "2026-01-01T00:00:00Z".to_string(),
            favorite,
        }
    }

    #[test]
    fn test_toggle_favorite_on() {
        let dir = temp_dir();
        let index = GalleryIndex {
            items: vec![make_item("a", false)],
        };
        write_index(&dir, &index).unwrap();
        let result = toggle_favorite(&dir, "a").unwrap();
        assert!(result);
        let updated = read_index(&dir).unwrap();
        assert!(updated.items[0].favorite);
    }

    #[test]
    fn test_toggle_favorite_off() {
        let dir = temp_dir();
        let index = GalleryIndex {
            items: vec![make_item("b", true)],
        };
        write_index(&dir, &index).unwrap();
        let result = toggle_favorite(&dir, "b").unwrap();
        assert!(!result);
    }

    #[test]
    fn test_toggle_favorite_not_found() {
        let dir = temp_dir();
        let index = GalleryIndex {
            items: vec![make_item("c", false)],
        };
        write_index(&dir, &index).unwrap();
        let result = toggle_favorite(&dir, "nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_delete_batch() {
        let dir = temp_dir();
        fs::write(Path::new(&dir).join("x.png"), b"img").unwrap();
        fs::write(Path::new(&dir).join("y.png"), b"img").unwrap();
        let index = GalleryIndex {
            items: vec![
                make_item("x", false),
                make_item("y", false),
                make_item("z", false),
            ],
        };
        write_index(&dir, &index).unwrap();
        let deleted =
            delete_batch(&dir, &["x".to_string(), "y".to_string()])
                .unwrap();
        assert_eq!(deleted, 2);
        let updated = read_index(&dir).unwrap();
        assert_eq!(updated.items.len(), 1);
        assert_eq!(updated.items[0].id, "z");
        assert!(!Path::new(&dir).join("x.png").exists());
        assert!(!Path::new(&dir).join("y.png").exists());
    }

    #[test]
    fn test_favorite_field_defaults_false() {
        let json = r#"{"id":"old","filename":"old.png","prompt":"p","revised_prompt":null,"mode":"generate","params":{"ratio":1,"quality":"auto","format":"png","moderation":"auto"},"created_at":"2026-01-01T00:00:00Z"}"#;
        let item: HistoryItem = serde_json::from_str(json).unwrap();
        assert!(!item.favorite);
    }
}
