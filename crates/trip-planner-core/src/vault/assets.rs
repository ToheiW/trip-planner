use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

use image::{DynamicImage, ImageFormat, ImageReader, Limits};
use rusqlite::{params, Connection};
use uuid::Uuid;

use super::types::VaultError;
use super::VaultService;

pub const MAX_IMAGE_FILE_BYTES: usize = 15 * 1024 * 1024;
pub const MAX_IMAGE_DIMENSION: u32 = 16_384;
pub const MAX_IMAGE_DECODE_ALLOC_BYTES: u64 = 128 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PostCommitEffect {
    RemoveAssetFile(String),
    RemoveTripAssetsDir(String),
}

#[derive(Debug, Default)]
pub(super) struct PostCommitEffects {
    effects: Vec<PostCommitEffect>,
}

impl PostCommitEffects {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn remove_asset_file(&mut self, rel_path: impl Into<String>) {
        self.effects
            .push(PostCommitEffect::RemoveAssetFile(rel_path.into()));
    }

    pub(super) fn remove_trip_assets_dir(&mut self, trip_id: impl Into<String>) {
        self.effects
            .push(PostCommitEffect::RemoveTripAssetsDir(trip_id.into()));
    }

    pub(super) fn execute(self, vault_root: &Path) {
        for effect in self.effects {
            match effect {
                PostCommitEffect::RemoveAssetFile(rel_path) => {
                    if let Ok(full_path) = resolve_vault_asset_path(vault_root, &rel_path) {
                        let _ = fs::remove_file(full_path);
                    }
                }
                PostCommitEffect::RemoveTripAssetsDir(trip_id) => {
                    if is_single_normal_component(&trip_id) {
                        let assets_dir = trip_assets_dir_for(vault_root, &trip_id);
                        if !fs::symlink_metadata(&assets_dir)
                            .map(|meta| meta.file_type().is_symlink())
                            .unwrap_or(false)
                        {
                            let _ = fs::remove_dir_all(assets_dir);
                        }
                    }
                }
            }
        }
    }
}

fn is_single_normal_component(segment: &str) -> bool {
    if segment.is_empty() {
        return false;
    }
    let mut comps = Path::new(segment).components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

pub fn expand_tilde_path(raw: &str) -> Result<PathBuf, VaultError> {
    if raw == "~" {
        return dirs::home_dir()
            .ok_or_else(|| VaultError::Internal("Could not resolve home directory".into()));
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        let home = dirs::home_dir()
            .ok_or_else(|| VaultError::Internal("Could not resolve home directory".into()))?;
        return Ok(home.join(rest));
    }
    #[cfg(windows)]
    if let Some(rest) = raw.strip_prefix("~\\") {
        let home = dirs::home_dir()
            .ok_or_else(|| VaultError::Internal("Could not resolve home directory".into()))?;
        return Ok(home.join(rest));
    }
    Ok(PathBuf::from(raw))
}

pub fn absolutize_path(path: PathBuf) -> Result<PathBuf, VaultError> {
    if path.is_absolute() {
        Ok(path)
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

/// Validates and resolves a Vault-relative asset path (e.g. `assets/<trip_id>/<file>`),
/// rejecting absolute paths, `..` / `.` traversal components, paths outside `assets/`,
/// and symlinks inside `vault_root/assets/`.
pub fn resolve_vault_asset_path(vault_root: &Path, rel_path: &str) -> Result<PathBuf, VaultError> {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() {
        return Err(VaultError::Validation("Asset path cannot be empty".into()));
    }

    let path = Path::new(trimmed);
    if path.is_absolute() {
        return Err(VaultError::Validation(format!(
            "Vault asset path must be relative: {rel_path}"
        )));
    }

    let mut normal_segments = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => normal_segments.push(part),
            _ => {
                return Err(VaultError::Validation(format!(
                    "Vault asset path contains disallowed path component: {rel_path}"
                )));
            }
        }
    }

    if normal_segments.len() < 2 || normal_segments[0] != "assets" {
        return Err(VaultError::Validation(format!(
            "Vault asset path must stay within assets/: {rel_path}"
        )));
    }

    let mut current = vault_root.to_path_buf();
    for segment in &normal_segments {
        current.push(segment);
        if let Ok(meta) = fs::symlink_metadata(&current) {
            if meta.file_type().is_symlink() {
                return Err(VaultError::Validation(format!(
                    "Vault asset path cannot traverse or reference a symlink: {rel_path}"
                )));
            }
        }
    }

    Ok(current)
}

pub fn decode_image_with_limits(
    bytes: &[u8],
    format_hint: Option<ImageFormat>,
) -> Result<DynamicImage, VaultError> {
    let mut reader = match format_hint {
        Some(format) => {
            let mut reader = ImageReader::new(Cursor::new(bytes));
            reader.set_format(format);
            reader
        }
        None => ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|err| VaultError::Validation(format!("Failed to inspect image format: {err}")))?,
    };

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_DECODE_ALLOC_BYTES);
    reader.limits(limits);

    reader
        .decode()
        .map_err(|err| VaultError::Validation(format!("Invalid or unsafe image payload: {err}")))
}

