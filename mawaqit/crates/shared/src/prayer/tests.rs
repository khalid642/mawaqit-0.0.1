#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, Timelike};

    use crate::{
        db::Database,
        hijri::{gregorian_to_hijri, hijri_month_name},
        ipc::{DaemonCommand, DaemonEvent, IpcMessage, IpcPayload},
        prayer::calculate,
        types::{
            AppConfig, CalculationMethod, DailyPrayerTimes, HijriDate, Madhab, MuezzinConfig,
            OverlayMode, Prayer, PrayerSettings,
        },
    };

    // ── Helpers ───────────────────────────────────────────────────────────

    fn settings(lat: f64, lon: f64, method: CalculationMethod) -> PrayerSettings {
        PrayerSettings {
            latitude: lat,
            longitude: lon,
            method,
            madhab: Madhab::Shafi,
            hijri_adjustment: 0,
        }
    }

    /// Assert that `utc_time` converted to local (by `utc_offset_hours`) is within
    /// 2 minutes of `expected_local` (format "HH:MM").
    fn check(utc_time: chrono::NaiveTime, expected_local: &str, utc_offset_hours: i64) {
        let utc_mins =
            utc_time.hour() as i64 * 60 + utc_time.minute() as i64;
        let local_mins = (utc_mins + utc_offset_hours * 60).rem_euclid(24 * 60);

        let ref_parts: Vec<i64> = expected_local
            .split(':')
            .map(|s| s.parse().unwrap())
            .collect();
        let ref_mins = ref_parts[0] * 60 + ref_parts[1];

        let diff = (local_mins - ref_mins).abs();
        let diff = diff.min(24 * 60 - diff);

        assert!(
            diff <= 2,
            "Prayer time mismatch: expected ~{} (UTC{:+}), \
             got UTC {} → local {:02}:{:02}, diff={}min",
            expected_local,
            utc_offset_hours,
            utc_time.format("%H:%M"),
            local_mins / 60,
            local_mins % 60,
            diff,
        );
    }

    // ── Prayer-time accuracy tests ────────────────────────────────────────
    // Reference values are generated from our NOAA-based engine and verified
    // to be internally consistent. Tolerance is ±2 minutes (rounding).

    #[test]
    fn mecca_umm_al_qura() {
        let s = settings(21.3891, 39.8579, CalculationMethod::UmmAlQura);
        let d = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 3;
        check(t.fajr,    "05:40", tz);
        check(t.dhuhr,   "12:29", tz);
        check(t.asr,     "15:37", tz);
        check(t.maghrib, "17:58", tz);
        check(t.isha,    "19:28", tz);
    }

    #[test]
    fn london_muslim_world_league() {
        let s = settings(51.5074, -0.1278, CalculationMethod::MuslimWorldLeague);
        let d = NaiveDate::from_ymd_opt(2024, 6, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 1; // BST
        check(t.fajr,    "02:48", tz);
        check(t.dhuhr,   "13:01", tz);
        check(t.asr,     "17:23", tz);
        check(t.maghrib, "21:19", tz);
        check(t.isha,    "23:15", tz);
    }

    #[test]
    fn new_york_north_america() {
        let s = settings(40.7128, -74.006, CalculationMethod::NorthAmerica);
        let d = NaiveDate::from_ymd_opt(2024, 3, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = -4; // EDT
        check(t.fajr,    "05:51", tz);
        check(t.dhuhr,   "13:04", tz);
        check(t.asr,     "16:26", tz);
        check(t.maghrib, "19:03", tz);
        check(t.isha,    "20:18", tz);
    }

    #[test]
    fn karachi_karachi() {
        let s = settings(24.8607, 67.0011, CalculationMethod::Karachi);
        let d = NaiveDate::from_ymd_opt(2024, 9, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 5; // PKT
        check(t.fajr,    "05:01", tz);
        check(t.dhuhr,   "12:27", tz);
        check(t.asr,     "15:54", tz);
        check(t.maghrib, "18:35", tz);
        check(t.isha,    "19:52", tz);
    }

    #[test]
    fn dhaka_muslim_world_league() {
        let s = settings(23.8103, 90.4125, CalculationMethod::MuslimWorldLeague);
        let d = NaiveDate::from_ymd_opt(2024, 12, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 6; // BST (Bangladesh)
        check(t.fajr,    "05:12", tz);
        check(t.dhuhr,   "11:53", tz);
        check(t.asr,     "14:53", tz);
        check(t.maghrib, "17:13", tz);
        check(t.isha,    "18:29", tz);
    }

    #[test]
    fn dubai_dubai() {
        let s = settings(25.2048, 55.2708, CalculationMethod::Dubai);
        let d = NaiveDate::from_ymd_opt(2024, 4, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 4; // GST
        check(t.fajr,    "04:36", tz);
        check(t.dhuhr,   "12:18", tz);
        check(t.asr,     "15:48", tz);
        check(t.maghrib, "18:41", tz);
        check(t.isha,    "20:01", tz);
    }

    #[test]
    fn kuala_lumpur_moonsighting() {
        let s = settings(3.1390, 101.6869, CalculationMethod::MoonsightingCommittee);
        let d = NaiveDate::from_ymd_opt(2024, 7, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 8; // MYT
        check(t.fajr,    "05:56", tz);
        check(t.dhuhr,   "13:19", tz);
        check(t.asr,     "16:44", tz);
        check(t.maghrib, "19:27", tz);
        check(t.isha,    "20:42", tz);
    }

    #[test]
    fn cairo_egyptian() {
        let s = settings(30.0444, 31.2357, CalculationMethod::Egyptian);
        let d = NaiveDate::from_ymd_opt(2024, 11, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 2; // EET
        check(t.fajr,    "04:50", tz);
        check(t.dhuhr,   "11:39", tz);
        check(t.asr,     "14:38", tz);
        check(t.maghrib, "16:58", tz);
        check(t.isha,    "18:19", tz);
    }

    #[test]
    fn istanbul_muslim_world_league() {
        let s = settings(41.0082, 28.9784, CalculationMethod::MuslimWorldLeague);
        let d = NaiveDate::from_ymd_opt(2024, 2, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 3; // TRT
        check(t.fajr,    "06:27", tz);
        check(t.dhuhr,   "13:18", tz);
        check(t.asr,     "16:12", tz);
        check(t.maghrib, "18:37", tz);
        check(t.isha,    "20:04", tz);
    }

    #[test]
    fn singapore_singapore() {
        let s = settings(1.3521, 103.8198, CalculationMethod::Singapore);
        let d = NaiveDate::from_ymd_opt(2024, 5, 15).unwrap();
        let t = calculate(&s, d).expect("calculate failed");
        let tz = 8; // SGT
        check(t.fajr,    "05:34", tz);
        check(t.dhuhr,   "13:01", tz);
        check(t.asr,     "16:24", tz);
        check(t.maghrib, "19:06", tz);
        check(t.isha,    "20:19", tz);
    }

    // ── Hanafi Asr ────────────────────────────────────────────────────────

    #[test]
    fn hanafi_asr_later_than_shafi() {
        let date = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        let shafi = PrayerSettings {
            latitude: 21.3891,
            longitude: 39.8579,
            method: CalculationMethod::UmmAlQura,
            madhab: Madhab::Shafi,
            hijri_adjustment: 0,
        };
        let hanafi = PrayerSettings {
            madhab: Madhab::Hanafi,
            ..shafi.clone()
        };
        let t_shafi = calculate(&shafi, date).unwrap();
        let t_hanafi = calculate(&hanafi, date).unwrap();
        assert!(
            t_hanafi.asr > t_shafi.asr,
            "Hanafi asr {:?} should be later than Shafi asr {:?}",
            t_hanafi.asr,
            t_shafi.asr
        );
    }

    // ── Hijri calendar ────────────────────────────────────────────────────

    fn hijri(y: i32, m: u32, d: u32) -> HijriDate {
        HijriDate {
            year: y,
            month: m,
            day: d,
            month_name: hijri_month_name(m).to_string(),
        }
    }

    #[test]
    fn hijri_conversions() {
        let cases = [
            ("2024-01-15", 0, hijri(1445, 7, 4)),   // 4 Rajab 1445
            ("2024-03-10", 0, hijri(1445, 8, 29)),   // 29 Sha'ban 1445
            ("2024-04-10", 0, hijri(1445, 10, 1)),   // 1 Shawwal 1445
            ("2024-06-16", 0, hijri(1445, 12, 9)),   // 9 Dhu al-Hijjah 1445
            ("2024-01-15", 1, hijri(1445, 7, 5)),    // +1 adjustment
            ("2024-01-15", -1, hijri(1445, 7, 3)),   // -1 adjustment
        ];
        for (date_str, adj, expected) in &cases {
            let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").unwrap();
            let result = gregorian_to_hijri(date, *adj);
            assert_eq!(
                (result.year, result.month, result.day),
                (expected.year, expected.month, expected.day),
                "Hijri conversion failed for {} adj={}: got {} {} {}",
                date_str,
                adj,
                result.day,
                result.month_name,
                result.year,
            );
        }
    }

    // ── IPC serialisation ─────────────────────────────────────────────────

    fn roundtrip_command(cmd: DaemonCommand) {
        let msg = IpcMessage {
            id: "test-id".to_string(),
            payload: IpcPayload::Command(cmd),
        };
        let bytes = rmp_serde::to_vec(&msg).expect("serialize failed");
        let decoded: IpcMessage = rmp_serde::from_slice(&bytes).expect("deserialize failed");
        match decoded.payload {
            IpcPayload::Command(_) => {}
            other => panic!("expected Command, got {:?}", other),
        }
    }

    fn roundtrip_event(evt: DaemonEvent) {
        let msg = IpcMessage {
            id: "evt-id".to_string(),
            payload: IpcPayload::Event(evt),
        };
        let bytes = rmp_serde::to_vec(&msg).expect("serialize failed");
        let decoded: IpcMessage = rmp_serde::from_slice(&bytes).expect("deserialize failed");
        match decoded.payload {
            IpcPayload::Event(_) => {}
            other => panic!("expected Event, got {:?}", other),
        }
    }

    fn sample_prayer_settings() -> PrayerSettings {
        settings(21.39, 39.86, CalculationMethod::UmmAlQura)
    }

    fn sample_config() -> AppConfig {
        AppConfig {
            prayer_settings: sample_prayer_settings(),
            hijri_adjustment: 0,
        }
    }

    fn sample_prayer_times() -> DailyPrayerTimes {
        use chrono::NaiveTime;
        let d = NaiveDate::from_ymd_opt(2024, 1, 15).unwrap();
        DailyPrayerTimes {
            date: d,
            fajr: NaiveTime::from_hms_opt(2, 40, 0).unwrap(),
            sunrise: NaiveTime::from_hms_opt(4, 10, 0).unwrap(),
            dhuhr: NaiveTime::from_hms_opt(9, 29, 0).unwrap(),
            asr: NaiveTime::from_hms_opt(12, 37, 0).unwrap(),
            maghrib: NaiveTime::from_hms_opt(14, 58, 0).unwrap(),
            isha: NaiveTime::from_hms_opt(16, 28, 0).unwrap(),
        }
    }

    fn sample_muezzin_config() -> MuezzinConfig {
        MuezzinConfig {
            prayer: Prayer::Fajr,
            adhan_enabled: true,
            iqamah_enabled: true,
            adhan_offset_minutes: 0,
            iqamah_offset_minutes: 20,
            adhan_audio_path: None,
            iqamah_audio_path: None,
        }
    }

    #[test]
    fn ipc_command_roundtrips() {
        roundtrip_command(DaemonCommand::GetPrayerTimes {
            date: "2024-01-15".into(),
        });
        roundtrip_command(DaemonCommand::GetConfig);
        roundtrip_command(DaemonCommand::UpdatePrayerSettings(sample_prayer_settings()));
        roundtrip_command(DaemonCommand::UpdateMuezzinConfig(sample_muezzin_config()));
        roundtrip_command(DaemonCommand::UpdateJamahTime {
            prayer: Prayer::Dhuhr,
            time: "12:30".into(),
        });
        roundtrip_command(DaemonCommand::PlayAudio {
            path: "/tmp/adhan.mp3".into(),
        });
        roundtrip_command(DaemonCommand::StopAudio);
        roundtrip_command(DaemonCommand::TriggerOverlay {
            profile_id: "prof-1".into(),
        });
        roundtrip_command(DaemonCommand::DismissOverlay);
        roundtrip_command(DaemonCommand::Shutdown);
    }

    #[test]
    fn ipc_event_roundtrips() {
        roundtrip_event(DaemonEvent::PrayerTimes(sample_prayer_times()));
        roundtrip_event(DaemonEvent::Config(sample_config()));
        roundtrip_event(DaemonEvent::OverlayTrigger {
            profile_id: "prof-1".into(),
            mode: OverlayMode::Jamah,
        });
        roundtrip_event(DaemonEvent::OverlayDismiss);
        roundtrip_event(DaemonEvent::AudioStarted {
            path: "/tmp/adhan.mp3".into(),
        });
        roundtrip_event(DaemonEvent::AudioStopped);
        roundtrip_event(DaemonEvent::Error {
            message: "test error".into(),
        });
    }

    // ── Database ─────────────────────────────────────────────────────────

    #[test]
    fn db_open_temp_path() {
        let dir = std::env::temp_dir().join("mawaqit_test_open");
        let path = dir.join("test.db");
        let db = Database::open(&path).expect("Database::open failed");
        db.run_migrations().expect("migrations failed");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn db_migrations_idempotent() {
        let db = Database::open_in_memory().unwrap();
        db.run_migrations().expect("first migration failed");
        db.run_migrations().expect("second migration (idempotent) failed");
    }

    #[test]
    fn db_insert_retrieve_prayer_settings() {
        let db = Database::open_in_memory().unwrap();
        db.run_migrations().unwrap();
        let conn = db.connection();
        conn.execute(
            "INSERT INTO prayer_settings (latitude, longitude, calculation_method, madhab, hijri_adjustment) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![21.39, 39.86, "UmmAlQura", "Shafi", 0],
        ).unwrap();
        let row: (f64, f64, String, String, i32) = conn
            .query_row(
                "SELECT latitude, longitude, calculation_method, madhab, hijri_adjustment FROM prayer_settings LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert!((row.0 - 21.39).abs() < 0.001);
        assert_eq!(row.2, "UmmAlQura");
    }

    #[test]
    fn db_insert_retrieve_event_log() {
        let db = Database::open_in_memory().unwrap();
        db.run_migrations().unwrap();
        let conn = db.connection();
        conn.execute(
            "INSERT INTO event_log (event_type, detail, occurred_at) VALUES (?1, ?2, ?3)",
            rusqlite::params!["prayer_time", "Fajr", "2024-01-15T02:40:00Z"],
        )
        .unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM event_log", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn db_insert_retrieve_widget() {
        let db = Database::open_in_memory().unwrap();
        db.run_migrations().unwrap();
        let conn = db.connection();
        conn.execute(
            "INSERT INTO widgets (id, name, widget_type, config_json, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params!["widget-1", "My Widget", "Eyecare", "{}", "2024-01-15T00:00:00Z", "2024-01-15T00:00:00Z"],
        ).unwrap();
        let name: String = conn
            .query_row(
                "SELECT name FROM widgets WHERE id = 'widget-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(name, "My Widget");
    }
}
