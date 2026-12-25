//! Lets AI agents use the tasks, notes and calendar, over the Model Context
//! Protocol. Each request stands alone, so there are no sessions to keep and
//! nothing to stream.

use std::sync::Arc;

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    api::{save_note, save_task, Error},
    db::{Db, Table, Task},
    google::{is_day, EventChange, EventInput, Google},
};

/// Newest first.
const VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

pub async fn handle(
    State((db, google)): State<(Db, Arc<Google>)>,
    Json(message): Json<Value>,
) -> Response {
    let Some(method) = message["method"].as_str() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    // Without an id it's a notification, which gets no answer.
    let Some(id) = message.get("id") else {
        return StatusCode::ACCEPTED.into_response();
    };
    let params = &message["params"];
    let answer = match method {
        "initialize" => Ok(initialize(params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => call(&db, &google, params).await,
        _ => Err((-32601, "Unknown method")),
    };
    Json(match answer {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => {
            json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
        }
    })
    .into_response()
}

fn initialize(params: &Value) -> Value {
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = VERSIONS.iter().find(|v| **v == asked);
    json!({
        "protocolVersion": version.unwrap_or(&VERSIONS[0]),
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "domodesk", "version": env!("CARGO_PKG_VERSION") },
        "instructions": "The user's personal task board, notes and Google Calendar. \
            Task due dates already show in their calendar here, so don't add events for them. \
            Write event times with the user's own UTC offset.",
    })
}

fn tools() -> Value {
    let text = |about: &str| json!({ "type": "string", "description": about });
    let task_id = json!({ "id": text("From list_tasks") });
    let note_id = json!({ "id": text("From list_notes") });
    let event_id =
        json!({ "id": text("From list_events"), "calendar_id": text("From list_events") });
    let status = json!({ "type": "string", "enum": ["todo", "doing", "done"] });
    let task = json!({
        "title": text("Short, as it's all the board shows"),
        "due_date": { "type": ["string", "null"], "description": "YYYY-MM-DD, or null for none" },
        "status": status,
        "description": text("Plain text"),
        "checklist": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": { "text": { "type": "string" }, "done": { "type": "boolean" } },
                "required": ["text", "done"],
            },
        },
        "links": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "url": text("Starts with http:// or https://"),
                    "name": text("Shown instead of the address"),
                },
                "required": ["url"],
            },
        },
    });
    let note = json!({ "body": text("The first line is shown as the title") });
    let event = json!({
        "title": { "type": "string" },
        "start": text("A time like 2026-12-30T09:00:00+07:00, or YYYY-MM-DD for all day"),
        "end": text("The same kind as start. For all day, the day after the last one"),
    });
    let range = json!({
        "from": text("Like 2026-12-30T00:00:00+07:00"),
        "to": text("Like 2026-12-31T00:00:00+07:00"),
    });

    json!([
        tool(
            "list_tasks",
            "Lists tasks with their details. Leaves out finished ones unless asked \
            for by status.",
            json!({ "status": status }),
            &[]
        ),
        tool(
            "add_task",
            "Adds a task to the board, in To do unless a status is given.",
            task.clone(),
            &["title"]
        ),
        tool(
            "update_task",
            "Changes a task. Fields left out stay as they are. A checklist or \
            links replace the whole list, so include the existing ones to keep them.",
            with(&task_id, &task),
            &["id"]
        ),
        tool(
            "delete_task",
            "Deletes a task. If it was finished, set its status to done instead.",
            task_id,
            &["id"]
        ),
        tool(
            "list_notes",
            "Lists all notes, newest first.",
            json!({}),
            &[]
        ),
        tool("add_note", "Adds a note.", note.clone(), &["body"]),
        tool(
            "update_note",
            "Replaces the whole text of a note.",
            with(&note_id, &note),
            &["id", "body"]
        ),
        tool("delete_note", "Deletes a note.", note_id, &["id"]),
        tool(
            "list_events",
            "Lists Google Calendar events between two times.",
            range,
            &["from", "to"]
        ),
        tool(
            "add_event",
            "Adds an event to the user's main Google calendar.",
            event.clone(),
            &["title", "start", "end"]
        ),
        tool(
            "update_event",
            "Changes a Google Calendar event. Fields left out stay as they are. \
            For a repeating event, changes only that one. Guests aren't told.",
            with(&event_id, &event),
            &["id", "calendar_id"]
        ),
        tool(
            "delete_event",
            "Deletes a Google Calendar event. For a repeating event, deletes \
            only that one. Guests aren't told.",
            event_id,
            &["id", "calendar_id"]
        ),
    ])
}

