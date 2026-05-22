#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use chrono::{DateTime, NaiveDate, TimeZone, Utc};
    use tokio::sync::broadcast;
    use mawaqit_shared::{
        db::Database,
        ipc::{DaemonCommand, DaemonEvent, IpcMessage, IpcPayload},
        types::{CalculationMethod, Madhab, PrayerSettings},
    };
    use crate::{ipc::IpcServer, scheduler::Scheduler, state::AppState};

    fn default_settings() -> PrayerSettings {
        PrayerSettings {
            latitude: 21.3891,
            longitude: 39.8579,
            method: CalculationMethod::UmmAlQura,
            madhab: Madhab::Shafi,
            hijri_adjustment: 0,
        }
    }

    async fn make_state(settings: PrayerSettings) -> Arc<AppState> {
        let db = Database::open_in_memory().unwrap();
        db.run_migrations().unwrap();
        let (event_tx, _) = broadcast::channel(64);
        Arc::new(AppState::new(db, settings, event_tx).await)
    }

    #[tokio::test(start_paused = true)]
    async fn scheduler_fires_correct_prayer_order() {
        let state = make_state(default_settings()).await;
        let (event_tx, _rx) = broadcast::channel::<DaemonEvent>(64);

        let start_utc: DateTime<Utc> = Utc
            .from_utc_datetime(
                &NaiveDate::from_ymd_opt(2024, 1, 15)
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap(),
            );

        let state2 = state.clone();
        let tx2 = event_tx.clone();
        tokio::spawn(async move {
            let _ = Scheduler::run_day(state2, tx2, start_utc, None).await;
        });

        for _ in 0..10 {
            tokio::task::yield_now().await;
        }

        tokio::time::advance(std::time::Duration::from_secs(25 * 3600)).await;

        for _ in 0..20 {
            tokio::task::yield_now().await;
        }

        let db_guard = state.db.lock().await;
        let conn = db_guard.connection();
        let mut stmt = conn
            .prepare(
                "SELECT detail FROM event_log \
                 WHERE event_type = 'prayer_time' ORDER BY id",
            )
            .unwrap();
        let entries: Vec<Option<String>> = stmt
            .query_map([], |r| r.get(0))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();

        let expected: Vec<Option<String>> = vec![
            Some("Fajr".into()),
            Some("Dhuhr".into()),
            Some("Asr".into()),
            Some("Maghrib".into()),
            Some("Isha".into()),
        ];
        assert_eq!(entries, expected, "prayers must fire Fajr→Dhuhr→Asr→Maghrib→Isha");
    }

    #[test]
    #[ignore = "Replit sandbox has no audio output device; run on a machine with ALSA/PulseAudio"]
    fn audio_play_stop() {
        use crate::audio::AudioEngine;
        use rodio::source::SineWave;
        use rodio::{OutputStream, Sink, Source};
        use std::time::Duration;

        let engine = AudioEngine::new().expect("audio engine should initialise");

        let (_stream, handle) = OutputStream::try_default().expect("need output device");
        let sink = Sink::try_new(&handle).unwrap();
        sink.append(SineWave::new(440.0).take_duration(Duration::from_millis(500)));
        assert!(!sink.empty(), "sink should have content");
        sink.stop();
        assert!(sink.empty(), "sink should be empty after stop");
        drop(_stream);

        engine.stop();
        assert!(!engine.is_playing());
    }

    #[tokio::test]
    async fn ipc_roundtrip() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::UnixStream;

        let state = make_state(default_settings()).await;

        use std::sync::atomic::{AtomicU32, Ordering};
        static CTR: AtomicU32 = AtomicU32::new(0);
        let n = CTR.fetch_add(1, Ordering::Relaxed);
        let path = format!("/tmp/mawaqit_ipc_test_{}.sock", n);

        let server = IpcServer::new_at(&path).await.unwrap();

        let state2 = state.clone();
        tokio::spawn(async move {
            let _ = server.run(state2).await;
        });

        tokio::time::sleep(std::time::Duration::from_millis(20)).await;

        let mut client = UnixStream::connect(&path).await.unwrap();

        let sent_id = "test-msg-1".to_string();
        let cmd_msg = IpcMessage {
            id: sent_id.clone(),
            payload: IpcPayload::Command(DaemonCommand::GetConfig),
        };
        let bytes = rmp_serde::to_vec(&cmd_msg).unwrap();
        let len = (bytes.len() as u32).to_be_bytes();
        client.write_all(&len).await.unwrap();
        client.write_all(&bytes).await.unwrap();

        let mut len_buf = [0u8; 4];
        client.read_exact(&mut len_buf).await.unwrap();
        let resp_len = u32::from_be_bytes(len_buf) as usize;
        let mut resp_buf = vec![0u8; resp_len];
        client.read_exact(&mut resp_buf).await.unwrap();

        let resp: IpcMessage = rmp_serde::from_slice(&resp_buf).unwrap();

        assert_eq!(resp.id, sent_id);

        match resp.payload {
            IpcPayload::Event(DaemonEvent::Config(_)) => {}
            other => panic!("expected DaemonEvent::Config, got {:?}", other),
        }

        let _ = std::fs::remove_file(&path);
    }

    #[tokio::test]
    async fn state_log_event() {
        let state = make_state(default_settings()).await;

        state.log_event("prayer_time", Some("Fajr")).await.unwrap();
        state.log_event("adhan_played", None).await.unwrap();
        state
            .log_error("warn", "audio device unavailable", Some("audio::play"))
            .await
            .unwrap();

        let db = state.db.lock().await;
        let conn = db.connection();

        let event_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM event_log", [], |r| r.get(0))
            .unwrap();
        assert_eq!(event_count, 2, "two event_log rows expected");

        let error_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM error_log", [], |r| r.get(0))
            .unwrap();
        assert_eq!(error_count, 1, "one error_log row expected");

        let (etype, detail): (String, Option<String>) = conn
            .query_row(
                "SELECT event_type, detail FROM event_log ORDER BY id LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(etype, "prayer_time");
        assert_eq!(detail.as_deref(), Some("Fajr"));

        let (level, msg, ctx): (String, String, Option<String>) = conn
            .query_row(
                "SELECT level, message, context FROM error_log LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(level, "warn");
        assert_eq!(msg, "audio device unavailable");
        assert_eq!(ctx.as_deref(), Some("audio::play"));
    }
}
