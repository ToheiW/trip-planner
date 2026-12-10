use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};
use uuid::Uuid;

use super::types::VaultError;
use super::VaultService;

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
                    let full_path = vault_root.join(rel_path);
                    let _ = fs::remove_file(full_path);
                }
                PostCommitEffect::RemoveTripAssetsDir(trip_id) => {
                    let assets_dir = trip_assets_dir_for(vault_root, &trip_id);
                    let _ = fs::remove_dir_all(assets_dir);
                }
            }
        }
    }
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
    if path.is_dir() {
        return Err(VaultError::Validation(format!(
            "Image path must be a file, not a directory: {}",
            path.display()
        )));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .ok_or_else(|| VaultError::Validation("Image file must have a valid extension".into()))?;
    let ext = normalize_image_extension(ext)?;
    let bytes = fs::read(path)?;
    if bytes.is_empty() {
        return Err(VaultError::Validation("Image data cannot be empty".into()));
    }
    Ok((bytes, ext))
}