fn tool(name: &str, about: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": about,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": name.starts_with("list_"),
            "destructiveHint": name.starts_with("update_") || name.starts_with("delete_"),
        },
    })
}

async fn call(db: &Db, google: &Google, params: &Value) -> Result<Value, (i32, &'static str)> {
    let tools = tools();
    let tool = tools
        .as_array()
        .and_then(|tools| tools.iter().find(|t| t["name"] == params["name"]))
        .ok_or((-32602, "Unknown tool"))?;
    let arguments = &params["arguments"];
    let result = match check(&tool["inputSchema"], arguments) {
        Ok(()) => {
            let name = tool["name"].as_str().unwrap_or_default();
            run(db, google, name, arguments).await
        }
        Err(message) => Err(message),
    };
    // Mistakes go back as results, which agents read and can correct.
    let (text, failed) = match result {
        Ok(value) => (value.to_string(), false),
        Err(message) => (message, true),
    };
    Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
}

/// Finds misspelled fields, which would otherwise be ignored, and missing ones.
fn check(schema: &Value, arguments: &Value) -> Result<(), String> {
    for name in arguments.as_object().into_iter().flat_map(|a| a.keys()) {
        if schema["properties"].get(name).is_none() {
            return Err(format!("There's no field called {name}"));
        }
    }
    let required = schema["required"].as_array().into_iter().flatten();
    for name in required.filter_map(Value::as_str) {
        if arguments[name].is_null() {
            return Err(format!("{name} is missing"));
        }
    }
    Ok(())
}

async fn run(db: &Db, google: &Google, name: &str, arguments: &Value) -> Result<Value, String> {
    let tasks = || db.tasks().map_err(explain);
    let notes = || db.notes().map_err(explain);
    // Any other kind of value is refused rather than ignored.
    let text = |name: &str| parse::<Option<String>>(arguments[name].clone());
    let needed = |name: &str| parse::<String>(arguments[name].clone());
    let id = || parse::<Uuid>(arguments["id"].clone());

    Ok(match name {
        "list_tasks" => {
            let mut tasks = tasks()?;
            match text("status")? {
                Some(status) => tasks.retain(|t| t.status == status),
                None => tasks.retain(|t| t.status != "done"),
            }
            json!(tasks)
        }
        "add_task" => {
            let input = with(&json!({ "status": "todo" }), arguments);
            let position = json!({ "position": end_of(&tasks()?, &input["status"]) });
            let input = parse(with(&input, &position))?;
            json!(save_task(db, Uuid::new_v4(), &input).map_err(explain)?)
        }
        "update_task" => {
            let id = id()?;
            let tasks = tasks()?;
            let task = find(&tasks, |t| t.id == id.to_string())?;
            let current = json!({
                "title": task.title,
                "due_date": task.due_date,
                "status": task.status,
                "position": task.position,
            });
            let mut input = with(&current, arguments);
            if input["status"] != current["status"] {
                input["position"] = end_of(&tasks, &input["status"]).into();
            }
            json!(save_task(db, id, &parse(input)?).map_err(explain)?)
        }
        "delete_task" => {
            let id = id()?;
            find(&tasks()?, |t| t.id == id.to_string())?;
            db.delete(Table::Tasks, id).map_err(explain)?;
            json!("Deleted")
        }
        "list_notes" => json!(notes()?),
        "add_note" => {
            let input = parse(arguments.clone())?;
            json!(save_note(db, Uuid::new_v4(), &input).map_err(explain)?)
        }
        "update_note" => {
            let id = id()?;
            find(&notes()?, |n| n.id == id.to_string())?;
            json!(save_note(db, id, &parse(arguments.clone())?).map_err(explain)?)
        }
        "delete_note" => {
            let id = id()?;
            find(&notes()?, |n| n.id == id.to_string())?;
            db.delete(Table::Notes, id).map_err(explain)?;
            json!("Deleted")
        }
        "list_events" => {
            let (from, to) = (needed("from")?, needed("to")?);
            let mut events = google.events(&from, &to).await.map_err(explain)?;
            events.sort_by(|a, b| a.start.cmp(&b.start));
            json!(events)
        }
        "add_event" => {
            let start = needed("start")?;
            let input = EventInput {
                title: needed("title")?,
                all_day: is_day(&start),
                start,
                end: needed("end")?,
            };
            let added = google.add_event(Uuid::new_v4(), &input).await;
            added.map_err(explain)?;
            json!("Added")
        }
        "update_event" => {
            let (calendar, id) = (needed("calendar_id")?, needed("id")?);
            let change = EventChange {
                title: text("title")?,
                start: text("start")?,
                end: text("end")?,
            };
            let changed = google.update_event(&calendar, &id, &change).await;
            changed.map_err(explain)?;
            json!("Changed")
        }
        "delete_event" => {
            let (calendar, id) = (needed("calendar_id")?, needed("id")?);
            let deleted = google.delete_event(&calendar, &id).await;
            deleted.map_err(explain)?;
            json!("Deleted")
        }
        name => return Err(format!("{name} isn't available")),
    })
}

