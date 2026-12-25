use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

const BACKUPS_KEPT: usize = 14;

/// Applied in order. `user_version` records how many have run, so only add to the end.
const MIGRATIONS: &[&str] = &[
    "
CREATE TABLE IF NOT EXISTS notes (
    id TEXT PRIMARY KEY,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);
CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    due_date TEXT,
    done INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);
",
    // Kanban: a column and a place within it, instead of a done flag.
    "
ALTER TABLE tasks ADD COLUMN status TEXT NOT NULL DEFAULT 'todo';
ALTER TABLE tasks ADD COLUMN position REAL NOT NULL DEFAULT 0;
UPDATE tasks SET status = iif(done, 'done', 'todo'), position = rowid;
ALTER TABLE tasks DROP COLUMN done;
",
    // The task window. The lists are JSON, as they're only ever used whole.
    "
ALTER TABLE tasks ADD COLUMN description TEXT NOT NULL DEFAULT '';
ALTER TABLE tasks ADD COLUMN checklist TEXT NOT NULL DEFAULT '[]';
ALTER TABLE tasks ADD COLUMN links TEXT NOT NULL DEFAULT '[]';
",
];

const TASK_COLUMNS: &str = "id, title, due_date, status, position, created_at, updated_at,
    description, checklist, links";

/// All timestamps are Unix milliseconds. `due_date` is a plain YYYY-MM-DD.
#[derive(Serialize)]
pub struct Note {
    pub id: String,
    body: String,
    created_at: i64,
    updated_at: i64,
}

#[derive(Serialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub due_date: Option<String>,
    pub status: String,
    pub position: f64,
    created_at: i64,
    updated_at: i64,
    description: String,
    checklist: Value,
    links: Value,
}

#[derive(Deserialize)]
pub struct NoteInput {
    pub body: String,
    /// Set by quick capture, so a note sent late keeps the time it was written.
    pub created_at: Option<i64>,
}

#[derive(Deserialize)]
pub struct TaskInput {
    pub title: String,
    pub due_date: Option<String>,
    pub status: Status,
    /// Order within the column, lowest first. Fractions let a task move
    /// between two others without renumbering them.
    pub position: f64,
    /// These stay as they are when left out, so moving a task (or an older app)
    /// can't undo what was written somewhere else.
    pub description: Option<String>,
    pub checklist: Option<Vec<ChecklistItem>>,
    pub links: Option<Vec<Link>>,
}

