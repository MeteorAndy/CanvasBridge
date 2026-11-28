use crate::image_io::ValidatedImage;
use base64::engine::{general_purpose::STANDARD, Engine};
use reqwest::{header::HeaderValue, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageProtocol {
    #[default]
    #[serde(rename = "openai")]
    OpenAi,
    Gemini,
    Xai,
}

pub(crate) fn endpoint(protocol: ImageProtocol, base_url: &str, path: &str) -> String {
    let base_url = base_url.trim_end_matches('/');
    let path = path.trim_start_matches('/');
    let has_version = reqwest::Url::parse(base_url).ok().is_some_and(|url| {
        let mut segments = url.path().rsplit('/');
        match segments.next() {
            Some("openai") => segments.next().is_some_and(is_api_version),
            Some(segment) => is_api_version(segment),
            None => false,
        }
    });
    if has_version {
        format!("{base_url}/{path}")
    } else {
        let version = match protocol {
            ImageProtocol::Gemini => "v1beta",
            ImageProtocol::OpenAi | ImageProtocol::Xai => "v1",
        };
        format!("{base_url}/{version}/{path}")
    }
}

fn is_api_version(segment: &str) -> bool {
    let Some(version) = segment.strip_prefix('v') else {
        return false;
    };
    let suffix = version.trim_start_matches(|ch: char| ch.is_ascii_digit());
    if suffix.len() == version.len() {
        return false;
    }
    suffix.is_empty()
        || suffix
            .strip_prefix("beta")
            .or_else(|| suffix.strip_prefix("alpha"))
            .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
}

pub(crate) fn authenticate(
    protocol: ImageProtocol,
    request: RequestBuilder,
    key: &str,
) -> RequestBuilder {
    match protocol {
        ImageProtocol::Gemini => match HeaderValue::from_str(key) {
            Ok(mut header) => {
                header.set_sensitive(true);
                request.header("x-goog-api-key", header)
            }
            Err(_) => request.header("x-goog-api-key", key),
        },
        ImageProtocol::OpenAi | ImageProtocol::Xai => request.bearer_auth(key),
    }
}

pub(crate) fn parse_models(protocol: ImageProtocol, response: &Value) -> Vec<String> {
    if protocol == ImageProtocol::Xai && response["models"].is_array() {
        return array_items(&response["models"])
            .filter(|model| accepts_image_output(model))
            .flat_map(|model| std::iter::once(&model["id"]).chain(array_items(&model["aliases"])))
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|model| !model.is_empty())
            .map(str::to_owned)
            .collect();
    }
    let (collection, identifier) = match protocol {
        ImageProtocol::Gemini => ("models", "name"),
        ImageProtocol::OpenAi | ImageProtocol::Xai => ("data", "id"),
    };
    array_items(&response[collection])
        .filter(|model| accepts_image_output(model))
        .filter_map(|model| model[identifier].as_str())
        .map(|model| match protocol {
            ImageProtocol::Gemini => gemini_model_id(model),
            ImageProtocol::OpenAi | ImageProtocol::Xai => model.trim(),
        })
        .filter(|model| !model.is_empty())
        .map(str::to_owned)
        .collect()
}

fn accepts_image_output(model: &Value) -> bool {
    model
        .get("outputModalities")
        .or_else(|| model.get("output_modalities"))
        .and_then(Value::as_array)
        .map_or(true, |modalities| {
            modalities.is_empty()
                || modalities.iter().filter_map(Value::as_str).any(|modality| {
                    modality.eq_ignore_ascii_case("image") || modality.starts_with("image/")
                })
        })
}

pub(crate) fn shortlist_models(protocol: ImageProtocol, base_url: &str, models: &mut Vec<String>) {
    let Ok(url) = reqwest::Url::parse(base_url) else {
        return;
    };
    let known_image_model: fn(&str) -> bool = match (protocol, url.host_str()) {
        (ImageProtocol::Gemini, Some("generativelanguage.googleapis.com")) => |model| {
            (model.starts_with("gemini-") && model.contains("-image"))
                || model.starts_with("gemini-nano-banana-")
                || is_imagen(model)
        },
        (ImageProtocol::OpenAi, Some("api.openai.com")) => |model| {
            ["gpt-image-", "chatgpt-image-", "dall-e-"]
                .iter()
                .any(|prefix| model.starts_with(prefix))
        },
        _ => return,
    };
    if models.iter().any(|model| known_image_model(model)) {
        models.retain(|model| known_image_model(model));
    }
}

fn array_items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn gemini_model_id(model: &str) -> &str {
    let model = model.trim();
    model.strip_prefix("models/").unwrap_or(model)
}

pub(crate) fn is_imagen(model: &str) -> bool {
    gemini_model_id(model).starts_with("imagen-")
}