fn explain(e: impl Into<Error>) -> String {
    e.into().message()
}

fn find<T>(list: &[T], matches: impl Fn(&T) -> bool) -> Result<&T, String> {
    let found = list.iter().find(|item| matches(item));
    found.ok_or_else(|| "There's nothing with that id".into())
}

/// The fields of both, preferring the second.
fn with(first: &Value, second: &Value) -> Value {
    let mut all = first.clone();
    for (key, value) in second.as_object().into_iter().flatten() {
        all[key] = value.clone();
    }
    all
}

fn parse<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// A position after every task in the column.
fn end_of(tasks: &[Task], status: &Value) -> f64 {
    let column = tasks.iter().filter(|t| *status == t.status.as_str());
    column.map(|t| t.position).fold(0.0, f64::max) + 1.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    async fn send(db: &Db, message: Value) -> (StatusCode, Value) {
        let google = Google::new(None, "/nonexistent/google-token".into()).unwrap();
        let state = (db.clone(), Arc::new(google));
        let response = handle(State(state), Json(message)).await;
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// The tool's answer, or its complaint.
    async fn tool(db: &Db, name: &str, arguments: Value) -> Result<Value, String> {
        let params = json!({ "name": name, "arguments": arguments });
        let request =
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        let result = send(db, request).await.1["result"].take();
        let text = result["content"][0]["text"].as_str().unwrap();
        match result["isError"] == true {
            true => Err(text.into()),
            false => Ok(serde_json::from_str(text).unwrap()),
        }
    }

    #[tokio::test]
    async fn follows_the_protocol() {
        let db = Db::in_memory();
        let ask =
            |method: &str, params: Value| json!({ "id": 7, "method": method, "params": params });
        for (asked, given) in [("2025-06-18", "2025-06-18"), ("1999-01-01", VERSIONS[0])] {
            let params = json!({ "protocolVersion": asked });
            let (_, answer) = send(&db, ask("initialize", params)).await;
            assert_eq!(answer["id"], 7);
            assert_eq!(answer["result"]["protocolVersion"], given);
        }
        let (status, _) = send(&db, json!({ "method": "notifications/initialized" })).await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let (_, answer) = send(&db, ask("resources/list", json!({}))).await;
        assert_eq!(answer["error"]["code"], -32601);
        let (_, answer) = send(&db, ask("tools/call", json!({ "name": "nope" }))).await;
        assert_eq!(answer["error"]["code"], -32602);
    }

    #[tokio::test]
    async fn agents_can_add_find_and_change_tasks() {
        let db = Db::in_memory();
        let first = tool(&db, "add_task", json!({ "title": "one" }))
            .await
            .unwrap();
        let full = json!({
            "title": "two",
            "due_date": "2026-12-30",
            "description": "why",
            "checklist": [{ "text": "a", "done": false }],
            "links": [{ "url": "https://x.com" }],
        });
        let second = tool(&db, "add_task", full).await.unwrap();
        assert!(second["position"].as_f64() > first["position"].as_f64());

        let change = json!({ "id": second["id"], "status": "done", "due_date": null });
        let changed = tool(&db, "update_task", change).await.unwrap();
        assert_eq!(changed["status"], "done");
        assert_eq!(changed["due_date"], Value::Null);
        assert_eq!(changed["checklist"], second["checklist"]);
        assert_eq!(changed["description"], "why");

        let gone = tool(&db, "add_task", json!({ "title": "three" })).await;
        let gone = json!({ "id": gone.unwrap()["id"] });
        tool(&db, "delete_task", gone.clone()).await.unwrap();
        assert!(tool(&db, "delete_task", gone).await.is_err());

        let titles = |list: Value| -> Vec<Value> {
            let list = list.as_array().unwrap().iter();
            list.map(|t| t["title"].clone()).collect()
        };
        let open = tool(&db, "list_tasks", json!({})).await.unwrap();
        assert_eq!(titles(open), ["one"]);
        let done = tool(&db, "list_tasks", json!({ "status": "done" }))
            .await
            .unwrap();
        assert_eq!(titles(done), ["two"]);
    }

    #[tokio::test]
    async fn mistakes_are_explained_and_change_nothing() {
        let db = Db::in_memory();
        for wrong in [
            json!({}),
            json!({ "title": " " }),
            json!({ "title": "x", "due_date": "tomorrow" }),
            json!({ "title": "x", "due": "2026-12-30" }),
            json!({ "title": "x", "status": "later" }),
            json!({ "title": "x", "links": [{ "url": "file:///etc" }] }),
        ] {
            assert!(
                tool(&db, "add_task", wrong.clone()).await.is_err(),
                "{wrong}"
            );
        }
        let missing = json!({ "id": Uuid::new_v4(), "title": "x" });
        assert!(tool(&db, "update_task", missing).await.is_err());
        assert_eq!(tool(&db, "list_tasks", json!({})).await.unwrap(), json!([]));
    }

    #[tokio::test]
    async fn agents_can_manage_notes() {
        let db = Db::in_memory();
        tool(&db, "add_note", json!({ "body": "Idea\nmore" }))
            .await
            .unwrap();
        let notes = tool(&db, "list_notes", json!({})).await.unwrap();
        assert_eq!(notes[0]["body"], "Idea\nmore");

        let id = &notes[0]["id"];
        let change = json!({ "id": id, "body": "Better" });
        let changed = tool(&db, "update_note", change).await.unwrap();
        assert_eq!(changed["body"], "Better");
        assert_eq!(changed["created_at"], notes[0]["created_at"]);
        tool(&db, "delete_note", json!({ "id": id })).await.unwrap();
        let notes = tool(&db, "list_notes", json!({})).await.unwrap();
        assert_eq!(notes, json!([]));
    }

    #[tokio::test]
    async fn every_tool_is_connected() {
        let db = Db::in_memory();
        for listed in tools().as_array().unwrap() {
            let mut arguments = json!({});
            for name in listed["inputSchema"]["required"].as_array().unwrap() {
                arguments[name.as_str().unwrap()] = "x".into();
            }
            let name = listed["name"].as_str().unwrap();
            let answer = tool(&db, name, arguments).await;
            let message = answer.err().unwrap_or_default();
            assert!(!message.contains("isn't available"), "{name}");
            let reached_google = message.contains("Google Calendar isn't set up");
            assert_eq!(name.contains("event"), reached_google, "{name}: {message}");
        }
    }
}
