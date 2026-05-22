use anyhow::Context;
use rusqlite::Connection;

use super::SCHEMA_SQL;

fn migrate_v1(conn: &Connection) -> anyhow::Result<()> {
    conn.execute_batch(SCHEMA_SQL)
        .context("migrate_v1: applying initial schema")?;
    Ok(())
}

const MIGRATIONS: &[fn(&Connection) -> anyhow::Result<()>] = &[
    migrate_v1,
];

pub fn run_versioned_migrations(conn: &Connection) -> anyhow::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            version    INTEGER NOT NULL,
            applied_at TEXT    NOT NULL
        );",
    )
    .context("creating schema_version table")?;

    let current_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    for (idx, migration) in MIGRATIONS.iter().enumerate() {
        let version = (idx + 1) as i64;
        if version <= current_version {
            continue;
        }
        migration(conn).with_context(|| format!("running migration v{}", version))?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![version, chrono::Utc::now().to_rfc3339()],
        )
        .with_context(|| format!("recording migration v{}", version))?;
    }

    Ok(())
}
