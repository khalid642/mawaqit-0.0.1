mod audio;
mod backup;
mod cron_scheduler;
mod eyecare_timer;
mod handler;
mod ipc;
mod log_rotation;
mod overlay_dispatcher;
mod paths;
mod power_monitor;
mod scheduler;
mod state;

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod overlay_tests;
#[cfg(test)]
mod tests;

use std::sync::Arc;
use anyhow::Context;
use signal_hook::consts::{SIGINT, SIGTERM};
use signal_hook_tokio::Signals;
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use mawaqit_shared::{
    db::Database,
    ipc::DaemonEvent,
    types::{CalculationMethod, Madhab, PrayerSettings},
};
use crate::{
    cron_scheduler::CronScheduler,
    eyecare_timer::EyecareTimer,
    ipc::IpcServer,
    overlay_dispatcher::OverlayDispatcher,
    power_monitor::PowerMonitor,
    scheduler::Scheduler,
    state::AppState,
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let db_path = paths::db_path();
    tracing::info!("Opening database at {}", db_path.display());

    let db = Database::open(&db_path)
        .with_context(|| format!("opening database at {}", db_path.display()))?;
    db.run_migrations().context("running migrations")?;

    let settings = load_settings_from_db(&db).unwrap_or_else(|| {
        tracing::info!("No saved settings — using defaults (Mecca, UmmAlQura)");
        PrayerSettings {
            latitude: 21.3891,
            longitude: 39.8579,
            method: CalculationMethod::UmmAlQura,
            madhab: Madhab::Shafi,
            hijri_adjustment: 0,
        }
    });

    let (event_tx, _) = broadcast::channel::<DaemonEvent>(128);
    let state = Arc::new(AppState::new(db, settings, event_tx.clone()).await);

    let dispatcher = Arc::new(OverlayDispatcher::new(state.clone(), event_tx.clone()));

    let ipc_server = IpcServer::new().await.context("creating IPC server")?;

    let state_ipc = state.clone();
    let ipc_task = tokio::spawn(async move {
        if let Err(e) = ipc_server.run(state_ipc).await {
            tracing::error!("IPC server error: {}", e);
        }
    });

    let state_sched = state.clone();
    let tx_sched = event_tx.clone();
    let disp_sched = dispatcher.clone();
    let scheduler_task = tokio::spawn(async move {
        if let Err(e) = Scheduler::run(state_sched, tx_sched, Some(disp_sched)).await {
            tracing::error!("Scheduler error: {}", e);
        }
    });

    let state_eyecare = state.clone();
    let disp_eyecare = dispatcher.clone();
    let eyecare_task = tokio::spawn(async move {
        if let Err(e) = EyecareTimer::run(state_eyecare, disp_eyecare).await {
            tracing::error!("EyecareTimer error: {}", e);
        }
    });

    let state_power = state.clone();
    let disp_power = dispatcher.clone();
    let power_task = tokio::spawn(async move {
        if let Err(e) = PowerMonitor::run(state_power, disp_power).await {
            tracing::error!("PowerMonitor error: {}", e);
        }
    });

    let state_cron = state.clone();
    let disp_cron = dispatcher.clone();
    let cron_task = tokio::spawn(async move {
        if let Err(e) = CronScheduler::run(state_cron, disp_cron).await {
            tracing::error!("CronScheduler error: {}", e);
        }
    });

    let db_rotation = state.db.clone();
    let rotation_task = tokio::spawn(async move {
        log_rotation::run_log_rotation_loop(db_rotation).await;
    });

    let audio_task = tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });

    let mut signals = Signals::new([SIGTERM, SIGINT]).context("registering signal handlers")?;
    if let Some(sig) = signals.next().await {
        tracing::info!("Received signal {} — shutting down", sig);
    }

    ipc_task.abort();
    scheduler_task.abort();
    eyecare_task.abort();
    power_task.abort();
    cron_task.abort();
    rotation_task.abort();
    audio_task.abort();

    tracing::info!("mawaqit-daemon stopped");
    Ok(())
}

fn load_settings_from_db(db: &Database) -> Option<PrayerSettings> {
    use state::{madhab_from_str, method_from_str};
    db.connection()
        .query_row(
            "SELECT latitude, longitude, calculation_method, madhab, hijri_adjustment \
             FROM prayer_settings LIMIT 1",
            [],
            |row| {
                Ok(PrayerSettings {
                    latitude: row.get(0)?,
                    longitude: row.get(1)?,
                    method: method_from_str(&row.get::<_, String>(2)?),
                    madhab: madhab_from_str(&row.get::<_, String>(3)?),
                    hijri_adjustment: row.get(4)?,
                })
            },
        )
        .ok()
}
