mod assets;
mod bounds;
mod canvas;
mod categories;
mod db;
pub mod layout;
mod schedule;
mod trips;
mod types;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;

pub use assets::{
    absolutize_path, decode_image_with_limits, expand_tilde_path, read_validated_image_file,
    resolve_vault_asset_path, MAX_IMAGE_DECODE_ALLOC_BYTES, MAX_IMAGE_DIMENSION,
    MAX_IMAGE_FILE_BYTES,
};
pub use canvas::{
    card_display_title, validate_image_fit, validate_pastel_group_color, VALID_GROUP_COLORS,
};
pub use categories::{validate_category_color, DEFAULT_CATEGORIES};
pub use schedule::schedule_entry_display_title;
pub use types::*;

pub struct VaultService {
    pub(super) vault_root: PathBuf,
    pub(super) conn: Mutex<Connection>,
}

impl VaultService {
    pub fn default_vault_root() -> Result<PathBuf, VaultError> {
        let home = dirs::home_dir()
            .ok_or_else(|| VaultError::Internal("Could not resolve home directory".into()))?;
        Ok(home.join("TripVault"))
    }

    pub fn open(vault_root: PathBuf) -> Result<Self, VaultError> {
        let vault_root = absolutize_path(vault_root)?;
        fs::create_dir_all(&vault_root)?;
        fs::create_dir_all(vault_root.join("assets"))?;

        let db_path = vault_root.join("trip_planner.db");
        let conn = db::open_connection(&db_path)?;

        Ok(Self {
            vault_root,
            conn: Mutex::new(conn),
        })
    }

    pub fn vault_root(&self) -> &PathBuf {
        &self.vault_root
    }

    pub fn trip_assets_dir(&self, trip_id: &str) -> PathBuf {
        assets::trip_assets_dir_for(&self.vault_root, trip_id)
    }
}
