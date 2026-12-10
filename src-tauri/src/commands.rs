//! Commands: the Tauri command layer. Every command returns
//! `AppResult<T>` so the frontend gets a structured, user-friendly error
//! string instead of a silent failure.

use crate::catalog::{fetch_remote, is_real_magnet, parse_catalog, Catalog, GameEntry, BUNDLED_CATALOG};
use crate::error::{AppError, AppResult};
use crate::library::InstalledGame;
use crate::settings::AppSettings;
use crate::torrent::{check_disk_space, DownloadProgress, DownloadStatus};
use crate::AppState;
use chrono::Utc;
use std::sync::Mutex;
use tauri::State;

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_catalog(state: State<'_, Mutex<AppState>>) -> AppResult<Vec<GameEntry>> {
    let cached = {
        let state = state.lock().unwrap();
        let cached = state.catalog_cache.lock().unwrap().clone();
        cached
    };
    if let Some(games) = cached {
        return Ok(games);
    }
    let catalog = parse_catalog(BUNDLED_CATALOG)?;
    let games = catalog.games.clone();
    let state = state.lock().unwrap();
    *state.catalog_cache.lock().unwrap() = Some(games.clone());
    Ok(games)
}

#[tauri::command]
pub async fn refresh_catalog(state: State<'_, Mutex<AppState>>) -> AppResult<Vec<GameEntry>> {
    let url = {
        let state = state.lock().unwrap();
        let url = state.settings.lock().unwrap().catalog_url.clone();
        url
    };
    match fetch_remote(&url).await {
        Ok(catalog) => {
            let games = catalog.games.clone();
            let state = state.lock().unwrap();
            *state.catalog_cache.lock().unwrap() = Some(games.clone());
            // Cache the validated catalog on disk for the next offline start.
            if let Some(cache_path) = state.catalog_cache_path.clone() {
                let _ = std::fs::write(&cache_path, serde_json::to_string(&catalog).unwrap());
            }
            Ok(games)
        }
        Err(e) => {
            // Remote failed: fall back to the bundled catalog, never to nothing.
            tracing::warn!("catalog refresh failed ({e}); using bundled catalog");
            get_catalog(state).await
        }
    }
}

