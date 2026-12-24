//! Finds new releases on GitHub. Nothing is installed until the user asks.

use std::{sync::Mutex, time::Duration};

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::windows;

const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// The newest release, if it's newer than this one.
#[derive(Default)]
pub struct Ready(Mutex<Option<Update>>);

pub async fn watch(app: AppHandle) {
    loop {
        match check(&app).await {
            Ok(Some(update)) => {
                *app.state::<Ready>().0.lock().unwrap() = Some(update);
                let _ = app.emit_to(windows::MAIN, "update-ready", ());
            }
            Ok(None) => {}
            // Usually just offline, so try again next time.
            Err(e) => eprintln!("cannot check for updates: {e}"),
        }
        tokio::time::sleep(CHECK_EVERY).await;
    }
}

async fn check(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    app.updater()?.check().await
}

#[tauri::command]
pub fn update_version(ready: State<Ready>) -> Option<String> {
    ready.0.lock().unwrap().as_ref().map(|u| u.version.clone())
}

/// Only returns if it fails. The download is refused unless it was signed with our key.
#[tauri::command]
pub async fn install_update(app: AppHandle, ready: State<'_, Ready>) -> Result<(), String> {
    let update = ready.0.lock().unwrap().clone();
    let update = update.ok_or("There's no update to install")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("Couldn't update: {e}"))?;
    app.restart()
}
