use std::sync::Arc;

use axum::{
    extract::{Path, Query, Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{
    db::{Db, Note, NoteInput, Table, Task, TaskInput},
    google::{self, Google},
    mcp,
};

pub fn router(db: Db, google: Google, token: String) -> Router {
    let expected: Arc<str> = format!("Bearer {token}").into();
    let google = Arc::new(google);
    // Agents get 405 for anything but POST, which tells them not to stream.
    let agents = Router::new()
        .route("/mcp", post(mcp::handle))
        .with_state((db.clone(), google.clone()));
    let calendar = Router::new()
        .route("/v1/calendar", get(calendar_status).delete(disconnect))
        .route(
            "/v1/calendar/sign-in",
            post(start_sign_in).put(finish_sign_in),
        )
        .route("/v1/calendar/events", get(list_events))
        .route("/v1/calendar/events/{id}", put(put_event))
        .with_state(google);
    Router::new()
        .route("/v1/notes", get(list_notes))
        .route("/v1/notes/{id}", put(put_note).delete(delete_note))
        .route("/v1/tasks", get(list_tasks))
        .route("/v1/tasks/{id}", put(put_task).delete(delete_task))
        .with_state(db)
        .merge(calendar)
        .merge(agents)
        .route_layer(middleware::from_fn_with_state(expected, require_token))
        .route("/health", get(|| async { "ok" }))
}

async fn require_token(State(expected): State<Arc<str>>, req: Request, next: Next) -> Response {
    let given = req
        .headers()
        .get(header::AUTHORIZATION)
        .map_or(&b""[..], |v| v.as_bytes());
    if bool::from(given.ct_eq(expected.as_bytes())) {
        next.run(req).await
    } else {
        Error::Unauthorized.into_response()
    }
}

async fn list_notes(State(db): State<Db>) -> Result<Json<Vec<Note>>, Error> {
    Ok(Json(db.notes()?))
}

async fn put_note(
    State(db): State<Db>,
    Path(id): Path<Uuid>,
    Json(input): Json<NoteInput>,
) -> Result<Json<Note>, Error> {
    Ok(Json(save_note(&db, id, &input)?))
}

pub fn save_note(db: &Db, id: Uuid, input: &NoteInput) -> Result<Note, Error> {
    if input.body.trim().is_empty() {
        return Err(Error::Invalid("A note can't be empty"));
    }
    Ok(db.put_note(id, input)?)
}

async fn delete_note(State(db): State<Db>, Path(id): Path<Uuid>) -> Result<StatusCode, Error> {
    db.delete(Table::Notes, id)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn list_tasks(State(db): State<Db>) -> Result<Json<Vec<Task>>, Error> {
    Ok(Json(db.tasks()?))
}

async fn put_task(
    State(db): State<Db>,
    Path(id): Path<Uuid>,
    Json(input): Json<TaskInput>,
) -> Result<Json<Task>, Error> {
    Ok(Json(save_task(&db, id, &input)?))
}

pub fn save_task(db: &Db, id: Uuid, input: &TaskInput) -> Result<Task, Error> {
    if input.title.trim().is_empty() {
        return Err(Error::Invalid("A task needs a title"));
    }
    if let Some(date) = &input.due_date {
        if !db.is_real_date(date)? {
            return Err(Error::Invalid(
                "The due date must be a real YYYY-MM-DD date",
            ));
        }
    }
    let is_web = |url: &str| url.starts_with("https://") || url.starts_with("http://");
    if !input.links.iter().flatten().all(|l| is_web(&l.url)) {
        return Err(Error::Invalid("Links must start with http:// or https://"));
    }
    Ok(db.put_task(id, input)?)
}

async fn delete_task(State(db): State<Db>, Path(id): Path<Uuid>) -> Result<StatusCode, Error> {
    db.delete(Table::Tasks, id)?;
    Ok(StatusCode::NO_CONTENT)
}

type Calendar = State<Arc<Google>>;

async fn calendar_status(State(google): Calendar) -> Json<google::Status> {
    Json(google.status().await)
}

async fn disconnect(State(google): Calendar) -> Result<StatusCode, Error> {
    google.disconnect().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct StartSignIn {
    redirect_uri: String,
}

async fn start_sign_in(
    State(google): Calendar,
    Json(input): Json<StartSignIn>,
) -> Result<Json<google::SignIn>, Error> {
    Ok(Json(google.start_sign_in(input.redirect_uri)?))
}

#[derive(Deserialize)]
struct FinishSignIn {
    state: String,
    code: String,
}

async fn finish_sign_in(
    State(google): Calendar,
    Json(input): Json<FinishSignIn>,
) -> Result<StatusCode, Error> {
    google.finish_sign_in(&input.state, &input.code).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Range {
    from: String,
    to: String,
}

async fn list_events(
    State(google): Calendar,
    Query(range): Query<Range>,
) -> Result<Json<Vec<google::Event>>, Error> {
    Ok(Json(google.events(&range.from, &range.to).await?))
}

async fn put_event(
    State(google): Calendar,
    Path(id): Path<Uuid>,
    Json(input): Json<google::EventInput>,
) -> Result<StatusCode, Error> {
    if input.title.trim().is_empty() {
        return Err(Error::Invalid("An event needs a title"));
    }
    google.add_event(id, &input).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub enum Error {
    Unauthorized,
    Invalid(&'static str),
    Deleted,
    Database(rusqlite::Error),
    Google(google::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Self::Deleted,
            e => Self::Database(e),
        }
    }
}

impl From<google::Error> for Error {
    fn from(e: google::Error) -> Self {
        Self::Google(e)
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, message) = self.describe();
        (status, Json(json!({ "error": message }))).into_response()
    }
}

impl Error {
    pub fn message(self) -> String {
        self.describe().1
    }

    fn describe(self) -> (StatusCode, String) {
        match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "Wrong or missing token".into()),
            Self::Invalid(message) => (StatusCode::UNPROCESSABLE_ENTITY, message.into()),
            Self::Deleted => (StatusCode::GONE, "This was deleted".into()),
            Self::Database(e) => {
                eprintln!("database error: {e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Database error".into())
            }
            Self::Google(e) => google_error(e),
        }
    }
}

fn google_error(e: google::Error) -> (StatusCode, String) {
    use google::Error::*;
    match e {
        NotConfigured => (
            StatusCode::CONFLICT,
            "Google Calendar isn't set up on the server".into(),
        ),
        NotConnected => (
            StatusCode::CONFLICT,
            "Google Calendar isn't connected".into(),
        ),
        SignIn(message) => (StatusCode::UNPROCESSABLE_ENTITY, message.into()),
        Unreachable(e) => {
            eprintln!("cannot reach Google: {e:?}");
            (
                StatusCode::BAD_GATEWAY,
                "The server can't reach Google".into(),
            )
        }
        Refused(status, message) => {
            eprintln!("Google refused with {status}: {message}");
            (
                StatusCode::BAD_GATEWAY,
                format!("Google refused this: {message}"),
            )
        }
        Storage(e) => {
            eprintln!("cannot store the Google sign-in: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "The server can't save the Google sign-in".into(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;

    const ID: &str = "8c5b3f0e-6f0e-4b38-9d0e-2f6f3c1f7a11";

    fn app() -> Router {
        let google = Google::new(None, "/nonexistent/google-token".into()).unwrap();
        router(Db::in_memory(), google, "secret".into())
    }

    async fn call(app: &Router, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", "Bearer secret")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    #[tokio::test]
    async fn rejects_missing_and_wrong_tokens() {
        for path in ["/v1/notes", "/v1/calendar", "/mcp"] {
            for token in [None, Some("Bearer nope"), Some("secret")] {
                let mut req = Request::builder().uri(path);
                if let Some(t) = token {
                    req = req.header("authorization", t);
                }
                let res = app()
                    .oneshot(req.body(Body::empty()).unwrap())
                    .await
                    .unwrap();
                assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
            }
        }
    }

    #[tokio::test]
    async fn the_calendar_is_optional() {
        let app = app();
        let (status, body) = call(&app, "GET", "/v1/calendar", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "configured": false, "connected": false }));
        let path = "/v1/calendar/events?from=a&to=b";
        let (status, _) = call(&app, "GET", path, Value::Null).await;
        assert_eq!(status, StatusCode::CONFLICT);
    }

    #[tokio::test]
    async fn retrying_a_note_does_not_duplicate_or_restore_it() {
        let app = app();
        let path = format!("/v1/notes/{ID}");
        let note = json!({ "body": "milk", "created_at": 5 });

        call(&app, "PUT", &path, note.clone()).await;
        let (status, saved) = call(&app, "PUT", &path, note.clone()).await;
        assert_eq!((status, &saved["created_at"]), (StatusCode::OK, &json!(5)));
        let (_, list) = call(&app, "GET", "/v1/notes", Value::Null).await;
        assert_eq!(list.as_array().unwrap().len(), 1);

        let (status, _) = call(&app, "DELETE", &path, Value::Null).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = call(&app, "PUT", &path, note).await;
        assert_eq!(status, StatusCode::GONE);
        let (_, list) = call(&app, "GET", "/v1/notes", Value::Null).await;
        assert_eq!(list, json!([]));
    }

    #[tokio::test]
    async fn tasks_are_checked() {
        let app = app();
        let path = format!("/v1/tasks/{ID}");
        let good =
            json!({ "title": "x", "due_date": "2028-02-29", "status": "todo", "position": 1 });
        for (field, value) in [
            ("due_date", json!("2026-02-30")),
            ("due_date", json!("now")),
            ("due_date", json!("")),
            ("title", json!(" ")),
            ("status", json!("later")),
            ("links", json!([{ "name": "", "url": "file:///etc" }])),
            ("checklist", json!([{ "text": "no done" }])),
        ] {
            let mut body = good.clone();
            body[field] = value;
            let (status, _) = call(&app, "PUT", &path, body).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{field}");
        }
        let (status, _) = call(&app, "PUT", &path, good).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn tasks_move_between_columns_and_keep_their_order() {
        let app = app();
        let put = |n: u32, status: &str, position: f64| {
            let path = format!("/v1/tasks/8c5b3f0e-6f0e-4b38-9d0e-2f6f3c1f7a1{n}");
            let body = json!({ "title": n.to_string(), "status": status, "position": position });
            let app = &app;
            async move { call(app, "PUT", &path, body).await }
        };
        put(1, "todo", 1.0).await;
        put(2, "todo", 2.0).await;
        put(3, "todo", 3.0).await;
        put(3, "doing", 1.5).await;

        let (_, list) = call(&app, "GET", "/v1/tasks", Value::Null).await;
        let order: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|t| &t["title"])
            .collect();
        assert_eq!(order, ["1", "3", "2"]);
        assert_eq!(list[1]["status"], "doing");
    }

    #[tokio::test]
    async fn task_details_survive_changes_that_leave_them_out() {
        let app = app();
        let path = format!("/v1/tasks/{ID}");
        let basic = json!({ "title": "x", "status": "todo", "position": 1.0 });
        let (_, new) = call(&app, "PUT", &path, basic.clone()).await;
        assert_eq!(new["description"], "");
        assert_eq!(new["links"], json!([]));

        let mut full = basic.clone();
        full["description"] = json!("why");
        full["checklist"] = json!([{ "text": "a", "done": true }]);
        full["links"] = json!([{ "name": "Docs", "url": "https://x.com" }]);
        call(&app, "PUT", &path, full.clone()).await;
        call(&app, "PUT", &path, basic).await;
        let (_, list) = call(&app, "GET", "/v1/tasks", Value::Null).await;
        for field in ["description", "checklist", "links"] {
            assert_eq!(list[0][field], full[field]);
        }

        full["checklist"] = json!([]);
        let (_, cleared) = call(&app, "PUT", &path, full).await;
        assert_eq!(cleared["checklist"], json!([]));
    }

    #[test]
    fn backup_is_a_readable_copy() {
        let dir = std::env::temp_dir().join(format!("domodesk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::in_memory();
        let input = NoteInput {
            body: "keep me".into(),
            created_at: None,
        };
        db.put_note(ID.parse().unwrap(), &input).unwrap();
        db.backup_daily(&dir).unwrap();
        db.backup_daily(&dir).unwrap();

        let files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        let copy = Db::open(&files[0]).unwrap();
        assert_eq!(copy.notes().unwrap().len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
