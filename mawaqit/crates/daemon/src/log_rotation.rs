use std::sync::Arc;
use tokio::sync::Mutex;
use mawaqit_shared::db::Database;

pub async fn rotate_logs(db: Arc<Mutex<Database>>) -> anyhow::Result<()> {
    let guard = db.lock().await;
    let conn = guard.connection();
    conn.execute(
        "DELETE FROM event_log WHERE occurred_at < datetime('now', '-30 days')",
        [],
    )?;
    conn.execute(
        "DELETE FROM error_log WHERE occurred_at < datetime('now', '-90 days')",
        [],
    )?;
    tracing::debug!("Log rotation complete");
    Ok(())
}

pub async fn run_log_rotation_loop(db: Arc<Mutex<Database>>) {
    if let Err(e) = rotate_logs(db.clone()).await {
        tracing::warn!("Initial log rotation failed: {}", e);
    }
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
        if let Err(e) = rotate_logs(db.clone()).await {
            tracing::warn!("Log rotation failed: {}", e);
        }
    }
}
