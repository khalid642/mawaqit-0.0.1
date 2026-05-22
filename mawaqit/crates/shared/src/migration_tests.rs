#[cfg(test)]
mod tests {
    use crate::db::{run_versioned_migrations, Database};

    #[test]
    fn migrations_idempotent() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let conn = db.connection();
        run_versioned_migrations(conn).expect("first migration run");
        run_versioned_migrations(conn).expect("second migration run — must not error");
    }

    #[test]
    fn migrations_version_tracked() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let conn = db.connection();
        run_versioned_migrations(conn).expect("migration run");
        let version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_version",
                [],
                |r| r.get(0),
            )
            .expect("querying schema_version");
        assert!(version >= 1, "schema version should be >= 1, got {}", version);
    }
}
