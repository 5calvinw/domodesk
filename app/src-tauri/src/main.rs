#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod client;
mod commands;
mod google;
mod store;
mod updates;
mod windows;

use std::{sync::Mutex, time::Duration};

use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, RunEvent,
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Why the hotkey couldn't be registered, shown in Settings.
pub struct HotkeyError(pub Option<String>);

fn main() {
    tauri::Builder::default()
        // Must be first, so a second launch stops before doing anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            windows::open_main(app)
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        windows::open_capture(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::api,
            commands::capture,
            commands::close_capture,
            commands::get_settings,
            commands::open_link,
            commands::save_settings,
            google::connect_google,
            updates::install_update,
            updates::update_version,
        ])
        .setup(|app| {
            let store = store::Store::load(app.path().app_data_dir()?)?;
            app.manage(Mutex::new(store));
            app.manage(client::Client::new()?);
            app.manage(updates::Ready::default());

            let hotkey = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN);
            let error = app.global_shortcut().register(hotkey).err();
            app.manage(HotkeyError(error.map(|e| e.to_string())));

            build_tray(app.handle())?;
            windows::open_main(app.handle());
            tauri::async_runtime::spawn(retry_unsent(app.handle().clone()));
            tauri::async_runtime::spawn(updates::watch(app.handle().clone()));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to start Domodesk")
        .run(|app, event| match event {
            // Closing a window frees its web engine. Stay in the tray until Quit,
            // which carries a code, as does restarting for an update.
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => windows::open_main(app),
            _ => {
                let _ = app;
            }
        });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", "Open Domodesk", true, None::<&str>)?,
            &MenuItem::with_id(app, "capture", "Quick note", true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Domodesk")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => windows::open_main(app),
            "capture" => windows::open_capture(app),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

async fn retry_unsent(app: AppHandle) {
    loop {
        client::send_unsent(&app).await;
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
