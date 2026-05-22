#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use chrono::{NaiveDate, TimeZone, Utc};
    use tokio::sync::broadcast;
    use mawaqit_shared::{
        db::Database,
        ipc::DaemonEvent,
        types::{CalculationMethod, Madhab, OverlayMode, PrayerSettings},
    };
    use crate::{
        cron_scheduler::CronScheduler,
        eyecare_timer::EyecareTimer,
        overlay_dispatcher::OverlayDispatcher,
        scheduler::Scheduler,
        state::AppState,
    };

    fn default_settings() -> PrayerSettings {
        PrayerSettings {
            latitude: 21.3891,
            longitude: 39.8579,
            method: CalculationMethod::UmmAlQura,
            madhab: Madhab::Shafi,
            hijri_adjustment: 0,
        }
    }

    async fn make_state() -> Arc<AppState> {
        let db = Database::open_in_memory().unwrap();
        db.run_migrations().unwrap();
        let (event_tx, _) = broadcast::channel(128);
        Arc::new(AppState::new(db, default_settings(), event_tx).await)
    }

    #[tokio::test]
    async fn autofire_chain_fires_in_order() {
        let state = make_state().await;

        {
            let db = state.db.lock().await;
            let conn = db.connection();
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO overlay_profiles \
                 (id, name, overlay_mode, locked, duration_seconds, widget_ids, \
                  created_at, updated_at) \
                 VALUES ('profile-a', 'Profile A', 'Zikr', 1, 60, '[]', ?1, ?1)",
                rusqlite::params![now],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO overlay_profiles \
                 (id, name, overlay_mode, locked, duration_seconds, widget_ids, \
                  created_at, updated_at) \
                 VALUES ('profile-b', 'Profile B', 'Reminder', 1, 60, '[]', ?1, ?1)",
                rusqlite::params![now],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO schedules \
                 (id, overlay_profile_id, trigger_type, trigger_value, enabled, created_at) \
                 VALUES ('sched-1', 'profile-b', 'autofire', 'profile-a', 1, ?1)",
                rusqlite::params![now],
            )
            .unwrap();
        }

        let dispatcher =
            Arc::new(OverlayDispatcher::new(state.clone(), state.event_tx.clone()));
        let mut rx = state.event_tx.subscribe();

        dispatcher
            .on_mode_ended(OverlayMode::Zikr, "profile-a")
            .await
            .unwrap();

        let mut found_b = false;
        while let Ok(event) = rx.try_recv() {
            if let DaemonEvent::OverlayTrigger { profile_id, .. } = event {
                if profile_id == "profile-b" {
                    found_b = true;
                }
            }
        }
        assert!(found_b, "autofire should trigger profile-b after profile-a ends");
    }

    #[tokio::test(start_paused = true)]
    async fn eyecare_timer_fires_on_interval() {
        let state = make_state().await;

        {
            let db = state.db.lock().await;
            let conn = db.connection();
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT OR REPLACE INTO config (key, value, updated_at) \
                 VALUES ('eyecare_interval_minutes', '1', ?1)",
                rusqlite::params![now],
            )
            .unwrap();
        }

        let dispatcher =
            Arc::new(OverlayDispatcher::new(state.clone(), state.event_tx.clone()));
        let mut rx = state.event_tx.subscribe();

        tokio::spawn(EyecareTimer::run(state.clone(), dispatcher));

        tokio::task::yield_now().await;
        tokio::time::advance(std::time::Duration::from_secs(61)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        tokio::time::advance(std::time::Duration::from_secs(61)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }

        let mut trigger_count = 0;
        while let Ok(event) = rx.try_recv() {
            if matches!(event, DaemonEvent::OverlayTrigger { .. }) {
                trigger_count += 1;
            }
        }
        assert!(
            trigger_count >= 2,
            "expected at least 2 eyecare triggers, got {}",
            trigger_count
        );
    }

    #[tokio::test(start_paused = true)]
    async fn cron_schedule_fires() {
        let state = make_state().await;

        {
            let db = state.db.lock().await;
            let conn = db.connection();
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO overlay_profiles \
                 (id, name, overlay_mode, locked, duration_seconds, widget_ids, \
                  created_at, updated_at) \
                 VALUES ('zikr-profile', 'Test Zikr', 'Zikr', 0, 60, '[]', ?1, ?1)",
                rusqlite::params![now],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO schedules \
                 (id, overlay_profile_id, trigger_type, trigger_value, enabled, created_at) \
                 VALUES ('cron-1', 'zikr-profile', 'cron_schedule', '0 * * * * *', 1, ?1)",
                rusqlite::params![now],
            )
            .unwrap();
        }

        let dispatcher =
            Arc::new(OverlayDispatcher::new(state.clone(), state.event_tx.clone()));
        let mut rx = state.event_tx.subscribe();

        tokio::spawn(CronScheduler::run(state.clone(), dispatcher));

        tokio::task::yield_now().await;
        tokio::time::advance(std::time::Duration::from_secs(61)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }

        let mut fired = false;
        while let Ok(event) = rx.try_recv() {
            if matches!(event, DaemonEvent::OverlayTrigger { .. }) {
                fired = true;
            }
        }
        assert!(fired, "cron schedule should have fired at least once");
    }

    #[tokio::test(start_paused = true)]
    async fn jamah_mode_after_prayer() {
        let state = make_state().await;
        let (event_tx, _) = broadcast::channel::<DaemonEvent>(64);

        {
            let db = state.db.lock().await;
            let conn = db.connection();
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO jamah_times (prayer, time, updated_at) \
                 VALUES ('Dhuhr', '12:27', ?1)",
                rusqlite::params![now],
            )
            .unwrap();
        }

        let dispatcher =
            Arc::new(OverlayDispatcher::new(state.clone(), state.event_tx.clone()));
        let mut rx = state.event_tx.subscribe();

        let start_utc: chrono::DateTime<Utc> = Utc.from_utc_datetime(
            &NaiveDate::from_ymd_opt(2024, 1, 15)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap(),
        );

        let state2 = state.clone();
        let tx2 = event_tx.clone();
        let disp2 = dispatcher.clone();
        tokio::spawn(async move {
            let _ = Scheduler::run_day(state2, tx2, start_utc, Some(disp2)).await;
        });

        for _ in 0..10 {
            tokio::task::yield_now().await;
        }

        tokio::time::advance(std::time::Duration::from_secs(12 * 3600 + 18 * 60)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }

        tokio::time::advance(std::time::Duration::from_secs(10 * 60 + 30)).await;
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }

        let mut jamah_triggered = false;
        while let Ok(event) = rx.try_recv() {
            if let DaemonEvent::OverlayTrigger {
                mode: OverlayMode::Jamah,
                ..
            } = event
            {
                jamah_triggered = true;
            }
        }
        assert!(
            jamah_triggered,
            "Jamah overlay should be triggered after Dhuhr Jamah time"
        );
    }
}
