//! HTTP downloader: plain direct downloads alongside the torrent engine.
//!
//! Used when a catalog entry has a verified official `download_url` and
//! no official torrent. It reports progress in the same `DownloadProgress`
//! shape the torrent engine uses, so the Downloads view shows both kinds
//! in one queue and the completion watcher promotes finished games into
//! the library the same way.
//!
//! Behaviour:
//! - Streams with reqwest; progress is polled once a second by the same
//!   emitter that polls the torrent engine (speed is the bytes delta
//!   between polls).
//! - Pause/resume via HTTP Range: pausing aborts the in-flight task and
//!   keeps the partial file; resuming continues from the bytes already on
//!   disk. A server that ignores Range restarts the file from 0.
//! - After the file lands it is *finalized*: `.zip` archives are extracted
//!   into the install folder (a single top-level folder inside the zip is
//!   flattened); installer `.exe` files are run silently (NSIS `/S
//!   /D=<folder>`) and the expected game executable is checked afterwards.
//!   Anything else is left as-is and the expected executable is checked.
//! - A download only becomes `Complete` after finalization succeeds, so a
//!   game that failed to extract/install never shows up as installed.

use crate::error::{AppError, AppResult};
use crate::torrent::{check_disk_space, DownloadProgress, DownloadStatus};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::task::JoinHandle;

struct HttpRecord {
    game_id: String,
    name: String,
    url: String,
    dest: PathBuf,
    file_name: String,
    executable_path: String,
    total_bytes: u64,
    downloaded: Arc<AtomicU64>,
    status: DownloadStatus,
    error: Option<String>,
    task: Option<JoinHandle<()>>,
    last_poll_bytes: u64,
    last_poll_at: Instant,
}

pub struct HttpDownloader {
    downloads: Arc<Mutex<HashMap<String, HttpRecord>>>,
    client: reqwest::Client,
}

