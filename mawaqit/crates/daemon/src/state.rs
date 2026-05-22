use std::sync::Arc;
use tokio::sync::{broadcast, Mutex, RwLock};
use mawaqit_shared::{db::Database, ipc::DaemonEvent, types::PrayerSettings};
use crate::audio::AudioEngine;

pub struct AppState {
    pub db: Arc<Mutex<Database>>,
    pub prayer_settings: Arc<RwLock<PrayerSettings>>,
    pub event_tx: broadcast::Sender<DaemonEvent>,
    pub audio: Arc<Mutex<AudioEngine>>,
}

impl AppState {
    pub async fn new(
        db: Database,
        settings: PrayerSettings,
        event_tx: broadcast::Sender<DaemonEvent>,
    ) -> Self {
        let audio = AudioEngine::new().unwrap_or_default();
        Self {
            db: Arc::new(Mutex::new(db)),
            prayer_settings: Arc::new(RwLock::new(settings)),
            event_tx,
            audio: Arc::new(Mutex::new(audio)),
        }
    }

    pub async fn get_prayer_settings(&self) -> PrayerSettings {
        self.prayer_settings.read().await.clone()
    }

    pub async fn update_prayer_settings(&self, settings: PrayerSettings) -> anyhow::Result<()> {
        {
            let db = self.db.lock().await;
            let conn = db.connection();
            conn.execute("DELETE FROM prayer_settings", [])?;
            conn.execute(
                "INSERT INTO prayer_settings \
                 (latitude, longitude, calculation_method, madhab, hijri_adjustment) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    settings.latitude,
                    settings.longitude,
                    method_to_str(&settings.method),
                    madhab_to_str(&settings.madhab),
                    settings.hijri_adjustment,
                ],
            )?;
        }
        *self.prayer_settings.write().await = settings;
        Ok(())
    }

    pub async fn log_event(
        &self,
        event_type: &str,
        detail: Option<&str>,
    ) -> anyhow::Result<()> {
        let db = self.db.lock().await;
        let conn = db.connection();
        conn.execute(
            "INSERT INTO event_log (event_type, detail, occurred_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![event_type, detail, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }

    pub async fn log_error(
        &self,
        level: &str,
        message: &str,
        context: Option<&str>,
    ) -> anyhow::Result<()> {
        let db = self.db.lock().await;
        let conn = db.connection();
        conn.execute(
            "INSERT INTO error_log (level, message, context, occurred_at) \
             VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![level, message, context, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    }
}

pub fn method_to_str(method: &mawaqit_shared::types::CalculationMethod) -> String {
    serde_json::to_string(method)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}

pub fn madhab_to_str(madhab: &mawaqit_shared::types::Madhab) -> String {
    serde_json::to_string(madhab)
        .unwrap_or_default()
        .trim_matches('"')
        .to_string()
}

pub fn method_from_str(s: &str) -> mawaqit_shared::types::CalculationMethod {
    serde_json::from_str(&format!("\"{}\"", s))
        .unwrap_or(mawaqit_shared::types::CalculationMethod::MuslimWorldLeague)
}

pub fn madhab_from_str(s: &str) -> mawaqit_shared::types::Madhab {
    serde_json::from_str(&format!("\"{}\"", s))
        .unwrap_or(mawaqit_shared::types::Madhab::Shafi)
}