pub(super) fn trip_assets_dir_for(vault_root: &Path, trip_id: &str) -> PathBuf {
    vault_root.join("assets").join(trip_id)
}

pub(super) fn queue_orphan_asset_cleanup(
    conn: &Connection,
    effects: &mut PostCommitEffects,
    rel_path: Option<&str>,
) -> Result<(), VaultError> {
    let Some(path) = rel_path else {
        return Ok(());
    };
    let still_referenced: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM cards WHERE image_path = ?1)",
        params![path],
        |row| row.get(0),
    )?;
    if !still_referenced {
        effects.remove_asset_file(path);
    }
    Ok(())
}

impl VaultService {
    pub(super) fn write_trip_asset(
        &self,
        trip_id: &str,
        bytes: &[u8],
        ext: &str,
    ) -> Result<String, VaultError> {
        let assets_dir = self.trip_assets_dir(trip_id);
        fs::create_dir_all(&assets_dir)?;
        let filename = format!("{}.{ext}", Uuid::new_v4());
        let full_path = assets_dir.join(&filename);
        fs::write(&full_path, bytes)?;
        Ok(format!("assets/{trip_id}/{filename}"))
    }
}

pub(super) fn normalize_image_extension(ext: &str) -> Result<String, VaultError> {
    let cleaned = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match cleaned.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "heif" | "bmp" | "tiff" | "tif"
        | "avif" | "svg" => Ok(cleaned),
        _ => Err(VaultError::Validation(format!(
            "Unsupported image format: {ext}"
        ))),
    }
}

pub fn read_validated_image_file(path: &Path) -> Result<(Vec<u8>, String), VaultError> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() {
        return Err(VaultError::Validation(format!(
            "Image path must be a regular file: {}",
            path.display()
        )));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| VaultError::Validation("Image file must have a valid extension".into()))?;
    let ext = normalize_image_extension(ext)?;

    if metadata.len() == 0 {
        return Err(VaultError::Validation("Image data cannot be empty".into()));
    }
    if metadata.len() > MAX_IMAGE_FILE_BYTES as u64 {
        return Err(VaultError::Validation(format!(
            "Image file exceeds maximum allowed size of {} bytes",
            MAX_IMAGE_FILE_BYTES
        )));
    }

    let mut bytes = Vec::with_capacity((metadata.len() as usize).min(MAX_IMAGE_FILE_BYTES));
    File::open(path)?
        .take((MAX_IMAGE_FILE_BYTES as u64).saturating_add(1))
        .read_to_end(&mut bytes)?;

    if bytes.is_empty() {
        return Err(VaultError::Validation("Image data cannot be empty".into()));
    }
    if bytes.len() > MAX_IMAGE_FILE_BYTES {
        return Err(VaultError::Validation(format!(
            "Image file exceeds maximum allowed size of {} bytes",
            MAX_IMAGE_FILE_BYTES
        )));
    }

    validate_image_file_bytes(&bytes, &ext)?;
    Ok((bytes, ext))
}

fn validate_image_file_bytes(bytes: &[u8], ext: &str) -> Result<(), VaultError> {
    match ext {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tiff" | "tif" => {
            let format = image::guess_format(bytes).map_err(|_| {
                VaultError::Validation(format!(
                    "File content is not a valid raster image for .{ext}"
                ))
            })?;
            decode_image_with_limits(bytes, Some(format))?;
            Ok(())
        }
        "heic" | "heif" | "avif" => {
            if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
                Ok(())
            } else {
                Err(VaultError::Validation(format!(
                    "File content does not have a valid .{ext} container header"
                )))
            }
        }
        "svg" => {
            let text = std::str::from_utf8(bytes).map_err(|_| {
                VaultError::Validation("SVG file must contain valid UTF-8 text".into())
            })?;
            if text.to_ascii_lowercase().contains("<svg") {
                Ok(())
            } else {
                Err(VaultError::Validation(
                    "File content is not a valid SVG document".into(),
                ))
            }
        }
        _ => Err(VaultError::Validation(format!(
            "Unsupported image format: {ext}"
        ))),
    }
}
