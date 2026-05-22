use mawaqit_shared::{
    db::Database,
    types::{MuezzinConfig, Prayer},
    widget::{WidgetManifest, WidgetType},
};

fn open_db() -> Database {
    let db = Database::open_in_memory().expect("open in-memory db");
    db.run_migrations().expect("run migrations");
    db
}

#[test]
fn muezzin_config_roundtrip() {
    let db = open_db();
    let conn = db.connection();

    let cfg = MuezzinConfig {
        prayer: Prayer::Fajr,
        adhan_enabled: true,
        iqamah_enabled: false,
        adhan_offset_minutes: 5,
        iqamah_offset_minutes: 15,
        adhan_audio_path: Some("/audio/fajr.mp3".to_string()),
        iqamah_audio_path: None,
    };

    conn.execute(
        "INSERT OR REPLACE INTO muezzin_config
         (prayer, adhan_enabled, iqamah_enabled,
          adhan_offset_minutes, iqamah_offset_minutes,
          adhan_audio_path, iqamah_audio_path)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        rusqlite::params![
            "Fajr",
            cfg.adhan_enabled as i32,
            cfg.iqamah_enabled as i32,
            cfg.adhan_offset_minutes,
            cfg.iqamah_offset_minutes,
            cfg.adhan_audio_path.as_deref(),
            cfg.iqamah_audio_path.as_deref(),
        ],
    )
    .expect("insert muezzin_config");

    let (adhan_en, iqamah_en, adhan_off, iqamah_off, adhan_path): (i32, i32, i32, i32, Option<String>) =
        conn.query_row(
            "SELECT adhan_enabled, iqamah_enabled, adhan_offset_minutes,
                    iqamah_offset_minutes, adhan_audio_path
             FROM muezzin_config WHERE prayer = 'Fajr'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .expect("select muezzin_config");

    assert_eq!(adhan_en, 1);
    assert_eq!(iqamah_en, 0);
    assert_eq!(adhan_off, 5);
    assert_eq!(iqamah_off, 15);
    assert_eq!(adhan_path.as_deref(), Some("/audio/fajr.mp3"));
}

#[test]
fn jamah_times_saved() {
    let db = open_db();
    let conn = db.connection();

    let now = chrono::Utc::now().to_rfc3339();
    let prayers = [
        ("Fajr", "05:45"),
        ("Dhuhr", "13:15"),
        ("Asr", "16:30"),
        ("Maghrib", "19:00"),
        ("Isha", "20:30"),
    ];

    for (prayer, time) in &prayers {
        conn.execute(
            "INSERT OR REPLACE INTO jamah_times (prayer, time, updated_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![prayer, time, now],
        )
        .unwrap_or_else(|e| panic!("insert jamah_time for {prayer}: {e}"));
    }

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM jamah_times", [], |row| row.get(0))
        .expect("count jamah_times");

    assert_eq!(count, 5, "expected 5 jamah time rows, got {count}");

    let fajr_time: String = conn
        .query_row(
            "SELECT time FROM jamah_times WHERE prayer = 'Fajr'",
            [],
            |row| row.get(0),
        )
        .expect("select fajr jamah time");

    assert_eq!(fajr_time, "05:45");
}

#[test]
fn widget_create_and_list() {
    let db = open_db();
    let conn = db.connection();

    let manifest = WidgetManifest::new(
        "My Tasbih",
        WidgetType::Tasbih,
        serde_json::json!({ "dhikr": "SubhanAllah", "target": 33 }),
    );

    let config_json = serde_json::to_string(&manifest.config).expect("serialize config");

    conn.execute(
        "INSERT INTO widgets (id, name, widget_type, config_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            manifest.id,
            manifest.name,
            "tasbih",
            config_json,
            manifest.created_at,
            manifest.updated_at,
        ],
    )
    .expect("insert widget");

    let (id, name, wtype): (String, String, String) = conn
        .query_row(
            "SELECT id, name, widget_type FROM widgets WHERE name = 'My Tasbih'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("select widget");

    assert_eq!(name, "My Tasbih");
    assert_eq!(wtype, "tasbih");
    assert!(!id.is_empty());
}

#[test]
fn backup_export_creates_file() {
    let tmp = std::env::temp_dir().join(format!(
        "mawaqit_backup_test_{}.zip",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos()
    ));

    crate::backup::export_backup(&tmp).expect("export_backup should succeed");

    assert!(tmp.exists(), "backup zip should exist at {}", tmp.display());
    let metadata = std::fs::metadata(&tmp).expect("read backup zip metadata");
    assert!(metadata.len() > 0, "backup zip should be non-empty");

    let _ = std::fs::remove_file(&tmp);
}
