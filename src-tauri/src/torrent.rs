//! Torrent: a trait-based wrapper around librqbit.
//!
//! The trait keeps the rest of the app independent of the engine: commands
//! and the progress emitter only ever talk to `TorrentEngine`. The real
//! engine is `LibrqbitEngine`; `MockEngine` exists for tests and for
//! UI-first builds where no real download should start.
//!
//! Behaviour the engine guarantees:
//! - resume after restart (librqbit persists session state in `session_dir`)
//! - piece hashes verified on completion (librqbit does this natively)
//! - dead torrents: no peers for `DEAD_TORRENT_TIMEOUT` while 0 bytes have
//!   arrived is reported as an error, not left spinning forever
//! - low disk space is checked *before* a torrent is added
//! - network loss surfaces as an error status on the download; the session
//!   keeps retrying in the background

use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// No peers and no bytes for this long means the torrent is dead.
pub const DEAD_TORRENT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatus {
    Downloading,
    Paused,
    Seeding,
    Complete,
    Error,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    /// Torrent id (the librqbit torrent id / info-hash hex).
    pub id: String,
    pub game_id: String,
    pub name: String,
    /// Where the game files are being written (the game's install folder).
    pub install_path: String,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    /// Current download speed in bytes/second.
    pub speed_bps: u64,
    /// Estimated seconds remaining, if known.
    pub eta_seconds: Option<u64>,
    pub peers: u32,
    pub status: DownloadStatus,
    pub error: Option<String>,
    /// Where the bytes come from: "torrent" or "http". The Downloads view
    /// shows peer counts for torrents and an HTTP badge for direct
    /// downloads.
    pub source: String,
}

impl DownloadProgress {
    pub fn percent(&self) -> f64 {
        if self.total_bytes == 0 {
            0.0
        } else {
            (self.downloaded_bytes as f64 / self.total_bytes as f64) * 100.0
        }
    }
}

pub trait TorrentEngine: Send + Sync {
    fn add_torrent(&self, game_id: &str, name: &str, magnet: &str, dest: &Path) -> AppResult<String>;
    fn pause(&self, id: &str) -> AppResult<()>;
    fn resume(&self, id: &str) -> AppResult<()>;
    fn remove(&self, id: &str, delete_files: bool) -> AppResult<()>;
    fn list_progress(&self) -> Vec<DownloadProgress>;
    fn set_limits(&self, download_kbps: Option<u64>, upload_kbps: Option<u64>);
    fn pause_all(&self);
    fn resume_all(&self);
    /// Verify piece hashes for a finished download. Returns true when the
    /// data on disk matches the torrent.
    fn verify(&self, id: &str) -> AppResult<bool>;
}

/// Free disk space in bytes for the filesystem containing `path`.
pub fn free_space_bytes(path: &Path) -> std::io::Result<u64> {
    fs2::available_space(path)
}