impl HttpDownloader {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("X Vault/0.2.0")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("reqwest client must build");
        Self {
            downloads: Arc::new(Mutex::new(HashMap::new())),
            client,
        }
    }

    /// Start (or restart) a direct download. The id is `http-<game_id>`;
    /// commands route pause/resume/cancel by that prefix.
    pub fn start(
        &self,
        game_id: &str,
        name: &str,
        url: &str,
        dest: &Path,
        executable_path: &str,
        size_hint: u64,
    ) -> AppResult<String> {
        let _ = std::fs::create_dir_all(dest);
        check_disk_space(dest, size_hint)?;
        let id = format!("http-{game_id}");
        let file_name = file_name_from_url(url).unwrap_or_else(|| format!("{game_id}.bin"));
        // Resume: keep bytes already on disk from an earlier attempt.
        let existing = std::fs::metadata(dest.join(&file_name))
            .map(|m| m.len())
            .unwrap_or(0);
        {
            let mut downloads = self.downloads.lock().unwrap();
            if let Some(old) = downloads.remove(&id) {
                if let Some(task) = old.task {
                    task.abort();
                }
            }
            downloads.insert(
                id.clone(),
                HttpRecord {
                    game_id: game_id.to_string(),
                    name: name.to_string(),
                    url: url.to_string(),
                    dest: dest.to_path_buf(),
                    file_name,
                    executable_path: executable_path.to_string(),
                    total_bytes: size_hint,
                    downloaded: Arc::new(AtomicU64::new(existing)),
                    status: DownloadStatus::Downloading,
                    error: None,
                    task: None,
                    last_poll_bytes: existing,
                    last_poll_at: Instant::now(),
                },
            );
        }
        let task = {
            let downloads = Arc::clone(&self.downloads);
            let client = self.client.clone();
            let id = id.clone();
            tokio::spawn(async move {
                run_download(downloads, client, id).await;
            })
        };
        self.downloads.lock().unwrap().get_mut(&id).unwrap().task = Some(task);
        Ok(id)
    }

    pub fn pause(&self, id: &str) -> AppResult<()> {
        let mut downloads = self.downloads.lock().unwrap();
        let record = downloads
            .get_mut(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        if let Some(task) = record.task.take() {
            task.abort();
        }
        if record.status == DownloadStatus::Downloading {
            record.status = DownloadStatus::Paused;
        }
        Ok(())
    }

    pub fn resume(&self, id: &str) -> AppResult<()> {
        let should_start = {
            let downloads = self.downloads.lock().unwrap();
            let record = downloads
                .get(id)
                .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
            matches!(
                record.status,
                DownloadStatus::Paused | DownloadStatus::Error
            )
        };
        if !should_start {
            return Ok(());
        }
        // Re-stat the partial file: an aborted write can leave the file a
        // chunk ahead of the counter.
        {
            let mut downloads = self.downloads.lock().unwrap();
            let record = downloads.get_mut(id).unwrap();
            let existing = std::fs::metadata(record.dest.join(&record.file_name))
                .map(|m| m.len())
                .unwrap_or(0);
            record.downloaded.store(existing, Ordering::SeqCst);
            record.last_poll_bytes = existing;
            record.last_poll_at = Instant::now();
            record.status = DownloadStatus::Downloading;
            record.error = None;
        }
        let task = {
            let downloads = Arc::clone(&self.downloads);
            let client = self.client.clone();
            let id = id.to_string();
            tokio::spawn(async move {
                run_download(downloads, client, id).await;
            })
        };
        self.downloads.lock().unwrap().get_mut(id).unwrap().task = Some(task);
        Ok(())
    }

    pub fn remove(&self, id: &str, delete_files: bool) -> AppResult<()> {
        let mut downloads = self.downloads.lock().unwrap();
        let record = downloads
            .remove(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        drop(downloads);
        if let Some(task) = record.task {
            task.abort();
        }
        if delete_files {
            let _ = std::fs::remove_dir_all(&record.dest);
        }
        Ok(())
    }

    pub fn list_progress(&self) -> Vec<DownloadProgress> {
        let mut downloads = self.downloads.lock().unwrap();
        let mut out = Vec::new();
        for (id, record) in downloads.iter_mut() {
            let downloaded = record.downloaded.load(Ordering::SeqCst);
            let elapsed = record.last_poll_at.elapsed().as_secs_f64().max(0.001);
            let speed = if record.status == DownloadStatus::Downloading {
                ((downloaded.saturating_sub(record.last_poll_bytes)) as f64 / elapsed) as u64
            } else {
                0
            };
            record.last_poll_bytes = downloaded;
            record.last_poll_at = Instant::now();
            let eta = if speed > 0 && record.total_bytes > downloaded {
                Some((record.total_bytes - downloaded) / speed)
            } else {
                None
            };
            out.push(DownloadProgress {
                id: id.clone(),
                game_id: record.game_id.clone(),
                name: record.name.clone(),
                install_path: record.dest.to_string_lossy().into_owned(),
                total_bytes: record.total_bytes,
                downloaded_bytes: downloaded,
                speed_bps: speed,
                eta_seconds: eta,
                peers: 0,
                status: record.status.clone(),
                error: record.error.clone(),
                source: "http".into(),
            });
        }
        out
    }

    pub fn pause_all(&self) {
        let ids: Vec<String> = self.downloads.lock().unwrap().keys().cloned().collect();
        for id in ids {
            let _ = self.pause(&id);
        }
    }

    pub fn resume_all(&self) {
        let ids: Vec<String> = self.downloads.lock().unwrap().keys().cloned().collect();
        for id in ids {
            let _ = self.resume(&id);
        }
    }

    /// Verify a finished download: the expected executable must exist in
    /// the install folder.
    pub fn verify(&self, id: &str) -> AppResult<bool> {
        let downloads = self.downloads.lock().unwrap();
        let record = downloads
            .get(id)
            .ok_or_else(|| AppError::NotFound(format!("download {id}")))?;
        Ok(record.dest.join(&record.executable_path).exists())
    }
}

/// One download attempt: stream the file (resuming with Range when a
/// partial file exists), then finalize it. Any failure is recorded on the
/// record as `Error` with a user-facing message.
async fn run_download(
    downloads: Arc<Mutex<HashMap<String, HttpRecord>>>,
    client: reqwest::Client,
    id: String,
) {
    let (url, dest, file_name, total_hint, downloaded) = {
        let downloads = downloads.lock().unwrap();
        let Some(record) = downloads.get(&id) else {
            return;
        };
        (
            record.url.clone(),
            record.dest.clone(),
            record.file_name.clone(),
            record.total_bytes,
            Arc::clone(&record.downloaded),
        )
    };
    let file_path = dest.join(&file_name);
    let existing = std::fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);

    let fail = |downloads: &Arc<Mutex<HashMap<String, HttpRecord>>>, msg: String| {
        let mut downloads = downloads.lock().unwrap();
        if let Some(record) = downloads.get_mut(&id) {
            record.status = DownloadStatus::Error;
            record.error = Some(msg);
            record.task = None;
        }
    };

    let mut request = client.get(&url);
    if existing > 0 {
        request = request.header("Range", format!("bytes={existing}-"));
    }
    let mut response = match request.send().await {
        Ok(r) => r,
        Err(e) => {
            fail(&downloads, format!("Download failed: {e}"));
            return;
        }
    };
    if !response.status().is_success() && response.status().as_u16() != 206 {
        fail(
            &downloads,
            format!("Download failed: server returned HTTP {}", response.status()),
        );
        return;
    }
    // A 206 means the server honoured Range; a 200 after a partial file
    // means it did not, so restart the file from scratch.
    let resumed = response.status().as_u16() == 206;
    let content_len = response.content_length().unwrap_or(0);
    let total = if resumed {
        existing.saturating_add(content_len)
    } else if content_len > 0 {
        content_len
    } else {
        total_hint
    };
    if total > 0 {
        let mut downloads = downloads.lock().unwrap();
        if let Some(record) = downloads.get_mut(&id) {
            record.total_bytes = total;
        }
    }
    if !resumed && existing > 0 {
        downloaded.store(0, Ordering::SeqCst);
        let _ = std::fs::remove_file(&file_path);
    }
    // Prefer the filename the server reports over the one guessed from
    // the URL (SourceForge /download links end in "/download") — but only
    // when no partial file exists yet, so a resume never switches names
    // mid-download.
    if existing == 0 {
        if let Some(name) = filename_from_content_disposition(
            response
                .headers()
                .get(reqwest::header::CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok()),
        ) {
            let mut downloads = downloads.lock().unwrap();
            if let Some(record) = downloads.get_mut(&id) {
                record.file_name = name;
            }
        }
    }
    let file_path = {
        let downloads = downloads.lock().unwrap();
        let record = downloads.get(&id).unwrap();
        record.dest.join(&record.file_name)
    };
    let mut file = match std::fs::OpenOptions::new()
        .create(true)
        .append(resumed)
        .write(true)
        .truncate(!resumed)
        .open(&file_path)
    {
        Ok(f) => f,
        Err(e) => {
            fail(&downloads, format!("Could not write to the install folder: {e}"));
            return;
        }
    };
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if let Err(e) = file.write_all(&chunk) {
                    fail(&downloads, format!("Could not write to the install folder: {e}"));
                    return;
                }
                downloaded.fetch_add(chunk.len() as u64, Ordering::SeqCst);
            }
            Ok(None) => break,
            Err(e) => {
                let _ = file.flush();
                fail(&downloads, format!("Download interrupted: {e}"));
                return;
            }
        }
    }
    let _ = file.flush();
    drop(file);

    // Finalize on a blocking thread: extraction and installer runs can
    // take seconds and must not stall the async runtime.
    let (dest, file_path, executable_path) = {
        let downloads = downloads.lock().unwrap();
        let Some(record) = downloads.get(&id) else {
            return;
        };
        (
            record.dest.clone(),
            record.dest.join(&record.file_name),
            record.executable_path.clone(),
        )
    };
    let result =
        tokio::task::spawn_blocking(move || finalize_download(&dest, &file_path, &executable_path))
            .await;
    match result {
        Ok(Ok(())) => {
            let mut downloads = downloads.lock().unwrap();
            if let Some(record) = downloads.get_mut(&id) {
                record.status = DownloadStatus::Complete;
                record.task = None;
            }
        }
        Ok(Err(msg)) => fail(&downloads, msg),
        Err(e) => fail(&downloads, format!("Finalization failed: {e}")),
    }
}

