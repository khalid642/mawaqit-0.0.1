#[cfg(test)]
mod tests {
    use crate::backup::{export_backup, import_backup};
    use crate::log_rotation::rotate_logs;
    use mawaqit_shared::db::Database;
    use std::sync::Arc;
    use tokio::sync::Mutex;

    static TEST_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    fn tempdir() -> std::path::PathBuf {
        let id = TEST_ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("mawaqit_bkup_test_{}", id));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn backup_export_import_roundtrip() {
        let dir = tempdir();
        let db_path = dir.join("test.db");
        let asset_dir = dir.join("assets");
        let backup_path = dir.join("backup.zip");

        {
            let db = Database::open(&db_path).unwrap();
            db.run_migrations().unwrap();
            let conn = db.connection();
            conn.execute(
                "INSERT INTO prayer_settings \
                 (latitude, longitude, calculation_method, madhab, hijri_adjustment) \
                 VALUES (21.3891, 39.8579, 'UmmAlQura', 'Shafi', 0)",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO widgets \
                 (id, name, widget_type, config_json, created_at, updated_at) \
                 VALUES ('w1', 'test', 'Blank', '{}', '2024-01-01T00:00:00Z', '2024-01-01T00:00:00Z')",
                [],
            )
            .unwrap();
        }

        std::fs::create_dir_all(&asset_dir).unwrap();
        export_backup(&db_path, &asset_dir, &backup_path).unwrap();
        assert!(backup_path.exists(), "backup zip should exist");

        let import_dir = dir.join("import");
        let new_db = import_dir.join("mawaqit.db");
        let new_assets = import_dir.join("assets");
        std::fs::create_dir_all(&import_dir).unwrap();
        import_backup(&backup_path, &new_db, &new_assets).unwrap();

        let db2 = Database::open(&new_db).unwrap();
        let conn2 = db2.connection();
        let lat: f64 = conn2
            .query_row("SELECT latitude FROM prayer_settings LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!((lat - 21.3891).abs() < 0.001, "latitude should round-trip");

        let wcount: i64 = conn2
            .query_row("SELECT COUNT(*) FROM widgets", [], |r| r.get(0))
            .unwrap();
        assert_eq!(wcount, 1, "widget row should be present after import");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn log_rotation_deletes_old_rows() {
        let dir = tempdir();
        let db_path = dir.join("rot.db");
        let db = Arc::new(Mutex::new(Database::open(&db_path).unwrap()));

        {
            let guard = db.lock().await;
            guard.run_migrations().unwrap();
            let conn = guard.connection();
            conn.execute(
                "INSERT INTO event_log (event_type, occurred_at) \
                 VALUES ('old', datetime('now', '-40 days'))",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO event_log (event_type, occurred_at) \
                 VALUES ('recent', datetime('now', '-1 day'))",
                [],
            )
            .unwrap();
        }

        rotate_logs(db.clone()).await.unwrap();

        let guard = db.lock().await;
        let count: i64 = guard
            .connection()
            .query_row("SELECT COUNT(*) FROM event_log", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1, "only the recent row should remain after rotation");

        std::fs::remove_dir_all(&dir).ok();
    }
}
