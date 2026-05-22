use std::sync::Arc;
use tokio::sync::broadcast;
use mawaqit_shared::{
    ipc::DaemonEvent,
    types::{OverlayMode, Prayer},
};
use crate::state::AppState;

pub struct OverlayDispatcher {
    pub state: Arc<AppState>,
    pub event_tx: broadcast::Sender<DaemonEvent>,
}

impl OverlayDispatcher {
    pub fn new(state: Arc<AppState>, event_tx: broadcast::Sender<DaemonEvent>) -> Self {
        Self { state, event_tx }
    }

    pub async fn trigger_jamah_mode(&self, prayer: Prayer) -> anyhow::Result<()> {
        let profile_id = self
            .find_profile_id_for_mode("Jamah")
            .await
            .unwrap_or_else(|| "default-jamah".to_string());
        tracing::info!("Triggering Jamah overlay for {:?}, profile={}", prayer, profile_id);
        let _ = self.event_tx.send(DaemonEvent::OverlayTrigger {
            profile_id: profile_id.clone(),
            mode: OverlayMode::Jamah,
        });
        self.state
            .log_event("overlay_trigger", Some(&format!("Jamah/{:?}", prayer)))
            .await?;
        Ok(())
    }

    pub async fn trigger_eyecare_mode(&self) -> anyhow::Result<()> {
        let profile_id = self
            .find_profile_id_for_mode("Eyecare")
            .await
            .unwrap_or_else(|| "default-eyecare".to_string());
        tracing::info!("Triggering Eyecare overlay, profile={}", profile_id);
        let _ = self.event_tx.send(DaemonEvent::OverlayTrigger {
            profile_id: profile_id.clone(),
            mode: OverlayMode::Eyecare,
        });
        self.state.log_event("overlay_trigger", Some("Eyecare")).await?;
        Ok(())
    }

    pub async fn trigger_zikr_mode(&self, profile_id: &str) -> anyhow::Result<()> {
        tracing::info!("Triggering Zikr overlay, profile={}", profile_id);
        let _ = self.event_tx.send(DaemonEvent::OverlayTrigger {
            profile_id: profile_id.to_string(),
            mode: OverlayMode::Zikr,
        });
        self.state
            .log_event("overlay_trigger", Some(&format!("Zikr/{}", profile_id)))
            .await?;
        Ok(())
    }

    pub async fn trigger_reminder_mode(&self, profile_id: &str) -> anyhow::Result<()> {
        tracing::info!("Triggering Reminder overlay, profile={}", profile_id);
        let _ = self.event_tx.send(DaemonEvent::OverlayTrigger {
            profile_id: profile_id.to_string(),
            mode: OverlayMode::Reminder,
        });
        self.state
            .log_event("overlay_trigger", Some(&format!("Reminder/{}", profile_id)))
            .await?;
        Ok(())
    }

    #[allow(dead_code)]
    pub async fn on_mode_ended(
        &self,
        mode: OverlayMode,
        profile_id: &str,
    ) -> anyhow::Result<()> {
        tracing::info!("Mode ended: {:?} profile={}", mode, profile_id);
        self.state
            .log_event("overlay_dismissed", Some(profile_id))
            .await?;

        let next_profiles: Vec<String> = {
            let db = self.state.db.lock().await;
            let conn = db.connection();
            let mut stmt = conn.prepare(
                "SELECT overlay_profile_id FROM schedules \
                 WHERE trigger_type = 'autofire' AND trigger_value = ?1 AND enabled = 1 \
                 ORDER BY created_at",
            )?;
            let x = match stmt.query_map(rusqlite::params![profile_id], |r| r.get(0)) {
                Ok(rows) => rows.filter_map(|r| r.ok()).collect(),
                Err(_) => Vec::new(),
            };
            x
        };

        for next_pid in next_profiles {
            let next_mode = self
                .get_profile_mode(&next_pid)
                .await
                .unwrap_or(OverlayMode::Reminder);
            tracing::info!(
                "Autofire: triggering profile={} mode={:?}",
                next_pid,
                next_mode
            );
            let _ = self.event_tx.send(DaemonEvent::OverlayTrigger {
                profile_id: next_pid.clone(),
                mode: next_mode,
            });
            self.state
                .log_event("autofire_trigger", Some(&next_pid))
                .await?;
        }

        Ok(())
    }

    async fn find_profile_id_for_mode(&self, mode: &str) -> Option<String> {
        let db = self.state.db.lock().await;
        let conn = db.connection();
        conn.query_row(
            "SELECT id FROM overlay_profiles WHERE overlay_mode = ?1 LIMIT 1",
            rusqlite::params![mode],
            |r| r.get(0),
        )
        .ok()
    }

    #[allow(dead_code)]
    pub async fn get_profile_mode(&self, profile_id: &str) -> Option<OverlayMode> {
        let db = self.state.db.lock().await;
        let conn = db.connection();
        let mode_str: String = conn
            .query_row(
                "SELECT overlay_mode FROM overlay_profiles WHERE id = ?1",
                rusqlite::params![profile_id],
                |r| r.get(0),
            )
            .ok()?;
        match mode_str.as_str() {
            "Jamah" => Some(OverlayMode::Jamah),
            "Eyecare" => Some(OverlayMode::Eyecare),
            "Zikr" => Some(OverlayMode::Zikr),
            "Reminder" => Some(OverlayMode::Reminder),
            _ => None,
        }
    }
}