/// Extract a zip, or silently run an installer, or leave a plain file.
/// Returns `Err(message)` when the game is not playable afterwards.
fn finalize_download(dest: &Path, file_path: &Path, executable_path: &str) -> Result<(), String> {
    let name = file_path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if name.ends_with(".zip") {
        extract_zip(file_path, dest)?;
        let _ = std::fs::remove_file(file_path);
    } else if name.ends_with(".exe") {
        // Most of these installers are NSIS: /S is silent, /D=<folder>
        // must be last and unquoted.
        let output = std::process::Command::new(file_path)
            .arg("/S")
            .arg(format!("/D={}", dest.to_string_lossy()))
            .output()
            .map_err(|e| format!("Could not run the installer: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "The installer exited with code {} — run {} in {} manually to finish installing.",
                output
                    .status
                    .code()
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "unknown".into()),
                file_path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                dest.to_string_lossy()
            ));
        }
        // The installer is no longer needed once the game is in place.
        let _ = std::fs::remove_file(file_path);
    }
    if dest.join(executable_path).exists() {
        Ok(())
    } else {
        Err(format!(
            "Download finished but {executable_path} was not found in {} — the download may need a manual install step.",
            dest.to_string_lossy()
        ))
    }
}

/// Extract `zip_path` into `dest`, guarding against path traversal, then
/// flatten a single top-level folder (most game zips wrap everything in
/// one folder, e.g. `xonotic-0.8.6/`).
fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("Could not open download: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Download is not a valid zip file: {e}"))?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Could not read zip entry: {e}"))?;
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let out = dest.join(path);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)
                .map_err(|e| format!("Could not create folder in install dir: {e}"))?;
        } else {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Could not create folder in install dir: {e}"))?;
            }
            let mut out_file = std::fs::File::create(&out)
                .map_err(|e| format!("Could not write game file: {e}"))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Could not write game file: {e}"))?;
        }
    }
    drop(archive);
    flatten_single_top_folder(dest).map_err(|e| format!("Could not arrange game files: {e}"))?;
    Ok(())
}

