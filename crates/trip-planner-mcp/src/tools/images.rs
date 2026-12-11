use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::ImageFormat;
use serde::Deserialize;
use serde_json::{json, Value};
use trip_planner_core::vault::{
    decode_image_with_limits, expand_tilde_path, read_validated_image_file, validate_image_fit,
    PreloadedImage, MAX_IMAGE_FILE_BYTES,
};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::Url;

use crate::protocol::{
    parse_tool_args, ToolAnnotations, ToolCallResult, ToolDefinition, ToolError,
};

use super::budget::resolve_trip_currency;
use super::canvas::CanvasCardView;
use super::{ToolContext, ToolRegistry};

pub const DEFAULT_REMOTE_IMAGE_TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_REMOTE_IMAGE_BYTES: usize = MAX_IMAGE_FILE_BYTES;
const MAX_REMOTE_IMAGE_REDIRECTS: u32 = 5;

#[derive(Debug, Clone, Copy)]
pub struct RemoteImagePolicy {
    pub timeout: Duration,
    pub max_bytes: usize,
    #[cfg(any(test, debug_assertions))]
    pub allow_loopback_for_tests: bool,
}

impl Default for RemoteImagePolicy {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_REMOTE_IMAGE_TIMEOUT,
            max_bytes: MAX_REMOTE_IMAGE_BYTES,
            #[cfg(any(test, debug_assertions))]
            allow_loopback_for_tests: false,
        }
    }
}

impl RemoteImagePolicy {
    #[cfg(any(test, debug_assertions))]
    pub fn with_loopback_for_tests() -> Self {
        Self {
            allow_loopback_for_tests: true,
            ..Self::default()
        }
    }

    pub(crate) fn allows_loopback(&self) -> bool {
        #[cfg(any(test, debug_assertions))]
        {
            self.allow_loopback_for_tests
        }
        #[cfg(not(any(test, debug_assertions)))]
        {
            false
        }
    }
}

#[derive(Debug)]
struct SafeIpResolver<R = DefaultResolver> {
    inner: R,
    allow_loopback: bool,
    blocked_reason: Arc<Mutex<Option<String>>>,
}

impl<R: Resolver> Resolver for SafeIpResolver<R> {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let resolved = self.inner.resolve(uri, config, timeout)?;
        let allow_fake_ip = uri
            .host()
            .map(is_fake_ip_eligible_domain)
            .unwrap_or(false);

        let mut allowed_addrs = self.empty();
        let mut first_blocked_ip = None;
        for addr in &resolved {
            let ip = addr.ip();
            if is_allowed_remote_ip(ip, self.allow_loopback)
                || (allow_fake_ip && is_fake_ip_benchmark_range(ip))
            {
                allowed_addrs.push(*addr);
            } else if first_blocked_ip.is_none() {
                first_blocked_ip = Some(ip);
            }
        }

        if allowed_addrs.is_empty() {
            if let Some(ip) = first_blocked_ip {
                let msg = format!("Blocked remote image request to non-public IP address {ip}");
                if let Ok(mut guard) = self.blocked_reason.lock() {
                    *guard = Some(msg.clone());
                }
                return Err(ureq::Error::Io(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    msg,
                )));
            }
        }

        Ok(allowed_addrs)
    }
}

fn is_fake_ip_benchmark_range(ip: IpAddr) -> bool {
    let v4 = match ip {
        IpAddr::V4(v4) => v4,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => v4,
            None => return false,
        },
    };
    let octets = v4.octets();
    // 198.18.0.0/15 (RFC 2544 benchmarking range, widely used by TUN Fake-IP
    // DNS proxies such as Clash, Mihomo, Surge, Sing-box, and Shadowrocket).
    octets[0] == 198 && (octets[1] & 0xfe) == 18
}

fn is_fake_ip_eligible_domain(host: &str) -> bool {
    let trimmed = host.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.starts_with('[') || trimmed.parse::<IpAddr>().is_ok() {
        return false;
    }
    let lowered = trimmed.to_ascii_lowercase();
    if !lowered.contains('.') {
        return false;
    }
    const LOCAL_SUFFIXES: &[&str] = &[
        ".localhost",
        ".local",
        ".internal",
        ".lan",
        ".home.arpa",
    ];
    !LOCAL_SUFFIXES.iter().any(|suffix| lowered.ends_with(suffix))
}

