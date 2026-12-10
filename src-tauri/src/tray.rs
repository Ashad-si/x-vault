//! System tray: downloads keep running in the background when the window
//! is hidden. The tray menu offers pause all, resume all, and quit.
//! Desktop only — mobile builds skip this module.

#[cfg(desktop)]
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder},
    tray::TrayIconBuilder,
    App, Manager,
};

#[cfg(desktop)]
pub fn build_tray(app: &mut App) -> tauri::Result<()> {
    let pause_all = MenuItemBuilder::with_id("pause_all", "Pause all downloads").build(app)?;
    let resume_all = MenuItemBuilder::with_id("resume_all", "Resume all downloads").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit X Vault").build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&pause_all)
        .item(&resume_all)
        .separator()
        .item(&quit)
        .build()?;

    let _tray = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("X Vault")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "pause_all" => {
                let state = app.state::<std::sync::Mutex<crate::AppState>>();
                let state = state.lock().unwrap();
                state.torrent.pause_all();
                state.http.pause_all();
            }
            "resume_all" => {
                let state = app.state::<std::sync::Mutex<crate::AppState>>();
                let state = state.lock().unwrap();
                state.torrent.resume_all();
                state.http.resume_all();
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Clicking the tray icon brings the window back.
            if let tauri::tray::TrayIconEvent::Click { .. } = event {
                if let Some(window) = tray.app_handle().get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}
