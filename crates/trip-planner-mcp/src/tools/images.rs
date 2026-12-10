use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::ImageFormat;
use serde::Deserialize;
use serde_json::{json, Value};
use trip_planner_core::vault::{
    read_validated_image_file, validate_image_fit, PreloadedImage, VaultService,
};
use url::Url;

use crate::protocol::{parse_tool_args, ToolCallResult, ToolDefinition, ToolError};

use super::canvas::CanvasCardView;
use super::ToolRegistry;

pub const DEFAULT_REMOTE_IMAGE_TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_REMOTE_IMAGE_BYTES: usize = 15 * 1024 * 1024;
const MAX_REMOTE_IMAGE_REDIRECTS: u32 = 5;

#[derive(Debug, Clone, Copy)]
pub struct RemoteImagePolicy {
    pub timeout: Duration,
    pub max_bytes: usize,
}

impl Default for RemoteImagePolicy {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_REMOTE_IMAGE_TIMEOUT,
            max_bytes: MAX_REMOTE_IMAGE_BYTES,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GetCardImageArgs {
    card_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AttachCardImageArgs {
    card_id: String,
    #[serde(default)]
    image_path: Option<String>,
    #[serde(default)]
    image_url: Option<String>,
    #[serde(default)]
    image_fit: Option<String>,
}

/// Card image inspection and attachment tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "get_card_image",
            description: "Read a Card's saved image asset from the Vault and return it as MCP image content (base64 + MIME type) for visual inspection.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "card_id": {
                        "type": "string",
                        "description": "ID of the Card whose image should be inspected."
                    }
                },
                "required": ["card_id"],
                "additionalProperties": false
            }),
        },
        handle_get_card_image,
    );

    registry.register(
        ToolDefinition {
            name: "attach_card_image",
            description: "Attach or replace a Card's image from either a local image_path or a validated direct http(s) image_url (provide exactly one), with optional image_fit ('fill' or 'fit'). Cleans up replaced orphaned assets automatically.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "card_id": {
                        "type": "string",
                        "description": "ID of the Card to update."
                    },
                    "image_path": {
                        "type": ["string", "null"],
                        "description": "Local filesystem path to an image file. Mutually exclusive with image_url."
                    },
                    "image_url": {
                        "type": ["string", "null"],
                        "description": "Direct http:// or https:// image URL to download and validate. Mutually exclusive with image_path."
                    },
                    "image_fit": {
                        "type": "string",
                        "enum": ["fill", "fit"],
                        "description": "Optional image display mode: 'fill' (crop to fill) or 'fit' (letterbox). Omit to preserve the Card's current setting."
                    }
                },
                "required": ["card_id"],
                "additionalProperties": false
            }),
        },
        handle_attach_card_image,
    );
}

fn handle_get_card_image(
    vault: &VaultService,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: GetCardImageArgs = parse_tool_args(arguments)?;
    let asset = vault.read_card_image(&args.card_id)?;
    let mime_type = detect_image_mime_type(&asset.bytes, &asset.relative_path);
    let encoded = BASE64.encode(&asset.bytes);
    Ok(ToolCallResult::image(encoded, mime_type))
}

fn handle_attach_card_image(
    vault: &VaultService,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: AttachCardImageArgs = parse_tool_args(arguments)?;

    let validated_fit = match args.image_fit.as_deref() {
        Some(fit) => Some(validate_image_fit(Some(fit))?),
        None => None,
    };

    let source = parse_required_image_source(args.image_path, args.image_url)?;

    // Confirm the Card exists before performing local/remote image I/O.
    vault.get_card(&args.card_id)?;

    let preloaded = load_image_source(source)?;
    let updated = vault.attach_card_image_bytes(&args.card_id, preloaded, validated_fit)?;
    let view = CanvasCardView::from_card(vault.vault_root(), &updated);
    ToolCallResult::json(&json!({ "card": view }))
}

pub(super) enum ImageSource {
    LocalPath(String),
    RemoteUrl(String),
}

fn parse_required_image_source(
    image_path: Option<String>,
    image_url: Option<String>,
) -> Result<ImageSource, ToolError> {
    match (image_path, image_url) {
        (Some(path), None) => Ok(ImageSource::LocalPath(path)),
        (None, Some(url)) => Ok(ImageSource::RemoteUrl(url)),
        (None, None) => Err(ToolError::InvalidParams(
            "Provide either image_path or image_url".into(),
        )),
        (Some(_), Some(_)) => Err(ToolError::InvalidParams(
            "Provide either image_path or image_url, not both".into(),
        )),
    }
}

pub(super) fn resolve_optional_image_source(
    image_path: Option<String>,
    image_url: Option<String>,
) -> Result<Option<PreloadedImage>, ToolError> {
    match (image_path, image_url) {
        (None, None) => Ok(None),
        (Some(path), None) => Ok(Some(load_local_image(&path)?)),
        (None, Some(url)) => Ok(Some(fetch_remote_image(&url)?)),
        (Some(_), Some(_)) => Err(ToolError::InvalidParams(
            "Provide at most one of image_path or image_url, not both".into(),
        )),
    }
}

fn load_image_source(source: ImageSource) -> Result<PreloadedImage, ToolError> {
    match source {
        ImageSource::LocalPath(path) => load_local_image(&path),
        ImageSource::RemoteUrl(url) => fetch_remote_image(&url),
    }
}

pub(super) fn load_local_image(raw_path: &str) -> Result<PreloadedImage, ToolError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(ToolError::InvalidParams(
            "image_path cannot be empty".into(),
        ));
    }
    let path = expand_tilde_path(trimmed);
    let (bytes, extension) = read_validated_image_file(&path)?;
    Ok(PreloadedImage { bytes, extension })
}

