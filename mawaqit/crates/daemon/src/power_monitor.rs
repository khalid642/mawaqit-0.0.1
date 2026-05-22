use std::sync::Arc;
use crate::overlay_dispatcher::OverlayDispatcher;
use crate::state::AppState;

pub struct PowerMonitor;

#[zbus::proxy(
    interface = "org.freedesktop.login1.Manager",
    default_service = "org.freedesktop.login1",
    default_path = "/org/freedesktop/login1"
)]
trait Login1Manager {
    #[zbus(signal)]
    fn prepare_for_sleep(&self, start: bool) -> zbus::Result<()>;
}

impl PowerMonitor {
    pub async fn run(
        state: Arc<AppState>,
        dispatcher: Arc<OverlayDispatcher>,
    ) -> anyhow::Result<()> {
        let connection = match zbus::Connection::system().await {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!(
                    "PowerMonitor: cannot connect to D-Bus system bus: {}. \
                     Power-on triggers disabled.",
                    e
                );
                return Ok(());
            }
        };

        let proxy = match Login1ManagerProxy::new(&connection).await {
            Ok(p) => p,
            Err(e) => {
                tracing::warn!(
                    "PowerMonitor: cannot create login1 proxy: {}. \
                     Power-on triggers disabled.",
                    e
                );
                return Ok(());
            }
        };

        let mut stream = match proxy.receive_prepare_for_sleep().await {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!(
                    "PowerMonitor: cannot subscribe to PrepareForSleep: {}. \
                     Power-on triggers disabled.",
                    e
                );
                return Ok(());
            }
        };

        use futures_util::StreamExt;
        while let Some(signal) = stream.next().await {
            if let Ok(args) = signal.args() {
                if !args.start() {
                    tracing::info!("PowerMonitor: system resuming from sleep");
                    if let Err(e) = trigger_power_on_reminders(&state, &dispatcher).await {
                        tracing::error!("PowerMonitor trigger error: {}", e);
                    }
                }
            }
        }

        Ok(())
    }
}

async fn trigger_power_on_reminders(
    state: &AppState,
    dispatcher: &OverlayDispatcher,
) -> anyhow::Result<()> {
    let profile_ids: Vec<String> = {
        let db = state.db.lock().await;
        let conn = db.connection();
        let mut stmt = conn.prepare(
            "SELECT overlay_profile_id FROM schedules \
             WHERE trigger_type = 'on_power_on' AND enabled = 1",
        )?;
        let x = match stmt.query_map([], |r| r.get(0)) {
            Ok(rows) => rows.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        };
        x
    };

    for pid in profile_ids {
        tracing::info!("PowerMonitor: triggering reminder profile={}", pid);
        dispatcher.trigger_reminder_mode(&pid).await?;
    }
    Ok(())
}