const IMAGEN_RATIOS: &[(&str, f64)] = &[
    ("1:1", 1.0),
    ("3:4", 0.75),
    ("4:3", 4.0 / 3.0),
    ("9:16", 9.0 / 16.0),
    ("16:9", 16.0 / 9.0),
];
const GEMINI_RATIOS: &[(&str, f64)] = &[
    ("2:3", 2.0 / 3.0),
    ("3:2", 1.5),
    ("4:5", 0.8),
    ("5:4", 1.25),
    ("21:9", 21.0 / 9.0),
];
const GEMINI_FLASH_RATIOS: &[(&str, f64)] =
    &[("1:4", 0.25), ("4:1", 4.0), ("1:8", 0.125), ("8:1", 8.0)];
const XAI_RATIOS: &[(&str, f64)] = &[
    ("2:3", 2.0 / 3.0),
    ("3:2", 1.5),
    ("1:2", 0.5),
    ("2:1", 2.0),
    ("9:19.5", 9.0 / 19.5),
    ("19.5:9", 19.5 / 9.0),
    ("9:20", 9.0 / 20.0),
    ("20:9", 20.0 / 9.0),
    ("21:9", 21.0 / 9.0),
    ("5:2", 2.5),
];

fn aspect_ratio(
    (width, height): (u32, u32),
    extra_ratios: &[&[(&'static str, f64)]],
) -> &'static str {
    let ratio = width as f64 / height as f64;
    IMAGEN_RATIOS
        .iter()
        .chain(extra_ratios.iter().flat_map(|ratios| ratios.iter()))
        .min_by(|left, right| {
            // Relative error treats portrait and landscape counterparts equally.
            (ratio / left.1)
                .ln()
                .abs()
                .total_cmp(&(ratio / right.1).ln().abs())
        })
        .map(|&(label, _)| label)
        .unwrap_or("1:1")
}

fn resolution((width, height): (u32, u32)) -> &'static str {
    match width.max(height) {
        0..=1599 => "1K",
        1600..=2999 => "2K",
        _ => "4K",
    }
}

pub(crate) fn gemini_request(
    model: &str,
    prompt: &str,
    dimensions: (u32, u32),
    images: &[ValidatedImage],
) -> Result<(String, Value), String> {
    let model = gemini_model_id(model);
    if model.is_empty()
        || matches!(model, "." | "..")
        || !model
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "-_.".contains(ch))
    {
        return Err(
            "Gemini 模型名称只允许字母、数字、连字符、下划线和点，可包含 models/ 前缀".into(),
        );
    }

    let resolution = resolution(dimensions);
    if is_imagen(model) {
        if !images.is_empty() {
            return Err("Imagen 接口只支持文生图，请选择支持图片输入的 Gemini 模型".into());
        }
        let supports_2k = model.starts_with("imagen-4") && !model.contains("-fast-");
        if resolution == "4K" || (resolution == "2K" && !supports_2k) {
            return Err(format!(
                "所选 Imagen 模型不支持 {resolution} 输出，请调整尺寸"
            ));
        }
        let mut body = json!({
            "instances": [{ "prompt": prompt }],
            "parameters": { "sampleCount": 1, "aspectRatio": aspect_ratio(dimensions, &[]) },
        });
        if supports_2k && resolution == "2K" {
            body["parameters"]["sampleImageSize"] = json!(resolution);
        }
        return Ok((format!("/models/{model}:predict"), body));
    }

    if model.starts_with("gemini-2.5-flash-image") && resolution != "1K" {
        return Err(format!(
            "所选 Gemini 模型不支持 {resolution} 输出，请调整尺寸"
        ));
    }
    let ratio = if model.starts_with("gemini-3.1-flash-image")
        || model.starts_with("gemini-nano-banana-2.1")
    {
        aspect_ratio(dimensions, &[GEMINI_RATIOS, GEMINI_FLASH_RATIOS])
    } else {
        aspect_ratio(dimensions, &[GEMINI_RATIOS])
    };
    let mut parts = vec![json!({"text": prompt})];
    parts.extend(images.iter().map(|image| {
        json!({"inlineData": {"mimeType": image.mime, "data": STANDARD.encode(&image.bytes)}})
    }));
    let mut body = json!({
        "contents": [{"parts": parts}],
        "generationConfig": {
            "responseModalities": ["TEXT", "IMAGE"],
            "imageConfig": { "aspectRatio": ratio },
        },
    });
    if resolution != "1K" {
        body["generationConfig"]["imageConfig"]["imageSize"] = json!(resolution);
    }
    Ok((format!("/models/{model}:generateContent"), body))
}

