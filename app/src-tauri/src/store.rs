//! What this computer keeps on disk: the server settings, and quick notes that
//! haven't reached the server yet.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Config {
    pub server_url: String,
    pub token: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Unsent {
    pub id: Uuid,
    pub body: String,
    pub created_at: u64,
}

pub struct Store {
    dir: PathBuf,
    config: Config,
    outbox: Vec<Unsent>,
}

impl Store {
    pub fn load(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self {
            config: read(&dir.join("config.json"))?,
            outbox: read(&dir.join("outbox.json"))?,
            dir,
        })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn set_config(&mut self, config: Config) -> io::Result<()> {
        write(&self.dir.join("config.json"), &config)?;
        self.config = config;
        Ok(())
    }

    pub fn outbox(&self) -> &[Unsent] {
        &self.outbox
    }

    pub fn queue(&mut self, body: String) -> io::Result<()> {
        let mut outbox = self.outbox.clone();
        outbox.push(Unsent {
            id: Uuid::new_v4(),
            body,
            created_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
        });
        self.set_outbox(outbox)
    }

    pub fn mark_sent(&mut self, id: Uuid) -> io::Result<()> {
        let mut outbox = self.outbox.clone();
        outbox.retain(|n| n.id != id);
        self.set_outbox(outbox)
    }

    fn set_outbox(&mut self, outbox: Vec<Unsent>) -> io::Result<()> {
        write(&self.dir.join("outbox.json"), &outbox)?;
        self.outbox = outbox;
        Ok(())
    }
}

fn read<T: DeserializeOwned + Default>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}

/// Writes to a temporary file first, so a crash can't leave half a file behind.
fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    use io::Write;

    let partial = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&partial)?;
    file.write_all(&serde_json::to_vec(value)?)?;
    file.sync_all()?;
    drop(file);
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsent_notes_and_settings_survive_a_restart() {
        let dir = std::env::temp_dir().join(format!("domodesk-{}", Uuid::new_v4()));
        let mut store = Store::load(dir.clone()).unwrap();
        store.queue("one".into()).unwrap();
        store.queue("two".into()).unwrap();
        store.mark_sent(store.outbox()[0].id).unwrap();
        let config = Config {
            server_url: "http://x".into(),
            token: "t".into(),
        };
        store.set_config(config).unwrap();

        let store = Store::load(dir.clone()).unwrap();
        assert_eq!(store.outbox().len(), 1);
        assert_eq!(store.outbox()[0].body, "two");
        assert_eq!(store.config().token, "t");
        fs::remove_dir_all(dir).unwrap();
    }
}