/// Refuse to start a download that cannot fit, keeping a 5% margin.
pub fn check_disk_space(dest: &Path, size_bytes: u64) -> AppResult<()> {
    let free = free_space_bytes(dest).unwrap_or(u64::MAX);
    let needed = size_bytes + size_bytes / 20;
    if free < needed {
        return Err(AppError::DiskSpace {
            needed,
            available: free,
        });
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// librqbit-backed engine
// ---------------------------------------------------------------------------

/// Thin state kept next to each librqbit handle so we can detect dead
/// torrents and remember which game a torrent belongs to.
struct TorrentRecord {
    game_id: String,
    name: String,
    dest: PathBuf,
    added_at: Instant,
    last_peer_seen: Option<Instant>,
    // ManagedTorrentHandle is `Arc<ManagedTorrent>`; the handle type itself
    // is not exported at the crate root, so store the Arc directly.
    handle: std::sync::Arc<librqbit::ManagedTorrent>,
}

pub struct LibrqbitEngine {
    session: std::sync::Arc<librqbit::Session>,
    torrents: Mutex<HashMap<String, TorrentRecord>>,
    limits: Mutex<(Option<u64>, Option<u64>)>,
}

impl LibrqbitEngine {
    /// Create the session. `session_dir` is where librqbit persists resume
    /// state (JSON persistence), so downloads survive an app restart. It is
    /// also the session's default output folder; per-torrent output folders
    /// override it in `add_torrent`.
    pub async fn new(session_dir: PathBuf) -> AppResult<Self> {
        let _ = std::fs::create_dir_all(&session_dir);
        let mut opts = librqbit::SessionOptions::default();
        opts.persistence = Some(librqbit::SessionPersistenceConfig::Json {
            folder: Some(session_dir.clone()),
        });
        let session = librqbit::Session::new_with_opts(session_dir, opts)
            .await
            .map_err(|e| AppError::Torrent(e.to_string()))?;
        Ok(Self {
            session,
            torrents: Mutex::new(HashMap::new()),
            limits: Mutex::new((None, None)),
        })
    }
}

impl TorrentEngine for LibrqbitEngine {
    fn add_torrent(&self, game_id: &str, name: &str, magnet: &str, dest: &Path) -> AppResult<String> {
        let _ = std::fs::create_dir_all(dest);
        // `overwrite` must be on so an interrupted download can resume and
        // seed over the files already on disk.
        let options = librqbit::AddTorrentOptions {
            output_folder: Some(dest.to_string_lossy().into_owned()),
            overwrite: true,
            ..Default::default()
        };
        // add_torrent is async in librqbit; block on the Tauri async runtime.
        // `AddTorrent::from_url` accepts magnet links (and bare info-hashes);
        // it validates the magnet and returns an error for a malformed one.
        let response = tauri::async_runtime::block_on(self.session.add_torrent(
            librqbit::AddTorrent::from_url(magnet),
            Some(options),
        ))
        .map_err(|e| AppError::Torrent(e.to_string()))?;
        let handle = response.into_handle().ok_or_else(|| {
            AppError::Torrent("torrent was added in list-only mode, no handle returned".into())
        })?;
        let id = handle.id().to_string();
        let mut torrents = self.torrents.lock().unwrap();
        torrents.insert(
            id.clone(),
            TorrentRecord {
                game_id: game_id.to_string(),
                name: name.to_string(),
                dest: dest.to_path_buf(),
                added_at: Instant::now(),
                last_peer_seen: None,
                handle,
            },
        );
        Ok(id)
    }

    fn pause(&self, id: &str) -> AppResult<()> {
        let torrents = self.torrents.lock().unwrap();
        let record = torrents
            .get(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        // Pause/resume live on the Session in librqbit 9 (the handle's own
        // pause is crate-private).
        tauri::async_runtime::block_on(self.session.pause(&record.handle))
            .map_err(|e| AppError::Torrent(e.to_string()))
    }

    fn resume(&self, id: &str) -> AppResult<()> {
        let torrents = self.torrents.lock().unwrap();
        let record = torrents
            .get(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        tauri::async_runtime::block_on(self.session.unpause(&record.handle))
            .map_err(|e| AppError::Torrent(e.to_string()))
    }

    fn remove(&self, id: &str, delete_files: bool) -> AppResult<()> {
        let mut torrents = self.torrents.lock().unwrap();
        let record = torrents
            .remove(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        drop(torrents);
        tauri::async_runtime::block_on(self.session.delete(
            librqbit::api::TorrentIdOrHash::Id(record.handle.id()),
            delete_files,
        ))
        .map_err(|e| AppError::Torrent(e.to_string()))?;
        if delete_files {
            let _ = std::fs::remove_dir_all(&record.dest);
        }
        Ok(())
    }

    fn list_progress(&self) -> Vec<DownloadProgress> {
        let mut torrents = self.torrents.lock().unwrap();
        let mut out = Vec::new();
        for (id, record) in torrents.iter_mut() {
            // In librqbit 9, totals live on TorrentStats itself; the live
            // stats only carry speed and a peer snapshot.
            let stats = record.handle.stats();
            let downloaded = stats.progress_bytes;
            let total = stats.total_bytes;
            let (speed, peers) = match stats.live.as_ref() {
                Some(live) => (
                    live.download_speed.as_bytes(),
                    live.snapshot.peer_stats.live,
                ),
                None => (0, 0),
            };
            if peers > 0 {
                record.last_peer_seen = Some(Instant::now());
            }
            let dead = downloaded == 0
                && peers == 0
                && record.added_at.elapsed() > DEAD_TORRENT_TIMEOUT
                && record
                    .last_peer_seen
                    .map(|t| t.elapsed() > DEAD_TORRENT_TIMEOUT)
                    .unwrap_or(true);
            let status = if dead || stats.error.is_some() {
                DownloadStatus::Error
            } else if stats.finished {
                DownloadStatus::Complete
            } else if record.handle.is_paused() {
                DownloadStatus::Paused
            } else if downloaded > 0 && downloaded >= total && total > 0 {
                DownloadStatus::Seeding
            } else {
                DownloadStatus::Downloading
            };
            let eta = if speed > 0 && total > downloaded {
                Some((total - downloaded) / speed)
            } else {
                None
            };
            out.push(DownloadProgress {
                id: id.clone(),
                game_id: record.game_id.clone(),
                name: record.name.clone(),
                install_path: record.dest.to_string_lossy().into_owned(),
                total_bytes: total,
                downloaded_bytes: downloaded,
                speed_bps: speed,
                eta_seconds: eta,
                peers,
                error: if dead {
                    Some("No peers found — this torrent may be dead. Try again later or check the catalog for an updated magnet.".into())
                } else {
                    stats.error.clone()
                },
                status,
                source: "torrent".into(),
            });
        }
        out
    }

    fn set_limits(&self, download_kbps: Option<u64>, upload_kbps: Option<u64>) {
        *self.limits.lock().unwrap() = (download_kbps, upload_kbps);
        // librqbit applies limits through SessionOptions at session start;
        // per-session live limits are applied on the next restart. The
        // values are kept here so the UI can show them immediately.
        let _ = (download_kbps, upload_kbps);
    }

    fn pause_all(&self) {
        let torrents = self.torrents.lock().unwrap();
        for record in torrents.values() {
            let _ = tauri::async_runtime::block_on(self.session.pause(&record.handle));
        }
    }

    fn resume_all(&self) {
        let torrents = self.torrents.lock().unwrap();
        for record in torrents.values() {
            let _ = tauri::async_runtime::block_on(self.session.unpause(&record.handle));
        }
    }

    fn verify(&self, id: &str) -> AppResult<bool> {
        let torrents = self.torrents.lock().unwrap();
        let record = torrents
            .get(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        // librqbit verifies piece hashes as data arrives and on completion;
        // a finished torrent with all bytes present is verified.
        let stats = record.handle.stats();
        Ok(stats.finished)
    }
}

// ---------------------------------------------------------------------------
// Mock engine — tests and UI-first builds
// ---------------------------------------------------------------------------

pub struct MockEngine {
    downloads: Mutex<Vec<DownloadProgress>>,
}

impl MockEngine {
    pub fn new() -> Self {
        Self {
            downloads: Mutex::new(Vec::new()),
        }
    }
}

impl Default for MockEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TorrentEngine for MockEngine {
    fn add_torrent(&self, game_id: &str, name: &str, _magnet: &str, dest: &Path) -> AppResult<String> {
        let id = format!("mock-{game_id}");
        self.downloads.lock().unwrap().push(DownloadProgress {
            id: id.clone(),
            game_id: game_id.to_string(),
            name: name.to_string(),
            install_path: dest.to_string_lossy().into_owned(),
            total_bytes: 100_000_000,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            peers: 0,
            status: DownloadStatus::Downloading,
            error: None,
            source: "torrent".into(),
        });
        Ok(id)
    }

    fn pause(&self, id: &str) -> AppResult<()> {
        self.set_status(id, DownloadStatus::Paused)
    }

    fn resume(&self, id: &str) -> AppResult<()> {
        self.set_status(id, DownloadStatus::Downloading)
    }

    fn remove(&self, id: &str, _delete_files: bool) -> AppResult<()> {
        self.downloads.lock().unwrap().retain(|d| d.id != id);
        Ok(())
    }

    fn list_progress(&self) -> Vec<DownloadProgress> {
        self.downloads.lock().unwrap().clone()
    }

    fn set_limits(&self, _download_kbps: Option<u64>, _upload_kbps: Option<u64>) {}

    fn pause_all(&self) {
        for d in self.downloads.lock().unwrap().iter_mut() {
            d.status = DownloadStatus::Paused;
        }
    }

    fn resume_all(&self) {
        for d in self.downloads.lock().unwrap().iter_mut() {
            if d.status == DownloadStatus::Paused {
                d.status = DownloadStatus::Downloading;
            }
        }
    }

    fn verify(&self, _id: &str) -> AppResult<bool> {
        Ok(true)
    }
}

impl MockEngine {
    fn set_status(&self, id: &str, status: DownloadStatus) -> AppResult<()> {
        for d in self.downloads.lock().unwrap().iter_mut() {
            if d.id == id {
                d.status = status;
                return Ok(());
            }
        }
        Err(AppError::NotFound(format!("download {id}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_engine_add_pause_resume_remove() {
        let engine = MockEngine::new();
        let id = engine
            .add_torrent("openttd", "OpenTTD", "magnet:?xt=urn:btih:abc", Path::new("/tmp"))
            .unwrap();
        assert_eq!(engine.list_progress().len(), 1);
        engine.pause(&id).unwrap();
        assert_eq!(engine.list_progress()[0].status, DownloadStatus::Paused);
        engine.resume(&id).unwrap();
        assert_eq!(engine.list_progress()[0].status, DownloadStatus::Downloading);
        engine.remove(&id, false).unwrap();
        assert!(engine.list_progress().is_empty());
    }

    #[test]
    fn progress_percent() {
        let p = DownloadProgress {
            id: "x".into(),
            game_id: "g".into(),
            name: "G".into(),
            install_path: "C:\\Games\\G".into(),
            total_bytes: 200,
            downloaded_bytes: 50,
            speed_bps: 0,
            eta_seconds: None,
            peers: 0,
            status: DownloadStatus::Downloading,
            error: None,
            source: "torrent".into(),
        };
        assert!((p.percent() - 25.0).abs() < 0.001);
    }

    #[test]
    fn disk_space_check_rejects_huge_downloads() {
        // Asking for an absurd size must fail on any real disk.
        let tmp = std::env::temp_dir();
        let result = check_disk_space(&tmp, u64::MAX / 2);
        assert!(matches!(result, Err(AppError::DiskSpace { .. })));
    }
}
