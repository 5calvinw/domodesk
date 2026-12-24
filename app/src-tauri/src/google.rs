//! Signing in to Google. That needs a browser on this computer; the server does
//! the rest and keeps the result.

use std::{sync::Mutex, time::Duration};

use reqwest::{Method, Url};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

use crate::{client::Client, store::Store, windows};

const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// Opens the browser, and comes back once the calendar is connected.
#[tauri::command]
pub async fn connect_google(app: AppHandle) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Can't listen for the sign-in: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let body = json!({ "redirect_uri": format!("http://127.0.0.1:{port}") });
    let started = send(&app, Method::POST, body).await?;
    let (Some(url), Some(state)) = (started["url"].as_str(), started["state"].as_str()) else {
        return Err("The server sent an unexpected answer".into());
    };
    open(&app, url, &["accounts.google.com"])?;

    let (mut browser, code) = timeout(PATIENCE, wait_for_code(&listener, state))
        .await
        .map_err(|_| "The Google sign-in took too long. Try again")?;
    let result = match code {
        Some(code) => send(&app, Method::PUT, json!({ "state": state, "code": code })).await,
        None => Err("The Google sign-in was cancelled".into()),
    };
    let message = match &result {
        Ok(_) => "Google Calendar is connected. You can close this tab.",
        Err(e) => e,
    };
    let _ = browser.write_all(page(message).as_bytes()).await;
    let _ = browser.shutdown().await;
    windows::open_main(&app);
    result.map(|_| ())
}

/// Opens an event in the browser, to edit or delete it there.
#[tauri::command]
pub fn open_event(app: AppHandle, url: String) -> Result<(), String> {
    open(&app, &url, &["www.google.com", "calendar.google.com"])
}

fn open(app: &AppHandle, url: &str, hosts: &[&str]) -> Result<(), String> {
    let url = Url::parse(url).map_err(|_| "That link doesn't work")?;
    if url.scheme() != "https" || !url.host_str().is_some_and(|h| hosts.contains(&h)) {
        return Err("That isn't a Google link".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Can't open the browser: {e}"))
}

async fn send(app: &AppHandle, method: Method, body: Value) -> Result<Value, String> {
    let config = app.state::<Mutex<Store>>().lock().unwrap().config().clone();
    app.state::<Client>()
        .request(&config, method, "/v1/calendar/sign-in", Some(&body))
        .await
        .map_err(|e| e.to_string())
}

/// Browsers also open spare connections and ask for an icon, so this skips
/// everything except the answer to this sign-in. No code means it was refused.
async fn wait_for_code(listener: &TcpListener, state: &str) -> (TcpStream, Option<String>) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let request = timeout(Duration::from_secs(2), read_request(&mut stream)).await;
        if let Ok(Some(code)) = request.map(|r| parse(&r, state)) {
            return (stream, code);
        }
    }
}

async fn read_request(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut chunk = [0; 2048];
    while request.len() < 32 * 1024 && !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut chunk).await {
            Ok(n) if n > 0 => request.extend_from_slice(&chunk[..n]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&request).into_owned()
}

/// `None` if this isn't the answer, `Some(None)` if it says no.
fn parse(request: &str, state: &str) -> Option<Option<String>> {
    let path = request.strip_prefix("GET ")?.split(' ').next()?;
    let url = Url::parse("http://127.0.0.1").ok()?.join(path).ok()?;
    let field = |name| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    (field("state")? == state).then(|| field("code"))
}

fn page(message: &str) -> String {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{message}",
        message.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_matching_answer_counts() {
        let get = |path: &str| parse(&format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n"), "abc");
        assert_eq!(get("/?state=abc&code=4%2F0x"), Some(Some("4/0x".into())));
        assert_eq!(get("/?error=access_denied&state=abc"), Some(None));
        assert_eq!(get("/?state=other&code=1"), None);
        assert_eq!(get("/favicon.ico"), None);
        assert_eq!(parse("", "abc"), None);
    }

    #[tokio::test]
    async fn spare_connections_are_skipped() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let _spare = TcpStream::connect(address).await.unwrap();
        let mut browser = TcpStream::connect(address).await.unwrap();
        browser
            .write_all(b"GET /?state=abc&code=1 HTTP/1.1\r\n\r\n")
            .await
            .unwrap();
        let (_, code) = wait_for_code(&listener, "abc").await;
        assert_eq!(code.as_deref(), Some("1"));
    }
}