pub fn is_globally_routable_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_globally_routable_ipv4(v4),
        IpAddr::V6(v6) => is_globally_routable_ipv6(v6),
    }
}

fn is_allowed_remote_ip(ip: IpAddr, allow_loopback: bool) -> bool {
    if is_globally_routable_ip(ip) {
        return true;
    }
    if allow_loopback {
        return match ip {
            IpAddr::V4(v4) => v4.is_loopback(),
            IpAddr::V6(v6) => v6.is_loopback(),
        };
    }
    false
}

fn is_globally_routable_ipv4(v4: Ipv4Addr) -> bool {
    let octets = v4.octets();
    if v4.is_private()
        || v4.is_loopback()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_documentation()
        || v4.is_unspecified()
        || v4.is_multicast()
    {
        return false;
    }
    // 0.0.0.0/8 ("this network")
    if octets[0] == 0 {
        return false;
    }
    // 100.64.0.0/10 (Shared Address Space / CGNAT)
    if octets[0] == 100 && (octets[1] & 0b1100_0000) == 64 {
        return false;
    }
    // 192.0.0.0/24 (IETF Protocol Assignments)
    if octets[0] == 192 && octets[1] == 0 && octets[2] == 0 {
        return false;
    }
    // 198.18.0.0/15 (Benchmarking)
    if octets[0] == 198 && (octets[1] & 0xfe) == 18 {
        return false;
    }
    // 240.0.0.0/4 (Reserved for future use)
    if octets[0] >= 240 {
        return false;
    }
    true
}

fn is_globally_routable_ipv6(v6: Ipv6Addr) -> bool {
    // IPv4-mapped IPv6 (::ffff:a.b.c.d)
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_globally_routable_ipv4(v4);
    }

    let segs = v6.segments();
    // Unspecified (::), loopback (::1), and deprecated IPv4-compatible (::a.b.c.d)
    if segs[0..6] == [0, 0, 0, 0, 0, 0] {
        return false;
    }
    if v6.is_loopback() || v6.is_unspecified() || v6.is_multicast() {
        return false;
    }
    // Unique Local Address (fc00::/7)
    if (segs[0] & 0xfe00) == 0xfc00 {
        return false;
    }
    // Link-local unicast (fe80::/10) and deprecated site-local (fec0::/10)
    if (segs[0] & 0xffc0) == 0xfe80 || (segs[0] & 0xffc0) == 0xfec0 {
        return false;
    }
    // Documentation (2001:db8::/32)
    if segs[0] == 0x2001 && segs[1] == 0x0db8 {
        return false;
    }
    // Discard-only (100::/64)
    if segs[0..4] == [0x0100, 0, 0, 0] {
        return false;
    }
    // NAT64 well-known (64:ff9b::/96) and local-use (64:ff9b:1::/48)
    if segs[0] == 0x0064 && segs[1] == 0xff9b {
        return false;
    }
    // 6to4 (2002::/16) — inspect embedded IPv4
    if segs[0] == 0x2002 {
        let embedded = Ipv4Addr::new(
            (segs[1] >> 8) as u8,
            (segs[1] & 0xff) as u8,
            (segs[2] >> 8) as u8,
            (segs[2] & 0xff) as u8,
        );
        return is_globally_routable_ipv4(embedded);
    }
    // Teredo (2001::/32)
    if segs[0] == 0x2001 && segs[1] == 0x0000 {
        return false;
    }
    true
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
            annotations: ToolAnnotations::read_only("Get Card Image"),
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
            annotations: ToolAnnotations::non_destructive_write("Attach Card Image", true),
        },
        handle_attach_card_image,
    );
}

fn handle_get_card_image(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: GetCardImageArgs = parse_tool_args(arguments)?;
    let asset = ctx.vault.read_card_image(&args.card_id)?;
    let mime_type = detect_image_mime_type(&asset.bytes, &asset.relative_path);
    let encoded = BASE64.encode(&asset.bytes);
    Ok(ToolCallResult::image(encoded, mime_type))
}

