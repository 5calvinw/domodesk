use std::{sync::Mutex, time::Duration};

use reqwest::{redirect, Method, StatusCode};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::{
    store::{Config, Store},
    windows,
};

pub struct Client(reqwest::Client);

pub enum Error {
    /// The server never answered.
    Unreachable(String),
    /// The server answered with an error.
    Refused(StatusCode, String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Unreachable(e) => write!(f, "Can't reach the server. Is Tailscale on? ({e})"),
            Self::Refused(status, message) => write!(f, "{message} ({})", status.as_u16()),
        }
    }
}

impl Client {
    pub fn new() -> reqwest::Result<Self> {
        reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .redirect(redirect::Policy::none())
            .no_proxy()
            .build()
            .map(Self)
    }

    pub async fn request(
        &self,
        config: &Config,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, Error> {
        let mut request = self
            .0
            .request(method, format!("{}{path}", config.server_url))
            .bearer_auth(&config.token);
        if let Some(body) = body {
            request = request.json(body);
        }
        let unreachable = |e: reqwest::Error| Error::Unreachable(e.without_url().to_string());
        let response = request.send().await.map_err(unreachable)?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(unreachable)?;
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if status.is_success() {
            Ok(value)
        } else {
            let message = value["error"].as_str().unwrap_or("The server refused this");
            Err(Error::Refused(status, message.into()))
        }
    }
}

/// Sends queued quick notes. Safe to run twice at once, because each note has a
/// fixed id and the server ignores repeats.
pub async fn send_unsent(app: &AppHandle) {
    let store = app.state::<Mutex<Store>>();
    let (config, notes) = {
        let store = store.lock().unwrap();
        (store.config().clone(), store.outbox().to_vec())
    };
    if config.server_url.is_empty() {
        return;
    }

    let mut sent = false;
    for note in notes {
        let path = format!("/v1/notes/{}", note.id);
        let body = json!({ "body": note.body, "created_at": note.created_at });
        let client = app.state::<Client>();
        match client
            .request(&config, Method::PUT, &path, Some(&body))
            .await
        {
            // Gone: it arrived earlier and has since been deleted.
            Ok(_) | Err(Error::Refused(StatusCode::GONE, _)) => {
                if let Err(e) = store.lock().unwrap().mark_sent(note.id) {
                    eprintln!("cannot update the outbox: {e}");
                }
                sent = true;
            }
            Err(Error::Unreachable(_)) => break,
            Err(e) => eprintln!("a quick note was not accepted, will retry: {e}"),
        }
    }
    if sent {
        let _ = app.emit_to(windows::MAIN, "notes-changed", ());
    }
}
