use image::{DynamicImage, GenericImage, GenericImageView, ImageFormat};
use serde::Serialize;
use std::{
    fs::{self, OpenOptions},
    io::{Cursor, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, ToSocketAddrs},
    path::{Path, PathBuf},
};

pub const MAX_INPUT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_TOTAL_INPUT_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_RESPONSE_BYTES: usize = 25 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ValidatedImage {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub dimensions: (u32, u32),
}

#[derive(Debug, Clone, Serialize)]
pub struct SavedFile {
    pub path: String,
    pub filename: String,
    pub format: String,
    pub actual_size: String,
    pub size_bytes: u64,
}

fn supported_format(raw: &[u8]) -> Result<(ImageFormat, &'static str, &'static str), String> {
    let format = image::guess_format(raw).map_err(|_| "无法识别图片格式".to_string())?;
    match format {
        ImageFormat::Png => Ok((format, "image/png", "png")),
        ImageFormat::Jpeg => Ok((format, "image/jpeg", "jpg")),
        ImageFormat::WebP => Ok((format, "image/webp", "webp")),
        _ => Err("仅支持 PNG、JPEG 和 WebP 图片".into()),
    }
}

pub fn validate_image_bytes(
    raw: &[u8],
    label: &str,
) -> Result<(ImageFormat, DynamicImage), String> {
    if raw.is_empty() {
        return Err(format!("{label} 为空文件"));
    }
    if raw.len() > MAX_INPUT_BYTES {
        return Err(format!("{label} 超过 4MB，请先压缩"));
    }
    let (format, _, _) = supported_format(raw).map_err(|e| format!("{label}: {e}"))?;
    let image = image::load_from_memory_with_format(raw, format)
        .map_err(|_| format!("{label} 无法完整解码，文件可能损坏或截断"))?;
    if image.width() < 16 || image.height() < 16 {
        return Err(format!("{label} 尺寸过小"));
    }
    Ok((format, image))
}

pub fn validate_image_path(path: &str, label: &str) -> Result<ValidatedImage, String> {
    let path = PathBuf::from(path);
    if !path.is_file() {
        return Err(format!("{label} 不存在: {}", path.display()));
    }
    let metadata = fs::metadata(&path).map_err(|e| format!("读取 {label} 元数据失败: {e}"))?;
    if metadata.len() > MAX_INPUT_BYTES as u64 {
        return Err(format!("{label} 超过 4MB，请先压缩"));
    }
    let bytes = fs::read(&path).map_err(|e| format!("读取 {label} 失败: {e}"))?;
    let (format, image) = validate_image_bytes(&bytes, label)?;
    let mime = match format {
        ImageFormat::Png => "image/png",
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::WebP => "image/webp",
        _ => unreachable!(),
    };
    Ok(ValidatedImage {
        path,
        bytes,
        mime,
        dimensions: image.dimensions(),
    })
}

pub fn validate_mask(path: &str, source_dimensions: (u32, u32)) -> Result<ValidatedImage, String> {
    let mask = validate_image_path(path, "编辑蒙版")?;
    let (format, image) = validate_image_bytes(&mask.bytes, "编辑蒙版")?;
    if format != ImageFormat::Png {
        return Err("编辑蒙版必须是 PNG".into());
    }
    if image.dimensions() != source_dimensions {
        return Err(format!(
            "编辑蒙版尺寸 {}x{} 必须与原图 {}x{} 一致",
            image.width(),
            image.height(),
            source_dimensions.0,
            source_dimensions.1
        ));
    }
    if !image.color().has_alpha() {
        return Err("编辑蒙版必须包含 alpha 通道；透明区域表示编辑区域".into());
    }
    Ok(mask)
}

