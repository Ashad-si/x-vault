//! Settings: a typed config file (`settings.json` in the app data dir).
//!
//! Loading is forgiving — a missing or corrupt file falls back to defaults
//! rather than failing startup.

use crate::catalog::DEFAULT_CATALOG_URL;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub install_folder: String,
    /// Download speed limit in KiB/s; None means unlimited.
    pub download_limit_kbps: Option<u64>,
    /// Upload speed limit in KiB/s; None means unlimited.
    pub upload_limit_kbps: Option<u64>,
    pub max_concurrent_downloads: u32,
    pub start_with_windows: bool,
    pub minimize_to_tray: bool,
    pub seed_after_download: bool,
    pub catalog_url: String,
}

impl AppSettings {
    pub fn defaults(install_folder: String) -> Self {
        Self {
            install_folder,
            download_limit_kbps: None,
            upload_limit_kbps: None,
            max_concurrent_downloads: 3,
            start_with_windows: false,
            minimize_to_tray: true,
            seed_after_download: true,
            catalog_url: DEFAULT_CATALOG_URL.to_string(),
        }
    }

    pub fn load(path: &Path, install_folder: String) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| Self::defaults(install_folder)),
            Err(_) => Self::defaults(install_folder),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sane() {
        let s = AppSettings::defaults("C:\\Games\\X Vault".into());
        assert_eq!(s.max_concurrent_downloads, 3);
        assert!(s.seed_after_download);
        assert!(s.minimize_to_tray);
        assert!(!s.start_with_windows);
        assert_eq!(s.download_limit_kbps, None);
    }

    #[test]
    fn round_trips_through_json() {
        let dir = std::env::temp_dir().join("x-vault-settings-test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        let mut s = AppSettings::defaults("C:\\Games\\X Vault".into());
        s.download_limit_kbps = Some(5120);
        s.max_concurrent_downloads = 2;
        s.save(&path).unwrap();
        let loaded = AppSettings::load(&path, "C:\\Games\\X Vault".into());
        assert_eq!(loaded, s);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_file_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join("x-vault-settings-test-2");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");
        std::fs::write(&path, "{not json").unwrap();
        let loaded = AppSettings::load(&path, "C:\\Games\\X Vault".into());
        assert_eq!(loaded.max_concurrent_downloads, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