pub(crate) fn gemini_images(response: &Value) -> Vec<String> {
    let imagen = array_items(&response["predictions"])
        .filter_map(|prediction| prediction["bytesBase64Encoded"].as_str());
    let gemini = array_items(&response["candidates"])
        .flat_map(|candidate| array_items(&candidate["content"]["parts"]))
        .filter(|part| part["thought"].as_bool() != Some(true))
        .filter_map(|part| {
            let inline = part.get("inlineData").or_else(|| part.get("inline_data"))?;
            let mime_type = inline.get("mimeType").or_else(|| inline.get("mime_type"));
            if mime_type
                .and_then(Value::as_str)
                .is_some_and(|mime| !mime.starts_with("image/"))
            {
                return None;
            }
            inline["data"].as_str()
        });
    imagen
        .chain(gemini)
        .filter(|data| !data.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) const XAI_MAX_IMAGES: usize = 5;

pub(crate) fn xai_request(
    model: &str,
    prompt: &str,
    dimensions: (u32, u32),
    images: &[ValidatedImage],
    response_format: &str,
) -> Result<(String, Value), String> {
    let resolution = match resolution(dimensions) {
        "1K" => "1k",
        "2K" => "2k",
        _ => return Err("xAI 图像接口最高支持 2K 输出，请调整尺寸".into()),
    };
    if images.len() > XAI_MAX_IMAGES {
        return Err(format!("xAI 图像编辑最多支持 {XAI_MAX_IMAGES} 张输入图片"));
    }
    let mut body = json!({
        "model": model,
        "prompt": prompt,
        "n": 1,
        "aspect_ratio": aspect_ratio(dimensions, &[XAI_RATIOS]),
        "resolution": resolution,
        "response_format": response_format,
    });
    let path = match images {
        [] => "/images/generations",
        [image] => {
            body["image"] = xai_image(image);
            "/images/edits"
        }
        images => {
            body["images"] = Value::Array(images.iter().map(xai_image).collect());
            "/images/edits"
        }
    };
    Ok((path.into(), body))
}

fn xai_image(image: &ValidatedImage) -> Value {
    json!({
        "url": format!("data:{};base64,{}", image.mime, STANDARD.encode(&image.bytes)),
        "type": "image_url",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> ValidatedImage {
        ValidatedImage {
            path: Default::default(),
            bytes: b"image".to_vec(),
            mime: "image/png",
            dimensions: (1024, 1024),
        }
    }

    #[test]
    fn endpoints_keep_explicit_version_and_use_protocol_default() {
        assert_eq!(
            endpoint(
                ImageProtocol::OpenAi,
                "https://example.com/api/v3/",
                "/models"
            ),
            "https://example.com/api/v3/models"
        );
        assert_eq!(
            endpoint(ImageProtocol::Gemini, "https://example.com", "/models"),
            "https://example.com/v1beta/models"
        );
        assert_eq!(
            endpoint(
                ImageProtocol::Gemini,
                "https://example.com/prefix/v1",
                "models"
            ),
            "https://example.com/prefix/v1/models"
        );
        assert_eq!(
            endpoint(ImageProtocol::Xai, "https://example.com", "models"),
            "https://example.com/v1/models"
        );
        assert_eq!(
            endpoint(
                ImageProtocol::OpenAi,
                "https://example.com/v1beta/openai/",
                "models"
            ),
            "https://example.com/v1beta/openai/models"
        );
    }

    #[test]
    fn authentication_uses_only_the_protocol_header() {
        let client = reqwest::Client::new();
        let gemini = authenticate(
            ImageProtocol::Gemini,
            client.get("https://example.com/models"),
            "test-key",
        )
        .build()
        .unwrap();
        assert_eq!(gemini.headers()["x-goog-api-key"], "test-key");
        assert!(gemini.headers()["x-goog-api-key"].is_sensitive());
        assert!(!gemini
            .headers()
            .contains_key(reqwest::header::AUTHORIZATION));

        let xai = authenticate(
            ImageProtocol::Xai,
            client.get("https://example.com/models"),
            "test-key",
        )
        .build()
        .unwrap();
        assert_eq!(
            xai.headers()[reqwest::header::AUTHORIZATION],
            "Bearer test-key"
        );
        assert!(!xai.headers().contains_key("x-goog-api-key"));
    }

    #[test]
    fn model_discovery_extracts_provider_identifiers() {
        assert_eq!(
            parse_models(
                ImageProtocol::OpenAi,
                &json!({"data": [{"id": "some-image"}]})
            ),
            ["some-image"]
        );
        assert_eq!(
            parse_models(
                ImageProtocol::Gemini,
                &json!({"models": [{"name": "models/imagen-4"}, {"name": "relay-alias"}]})
            ),
            ["imagen-4", "relay-alias"]
        );
        assert_eq!(
            parse_models(
                ImageProtocol::Xai,
                &json!({"models": [
                    {"id": "grok-imagine-image-2.0", "aliases": ["grok-imagine-image"], "output_modalities": ["image"]},
                    {"id": "grok-text", "output_modalities": ["text"]},
                ]})
            ),
            ["grok-imagine-image-2.0", "grok-imagine-image"]
        );
    }

    #[test]
    fn official_catalogs_are_shortlisted_and_custom_aliases_are_preserved() {
        let mut models = vec![
            "gemini-2.5-flash-image".into(),
            "gemini-nano-banana-2.1".into(),
            "custom-alias".into(),
        ];
        shortlist_models(ImageProtocol::Gemini, "https://relay.invalid", &mut models);
        assert_eq!(
            models,
            [
                "gemini-2.5-flash-image",
                "gemini-nano-banana-2.1",
                "custom-alias"
            ]
        );
        shortlist_models(
            ImageProtocol::Gemini,
            "https://generativelanguage.googleapis.com",
            &mut models,
        );
        assert_eq!(models, ["gemini-2.5-flash-image", "gemini-nano-banana-2.1"]);
    }

    #[test]
    fn gemini_uses_the_selected_model_for_generation_and_editing() {
        let (path, body) =
            gemini_request("models/imagen-4.0-generate-001", "draw", (2048, 1152), &[]).unwrap();
        assert_eq!(path, "/models/imagen-4.0-generate-001:predict");
        assert_eq!(body["parameters"]["sampleImageSize"], "2K");
        assert_eq!(body["parameters"]["aspectRatio"], "16:9");

        let (path, body) = gemini_request(
            "gemini-3.1-flash-image-preview",
            "edit",
            (1024, 4096),
            &[input()],
        )
        .unwrap();
        assert_eq!(
            path,
            "/models/gemini-3.1-flash-image-preview:generateContent"
        );
        assert_eq!(body["generationConfig"]["imageConfig"]["imageSize"], "4K");
        assert_eq!(
            body["generationConfig"]["imageConfig"]["aspectRatio"],
            "1:4"
        );
        assert_eq!(
            body["contents"][0]["parts"][1]["inlineData"]["data"],
            "aW1hZ2U="
        );
    }

    #[test]
    fn gemini_extracts_imagen_and_inline_images_only() {
        let response = json!({
            "predictions": [{"bytesBase64Encoded": "imagen"}],
            "candidates": [{"content": {"parts": [
                {"text": "result"},
                {"inlineData": {"mimeType": "image/png", "data": "gemini"}},
                {"thought": true, "inlineData": {"mimeType": "image/png", "data": "draft"}},
                {"inlineData": {"mimeType": "audio/wav", "data": "audio"}},
            ]}}],
        });
        assert_eq!(gemini_images(&response), ["imagen", "gemini"]);
    }

    #[test]
    fn xai_distinguishes_generation_and_single_or_multiple_edits() {
        let (path, body) =
            xai_request("custom-model", "draw", (1024, 1024), &[], "b64_json").unwrap();
        assert_eq!(path, "/images/generations");
        assert_eq!(body["response_format"], "b64_json");
        assert_eq!(body["model"], "custom-model");

        let (path, body) =
            xai_request("custom-model", "edit", (2048, 1152), &[input()], "url").unwrap();
        assert_eq!(path, "/images/edits");
        assert_eq!(body["image"]["url"], "data:image/png;base64,aW1hZ2U=");
        assert_eq!(body["resolution"], "2k");
        assert_eq!(body["aspect_ratio"], "16:9");

        let (path, body) = xai_request(
            "custom-model",
            "combine",
            (1024, 1024),
            &[input(), input()],
            "url",
        )
        .unwrap();
        assert_eq!(path, "/images/edits");
        assert_eq!(body["images"].as_array().unwrap().len(), 2);
        assert!(body.get("image").is_none());
    }

    #[test]
    fn invalid_model_paths_and_unsupported_sizes_fail_without_model_switches() {
        assert!(gemini_request("models/a/b", "draw", (1024, 1024), &[]).is_err());
        assert!(gemini_request("imagen-4.0-fast-generate-001", "draw", (2048, 2048), &[]).is_err());
        assert!(gemini_request("gemini-2.5-flash-image", "draw", (4096, 4096), &[]).is_err());
        assert!(
            gemini_request("imagen-4.0-generate-001", "edit", (1024, 1024), &[input()]).is_err()
        );
        assert!(xai_request("custom-model", "draw", (4096, 4096), &[], "url").is_err());
        assert!(xai_request(
            "custom-model",
            "edit",
            (1024, 1024),
            &vec![input(); 6],
            "url"
        )
        .is_err());
    }
}