pub fn stage_input(name: &str, bytes: &[u8]) -> Result<String, String> {
    let (format, _) = validate_image_bytes(bytes, "粘贴图片")?;
    let extension = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::WebP => "webp",
        _ => unreachable!(),
    };
    let safe_name: String = name
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        .take(32)
        .collect();
    let dir = std::env::temp_dir().join("com.gptimage2.app-inputs");
    fs::create_dir_all(&dir).map_err(|e| format!("创建临时输入目录失败: {e}"))?;
    let path = dir.join(format!(
        "{}_{}.{}",
        if safe_name.is_empty() {
            "clipboard"
        } else {
            &safe_name
        },
        crate::gallery::generate_id("input"),
        extension
    ));
    fs::write(&path, bytes).map_err(|e| format!("保存临时输入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

fn is_fake_ip(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    a == 198 && matches!(b, 18 | 19)
}

fn blocked_ipv4(ip: Ipv4Addr, allow_fake: bool) -> bool {
    let [a, b, c, _] = ip.octets();
    if is_fake_ip(ip) {
        return !allow_fake;
    }
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_unspecified()
        || a == 0
        || a >= 240
        || (a == 100 && (64..=127).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 192 && b == 0 && c == 2)
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
}

fn blocked_ipv6(ip: Ipv6Addr) -> bool {
    let segments = ip.segments();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || segments[0] & 0xfe00 == 0xfc00
        || segments[0] & 0xffc0 == 0xfe80
        || segments[0] == 0x2001 && segments[1] == 0x0db8
}

fn host_is_trusted(host: &str, trusted_hosts: &[String]) -> bool {
    let host = host.trim_end_matches('.').to_lowercase();
    trusted_hosts.iter().any(|trusted| {
        let trusted = trusted.trim().trim_end_matches('.').to_lowercase();
        !trusted.is_empty() && (host == trusted || host.ends_with(&format!(".{trusted}")))
    })
}

pub fn validate_download_url(
    url: &str,
    trusted_hosts: &[String],
    allow_fake_ip_download: bool,
) -> Result<reqwest::Url, String> {
    let parsed = reqwest::Url::parse(url).map_err(|e| format!("下载 URL 无效: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("下载 URL 仅允许 HTTP/HTTPS".into());
    }
    let host = parsed.host_str().ok_or("下载 URL 缺少主机名")?;
    let trusted_fake = allow_fake_ip_download && host_is_trusted(host, trusted_hosts);
    let addresses: Vec<IpAddr> = if let Ok(ip) = host.parse() {
        vec![ip]
    } else {
        let port = parsed.port_or_known_default().ok_or("下载 URL 缺少端口")?;
        (host, port)
            .to_socket_addrs()
            .map_err(|e| format!("下载主机解析失败: {e}"))?
            .map(|address| address.ip())
            .collect()
    };
    if addresses.is_empty() {
        return Err("下载主机没有可用地址".into());
    }
    for address in addresses {
        let blocked = match address {
            IpAddr::V4(ip) => blocked_ipv4(ip, trusted_fake),
            IpAddr::V6(ip) => ip
                .to_ipv4_mapped()
                .map_or_else(|| blocked_ipv6(ip), |v4| blocked_ipv4(v4, trusted_fake)),
        };
        if blocked {
            return Err(format!("下载地址 {address} 属于受限网络范围"));
        }
    }
    Ok(parsed)
}

pub async fn download_image(
    client: &reqwest::Client,
    url: &str,
    trusted_hosts: &[String],
    allow_fake_ip_download: bool,
) -> Result<Vec<u8>, String> {
    let url = validate_download_url(url, trusted_hosts, allow_fake_ip_download)?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("下载图片失败: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("下载图片失败: HTTP {}", response.status().as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err("远端图片超过 25MB".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("读取远端图片失败: {e}"))?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err("远端图片超过 25MB".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn normalize_image(image: DynamicImage, target: (u32, u32), mode: &str) -> DynamicImage {
    use image::imageops::FilterType;
    match mode {
        "stretch" => image.resize_exact(target.0, target.1, FilterType::Lanczos3),
        "cover" => image.resize_to_fill(target.0, target.1, FilterType::Lanczos3),
        _ => {
            let fitted = image.resize(target.0, target.1, FilterType::Lanczos3);
            let has_alpha = fitted.color().has_alpha();
            let mut canvas = if has_alpha {
                DynamicImage::new_rgba8(target.0, target.1)
            } else {
                DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                    target.0,
                    target.1,
                    image::Rgb([255, 255, 255]),
                ))
            };
            let x = (target.0 - fitted.width()) / 2;
            let y = (target.1 - fitted.height()) / 2;
            let _ = canvas.copy_from(&fitted, x, y);
            canvas
        }
    }
}

fn encode_image(image: &DynamicImage, format: &str, quality: u8) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    match format {
        "png" => image
            .write_to(&mut Cursor::new(&mut output), ImageFormat::Png)
            .map_err(|e| format!("PNG 编码失败: {e}"))?,
        "jpeg" | "jpg" => {
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, quality);
            encoder
                .encode_image(image)
                .map_err(|e| format!("JPEG 编码失败: {e}"))?;
        }
        "webp" => {
            let rgba = image.to_rgba8();
            let encoder = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
            output.extend_from_slice(&encoder.encode(quality as f32));
        }
        _ => return Err(format!("不支持的输出格式: {format}")),
    }
    Ok(output)
}

