pub const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS config (
    id INTEGER PRIMARY KEY,
    key TEXT NOT NULL UNIQUE,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS prayer_settings (
    id INTEGER PRIMARY KEY,
    latitude REAL NOT NULL,
    longitude REAL NOT NULL,
    calculation_method TEXT NOT NULL,
    madhab TEXT NOT NULL,
    hijri_adjustment INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS prayer_times_cache (
    id INTEGER PRIMARY KEY,
    date TEXT NOT NULL UNIQUE,
    fajr TEXT NOT NULL,
    sunrise TEXT NOT NULL,
    dhuhr TEXT NOT NULL,
    asr TEXT NOT NULL,
    maghrib TEXT NOT NULL,
    isha TEXT NOT NULL,
    calculated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS jamah_times (
    id INTEGER PRIMARY KEY,
    prayer TEXT NOT NULL UNIQUE,
    time TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS muezzin_config (
    id INTEGER PRIMARY KEY,
    prayer TEXT NOT NULL UNIQUE,
    adhan_enabled INTEGER NOT NULL DEFAULT 1,
    iqamah_enabled INTEGER NOT NULL DEFAULT 1,
    adhan_offset_minutes INTEGER NOT NULL DEFAULT 0,
    iqamah_offset_minutes INTEGER NOT NULL DEFAULT 20,
    adhan_audio_path TEXT,
    iqamah_audio_path TEXT
);

CREATE TABLE IF NOT EXISTS widgets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    widget_type TEXT NOT NULL,
    config_json TEXT NOT NULL,
    asset_path TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS overlay_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    overlay_mode TEXT NOT NULL,
    locked INTEGER NOT NULL DEFAULT 1,
    duration_seconds INTEGER NOT NULL DEFAULT 60,
    widget_ids TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS schedules (
    id TEXT PRIMARY KEY,
    overlay_profile_id TEXT NOT NULL,
    trigger_type TEXT NOT NULL,
    trigger_value TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS event_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    event_type TEXT NOT NULL,
    detail TEXT,
    occurred_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS error_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    level TEXT NOT NULL,
    message TEXT NOT NULL,
    context TEXT,
    occurred_at TEXT NOT NULL
);
";