fn flatten_single_top_folder(dest: &Path) -> std::io::Result<()> {
    let entries: Vec<_> = std::fs::read_dir(dest)?
        .filter_map(|e| e.ok())
        .collect();
    if entries.len() == 1 && entries[0].file_type()?.is_dir() {
        let top = entries[0].path();
        for entry in std::fs::read_dir(&top)? {
            let entry = entry?;
            let target = dest.join(entry.file_name());
            if target.exists() {
                let _ = std::fs::remove_file(&target);
                let _ = std::fs::remove_dir_all(&target);
            }
            std::fs::rename(entry.path(), target)?;
        }
        std::fs::remove_dir(&top)?;
    }
    Ok(())
}

/// File name from a download URL. SourceForge `/download` links end in
/// the literal segment "download", so step back one segment there.
fn file_name_from_url(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?;
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let mut name = segments.last()?;
    if *name == "download" {
        name = segments.get(segments.len().saturating_sub(2))?;
    }
    if name.is_empty() {
        return None;
    }
    Some((*name).to_string())
}

fn filename_from_content_disposition(header: Option<&str>) -> Option<String> {
    let header = header?;
    let lower = header.to_lowercase();
    let pos = lower.find("filename=")?;
    let mut value = header[pos + "filename=".len()..].trim();
    if let Some(stripped) = value.strip_prefix('"') {
        value = stripped;
    }
    value = value.split(['"', ';']).next().unwrap_or("").trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_from_plain_url() {
        assert_eq!(
            file_name_from_url("https://example.com/files/game.zip"),
            Some("game.zip".into())
        );
    }

    #[test]
    fn file_name_from_sourceforge_download_link() {
        assert_eq!(
            file_name_from_url(
                "https://sourceforge.net/projects/wesnoth/files/wesnoth-1.18/wesnoth-1.18.8/wesnoth-1.18.8-win64.exe/download"
            ),
            Some("wesnoth-1.18.8-win64.exe".into())
        );
    }

    #[test]
    fn file_name_strips_query() {
        assert_eq!(
            file_name_from_url("https://github.com/a/b/releases/download/v1/game.zip?raw=1"),
            Some("game.zip".into())
        );
    }

    #[test]
    fn content_disposition_filename() {
        assert_eq!(
            filename_from_content_disposition(Some(
                "attachment; filename=\"SuperTuxKart-1.5-win.zip\""
            )),
            Some("SuperTuxKart-1.5-win.zip".into())
        );
        assert_eq!(filename_from_content_disposition(None), None);
    }

    #[test]
    fn extract_flattens_single_top_folder() {
        let dir = std::env::temp_dir().join("x-vault-downloader-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("game.zip");
        {
            let file = std::fs::File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file::<&str, ()>("game-1.0/game.exe", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"fake exe").unwrap();
            zip.start_file::<&str, ()>("game-1.0/readme.txt", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"readme").unwrap();
            zip.finish().unwrap();
        }
        let dest = dir.join("install");
        std::fs::create_dir_all(&dest).unwrap();
        extract_zip(&zip_path, &dest).unwrap();
        assert!(dest.join("game.exe").exists());
        assert!(dest.join("readme.txt").exists());
        assert!(!dest.join("game-1.0").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
