//! Google Calendar. Signing in happens in a browser next to the app, but the
//! server keeps the result, so connecting once covers every computer.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::{Method, RequestBuilder, Response, StatusCode, Url};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::{sync::Mutex as AsyncMutex, task::JoinSet};
use uuid::Uuid;

const SCOPES: [&str; 2] = [
    "https://www.googleapis.com/auth/calendar.events",
    "https://www.googleapis.com/auth/calendar.calendarlist.readonly",
];

#[derive(Debug)]
pub enum Error {
    NotConfigured,
    NotConnected,
    /// The sign-in can't be used, and has to be started again.
    SignIn(&'static str),
    Unreachable(reqwest::Error),
    Refused(StatusCode, String),
    Storage(io::Error),
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Unreachable(e.without_url())
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Storage(e)
    }
}

pub struct Credentials {
    pub id: String,
    pub secret: String,
}

struct Urls {
    token: Url,
    revoke: Url,
    api: Url,
}

pub struct Google {
    http: reqwest::Client,
    credentials: Option<Credentials>,
    urls: Urls,
    /// Kept out of the database so it doesn't end up in the backups.
    file: PathBuf,
    pending: Mutex<Option<Pending>>,
    session: AsyncMutex<Session>,
}

/// A sign-in that has been started but not finished.
struct Pending {
    state: String,
    verifier: String,
    redirect_uri: String,
}

#[derive(Default)]
struct Session {
    refresh_token: Option<String>,
    access: Option<(String, Instant)>,
}

#[derive(Serialize)]
pub struct Status {
    configured: bool,
    connected: bool,
}

#[derive(Serialize)]
pub struct SignIn {
    url: String,
    state: String,
}

/// `start` and `end` are YYYY-MM-DD for all-day events and RFC 3339 otherwise.
/// As in Google, an all-day event ends on the day after its last one.
#[derive(Debug, Serialize)]
pub struct Event {
    id: String,
    calendar_id: String,
    title: String,
    pub start: String,
    end: String,
    all_day: bool,
    calendar: String,
    color: String,
    link: String,
}

#[derive(Deserialize)]
pub struct EventInput {
    pub title: String,
    pub start: String,
    pub end: String,
    pub all_day: bool,
}

/// Fields that are `None` stay as they are.
pub struct EventChange {
    pub title: Option<String>,
    pub start: Option<String>,
    pub end: Option<String>,
}

impl Google {
    pub fn new(credentials: Option<Credentials>, file: PathBuf) -> Result<Self, Error> {
        let url = |s: &str| Url::parse(s).expect("a valid address");
        let urls = Urls {
            token: url("https://oauth2.googleapis.com/token"),
            revoke: url("https://oauth2.googleapis.com/revoke"),
            api: url("https://www.googleapis.com/calendar/v3"),
        };
        Self::with_urls(credentials, file, urls)
    }

