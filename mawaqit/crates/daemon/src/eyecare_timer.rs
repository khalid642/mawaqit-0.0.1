use std::sync::Arc;
use mawaqit_shared::ipc::DaemonEvent;
use crate::overlay_dispatcher::OverlayDispatcher;
use crate::state::AppState;

pub struct EyecareTimer;

impl EyecareTimer {
    pub async fn run(
        state: Arc<AppState>,
        dispatcher: Arc<OverlayDispatcher>,
    ) -> anyhow::Result<()> {
        loop {
            let interval = get_eyecare_interval(&state).await;
            let mut config_rx = state.event_tx.subscribe();

            let changed = tokio::select! {
                _ = tokio::time::sleep(interval) => false,
                _ = wait_for_config_change(&mut config_rx) => true,
            };

            if !changed {
                if let Err(e) = dispatcher.trigger_eyecare_mode().await {
                    tracing::error!("EyecareTimer trigger error: {}", e);
                }
            }
        }
    }
}

async fn get_eyecare_interval(state: &AppState) -> std::time::Duration {
    let db = state.db.lock().await;
    let conn = db.connection();
    let minutes: i64 = conn
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM config \
             WHERE key = 'eyecare_interval_minutes'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(20);
    std::time::Duration::from_secs(minutes.max(1) as u64 * 60)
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
