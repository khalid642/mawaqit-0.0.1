use std::sync::Arc;
use chrono::{DateTime, NaiveTime, Utc};
use tokio::sync::broadcast;
use mawaqit_shared::{
    ipc::DaemonEvent,
    prayer::calculate,
    types::Prayer,
};
use crate::overlay_dispatcher::OverlayDispatcher;
use crate::state::AppState;

pub struct Scheduler;

impl Scheduler {
    pub async fn run(
        state: Arc<AppState>,
        event_tx: broadcast::Sender<DaemonEvent>,
        dispatcher: Option<Arc<OverlayDispatcher>>,
    ) -> anyhow::Result<()> {
        loop {
            let now_utc = Utc::now();
            Self::run_day(state.clone(), event_tx.clone(), now_utc, dispatcher.clone()).await?;

            let now = Utc::now();
            let tomorrow = now.date_naive().succ_opt().unwrap_or(now.date_naive());
            let next_day_utc = tomorrow
                .and_time(NaiveTime::from_hms_opt(0, 2, 0).unwrap_or(NaiveTime::MIN))
                .and_utc();
            let sleep_dur = (next_day_utc - Utc::now())
                .to_std()
                .unwrap_or(std::time::Duration::from_secs(120));
            tokio::time::sleep(sleep_dur).await;
        }
    }

    pub(crate) async fn run_day(
        state: Arc<AppState>,
        event_tx: broadcast::Sender<DaemonEvent>,
        start_utc: DateTime<Utc>,
        dispatcher: Option<Arc<OverlayDispatcher>>,
    ) -> anyhow::Result<()> {
        let base_instant = tokio::time::Instant::now();
        let today = start_utc.date_naive();

        let settings = state.get_prayer_settings().await;
        let times = match calculate(&settings, today) {
            Ok(t) => t,
            Err(e) => {
                tracing::error!("Prayer calculation error: {}", e);
                let _ = state.log_error("error", &e.to_string(), Some("scheduler")).await;
                return Ok(());
            }
        };

        let prayer_list = vec![
            (times.fajr, Prayer::Fajr),
            (times.dhuhr, Prayer::Dhuhr),
            (times.asr, Prayer::Asr),
            (times.maghrib, Prayer::Maghrib),
            (times.isha, Prayer::Isha),
        ];

        let mut settings_rx = event_tx.subscribe();

        for (naive_utc, prayer) in &prayer_list {
            let prayer_utc = today.and_time(*naive_utc).and_utc();
            if prayer_utc <= start_utc {
                continue;
            }

            let duration = (prayer_utc - start_utc)
                .to_std()
                .unwrap_or(std::time::Duration::ZERO);
            let target = base_instant + duration;

            let recalculate = tokio::select! {
                _ = tokio::time::sleep_until(target) => {
                    let _ = event_tx.send(DaemonEvent::PrayerTimes(times.clone()));
                    let _ = state
                        .log_event("prayer_time", Some(&format!("{:?}", prayer)))
                        .await;
                    tracing::info!("Prayer time fired: {:?}", prayer);

                    if let Some(ref disp) = dispatcher {
                        let disp_clone = Arc::clone(disp);
                        let state_clone = state.clone();
                        let prayer_clone = prayer.clone();
                        tokio::spawn(async move {
                            if let Some(jamah_t) =
                                get_jamah_time(&state_clone, &prayer_clone).await
                            {
                                let jamah_utc = today.and_time(jamah_t).and_utc();
                                let now_utc = Utc::now();
                                if jamah_utc > now_utc {
                                    let dur = (jamah_utc - now_utc)
                                        .to_std()
                                        .unwrap_or(std::time::Duration::ZERO);
                                    tokio::time::sleep(dur).await;
                                }
                                if let Err(e) =
                                    disp_clone.trigger_jamah_mode(prayer_clone).await
                                {
                                    tracing::error!("Jamah trigger error: {}", e);
                                }
                            }
                        });
                    }

                    false
                }
                _ = wait_for_config_change(&mut settings_rx) => {
                    tracing::info!("Settings changed mid-day — recalculating");
                    true
                }
            };

            if recalculate {
                return Ok(());
            }
        }

        Ok(())
    }
}

async fn get_jamah_time(state: &AppState, prayer: &Prayer) -> Option<NaiveTime> {
    let prayer_str = format!("{:?}", prayer);
    let db = state.db.lock().await;
    let conn = db.connection();
    let time_str: String = conn
        .query_row(
            "SELECT time FROM jamah_times WHERE prayer = ?1",
            rusqlite::params![prayer_str],
            |r| r.get(0),
        )
        .ok()?;
    NaiveTime::parse_from_str(&time_str, "%H:%M").ok()
}

async fn wait_for_config_change(rx: &mut broadcast::Receiver<DaemonEvent>) {
    loop {
        match rx.recv().await {
            Ok(DaemonEvent::Config(_)) => return,
            Ok(_) => continue,
            Err(_) => return,
        }
    }
}