    fn with_urls(
        credentials: Option<Credentials>,
        file: PathBuf,
        urls: Urls,
    ) -> Result<Self, Error> {
        let refresh_token = match fs::read_to_string(&file) {
            Ok(token) => Some(token),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()?,
            credentials,
            urls,
            file,
            pending: Mutex::default(),
            session: AsyncMutex::new(Session {
                refresh_token,
                access: None,
            }),
        })
    }

    fn credentials(&self) -> Result<&Credentials, Error> {
        self.credentials.as_ref().ok_or(Error::NotConfigured)
    }

    pub async fn status(&self) -> Status {
        Status {
            configured: self.credentials.is_some(),
            connected: self.session.lock().await.refresh_token.is_some(),
        }
    }

    /// Google only sends people back to the computer they signed in on, so the
    /// app listens there and passes the answer to `finish_sign_in`.
    pub fn start_sign_in(&self, redirect_uri: String) -> Result<SignIn, Error> {
        let credentials = self.credentials()?;
        if !redirect_uri.starts_with("http://127.0.0.1:") {
            return Err(Error::SignIn("The sign-in must return to the app"));
        }
        let state = Uuid::new_v4().simple().to_string();
        let verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let url = Url::parse_with_params(
            "https://accounts.google.com/o/oauth2/v2/auth",
            [
                ("client_id", credentials.id.as_str()),
                ("redirect_uri", &redirect_uri),
                ("response_type", "code"),
                ("scope", &SCOPES.join(" ")),
                ("state", &state),
                ("code_challenge", &challenge(&verifier)),
                ("code_challenge_method", "S256"),
                // Together these make Google send a refresh token every time.
                ("access_type", "offline"),
                ("prompt", "consent"),
            ],
        )
        .expect("a valid address");
        *self.pending.lock().unwrap() = Some(Pending {
            state: state.clone(),
            verifier,
            redirect_uri,
        });
        Ok(SignIn {
            url: url.into(),
            state,
        })
    }

    pub async fn finish_sign_in(&self, state: &str, code: &str) -> Result<(), Error> {
        #[derive(Deserialize)]
        struct Tokens {
            refresh_token: String,
            #[serde(default)]
            scope: String,
        }

        let credentials = self.credentials()?;
        let pending = self
            .pending
            .lock()
            .unwrap()
            .take_if(|p| p.state == state)
            .ok_or(Error::SignIn("This sign-in is out of date. Try again"))?;
        let request = self.http.post(self.urls.token.clone()).form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", &pending.verifier),
            ("redirect_uri", &pending.redirect_uri),
            ("client_id", &credentials.id),
            ("client_secret", &credentials.secret),
        ]);
        let tokens: Tokens = read(request.send().await?).await?;
        // Google lets people untick each permission.
        let granted: Vec<_> = tokens.scope.split(' ').collect();
        if !SCOPES.iter().all(|s| granted.contains(s)) {
            return Err(Error::SignIn(
                "Domodesk needs both calendar permissions. Try again and tick them all",
            ));
        }

        let mut session = self.session.lock().await;
        write_private(&self.file, &tokens.refresh_token)?;
        *session = Session {
            refresh_token: Some(tokens.refresh_token),
            access: None,
        };
        Ok(())
    }

    pub async fn disconnect(&self) -> Result<(), Error> {
        let mut session = self.session.lock().await;
        let Some(token) = session.refresh_token.clone() else {
            return Ok(());
        };
        self.forget(&mut session)?;
        // Already forgotten here, so it doesn't matter much if Google can't be told.
        let request = self.http.post(self.urls.revoke.clone());
        if let Err(e) = request.form(&[("token", token)]).send().await {
            eprintln!("cannot revoke Google access: {}", e.without_url());
        }
        Ok(())
    }

    fn forget(&self, session: &mut Session) -> io::Result<()> {
        *session = Session::default();
        match fs::remove_file(&self.file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Everything between two RFC 3339 times, from each calendar that is
    /// switched on in Google Calendar.
    pub async fn events(&self, from: &str, to: &str) -> Result<Vec<Event>, Error> {
        let calendars: Vec<GoogleCalendar> = self
            .list(self.api(&["users", "me", "calendarList"]), &[])
            .await?;
        // Fetched side by side, since some people have a dozen calendars.
        let mut requests = JoinSet::new();
        for calendar in calendars.into_iter().filter(|c| c.selected) {
            let url = self.api(&["calendars", &calendar.id, "events"]);
            let query = [("singleEvents", "true"), ("timeMin", from), ("timeMax", to)];
            let pages = self.pages(url, &query).await?;
            requests.spawn(async move { (pages.fetch::<GoogleEvent>().await, calendar) });
        }

        let mut events = Vec::new();
        while let Some(result) = requests.join_next().await {
            let (found, calendar) = result.expect("fetching events panicked");
            match found {
                Ok(found) => events.extend(
                    found
                        .into_iter()
                        .filter(GoogleEvent::is_shown)
                        .map(|e| e.into_event(&calendar)),
                ),
                // A subscription whose calendar is gone shouldn't hide the rest.
                Err(Error::Refused(StatusCode::NOT_FOUND, _)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(events)
    }

    /// Adds to the main calendar. The app picks the id, so a retry can't add it twice.
    pub async fn add_event(&self, id: Uuid, input: &EventInput) -> Result<(), Error> {
        let id = id.simple().to_string();
        let kind = if input.all_day { "date" } else { "dateTime" };
        let mut body = json!({
            "id": id,
            "summary": input.title,
            "start": { kind: input.start },
            "end": { kind: input.end },
        });
        if input.all_day {
            // Like Google's own all-day events: don't show the day as busy.
            body["transparency"] = "transparent".into();
        }

        let url = self.api(&["calendars", "primary", "events"]);
        match self.send(Method::POST, url, Some(&body)).await {
            // An earlier try did arrive. Replace it, in case it was changed since.
            Err(Error::Refused(StatusCode::CONFLICT, _)) => {
                let url = self.api(&["calendars", "primary", "events", &id]);
                self.send(Method::PUT, url, Some(&body)).await
            }
            result => result,
        }
    }

    /// For a repeating event, this changes only the one with this id.
    pub async fn update_event(
        &self,
        calendar: &str,
        id: &str,
        change: &EventChange,
    ) -> Result<(), Error> {
        // Null clears the other kind, for switching to or from all day.
        let time = |t: &String| match is_day(t) {
            true => json!({ "date": t, "dateTime": null }),
            false => json!({ "date": null, "dateTime": t }),
        };
        let mut body = json!({});
        if let Some(title) = &change.title {
            body["summary"] = json!(title);
        }
        if let Some(start) = &change.start {
            body["start"] = time(start);
        }
        if let Some(end) = &change.end {
            body["end"] = time(end);
        }
        let url = self.api(&["calendars", calendar, "events", id]);
        self.send(Method::PATCH, url, Some(&body)).await
    }

    pub async fn delete_event(&self, calendar: &str, id: &str) -> Result<(), Error> {
        let url = self.api(&["calendars", calendar, "events", id]);
        self.send(Method::DELETE, url, None).await
    }

    fn api(&self, path: &[&str]) -> Url {
        let mut url = self.urls.api.clone();
        // Escapes each part: calendar ids contain # and @.
        url.path_segments_mut().expect("a web address").extend(path);
        url
    }

    async fn send(&self, method: Method, url: Url, body: Option<&Value>) -> Result<(), Error> {
        let token = self.access_token().await?;
        let mut request = self.http.request(method, url).bearer_auth(token);
        if let Some(body) = body {
            request = request.json(body);
        }
        check(request.send().await?).await?;
        Ok(())
    }

    async fn list<T: DeserializeOwned>(
        &self,
        url: Url,
        query: &[(&str, &str)],
    ) -> Result<Vec<T>, Error> {
        match self.pages(url.clone(), query).await?.fetch().await {
            // Access was withdrawn or replaced early. Asking again settles which.
            Err(Error::Refused(StatusCode::UNAUTHORIZED, _)) => {
                self.session.lock().await.access = None;
                self.pages(url, query).await?.fetch().await
            }
            result => result,
        }
    }

    async fn pages(&self, url: Url, query: &[(&str, &str)]) -> Result<Pages, Error> {
        let token = self.access_token().await?;
        Ok(Pages(self.http.get(url).query(query).bearer_auth(token)))
    }

    async fn access_token(&self) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct Access {
            access_token: String,
            expires_in: u64,
        }

        let credentials = self.credentials()?;
        // Held while refreshing, so requests arriving together share one refresh.
        let mut session = self.session.lock().await;
        if let Some((token, expires)) = &session.access {
            if *expires > Instant::now() {
                return Ok(token.clone());
            }
        }
        let refresh_token = session.refresh_token.as_ref().ok_or(Error::NotConnected)?;
        let request = self.http.post(self.urls.token.clone()).form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", &credentials.id),
            ("client_secret", &credentials.secret),
        ]);
        let access: Access = match read(request.send().await?).await {
            // Expired or withdrawn. It will never work again.
            Err(Error::Refused(_, message)) if message == "invalid_grant" => {
                self.forget(&mut session)?;
                return Err(Error::NotConnected);
            }
            result => result?,
        };
        let lifetime = Duration::from_secs(access.expires_in.saturating_sub(60));
        session.access = Some((access.access_token.clone(), Instant::now() + lifetime));
        Ok(access.access_token)
    }
}

/// A list request, which Google may answer in several parts.
struct Pages(RequestBuilder);

impl Pages {
    async fn fetch<T: DeserializeOwned>(self) -> Result<Vec<T>, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Page<T> {
            #[serde(default = "Vec::new")]
            items: Vec<T>,
            next_page_token: Option<String>,
        }

        let mut items = Vec::new();
        let mut next: Option<String> = None;
        loop {
            let mut request = self.0.try_clone().expect("a request without a body");
            if let Some(token) = &next {
                request = request.query(&[("pageToken", token)]);
            }
            let page: Page<T> = read(request.send().await?).await?;
            items.extend(page.items);
            next = page.next_page_token;
            if next.is_none() {
                return Ok(items);
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleCalendar {
    id: String,
    summary: String,
    summary_override: Option<String>,
    #[serde(default)]
    background_color: String,
    #[serde(default)]
    selected: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleEvent {
    id: String,
    summary: Option<String>,
    start: GoogleTime,
    end: GoogleTime,
    #[serde(default)]
    html_link: String,
    #[serde(default)]
    event_type: String,
    #[serde(default)]
    attendees: Vec<Attendee>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GoogleTime {
    date: Option<String>,
    date_time: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attendee {
    #[serde(default, rename = "self")]
    is_me: bool,
    #[serde(default)]
    response_status: String,
}

impl GoogleEvent {
    fn is_shown(&self) -> bool {
        let declined = |a: &Attendee| a.is_me && a.response_status == "declined";
        // Working locations are whole-day "Home" or "Office" labels, not events.
        self.event_type != "workingLocation" && !self.attendees.iter().any(declined)
    }

    fn into_event(self, calendar: &GoogleCalendar) -> Event {
        let time = |t: GoogleTime| t.date.or(t.date_time).unwrap_or_default();
        Event {
            id: self.id,
            calendar_id: calendar.id.clone(),
            title: self.summary.unwrap_or_else(|| "(No title)".into()),
            all_day: self.start.date.is_some(),
            start: time(self.start),
            end: time(self.end),
            calendar: calendar
                .summary_override
                .as_ref()
                .unwrap_or(&calendar.summary)
                .clone(),
            color: calendar.background_color.clone(),
            link: self.html_link,
        }
    }
}

/// Whether a time is a whole day, as YYYY-MM-DD.
pub fn is_day(time: &str) -> bool {
    !time.contains('T')
}

async fn read<T: DeserializeOwned>(response: Response) -> Result<T, Error> {
    Ok(check(response).await?.json().await?)
}

async fn check(response: Response) -> Result<Response, Error> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let body: Value = response.json().await.unwrap_or_default();
    // The sign-in address answers with a code, the calendar with an object.
    let message = body["error"]
        .as_str()
        .or(body["error"]["message"].as_str())
        .unwrap_or("no reason given");
    Err(Error::Refused(status, message.into()))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

fn write_private(path: &Path, text: &str) -> io::Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};

    let partial = path.with_extension("tmp");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&partial)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        extract::{Form, Path, Query, State},
        http::{HeaderMap, StatusCode},
        routing::{get, post, put},
        Json, Router,
    };
    use std::{collections::HashMap, sync::Arc};

    type Fields = HashMap<String, String>;

    /// What the pretend Google was asked to do.
    #[derive(Default)]
    struct Seen {
        challenge: String,
        refreshes: usize,
        saved: Vec<(&'static str, Value)>,
        withdrawn: bool,
    }
    type Shared = Arc<Mutex<Seen>>;

    async fn token(
        State(seen): State<Shared>,
        Form(form): Form<Fields>,
    ) -> (StatusCode, Json<Value>) {
        let mut seen = seen.lock().unwrap();
        assert_eq!(form["client_secret"], "client-secret");
        if form["grant_type"] == "authorization_code" {
            assert_eq!(challenge(&form["code_verifier"]), seen.challenge);
            let scope = match form["code"].as_str() {
                "partial" => SCOPES[0].to_owned(),
                _ => SCOPES.join(" "),
            };
            return (
                StatusCode::OK,
                Json(json!({ "refresh_token": "refresh", "scope": scope })),
            );
        }
        assert_eq!(form["refresh_token"], "refresh");
        if seen.withdrawn {
            let error = json!({ "error": "invalid_grant" });
            return (StatusCode::BAD_REQUEST, Json(error));
        }
        seen.refreshes += 1;
        let access =
            json!({ "access_token": format!("access{}", seen.refreshes), "expires_in": 3600 });
        (StatusCode::OK, Json(access))
    }

    async fn calendars(
        State(seen): State<Shared>,
        headers: HeaderMap,
    ) -> Result<Json<Value>, StatusCode> {
        let seen = seen.lock().unwrap();
        let expected = format!("Bearer access{}", seen.refreshes);
        if seen.withdrawn || headers["authorization"] != expected {
            return Err(StatusCode::UNAUTHORIZED);
        }
        Ok(Json(json!({ "items": [
            { "id": "me@x.com", "summary": "Me", "backgroundColor": "#123456", "selected": true },
            { "id": "en#holiday@x", "summary": "Long name", "summaryOverride": "Holidays", "selected": true },
            { "id": "gone", "summary": "Gone", "selected": true },
            { "id": "hidden", "summary": "Hidden" },
        ] })))
    }

    async fn events(
        Path(id): Path<String>,
        Query(query): Query<Fields>,
    ) -> Result<Json<Value>, StatusCode> {
        assert_eq!(query["timeMin"], "2026-12-01T00:00:00Z");
        let day = |d: &str| json!({ "date": d });
        let time = |t: &str| json!({ "dateTime": t });
        Ok(Json(match (id.as_str(), query.get("pageToken")) {
            ("me@x.com", None) => json!({ "nextPageToken": "2", "items": [
                { "id": "call", "summary": "Call", "start": time("2026-12-24T10:00:00+08:00"),
                  "end": time("2026-12-24T11:00:00+08:00"), "htmlLink": "https://link" },
                { "id": "no", "summary": "No thanks", "start": day("2026-12-24"), "end": day("2026-12-25"),
                  "attendees": [{ "self": true, "responseStatus": "declined" }] },
            ] }),
            ("me@x.com", Some(_)) => json!({ "items": [
                { "id": "untitled", "start": day("2026-12-26"), "end": day("2026-12-27") },
                { "id": "home", "summary": "Home", "eventType": "workingLocation",
                  "start": day("2026-12-26"), "end": day("2026-12-27") },
            ] }),
            ("en#holiday@x", _) => json!({ "items": [
                { "id": "xmas", "summary": "Christmas", "start": day("2026-12-25"), "end": day("2026-12-26") },
            ] }),
            ("gone", _) => return Err(StatusCode::NOT_FOUND),
            (other, _) => panic!("asked for {other}"),
        }))
    }

    async fn insert(
        State(seen): State<Shared>,
        Json(body): Json<Value>,
    ) -> (StatusCode, Json<Value>) {
        let mut seen = seen.lock().unwrap();
        let repeated = seen.saved.iter().any(|(_, e)| e["id"] == body["id"]);
        seen.saved.push(("added", body));
        match repeated {
            true => (StatusCode::CONFLICT, Json(json!({}))),
            false => (StatusCode::OK, Json(json!({}))),
        }
    }

    async fn replace(State(seen): State<Shared>, Json(body): Json<Value>) -> Json<Value> {
        seen.lock().unwrap().saved.push(("replaced", body));
        Json(json!({}))
    }

    async fn change(
        State(seen): State<Shared>,
        Path((calendar, _)): Path<(String, String)>,
        Json(body): Json<Value>,
    ) -> Json<Value> {
        assert_eq!(calendar, "en#holiday@x");
        seen.lock().unwrap().saved.push(("changed", body));
        Json(json!({}))
    }

    async fn remove(
        State(seen): State<Shared>,
        Path((_, event)): Path<(String, String)>,
    ) -> StatusCode {
        seen.lock().unwrap().saved.push(("removed", json!(event)));
        StatusCode::NO_CONTENT
    }

    async fn start() -> (Google, Shared, PathBuf) {
        let seen = Shared::default();
        let app = Router::new()
            .route("/token", post(token))
            .route("/revoke", post(|| async {}))
            .route("/api/users/me/calendarList", get(calendars))
            .route("/api/calendars/{id}/events", get(events).post(insert))
            .route(
                "/api/calendars/{id}/events/{event}",
                put(replace).patch(change).delete(remove),
            )
            .with_state(seen.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let file = std::env::temp_dir().join(format!("domodesk-{}", Uuid::new_v4()));
        (open(&base, &file), seen, file)
    }

    fn open(base: &str, file: &std::path::Path) -> Google {
        let url = |path: &str| Url::parse(&format!("{base}/{path}")).unwrap();
        let urls = Urls {
            token: url("token"),
            revoke: url("revoke"),
            api: url("api"),
        };
        let credentials = Credentials {
            id: "client".into(),
            secret: "client-secret".into(),
        };
        Google::with_urls(Some(credentials), file.into(), urls).unwrap()
    }

    async fn sign_in(google: &Google, seen: &Shared, code: &str) -> Result<(), Error> {
        let started = google.start_sign_in("http://127.0.0.1:5000".into())?;
        let url = Url::parse(&started.url).unwrap();
        let query: Fields = url.query_pairs().into_owned().collect();
        seen.lock().unwrap().challenge = query["code_challenge"].clone();
        google.finish_sign_in(&started.state, code).await
    }

    const FROM: &str = "2026-12-01T00:00:00Z";
    const TO: &str = "2027-01-01T00:00:00Z";

    #[tokio::test]
    async fn connecting_lists_events_from_every_calendar_in_use() {
        let (google, seen, file) = start().await;
        assert!(matches!(
            google.events(FROM, TO).await,
            Err(Error::NotConnected)
        ));
        sign_in(&google, &seen, "code").await.unwrap();

        let mut events = google.events(FROM, TO).await.unwrap();
        events.sort_by(|a, b| a.start.cmp(&b.start));
        let summary: Vec<_> = events
            .iter()
            .map(|e| (e.title.as_str(), e.calendar.as_str(), e.all_day))
            .collect();
        assert_eq!(
            summary,
            [
                ("Call", "Me", false),
                ("Christmas", "Holidays", true),
                ("(No title)", "Me", true),
            ]
        );
        assert_eq!(events[0].color, "#123456");
        assert_eq!(seen.lock().unwrap().refreshes, 1);

        // The sign-in is still there after a restart.
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(open("http://127.0.0.1:1", &file).status().await.connected);
        google.disconnect().await.unwrap();
        assert!(!file.exists());
    }

    #[tokio::test]
    async fn sign_ins_are_checked() {
        let (google, seen, file) = start().await;
        assert!(google.start_sign_in("https://evil.example".into()).is_err());
        google
            .start_sign_in("http://127.0.0.1:5000".into())
            .unwrap();
        assert!(google.finish_sign_in("wrong", "code").await.is_err());
        assert!(sign_in(&google, &seen, "partial").await.is_err());
        assert!(!google.status().await.connected);
        assert!(!file.exists());
    }

    #[tokio::test]
    async fn an_early_expiry_is_retried_and_a_withdrawal_disconnects() {
        let (google, seen, file) = start().await;
        sign_in(&google, &seen, "code").await.unwrap();
        google.events(FROM, TO).await.unwrap();
        seen.lock().unwrap().refreshes = 7;
        google.events(FROM, TO).await.unwrap();

        seen.lock().unwrap().withdrawn = true;
        assert!(matches!(
            google.events(FROM, TO).await,
            Err(Error::NotConnected)
        ));
        assert!(!google.status().await.connected);
        assert!(!file.exists());
    }

    #[tokio::test]
    async fn events_can_be_changed_and_deleted() {
        let (google, seen, _) = start().await;
        sign_in(&google, &seen, "code").await.unwrap();
        let change = EventChange {
            title: None,
            start: Some("2026-12-25".into()),
            end: Some("2026-12-25T10:00:00+07:00".into()),
        };
        google
            .update_event("en#holiday@x", "xmas", &change)
            .await
            .unwrap();
        google.delete_event("en#holiday@x", "xmas").await.unwrap();
        google.disconnect().await.unwrap();

        let time = "2026-12-25T10:00:00+07:00";
        let changed = json!({
            "start": { "date": "2026-12-25", "dateTime": null },
            "end": { "date": null, "dateTime": time },
        });
        let saved = &seen.lock().unwrap().saved;
        assert_eq!(
            saved[..],
            [("changed", changed), ("removed", json!("xmas"))]
        );
    }

    #[tokio::test]
    async fn retrying_an_event_replaces_it() {
        let (google, seen, _) = start().await;
        sign_in(&google, &seen, "code").await.unwrap();
        let id = Uuid::new_v4();
        let mut input = EventInput {
            title: "Lunch".into(),
            start: "2026-12-24T04:00:00.000Z".into(),
            end: "2026-12-24T05:00:00.000Z".into(),
            all_day: false,
        };
        google.add_event(id, &input).await.unwrap();
        input.title = "Late lunch".into();
        google.add_event(id, &input).await.unwrap();

        google.disconnect().await.unwrap();
        let seen = seen.lock().unwrap();
        let steps: Vec<_> = seen.saved.iter().map(|(step, _)| *step).collect();
        assert_eq!(steps, ["added", "added", "replaced"]);
        assert_eq!(seen.saved[2].1["summary"], "Late lunch");
        assert_eq!(seen.saved[0].1["start"]["dateTime"], input.start);
    }
}