fn handle_attach_card_image(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: AttachCardImageArgs = parse_tool_args(arguments)?;

    let validated_fit = match args.image_fit.as_deref() {
        Some(fit) => Some(validate_image_fit(Some(fit))?),
        None => None,
    };

    let source = parse_required_image_source(args.image_path, args.image_url)?;

    // Confirm the Card exists before performing local/remote image I/O.
    ctx.vault.get_card(&args.card_id)?;

    let preloaded = load_image_source(source, &ctx.remote_image_policy)?;
    let updated = ctx
        .vault
        .attach_card_image_bytes(&args.card_id, preloaded, validated_fit)?;
    let currency = resolve_trip_currency(ctx.vault, &updated.trip_id);
    let view = CanvasCardView::from_card(ctx.vault.vault_root(), &updated, &currency);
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

pub(super) fn validate_optional_image_source_spec(
    image_path: Option<&str>,
    image_url: Option<&str>,
    policy: &RemoteImagePolicy,
) -> Result<(), ToolError> {
    match (image_path, image_url) {
        (None, None) => Ok(()),
        (Some(path), None) => {
            if path.trim().is_empty() {
                return Err(ToolError::InvalidParams(
                    "image_path cannot be empty".into(),
                ));
            }
            Ok(())
        }
        (None, Some(url)) => {
            let trimmed = url.trim();
            if trimmed.is_empty() {
                return Err(ToolError::InvalidParams("image_url cannot be empty".into()));
            }
            parse_http_image_url(trimmed, "image_url", policy.allows_loopback())?;
            Ok(())
        }
        (Some(_), Some(_)) => Err(ToolError::InvalidParams(
            "Provide at most one of image_path or image_url, not both".into(),
        )),
    }
}

pub(super) fn resolve_optional_image_source_with_policy(
    image_path: Option<String>,
    image_url: Option<String>,
    policy: &RemoteImagePolicy,
) -> Result<Option<PreloadedImage>, ToolError> {
    match (image_path, image_url) {
        (None, None) => Ok(None),
        (Some(path), None) => Ok(Some(load_local_image(&path)?)),
        (None, Some(url)) => Ok(Some(fetch_remote_image_with_policy(&url, policy)?)),
        (Some(_), Some(_)) => Err(ToolError::InvalidParams(
            "Provide at most one of image_path or image_url, not both".into(),
        )),
    }
}

fn load_image_source(
    source: ImageSource,
    policy: &RemoteImagePolicy,
) -> Result<PreloadedImage, ToolError> {
    match source {
        ImageSource::LocalPath(path) => load_local_image(&path),
        ImageSource::RemoteUrl(url) => fetch_remote_image_with_policy(&url, policy),
    }
}

pub(super) fn load_local_image(raw_path: &str) -> Result<PreloadedImage, ToolError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(ToolError::InvalidParams(
            "image_path cannot be empty".into(),
        ));
    }
    let path = expand_tilde_path(trimmed)?;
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

    let allow_loopback = policy.allows_loopback();
    let mut current_url = parse_http_image_url(trimmed, "image_url", allow_loopback)?;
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

            let blocked_reason = Arc::new(Mutex::new(None));
            let resolver = SafeIpResolver {
                inner: DefaultResolver::default(),
                allow_loopback,
                blocked_reason: Arc::clone(&blocked_reason),
            };

            let config = ureq::Agent::config_builder()
                .timeout_global(Some(remaining))
                .max_redirects(0)
                .http_status_as_error(false)
                .proxy(None)
                .build();
            let agent = ureq::Agent::with_parts(config, DefaultConnector::default(), resolver);

            let resp = agent.get(current_url.as_str()).call().map_err(|err| {
                if let Ok(guard) = blocked_reason.lock() {
                    if let Some(reason) = guard.as_ref() {
                        return ToolError::InvalidParams(reason.clone());
                    }
                }
                match err {
                    ureq::Error::Timeout(kind) => {
                        ToolError::Execution(format!("Remote image download timed out ({kind:?})"))
                    }
                    other => {
                        ToolError::Execution(format!("Failed to download remote image: {other}"))
                    }
                }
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
                validate_http_url(&next_url, "Remote image redirect target", allow_loopback)?;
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

    decode_image_with_limits(&bytes, Some(format)).map_err(|err| {
        ToolError::InvalidParams(format!(
            "Remote URL payload is not a valid {extension} image: {err}"
        ))
    })?;

    Ok(PreloadedImage {
        bytes,
        extension: extension.to_string(),
    })
}

fn parse_http_image_url(
    raw: &str,
    label: &str,
    allow_loopback: bool,
) -> Result<Url, ToolError> {
    let parsed = Url::parse(raw)
        .map_err(|err| ToolError::InvalidParams(format!("Invalid {label} '{raw}': {err}")))?;
    validate_http_url(&parsed, label, allow_loopback)?;
    Ok(parsed)
}

fn validate_http_url(parsed: &Url, label: &str, allow_loopback: bool) -> Result<(), ToolError> {
    match parsed.scheme() {
        "http" | "https" => {}
        other => {
            return Err(ToolError::InvalidParams(format!(
                "{label} must use http:// or https:// scheme (got '{other}')"
            )));
        }
    }
    match parsed.host() {
        None => {
            return Err(ToolError::InvalidParams(format!(
                "{label} must include a valid host"
            )));
        }
        Some(url::Host::Ipv4(ip)) => {
            if !is_allowed_remote_ip(IpAddr::V4(ip), allow_loopback) {
                return Err(ToolError::InvalidParams(format!(
                    "{label} host {ip} is a private, loopback, link-local, or non-public IP address"
                )));
            }
        }
        Some(url::Host::Ipv6(ip)) => {
            if !is_allowed_remote_ip(IpAddr::V6(ip), allow_loopback) {
                return Err(ToolError::InvalidParams(format!(
                    "{label} host {ip} is a private, loopback, link-local, or non-public IP address"
                )));
            }
        }
        Some(url::Host::Domain(domain)) => {
            let lowered = domain.trim_end_matches('.').to_ascii_lowercase();
            if !allow_loopback && (lowered == "localhost" || lowered.ends_with(".localhost")) {
                return Err(ToolError::InvalidParams(format!(
                    "{label} host '{domain}' is a loopback hostname and is not allowed"
                )));
            }
        }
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

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn ip_classifier_blocks_private_loopback_link_local_cgnat_and_mapped_ipv6() {
        let blocked = [
            "127.0.0.1",
            "127.255.255.254",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "100.127.255.254",
            "0.0.0.0",
            "0.1.2.3",
            "224.0.0.1",
            "255.255.255.255",
            "192.0.2.1",
            "198.18.0.1",
            "240.0.0.1",
            "::1",
            "::",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "::ffff:100.64.0.1",
            "::127.0.0.1",
            "fc00::1",
            "fd12:3456:789a::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "2001:db8::1",
            "64:ff9b::127.0.0.1",
            "2002:0a00:0001::1",
            "2002:7f00:0001::1",
        ];
        for raw in blocked {
            let ip: IpAddr = raw.parse().unwrap();
            assert!(
                !is_globally_routable_ip(ip),
                "expected {raw} to be blocked as non-public IP"
            );
        }

        let allowed = [
            "93.184.216.34",
            "1.1.1.1",
            "8.8.8.8",
            "2606:2800:220:1:248:1893:25c8:1946",
            "2001:4860:4860::8888",
            "::ffff:93.184.216.34",
        ];
        for raw in allowed {
            let ip: IpAddr = raw.parse().unwrap();
            assert!(
                is_globally_routable_ip(ip),
                "expected {raw} to be allowed as globally routable IP"
            );
        }
    }

    #[test]
    fn safe_ip_resolver_blocks_loopback_and_private_ips_directly() {
        let resolver = SafeIpResolver {
            inner: DefaultResolver::default(),
            allow_loopback: false,
            blocked_reason: Arc::new(Mutex::new(None)),
        };
        let config = Config::default();
        let timeout = NextTimeout {
            after: ureq::unversioned::transport::time::Duration::NotHappening,
            reason: ureq::Timeout::Global,
            ..NextTimeout::default()
        };

        for raw_uri in [
            "http://127.0.0.1:8080/pic.png",
            "http://[::1]:8080/pic.png",
            "http://169.254.169.254/latest/meta-data/",
            "http://10.0.0.1/secret.png",
            "http://[::ffff:127.0.0.1]:8080/pic.png",
        ] {
            let uri: Uri = raw_uri.parse().unwrap();
            let err = resolver.resolve(&uri, &config, timeout);
            assert!(
                err.is_err(),
                "SafeIpResolver must block {raw_uri}"
            );
        }
    }

    #[derive(Debug)]
    struct StaticResolver {
        addrs: Vec<std::net::SocketAddr>,
    }

    impl Resolver for StaticResolver {
        fn resolve(
            &self,
            _uri: &Uri,
            _config: &Config,
            _timeout: NextTimeout,
        ) -> Result<ResolvedSocketAddrs, ureq::Error> {
            let mut out = self.empty();
            for addr in &self.addrs {
                out.push(*addr);
            }
            Ok(out)
        }
    }

    #[test]
    fn safe_ip_resolver_allows_tun_fake_ip_for_public_domains_and_blocks_literals_and_private_ips() {
        let config = Config::default();
        let timeout = NextTimeout {
            after: ureq::unversioned::transport::time::Duration::NotHappening,
            reason: ureq::Timeout::Global,
            ..NextTimeout::default()
        };

        // 1. Public domain resolving to 198.18.0.0/15 (TUN Fake-IP DNS) succeeds
        let fake_ip_resolver = SafeIpResolver {
            inner: StaticResolver {
                addrs: vec!["198.18.8.22:443".parse().unwrap()],
            },
            allow_loopback: false,
            blocked_reason: Arc::new(Mutex::new(None)),
        };
        let uri: Uri = "https://dimg04.c-ctrip.com/images/photo.jpg".parse().unwrap();
        let resolved = fake_ip_resolver
            .resolve(&uri, &config, timeout)
            .expect("public domain resolved via TUN Fake-IP 198.18.0.0/15 must be allowed");
        assert_eq!(
            resolved.iter().copied().collect::<Vec<_>>(),
            vec!["198.18.8.22:443".parse::<std::net::SocketAddr>().unwrap()]
        );

        // 2. Dual-stack Fake-IP returning 198.18.x.x + IPv6 ULA fc00:: filters to the IPv4 Fake-IP
        let dual_stack_resolver = SafeIpResolver {
            inner: StaticResolver {
                addrs: vec![
                    "[fc00::1234]:443".parse().unwrap(),
                    "198.18.8.21:443".parse().unwrap(),
                ],
            },
            allow_loopback: false,
            blocked_reason: Arc::new(Mutex::new(None)),
        };
        let uri: Uri = "https://ak-d.tripcdn.com/images/photo.jpg_.webp".parse().unwrap();
        let resolved = dual_stack_resolver
            .resolve(&uri, &config, timeout)
            .expect("dual-stack Fake-IP response should retain allowed 198.18.x.x address");
        assert_eq!(
            resolved.iter().copied().collect::<Vec<_>>(),
            vec!["198.18.8.21:443".parse::<std::net::SocketAddr>().unwrap()]
        );

        // 3. Raw IP literal in 198.18.0.0/15 and local/single-label hostnames must still be blocked
        for raw_uri in [
            "http://198.18.0.1/pic.png",
            "http://[::ffff:198.18.0.1]/pic.png",
            "http://localhost/pic.png",
            "http://router.local/pic.png",
            "http://intranet/pic.png",
        ] {
            let uri: Uri = raw_uri.parse().unwrap();
            assert!(
                fake_ip_resolver.resolve(&uri, &config, timeout).is_err(),
                "SafeIpResolver must still block 198.18.0.0/15 for {raw_uri}"
            );
        }

        // 4. Public domain resolving to loopback/private/link-local/ULA must still be blocked
        for blocked_addr in [
            "127.0.0.1:443",
            "10.0.0.1:443",
            "192.168.1.1:443",
            "169.254.169.254:443",
            "[fc00::1]:443",
        ] {
            let blocked_resolver = SafeIpResolver {
                inner: StaticResolver {
                    addrs: vec![blocked_addr.parse().unwrap()],
                },
                allow_loopback: false,
                blocked_reason: Arc::new(Mutex::new(None)),
            };
            let uri: Uri = "https://evil.example.com/pic.png".parse().unwrap();
            assert!(
                blocked_resolver.resolve(&uri, &config, timeout).is_err(),
                "SafeIpResolver must block public domain resolving to {blocked_addr}"
            );
        }
    }
}
