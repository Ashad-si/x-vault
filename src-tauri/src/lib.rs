//! X Vault — Rust backend entry point.
//!
//! All application logic lives here (and in the modules below); `main.rs`
//! is a thin passthrough. Commands are registered in `generate_handler!`
//! — a command missing from that list silently fails from the frontend.

pub mod catalog;
pub mod commands;
pub mod downloader;
pub mod error;
pub mod launcher;
pub mod library;
pub mod settings;
pub mod torrent;
pub mod tray;

use launcher::Launcher;
use library::LibraryDb;
use settings::AppSettings;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};
use tokio::sync::Mutex as AsyncMutex;

/// Shared application state, available to every command.
pub struct AppState {
    pub library: Mutex<LibraryDb>,
    pub settings: Mutex<AppSettings>,
    pub settings_path: PathBuf,
    pub catalog_cache_path: Option<PathBuf>,
    pub catalog_cache: Mutex<Option<Vec<catalog::GameEntry>>>,
    pub torrent: Arc<dyn torrent::TorrentEngine>,
    /// Direct (HTTP) downloads, alongside the torrent engine.
    pub http: Arc<downloader::HttpDownloader>,
    pub launcher: Arc<AsyncMutex<Launcher>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter("x_vault_lib=info,tauri=warn")
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data = app
                .path()
                .app_data_dir()
                .expect("app data dir must resolve");
            std::fs::create_dir_all(&app_data)?;

            // Settings (typed config file, forgiving load).
            let default_install = app_data.join("games");
            let settings_path = app_data.join("settings.json");
            let settings = AppSettings::load(&settings_path, default_install.to_string_lossy().into_owned());

            // Library database.
            let library = LibraryDb::open(&app_data.join("library.db"))?;

            // Bundled catalog is the starting point; refresh_catalog can
            // replace it from the remote URL on startup.
            let catalog_cache_path = Some(app_data.join("catalog.json"));
            let catalog_cache: Option<Vec<catalog::GameEntry>> =
                match std::fs::read_to_string(app_data.join("catalog.json")) {
                    Ok(text) => catalog::parse_catalog(&text).ok().map(|c| c.games),
                    Err(_) => None,
                };

            // Torrent session (resume state lives in the session dir).
            let session_dir = app_data.join("torrent-session");
            let torrent: Arc<dyn torrent::TorrentEngine> = {
                let engine = tauri::async_runtime::block_on(torrent::LibrqbitEngine::new(session_dir))
                    .map_err(|e| {
                        tracing::error!("torrent engine failed to start: {e}");
                        e
                    })?;
                Arc::new(engine)
            };

            let state = AppState {
                library: Mutex::new(library),
                settings: Mutex::new(settings),
                settings_path,
                catalog_cache_path,
                catalog_cache: Mutex::new(catalog_cache),
                torrent,
                http: Arc::new(downloader::HttpDownloader::new()),
                launcher: Arc::new(AsyncMutex::new(Launcher::new())),
            };
            app.manage(Mutex::new(state));

            // Progress emitter: emit `download-progress` about once per
            // second so the Downloads view and the sidebar badge stay live.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
                loop {
                    interval.tick().await;
                    // Snapshot the progress first, then drop the lock before
                    // doing any library work (the state Mutex is not
                    // re-entrant, so it must never be held across a call
                    // that locks it again).
                    let downloads = {
                        let state = handle.state::<Mutex<AppState>>();
                        let state = state.lock().unwrap();
                        // One queue for the UI: torrent + direct downloads.
                        let mut downloads = state.torrent.list_progress();
                        downloads.extend(state.http.list_progress());
                        downloads
                    };
                    let _ = handle.emit("download-progress", &downloads);
                    // Promote finished downloads into the library.
                    let finished: Vec<(String, String, u64)> = {
                        let state = handle.state::<Mutex<AppState>>();
                        let state = state.lock().unwrap();
                        downloads
                            .iter()
                            .filter(|d| d.status == torrent::DownloadStatus::Complete)
                            .filter(|d| {
                                state
                                    .library
                                    .lock()
                                    .unwrap()
                                    .get(&d.game_id)
                                    .map(|g| g.is_none())
                                    .unwrap_or(false)
                            })
                            .map(|d| (d.game_id.clone(), d.install_path.clone(), d.total_bytes))
                            .collect()
                    };
                    for (game_id, install_path, size_bytes) in finished {
                        let _ = commands::mark_installed(
                            handle.state::<Mutex<AppState>>(),
                            game_id,
                            install_path,
                            size_bytes,
                        )
                        .await;
                    }
                }
            });

            // Playtime watcher: poll running games; when one exits, add its
            // session length to the library's playtime total.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));
                loop {
                    interval.tick().await;
                    let exited = {
                        let state = handle.state::<Mutex<AppState>>();
                        let launcher = state.lock().unwrap().launcher.clone();
                        let exited = launcher.lock().await.poll_exited().await;
                        exited
                    };
                    for (game_id, playtime) in exited {
                        let state = handle.state::<Mutex<AppState>>();
                        let state = state.lock().unwrap();
                        let _ = state
                            .library
                            .lock()
                            .unwrap()
                            .add_playtime(&game_id, playtime.as_secs());
                    }
                }
            });

            #[cfg(desktop)]
            tray::build_tray(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_catalog,
            commands::refresh_catalog,
            commands::search_catalog,
            commands::install_game,
            commands::pause_download,
            commands::resume_download,
            commands::cancel_download,
            commands::get_downloads,
            commands::set_speed_limits,
            commands::verify_files,
            commands::get_library,
            commands::launch_game,
            commands::stop_game,
            commands::get_running_games,
            commands::uninstall_game,
            commands::open_install_folder,
            commands::mark_installed,
            commands::get_settings,
            commands::save_settings,
            commands::pick_install_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running X Vault");
}