pub fn save_result(
    gallery_dir: &str,
    stem: &str,
    raw: &[u8],
    output_format: &str,
    encoding_quality: u8,
    normalize: Option<((u32, u32), &str)>,
) -> Result<SavedFile, String> {
    if raw.len() > MAX_RESPONSE_BYTES {
        return Err("图片响应超过 25MB".into());
    }
    let (source_format, _, source_extension) = supported_format(raw)?;
    let mut decoded = image::load_from_memory_with_format(raw, source_format)
        .map_err(|_| "图片响应无法完整解码".to_string())?;
    let normalized = normalize.is_some_and(|(_, mode)| mode != "backend");
    if let Some((target, mode)) = normalize.filter(|(_, mode)| *mode != "backend") {
        if target.0 as u64 * target.1 as u64 > 64 * 1024 * 1024 {
            return Err("请求尺寸超过本地后处理像素上限".into());
        }
        if decoded.dimensions() != target {
            decoded = normalize_image(decoded, target, mode);
        }
    }

    let format = match output_format {
        "auto" => match source_format {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::WebP => "webp",
            _ => unreachable!(),
        },
        "png" | "jpeg" | "webp" => output_format,
        _ => return Err("输出格式必须是 auto、png、jpeg 或 webp".into()),
    };
    let bytes = if !normalized && output_format == "auto" {
        raw.to_vec()
    } else {
        encode_image(&decoded, format, encoding_quality.clamp(10, 100))?
    };
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err("编码后的图片超过 25MB".into());
    }
    let extension = match format {
        "jpeg" => "jpg",
        "auto" => source_extension,
        other => other,
    };
    let dir = Path::new(gallery_dir);
    fs::create_dir_all(dir).map_err(|e| format!("创建图库目录失败: {e}"))?;
    let mut suffix = 1u32;
    let (path, filename) = loop {
        let filename = if suffix == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}_{suffix}.{extension}")
        };
        let path = dir.join(&filename);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                if let Err(e) = file.write_all(&bytes) {
                    let _ = fs::remove_file(&path);
                    return Err(format!("写入图片失败: {e}"));
                }
                break (path, filename);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => suffix += 1,
            Err(e) => return Err(format!("创建图片文件失败: {e}")),
        }
        if suffix > 1000 {
            return Err("同名图片过多，无法分配文件名".into());
        }
    };
    let actual = image::load_from_memory(&bytes).map_err(|e| format!("复核图片失败: {e}"))?;
    Ok(SavedFile {
        path: path
            .canonicalize()
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned(),
        filename,
        format: format.into(),
        actual_size: format!("{}x{}", actual.width(), actual.height()),
        size_bytes: bytes.len() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_fake_ip_rules() {
        assert!(blocked_ipv4("127.0.0.1".parse().unwrap(), false));
        assert!(blocked_ipv4("198.18.1.2".parse().unwrap(), false));
        assert!(!blocked_ipv4("198.18.1.2".parse().unwrap(), true));
        assert!(!blocked_ipv4("8.8.8.8".parse().unwrap(), false));
        assert!(blocked_ipv6("fc00::1".parse().unwrap()));
        assert!(blocked_ipv6("fe80::1".parse().unwrap()));
        assert!(!blocked_ipv6("2606:4700:4700::1111".parse().unwrap()));
    }

    #[test]
    fn rejects_non_image_input() {
        assert!(validate_image_bytes(b"not an image", "test").is_err());
    }

    #[test]
    fn trusted_host_matches_subdomain_only() {
        let hosts = vec!["example.com".into()];
        assert!(host_is_trusted("cdn.example.com", &hosts));
        assert!(!host_is_trusted("example.com.evil.test", &hosts));
    }

    #[test]
    fn webp_encoding_round_trips() {
        let image = DynamicImage::new_rgba8(3, 2);
        let encoded = encode_image(&image, "webp", 80).unwrap();
        let decoded = image::load_from_memory(&encoded).unwrap();
        assert_eq!(decoded.dimensions(), (3, 2));
    }
}