#[derive(Serialize, Deserialize)]
pub struct ChecklistItem {
    text: String,
    done: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Link {
    /// Shown instead of the address, unless it's empty.
    #[serde(default)]
    name: String,
    pub url: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Todo,
    Doing,
    Done,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Doing => "doing",
            Self::Done => "done",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Table {
    Notes,
    Tasks,
}

#[derive(Clone)]
pub struct Db(Arc<Mutex<Connection>>);

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> Self {
        Self::init(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn init(mut conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        let applied: usize = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(applied) {
            let tx = conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i + 1)?;
            tx.commit()?;
        }
        Ok(Self(Arc::new(Mutex::new(conn))))
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn notes(&self) -> rusqlite::Result<Vec<Note>> {
        self.conn()
            .prepare(
                "SELECT id, body, created_at, updated_at FROM notes
                 WHERE deleted_at IS NULL ORDER BY created_at DESC",
            )?
            .query_map([], note)?
            .collect()
    }

    pub fn tasks(&self) -> rusqlite::Result<Vec<Task>> {
        self.conn()
            .prepare(&format!(
                "SELECT {TASK_COLUMNS} FROM tasks
                 WHERE deleted_at IS NULL ORDER BY position, created_at",
            ))?
            .query_map([], task)?
            .collect()
    }

    /// Creates or updates. Fails with `QueryReturnedNoRows` if it was deleted,
    /// so a retried request can't bring something back.
    pub fn put_note(&self, id: Uuid, input: &NoteInput) -> rusqlite::Result<Note> {
        let now = now_ms();
        self.conn().query_row(
            "INSERT INTO notes (id, body, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (id) DO UPDATE SET body = excluded.body, updated_at = excluded.updated_at
             WHERE deleted_at IS NULL
             RETURNING id, body, created_at, updated_at",
            params![
                id.to_string(),
                input.body,
                input.created_at.unwrap_or(now),
                now
            ],
            note,
        )
    }

    pub fn put_task(&self, id: Uuid, input: &TaskInput) -> rusqlite::Result<Task> {
        self.conn().query_row(
            &format!(
                "INSERT INTO tasks ({TASK_COLUMNS})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6,
                 coalesce(?7, ''), coalesce(?8, '[]'), coalesce(?9, '[]'))
             ON CONFLICT (id) DO UPDATE SET title = excluded.title, due_date = excluded.due_date,
                 status = excluded.status, position = excluded.position,
                 updated_at = excluded.updated_at,
                 description = coalesce(?7, description),
                 checklist = coalesce(?8, checklist), links = coalesce(?9, links)
             WHERE deleted_at IS NULL
             RETURNING {TASK_COLUMNS}"
            ),
            params![
                id.to_string(),
                input.title,
                input.due_date,
                input.status.as_str(),
                input.position,
                now_ms(),
                input.description,
                input.checklist.as_ref().map(|c| json!(c)),
                input.links.as_ref().map(|l| json!(l)),
            ],
            task,
        )
    }

    /// Marks as deleted rather than removing, which keeps offline sync possible later.
    pub fn delete(&self, table: Table, id: Uuid) -> rusqlite::Result<()> {
        let sql = match table {
            Table::Notes => "UPDATE notes SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            Table::Tasks => "UPDATE tasks SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        };
        self.conn()
            .execute(sql, params![now_ms(), id.to_string()])?;
        Ok(())
    }

    pub fn is_real_date(&self, date: &str) -> rusqlite::Result<bool> {
        // SQLite rolls 2026-02-30 over to March, so compare the round trip.
        self.conn()
            .query_row("SELECT date(?1, '+0 days') IS ?1", [date], |r| r.get(0))
    }

    /// Writes one copy per day and keeps the newest `BACKUPS_KEPT`.
    pub fn backup_daily(&self, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let conn = self.conn();
        let today: String = conn.query_row("SELECT date('now')", [], |r| r.get(0))?;
        let target = dir.join(format!("domodesk-{today}.db"));
        if target.exists() {
            return Ok(());
        }
        let partial = dir.join("partial.tmp");
        let _ = fs::remove_file(&partial);
        conn.execute("VACUUM INTO ?1", [partial.to_string_lossy()])?;
        drop(conn);
        fs::rename(&partial, &target)?;

        let mut backups: Vec<_> = fs::read_dir(dir)?
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "db"))
            .collect();
        backups.sort();
        for old in backups.iter().rev().skip(BACKUPS_KEPT) {
            fs::remove_file(old)?;
        }
        Ok(())
    }
}

fn note(r: &Row) -> rusqlite::Result<Note> {
    Ok(Note {
        id: r.get(0)?,
        body: r.get(1)?,
        created_at: r.get(2)?,
        updated_at: r.get(3)?,
    })
}

fn task(r: &Row) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?,
        title: r.get(1)?,
        due_date: r.get(2)?,
        status: r.get(3)?,
        position: r.get(4)?,
        created_at: r.get(5)?,
        updated_at: r.get(6)?,
        description: r.get(7)?,
        checklist: r.get(8)?,
        links: r.get(9)?,
    })
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrading_keeps_existing_tasks() {
        let conn = Connection::open_in_memory().unwrap();
        // The first release didn't set user_version.
        conn.execute_batch(MIGRATIONS[0]).unwrap();
        conn.execute_batch(
            "INSERT INTO tasks (id, title, due_date, done, created_at, updated_at)
             VALUES ('a', 'open', '2026-12-30', 0, 1, 1), ('b', 'finished', NULL, 1, 2, 2)",
        )
        .unwrap();

        let tasks = Db::init(conn).unwrap().tasks().unwrap();
        let seen: Vec<_> = tasks
            .iter()
            .map(|t| (t.title.as_str(), t.status.as_str(), t.due_date.as_deref()))
            .collect();
        assert_eq!(
            seen,
            [
                ("open", "todo", Some("2026-12-30")),
                ("finished", "done", None)
            ]
        );
        assert_eq!(tasks[0].checklist, json!([]));
    }
}