pub fn fetch_remote_image(raw_url: &str) -> Result<PreloadedImage, ToolError> {
    fetch_remote_image_with_policy(raw_url, &RemoteImagePolicy::default())
}

pub fn fetch_remote_image_with_policy(
    raw_url: &str,
    policy: &RemoteImagePolicy,
) -> Result<PreloadedImage, ToolError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(ToolError::InvalidParams("image_url cannot be empty".into()));
    }

    let mut current_url = parse_http_image_url(trimmed, "image_url")?;
    let deadline = Instant::now() + policy.timeout;

    let response = {
        let mut redirects = 0u32;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(ToolError::Execution(
                    "Remote image download timed out".into(),
                ));
            }

            let is_loopback = match current_url.host() {
                Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
                Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
                Some(url::Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
                None => false,
            };

            let mut config_builder = ureq::Agent::config_builder()
                .timeout_global(Some(remaining))
                .max_redirects(0)
                .http_status_as_error(false);
            if is_loopback {
                config_builder = config_builder.proxy(None);
            }
            let agent: ureq::Agent = config_builder.build().into();

            let resp = agent.get(current_url.as_str()).call().map_err(|err| match err {
                ureq::Error::Timeout(kind) => {
                    ToolError::Execution(format!("Remote image download timed out ({kind:?})"))
                }
                other => ToolError::Execution(format!("Failed to download remote image: {other}")),
            })?;

            let status = resp.status().as_u16();
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                if redirects >= MAX_REMOTE_IMAGE_REDIRECTS {
                    return Err(ToolError::InvalidParams(format!(
                        "Remote image URL exceeded maximum redirects ({MAX_REMOTE_IMAGE_REDIRECTS})"
                    )));
                }
                let location = resp
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        ToolError::InvalidParams(format!(
                            "Remote image redirect (HTTP {status}) missing Location header"
                        ))
                    })?;
                let next_url = current_url.join(location).map_err(|err| {
                    ToolError::InvalidParams(format!(
                        "Invalid redirect URL '{location}': {err}"
                    ))
                })?;
                validate_http_url(&next_url, "Remote image redirect target")?;
                current_url = next_url;
                redirects += 1;
                continue;
            }

            if !(200..300).contains(&status) {
                return Err(ToolError::InvalidParams(format!(
                    "Remote image URL returned HTTP status {status}"
                )));
            }

            break resp;
        }
    };

    if let Some(content_len) = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
    {
        if content_len > policy.max_bytes as u64 {
            return Err(ToolError::InvalidParams(format!(
                "Remote image exceeds maximum allowed size of {} bytes (Content-Length: {content_len})",
                policy.max_bytes
            )));
        }
    }

    let mut bytes = Vec::new();
    let read_cap = (policy.max_bytes as u64).saturating_add(1);
    response
        .into_body()
        .into_reader()
        .take(read_cap)
        .read_to_end(&mut bytes)
        .map_err(|err| {
            ToolError::Execution(format!("Failed reading remote image response body: {err}"))
        })?;

    if bytes.len() > policy.max_bytes {
        return Err(ToolError::InvalidParams(format!(
            "Remote image exceeds maximum allowed size of {} bytes",
            policy.max_bytes
        )));
    }

    if bytes.is_empty() {
        return Err(ToolError::InvalidParams(
            "Remote image URL returned an empty response".into(),
        ));
    }

    let format = image::guess_format(&bytes).map_err(|_| {
        ToolError::InvalidParams(
            "Remote URL did not return a valid image (received HTML, text, or unsupported binary payload)".into(),
        )
    })?;
    let extension = canonical_extension_for_format(format).ok_or_else(|| {
        ToolError::InvalidParams(format!(
            "Unsupported remote image format: {format:?}"
        ))
    })?;

    image::load_from_memory_with_format(&bytes, format).map_err(|err| {
        ToolError::InvalidParams(format!(
            "Remote URL payload is not a valid {extension} image: {err}"
        ))
    })?;

    Ok(PreloadedImage {
        bytes,
        extension: extension.to_string(),
    })
}

fn parse_http_image_url(raw: &str, label: &str) -> Result<Url, ToolError> {
    let parsed = Url::parse(raw)
        .map_err(|err| ToolError::InvalidParams(format!("Invalid {label} '{raw}': {err}")))?;
    validate_http_url(&parsed, label)?;
    Ok(parsed)
}

fn validate_http_url(parsed: &Url, label: &str) -> Result<(), ToolError> {
    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(ToolError::InvalidParams(format!(
                "{label} must use http:// or https:// scheme (got '{other}')"
            )));
        }
    }
    if parsed.host_str().is_none() {
        return Err(ToolError::InvalidParams(format!(
            "{label} must include a valid host"
        )));
    }
    Ok(())
}

fn canonical_extension_for_format(format: ImageFormat) -> Option<&'static str> {
    match format {
        ImageFormat::Png => Some("png"),
        ImageFormat::Jpeg => Some("jpg"),
        ImageFormat::WebP => Some("webp"),
        ImageFormat::Gif => Some("gif"),
        ImageFormat::Bmp => Some("bmp"),
        ImageFormat::Tiff => Some("tiff"),
        _ => None,
    }
}

fn expand_tilde_path(raw: &str) -> PathBuf {
    if raw == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    } else if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(raw)
}

fn detect_image_mime_type(bytes: &[u8], relative_path: &str) -> &'static str {
    if let Ok(format) = image::guess_format(bytes) {
        return format.to_mime_type();
    }
    let ext = Path::new(relative_path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("bmp") => "image/bmp",
        Some("tif") | Some("tiff") => "image/tiff",
        Some("heic") => "image/heic",
        Some("heif") => "image/heif",
        Some("avif") => "image/avif",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}
