mod schema;
pub mod migrations;

pub use migrations::run_versioned_migrations;
pub use schema::SCHEMA_SQL;

use anyhow::Context;
use rusqlite::Connection;
use std::path::Path;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating db directory {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("opening database at {}", path.display()))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .context("setting PRAGMA options")?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> anyhow::Result<Self> {
        let conn = Connection::open_in_memory().context("opening in-memory database")?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")
            .context("setting PRAGMA options")?;
        Ok(Self { conn })
    }

    pub fn run_migrations(&self) -> anyhow::Result<()> {
        run_versioned_migrations(&self.conn)
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}
