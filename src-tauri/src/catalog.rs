//! Catalog: fetch, cache, and validate the game catalog JSON.
//!
//! The bundled `public/catalog.json` ships with the app and is the offline
//! fallback. On startup the app tries the remote URL from settings and only
//! replaces the local copy after the new catalog validates.

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

/// The bundled catalog, compiled into the binary as the offline fallback.
pub const BUNDLED_CATALOG: &str = include_str!("../../public/catalog.json");

/// Default remote catalog URL. The catalog lives as `public/catalog.json`
/// in the X Vault GitHub repo (same layout as this project), and the admin
/// panel commits updates to it there; the app's startup refresh fetches
/// this raw URL so link updates reach users. If the repo's default branch
/// is `master` instead of `main`, change that segment too.
pub const DEFAULT_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Ashad-si/x-vault/main/public/catalog.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Requirements {
    pub os: String,
    pub cpu: String,
    pub memory: String,
    pub storage: String,
    pub graphics: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GameEntry {
    pub id: String,
    pub title: String,
    pub tagline: String,
    pub description: String,
    pub genres: Vec<String>,
    pub license: String,
    pub version: String,
    pub size_bytes: u64,
    pub cover_url: String,
    pub banner_url: String,
    pub screenshots: Vec<String>,
    pub magnet: String,
    /// Official direct-download URL for the Windows build (installer .exe
    /// or .zip), used by the HTTP downloader when there is no official
    /// torrent. Empty when the game has no verified direct link.
    /// `#[serde(default)]` so older cached catalogs without the field
    /// still parse.
    #[serde(default)]
    pub download_url: String,
    pub executable_path: String,
    pub requirements: Requirements,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Catalog {
    pub version: u32,
    pub updated_at: String,
    pub games: Vec<GameEntry>,
}

/// Parse and validate a catalog document. Rejects the whole document if any
/// entry is invalid — a bad catalog must never replace a good one.
pub fn parse_catalog(json: &str) -> AppResult<Catalog> {
    let catalog: Catalog = serde_json::from_str(json)?;
    if catalog.games.is_empty() {
        return Err(AppError::Catalog("catalog contains no games".into()));
    }
    let mut seen = std::collections::HashSet::new();
    for game in &catalog.games {
        validate_entry(game)?;
        if !seen.insert(game.id.clone()) {
            return Err(AppError::Catalog(format!("duplicate game id: {}", game.id)));
        }
    }
    Ok(catalog)
}

/// Validate one entry. Only legally redistributable games belong here:
/// the entry must carry a license, a size, and an executable path, and any
/// link it carries must be well-formed — a magnet must be a real magnet
/// URI (placeholder/zeroed info-hashes are rejected), a `download_url`
/// must be an http(s) URL. An entry may carry *either* a magnet *or* a
/// `download_url` (or neither, if no official source has been verified
/// yet — Install then reports "no official download available" instead
/// of starting a broken download).
pub fn validate_entry(game: &GameEntry) -> AppResult<()> {
    if game.id.trim().is_empty() {
        return Err(AppError::Catalog("game entry has an empty id".into()));
    }
    if game.title.trim().is_empty() {
        return Err(AppError::Catalog(format!("game {} has an empty title", game.id)));
    }
    if game.license.trim().is_empty() {
        return Err(AppError::Catalog(format!(
            "game {} has no license — only licensed games may be listed",
            game.id
        )));
    }
    if game.size_bytes == 0 {
        return Err(AppError::Catalog(format!("game {} has size 0", game.id)));
    }
    if !game.magnet.is_empty() && !is_real_magnet(&game.magnet) {
        return Err(AppError::Catalog(format!(
            "game {} has a malformed or placeholder magnet link",
            game.id
        )));
    }
    if !game.download_url.is_empty()
        && !(game.download_url.starts_with("https://")
            || game.download_url.starts_with("http://"))
    {
        return Err(AppError::Catalog(format!(
            "game {} has a malformed download_url",
            game.id
        )));
    }
    if game.executable_path.trim().is_empty() {
        return Err(AppError::Catalog(format!(
            "game {} has no executable_path",
            game.id
        )));
    }
    Ok(())
}

/// True when `magnet` is a real magnet URI: `magnet:?xt=urn:btih:` plus a
/// 40- or 64-character hex info-hash that is not a placeholder (all
/// zeroes / all the same digit, as the v1 catalog used).
pub fn is_real_magnet(magnet: &str) -> bool {
    let Some(hash) = magnet.strip_prefix("magnet:?xt=urn:btih:") else {
        return false;
    };
    // The hash is the part before any `&` parameter.
    let hash = hash.split('&').next().unwrap_or("");
    if hash.len() != 40 && hash.len() != 64 {
        return false;
    }
    if !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    // Placeholder hashes are one digit repeated (0000…, 1111…, …).
    let mut chars = hash.chars();
    let first = chars.next().unwrap_or(' ');
    if chars.all(|c| c == first) {
        return false;
    }
    true
}

/// Fetch the remote catalog. The caller validates the result before caching.
pub async fn fetch_remote(url: &str) -> AppResult<Catalog> {
    let response = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("X Vault/0.2.0")
        .build()?
        .get(url)
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AppError::Catalog(format!(
            "catalog fetch failed with HTTP {}",
            response.status()
        )));
    }
    let text = response.text().await?;
    parse_catalog(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry() -> GameEntry {
        GameEntry {
            id: "openttd".into(),
            title: "OpenTTD".into(),
            tagline: "Build a transport empire".into(),
            description: "Open source transport simulation.".into(),
            genres: vec!["Simulation".into(), "Strategy".into()],
            license: "GPL-2.0".into(),
            version: "14.1".into(),
            size_bytes: 42_000_000,
            cover_url: "https://example.com/openttd-cover.jpg".into(),
            banner_url: "https://example.com/openttd-banner.jpg".into(),
            screenshots: vec![],
            magnet: "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567".into(),
            download_url: "".into(),
            executable_path: "openttd.exe".into(),
            requirements: Requirements {
                os: "Windows 10+".into(),
                cpu: "Any x86-64".into(),
                memory: "512 MB".into(),
                storage: "100 MB".into(),
                graphics: "Any".into(),
            },
        }
    }

    #[test]
    fn bundled_catalog_parses_and_validates() {
        let catalog = parse_catalog(BUNDLED_CATALOG).expect("bundled catalog must parse");
        assert!(catalog.games.len() >= 6);
        assert!(catalog.games.iter().any(|g| g.id == "openttd"));
        assert!(catalog.games.iter().any(|g| g.id == "0ad"));
    }

    #[test]
    fn rejects_bad_magnet() {
        let mut entry = sample_entry();
        entry.magnet = "https://example.com/openttd.torrent".into();
        assert!(validate_entry(&entry).is_err());
    }

    #[test]
    fn rejects_placeholder_magnet() {
        let mut entry = sample_entry();
        entry.magnet =
            "magnet:?xt=urn:btih:0000000000000000000000000000000000000000".into();
        assert!(validate_entry(&entry).is_err());
        assert!(!is_real_magnet(&entry.magnet));
    }

    #[test]
    fn accepts_download_url_only() {
        let mut entry = sample_entry();
        entry.magnet = "".into();
        entry.download_url = "https://example.com/openttd.zip".into();
        assert!(validate_entry(&entry).is_ok());
    }

    #[test]
    fn accepts_entry_with_no_link_yet() {
        // No official torrent or direct link verified yet: the entry stays
        // listed; Install reports it at runtime instead of starting a
        // broken download.
        let mut entry = sample_entry();
        entry.magnet = "".into();
        entry.download_url = "".into();
        assert!(validate_entry(&entry).is_ok());
    }

    #[test]
    fn rejects_bad_download_url() {
        let mut entry = sample_entry();
        entry.magnet = "".into();
        entry.download_url = "ftp://example.com/openttd.zip".into();
        assert!(validate_entry(&entry).is_err());
    }

    #[test]
    fn rejects_zero_size() {
        let mut entry = sample_entry();
        entry.size_bytes = 0;
        assert!(validate_entry(&entry).is_err());
    }

    #[test]
    fn rejects_missing_license() {
        let mut entry = sample_entry();
        entry.license = "".into();
        assert!(validate_entry(&entry).is_err());
    }

    #[test]
    fn rejects_empty_catalog() {
        let json = r#"{"version":1,"updated_at":"2026-12-09","games":[]}"#;
        assert!(parse_catalog(json).is_err());
    }

    #[test]
    fn rejects_duplicate_ids() {
        let entry = sample_entry();
        let catalog = Catalog {
            version: 1,
            updated_at: "2026-12-09".into(),
            games: vec![entry.clone(), entry],
        };
        let json = serde_json::to_string(&catalog).unwrap();
        assert!(parse_catalog(&json).is_err());
    }
}
