use std::sync::Mutex;

use reqwest::{Method, Url};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    client::{self, Client},
    store::{Config, Store},
    windows, HotkeyError,
};

#[derive(Serialize)]
pub struct Settings {
    server_url: String,
    has_token: bool,
    hotkey_error: Option<String>,
    unsent: usize,
}

#[tauri::command]
pub fn get_settings(store: State<Mutex<Store>>, hotkey: State<HotkeyError>) -> Settings {
    let store = store.lock().unwrap();
    Settings {
        server_url: store.config().server_url.clone(),
        has_token: !store.config().token.is_empty(),
        hotkey_error: hotkey.0.clone(),
        unsent: store.outbox().len(),
    }
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    store: State<Mutex<Store>>,
    server_url: String,
    token: String,
) -> Result<(), String> {
    let server_url = clean_url(&server_url)?;
    {
        let mut store = store.lock().unwrap();
        let token = match token.trim() {
            "" => store.config().token.clone(),
            token => token.to_owned(),
        };
        store
            .set_config(Config { server_url, token })
            .map_err(|e| format!("Can't save the settings: {e}"))?;
    }
    tauri::async_runtime::spawn(async move { client::send_unsent(&app).await });
    Ok(())
}

fn clean_url(input: &str) -> Result<String, String> {
    let url = Url::parse(input.trim()).map_err(|_| "That isn't a valid address")?;
    if url.scheme() != "http" {
        return Err("The address must start with http://".into());
    }
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

/// Calls the server on behalf of the page, adding the token.
#[tauri::command]
pub async fn api(
    store: State<'_, Mutex<Store>>,
    client: State<'_, Client>,
    method: String,
    path: String,
    body: Option<Value>,
) -> Result<Value, String> {
    if !path.starts_with("/v1/") {
        return Err("Unknown request".into());
    }
    let method = Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
    let config = store.lock().unwrap().config().clone();
    if config.server_url.is_empty() {
        return Err("Add your server in Settings first".into());
    }
    client
        .request(&config, method, &path, body.as_ref())
        .await
        .map_err(|e| e.to_string())
}

/// Saves to disk and closes the box straight away; sending happens after.
#[tauri::command]
pub fn capture(app: AppHandle, store: State<Mutex<Store>>, body: String) -> Result<(), String> {
    store
        .lock()
        .unwrap()
        .queue(body)
        .map_err(|e| format!("Can't save the note: {e}"))?;
    close_capture(app.clone());
    tauri::async_runtime::spawn(async move { client::send_unsent(&app).await });
    Ok(())
}

#[tauri::command]
pub fn close_capture(app: AppHandle) {
    if let Some(window) = app.get_webview_window(windows::CAPTURE) {
        let _ = window.destroy();
    }
}

/// Opens a web page in the browser. Only web pages: anything else could start
/// a program or open a file.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    app.opener()
        .open_url(web_url(&url)?, None::<&str>)
        .map_err(|e| format!("Can't open the browser: {e}"))
}

fn web_url(input: &str) -> Result<Url, String> {
    Url::parse(input)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .ok_or_else(|| "That link doesn't work".into())
}

#[cfg(test)]
mod tests {
    use super::{clean_url, web_url};

    #[test]
    fn server_address_is_checked_and_tidied() {
        assert_eq!(
            clean_url(" http://10.0.0.1:8787/ ").unwrap(),
            "http://10.0.0.1:8787"
        );
        assert!(clean_url("10.0.0.1:8787").is_err());
        assert!(clean_url("https://example.com").is_err());
    }

    #[test]
    fn only_web_pages_are_opened() {
        assert!(web_url("https://example.com/a?b=c").is_ok());
        for bad in [
            "file:///etc/passwd",
            "ms-settings:",
            "example.com",
            "C:\\\\x.exe",
        ] {
            assert!(web_url(bad).is_err(), "{bad}");
        }
    }
}
