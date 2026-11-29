mod assets;
mod canvas;
mod db;
mod schedule;
mod trips;
mod types;

#[cfg(test)]
mod tests;

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;

#[allow(unused_imports)]
pub(crate) use canvas::card_display_title;
pub use types::*;
#[allow(unused_imports)]
pub(crate) use types::FullTripSnapshot;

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