#[tauri::command]
pub async fn search_catalog(
    state: State<'_, Mutex<AppState>>,
    query: Option<String>,
    genre: Option<String>,
    license: Option<String>,
    max_size_bytes: Option<u64>,
    installed_only: bool,
) -> AppResult<Vec<GameEntry>> {
    let games = get_catalog(state.clone()).await?;
    let installed: std::collections::HashSet<String> = {
        let state = state.lock().unwrap();
        let installed = state
            .library
            .lock()
            .unwrap()
            .list_installed()?
            .into_iter()
            .map(|g| g.game_id)
            .collect();
        installed
    };
    let query = query.unwrap_or_default().to_lowercase();
    Ok(games
        .into_iter()
        .filter(|g| {
            (query.is_empty()
                || g.title.to_lowercase().contains(&query)
                || g.description.to_lowercase().contains(&query)
                || g.genres.iter().any(|t| t.to_lowercase().contains(&query)))
                && genre
                    .as_ref()
                    .map(|genre| g.genres.iter().any(|t| t.eq_ignore_ascii_case(genre)))
                    .unwrap_or(true)
                && license
                    .as_ref()
                    .map(|license| g.license.eq_ignore_ascii_case(license))
                    .unwrap_or(true)
                && max_size_bytes.map(|max| g.size_bytes <= max).unwrap_or(true)
                && (!installed_only || installed.contains(&g.id))
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Downloads
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn install_game(state: State<'_, Mutex<AppState>>, game_id: String) -> AppResult<DownloadProgress> {
    let (entry, install_folder) = {
        let state = state.lock().unwrap();
        let games = state
            .catalog_cache
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| parse_catalog(BUNDLED_CATALOG).unwrap().games);
        let entry = games
            .into_iter()
            .find(|g| g.id == game_id)
            .ok_or_else(|| AppError::NotFound(format!("game {game_id}")))?;
        let folder = state.settings.lock().unwrap().install_folder.clone();
        (entry, folder)
    };
    let dest = std::path::Path::new(&install_folder).join(&entry.id);
    check_disk_space(&dest, entry.size_bytes)?;
    // Route to the right engine: a real official magnet goes to the
    // torrent engine; a verified official direct link goes to the HTTP
    // downloader. An entry with neither has no verified source yet.
    if is_real_magnet(&entry.magnet) {
        let id = {
            let state = state.lock().unwrap();
            state
                .torrent
                .add_torrent(&entry.id, &entry.title, &entry.magnet, &dest)?
        };
        Ok(DownloadProgress {
            id,
            game_id: entry.id,
            name: entry.title,
            install_path: dest.to_string_lossy().into_owned(),
            total_bytes: entry.size_bytes,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            peers: 0,
            status: DownloadStatus::Downloading,
            error: None,
            source: "torrent".into(),
        })
    } else if !entry.download_url.is_empty() {
        let id = {
            let state = state.lock().unwrap();
            state.http.start(
                &entry.id,
                &entry.title,
                &entry.download_url,
                &dest,
                &entry.executable_path,
                entry.size_bytes,
            )?
        };
        Ok(DownloadProgress {
            id,
            game_id: entry.id,
            name: entry.title,
            install_path: dest.to_string_lossy().into_owned(),
            total_bytes: entry.size_bytes,
            downloaded_bytes: 0,
            speed_bps: 0,
            eta_seconds: None,
            peers: 0,
            status: DownloadStatus::Downloading,
            error: None,
            source: "http".into(),
        })
    } else {
        Err(AppError::InvalidInput(format!(
            "{} has no official download link yet — the catalog entry is waiting for the project to publish an official torrent or direct download.",
            entry.title
        )))
    }
}

#[tauri::command]
pub async fn pause_download(state: State<'_, Mutex<AppState>>, id: String) -> AppResult<()> {
    let state = state.lock().unwrap();
    if id.starts_with("http-") {
        state.http.pause(&id)
    } else {
        state.torrent.pause(&id)
    }
}

#[tauri::command]
pub async fn resume_download(state: State<'_, Mutex<AppState>>, id: String) -> AppResult<()> {
    let state = state.lock().unwrap();
    if id.starts_with("http-") {
        state.http.resume(&id)
    } else {
        state.torrent.resume(&id)
    }
}

#[tauri::command]
pub async fn cancel_download(
    state: State<'_, Mutex<AppState>>,
    id: String,
    delete_files: bool,
) -> AppResult<()> {
    let state = state.lock().unwrap();
    if id.starts_with("http-") {
        state.http.remove(&id, delete_files)
    } else {
        state.torrent.remove(&id, delete_files)
    }
}

#[tauri::command]
pub async fn get_downloads(state: State<'_, Mutex<AppState>>) -> AppResult<Vec<DownloadProgress>> {
    let state = state.lock().unwrap();
    // One queue for the UI: torrent + direct downloads.
    let mut downloads = state.torrent.list_progress();
    downloads.extend(state.http.list_progress());
    Ok(downloads)
}

#[tauri::command]
pub async fn set_speed_limits(
    state: State<'_, Mutex<AppState>>,
    download_kbps: Option<u64>,
    upload_kbps: Option<u64>,
) -> AppResult<()> {
    let state = state.lock().unwrap();
    state.torrent.set_limits(download_kbps, upload_kbps);
    let mut settings = state.settings.lock().unwrap();
    settings.download_limit_kbps = download_kbps;
    settings.upload_limit_kbps = upload_kbps;
    let path = state.settings_path.clone();
    settings.save(&path).map_err(AppError::from)?;
    Ok(())
}

#[tauri::command]
pub async fn verify_files(state: State<'_, Mutex<AppState>>, game_id: String) -> AppResult<bool> {
    // Find the download id for this game in either engine; if there is
    // none, verify the executable exists on disk instead.
    let (torrent_id, http_id, install_path) = {
        let state = state.lock().unwrap();
        let torrent_id = state
            .torrent
            .list_progress()
            .into_iter()
            .find(|d| d.game_id == game_id)
            .map(|d| d.id);
        let http_id = state
            .http
            .list_progress()
            .into_iter()
            .find(|d| d.game_id == game_id)
            .map(|d| d.id);
        let game = state.library.lock().unwrap().get(&game_id)?;
        let path = game.map(|g| g.install_path);
        (torrent_id, http_id, path)
    };
    match (torrent_id, http_id, install_path) {
        (Some(id), _, _) => {
            let state = state.lock().unwrap();
            state.torrent.verify(&id)
        }
        (None, Some(id), _) => {
            let state = state.lock().unwrap();
            state.http.verify(&id)
        }
        (None, None, Some(path)) => {
            let state = state.lock().unwrap();
            let games = state
                .catalog_cache
                .lock()
                .unwrap()
                .clone()
                .unwrap_or_else(|| parse_catalog(BUNDLED_CATALOG).unwrap().games);
            let entry = games.into_iter().find(|g| g.id == game_id);
            match entry {
                Some(entry) => Ok(std::path::Path::new(&path).join(&entry.executable_path).exists()),
                None => Err(AppError::NotFound(format!("game {game_id}"))),
            }
        }
        (None, None, None) => Err(AppError::NotFound(format!("game {game_id}"))),
    }
}

// ---------------------------------------------------------------------------
// Library / launcher
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_library(state: State<'_, Mutex<AppState>>) -> AppResult<Vec<InstalledGame>> {
    let state = state.lock().unwrap();
    let games = state.library.lock().unwrap().list_installed();
    games
}

#[tauri::command]
pub async fn launch_game(state: State<'_, Mutex<AppState>>, game_id: String) -> AppResult<()> {
    let (install_path, executable) = {
        let state = state.lock().unwrap();
        let game = state
            .library
            .lock()
            .unwrap()
            .get(&game_id)?
            .ok_or_else(|| AppError::NotFound(format!("game {game_id} is not installed")))?;
        let games = state
            .catalog_cache
            .lock()
            .unwrap()
            .clone()
            .unwrap_or_else(|| parse_catalog(BUNDLED_CATALOG).unwrap().games);
        let entry = games
            .into_iter()
            .find(|g| g.id == game_id)
            .ok_or_else(|| AppError::NotFound(format!("game {game_id}")))?;
        (
            std::path::PathBuf::from(game.install_path),
            entry.executable_path,
        )
    };
    let launcher = {
        let state = state.lock().unwrap();
        state.launcher.clone()
    };
    launcher
        .lock()
        .await
        .launch(&game_id, &install_path, &executable)
        .await?;
    {
        let state = state.lock().unwrap();
        state
            .library
            .lock()
            .unwrap()
            .set_last_played(&game_id, &Utc::now().to_rfc3339())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_game(state: State<'_, Mutex<AppState>>, game_id: String) -> AppResult<()> {
    let launcher = {
        let state = state.lock().unwrap();
        state.launcher.clone()
    };
    let result = launcher.lock().await.stop(&game_id).await;
    result
}

#[tauri::command]
pub async fn get_running_games(state: State<'_, Mutex<AppState>>) -> AppResult<Vec<String>> {
    let launcher = {
        let state = state.lock().unwrap();
        state.launcher.clone()
    };
    let games = launcher.lock().await.running_games();
    Ok(games)
}

#[tauri::command]
pub async fn uninstall_game(
    state: State<'_, Mutex<AppState>>,
    game_id: String,
    delete_files: bool,
) -> AppResult<()> {
    let (install_path, launcher) = {
        let state = state.lock().unwrap();
        let game = state
            .library
            .lock()
            .unwrap()
            .get(&game_id)?
            .ok_or_else(|| AppError::NotFound(format!("game {game_id}")))?;
        (game.install_path, state.launcher.clone())
    };
    if launcher.lock().await.is_running(&game_id) {
        return Err(AppError::InvalidInput(format!(
            "{game_id} is running — stop it before uninstalling"
        )));
    }
    {
        let state = state.lock().unwrap();
        state.library.lock().unwrap().remove(&game_id)?;
    }
    if delete_files {
        let _ = std::fs::remove_dir_all(&install_path);
    }
    Ok(())
}

#[tauri::command]
pub async fn open_install_folder(state: State<'_, Mutex<AppState>>, game_id: String) -> AppResult<()> {
    let install_path = {
        let state = state.lock().unwrap();
        let game = state
            .library
            .lock()
            .unwrap()
            .get(&game_id)?
            .ok_or_else(|| AppError::NotFound(format!("game {game_id}")))?;
        game.install_path
    };
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&install_path)
            .spawn()
            .map_err(|e| AppError::Io(e))?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("xdg-open")
            .arg(&install_path)
            .spawn()
            .map_err(|e| AppError::Io(e))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn mark_installed(
    state: State<'_, Mutex<AppState>>,
    game_id: String,
    install_path: String,
    size_bytes: u64,
) -> AppResult<()> {
    // Called by the download-completion watcher when a torrent finishes:
    // the game is now in the library. Title and version come from the
    // catalog; the install folder comes from the finished download.
    let games = get_catalog(state.clone()).await?;
    let entry = games.iter().find(|g| g.id == game_id);
    let game = InstalledGame {
        game_id: game_id.clone(),
        title: entry
            .map(|g| g.title.clone())
            .unwrap_or_else(|| game_id.clone()),
        version: entry.map(|g| g.version.clone()).unwrap_or_default(),
        install_path,
        size_bytes,
        playtime_seconds: 0,
        last_played: None,
        installed_at: Utc::now().to_rfc3339(),
    };
    let state = state.lock().unwrap();
    let result = state.library.lock().unwrap().upsert_installed(&game);
    result
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_settings(state: State<'_, Mutex<AppState>>) -> AppResult<AppSettings> {
    let state = state.lock().unwrap();
    let settings = state.settings.lock().unwrap().clone();
    Ok(settings)
}

#[tauri::command]
pub async fn save_settings(state: State<'_, Mutex<AppState>>, settings: AppSettings) -> AppResult<()> {
    let state = state.lock().unwrap();
    let path = state.settings_path.clone();
    settings.save(&path).map_err(AppError::from)?;
    let mut settings_guard = state.settings.lock().unwrap();
    *settings_guard = settings;
    Ok(())
}

/// Open the native folder picker and return the chosen folder, or `None`
/// when the user cancels. The Settings screen saves the choice as the
/// install folder; both download engines install into it.
#[tauri::command]
pub async fn pick_install_folder(app: tauri::AppHandle) -> AppResult<Option<String>> {
    use tauri_plugin_dialog::DialogExt;
    // blocking_pick_folder returns the dialog plugin's FilePath enum, not
    // a PathBuf — take the path out of it (a URL result is not a folder).
    let picked = app.dialog().file().blocking_pick_folder();
    Ok(picked.and_then(|p| p.as_path().map(|path| path.to_string_lossy().into_owned())))
}

pub fn catalog_from_bundled() -> Catalog {
    parse_catalog(BUNDLED_CATALOG).expect("bundled catalog must be valid")
}
