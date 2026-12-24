use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const BACKUPS_KEPT: usize = 14;

const SCHEMA: &str = "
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
";

/// All timestamps are Unix milliseconds. `due_date` is a plain YYYY-MM-DD.
#[derive(Serialize)]
pub struct Note {
    id: String,
    body: String,
    created_at: i64,
    updated_at: i64,
}

#[derive(Serialize)]
pub struct Task {
    id: String,
    title: String,
    due_date: Option<String>,
    done: bool,
    created_at: i64,
    updated_at: i64,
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
    #[serde(default)]
    pub done: bool,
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

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA)?;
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
            .prepare(
                "SELECT id, title, due_date, done, created_at, updated_at FROM tasks
                 WHERE deleted_at IS NULL
                 ORDER BY done, due_date IS NULL, due_date, created_at",
            )?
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
            "INSERT INTO tasks (id, title, due_date, done, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT (id) DO UPDATE SET title = excluded.title, due_date = excluded.due_date,
                 done = excluded.done, updated_at = excluded.updated_at
             WHERE deleted_at IS NULL
             RETURNING id, title, due_date, done, created_at, updated_at",
            params![
                id.to_string(),
                input.title,
                input.due_date,
                input.done,
                now_ms()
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
        done: r.get(3)?,
        created_at: r.get(4)?,
        updated_at: r.get(5)?,
    })
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
