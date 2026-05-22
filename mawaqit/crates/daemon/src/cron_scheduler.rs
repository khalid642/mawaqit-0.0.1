use std::str::FromStr;
use std::sync::Arc;
use chrono::Utc;
use cron::Schedule;
use mawaqit_shared::ipc::DaemonEvent;
use crate::overlay_dispatcher::OverlayDispatcher;
use crate::state::AppState;

pub struct CronScheduler;

impl CronScheduler {
    pub async fn run(
        state: Arc<AppState>,
        dispatcher: Arc<OverlayDispatcher>,
    ) -> anyhow::Result<()> {
        loop {
            let schedules = load_cron_schedules(&state).await;

            if schedules.is_empty() {
                tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                continue;
            }

            let now = Utc::now();
            let earliest = schedules
                .iter()
                .filter_map(|(profile_id, expr)| {
                    let schedule = Schedule::from_str(expr).ok()?;
                    let next = schedule.upcoming(Utc).next()?;
                    if next > now {
                        Some((profile_id.clone(), next))
                    } else {
                        None
                    }
                })
                .min_by_key(|(_, t)| *t);

            let (profile_id, fire_time) = match earliest {
                Some(e) => e,
                None => {
                    tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                    continue;
                }
            };

            let duration = (fire_time - Utc::now())
                .to_std()
                .unwrap_or(std::time::Duration::from_secs(1));

            let mut config_rx = state.event_tx.subscribe();

            let changed = tokio::select! {
                _ = tokio::time::sleep(duration) => false,
                _ = wait_for_config_change(&mut config_rx) => true,
            };

            if !changed {
                let mode_str = get_profile_mode_str(&state, &profile_id).await;
                match mode_str.as_deref() {
                    Some("Reminder") => {
                        dispatcher.trigger_reminder_mode(&profile_id).await.ok();
                    }
                    _ => {
                        dispatcher.trigger_zikr_mode(&profile_id).await.ok();
                    }
                }
                tracing::info!("CronScheduler fired for profile={}", profile_id);
            }
        }
    }
}

async fn load_cron_schedules(state: &AppState) -> Vec<(String, String)> {
    let db = state.db.lock().await;
    let conn = db.connection();
    let mut stmt = match conn.prepare(
        "SELECT overlay_profile_id, trigger_value FROM schedules \
         WHERE trigger_type = 'cron_schedule' AND enabled = 1 \
         AND trigger_value IS NOT NULL",
    ) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };
    let x = match stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    }) {
        Ok(rows) => rows.filter_map(|r| r.ok()).collect(),
        Err(_) => Vec::new(),
    };
    x
}

async fn get_profile_mode_str(state: &AppState, profile_id: &str) -> Option<String> {
    let db = state.db.lock().await;
    let conn = db.connection();
    conn.query_row(
        "SELECT overlay_mode FROM overlay_profiles WHERE id = ?1",
        rusqlite::params![profile_id],
        |r| r.get(0),
    )
    .ok()
}

async fn wait_for_config_change(rx: &mut tokio::sync::broadcast::Receiver<DaemonEvent>) {
    loop {
        match rx.recv().await {
            Ok(DaemonEvent::Config(_)) => return,
            Ok(_) => continue,
            Err(_) => return,
        }
    }
}
