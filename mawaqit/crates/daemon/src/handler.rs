use std::{path::PathBuf, sync::Arc};
use chrono::NaiveDate;
use tokio::sync::Mutex;
use mawaqit_shared::{
    ipc::{DaemonCommand, DaemonEvent},
    prayer::calculate,
    types::{AppConfig, OverlayMode, OverlayProfileData},
    widget::{WidgetManifest, WidgetType},
};
use crate::{audio::AudioEngine, backup, paths, state::AppState};

pub async fn handle_command(
    cmd: DaemonCommand,
    state: Arc<AppState>,
    audio: Arc<Mutex<AudioEngine>>,
) -> DaemonEvent {
    match cmd {
        DaemonCommand::GetPrayerTimes { date } => {
            let d = match NaiveDate::parse_from_str(&date, "%Y-%m-%d") {
                Ok(d) => d,
                Err(e) => {
                    return DaemonEvent::Error {
                        message: format!("Invalid date '{}': {}", date, e),
                    }
                }
            };
            let settings = state.get_prayer_settings().await;
            match calculate(&settings, d) {
                Ok(times) => DaemonEvent::PrayerTimes(times),
                Err(e) => DaemonEvent::Error { message: e.to_string() },
            }
        }

        DaemonCommand::GetConfig => {
            let settings = state.get_prayer_settings().await;
            DaemonEvent::Config(AppConfig {
                hijri_adjustment: settings.hijri_adjustment,
                prayer_settings: settings,
            })
        }

        DaemonCommand::UpdatePrayerSettings(s) => {
            match state.update_prayer_settings(s.clone()).await {
                Ok(_) => {
                    let event = DaemonEvent::Config(AppConfig {
                        hijri_adjustment: s.hijri_adjustment,
                        prayer_settings: s,
                    });
                    let _ = state.event_tx.send(event.clone());
                    event
                }
                Err(e) => DaemonEvent::Error { message: e.to_string() },
            }
        }

        DaemonCommand::UpdateMuezzinConfig(c) => {
            let result = {
                let db = state.db.lock().await;
                let conn = db.connection();
                conn.execute(
                    "INSERT OR REPLACE INTO muezzin_config \
                     (prayer, adhan_enabled, iqamah_enabled, adhan_offset_minutes, \
                      iqamah_offset_minutes, adhan_audio_path, iqamah_audio_path) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![
                        format!("{:?}", c.prayer),
                        c.adhan_enabled as i32,
                        c.iqamah_enabled as i32,
                        c.adhan_offset_minutes,
                        c.iqamah_offset_minutes,
                        c.adhan_audio_path,
                        c.iqamah_audio_path,
                    ],
                )
            };
            let settings = state.get_prayer_settings().await;
            match result {
                Ok(_) => DaemonEvent::Config(AppConfig {
                    hijri_adjustment: settings.hijri_adjustment,
                    prayer_settings: settings,
                }),
                Err(e) => DaemonEvent::Error { message: e.to_string() },
            }
        }

        DaemonCommand::UpdateJamahTime { prayer, time } => {
            let result = {
                let db = state.db.lock().await;
                let conn = db.connection();
                conn.execute(
                    "INSERT OR REPLACE INTO jamah_times (prayer, time, updated_at) \
                     VALUES (?1, ?2, ?3)",
                    rusqlite::params![
                        format!("{:?}", prayer),
                        time,
                        chrono::Utc::now().to_rfc3339(),
                    ],
                )
            };
            let settings = state.get_prayer_settings().await;
            match result {
                Ok(_) => DaemonEvent::Config(AppConfig {
                    hijri_adjustment: settings.hijri_adjustment,
                    prayer_settings: settings,
                }),
                Err(e) => DaemonEvent::Error { message: e.to_string() },
            }
        }

        DaemonCommand::PlayAudio { path } => {
            let audio = audio.lock().await;
            match audio.play(&path) {
                Ok(_) => DaemonEvent::AudioStarted { path },
                Err(e) => DaemonEvent::Error {
                    message: format!("Audio error: {}", e),
                },
            }
        }

        DaemonCommand::StopAudio => {
            let audio = audio.lock().await;
            audio.stop();
            DaemonEvent::AudioStopped
        }

        DaemonCommand::TriggerOverlay { profile_id } => {
            let event = DaemonEvent::OverlayTrigger {
                profile_id: profile_id.clone(),
                mode: OverlayMode::Jamah,
            };
            let _ = state.event_tx.send(event);
            let settings = state.get_prayer_settings().await;
            DaemonEvent::Config(AppConfig {
                hijri_adjustment: settings.hijri_adjustment,
                prayer_settings: settings,
            })
        }

        DaemonCommand::DismissOverlay => {
            let _ = state.event_tx.send(DaemonEvent::OverlayDismiss);
            let settings = state.get_prayer_settings().await;
            DaemonEvent::Config(AppConfig {
                hijri_adjustment: settings.hijri_adjustment,
                prayer_settings: settings,
            })
        }

        DaemonCommand::Shutdown => {
            let settings = state.get_prayer_settings().await;
            DaemonEvent::Config(AppConfig {
                hijri_adjustment: settings.hijri_adjustment,
                prayer_settings: settings,
            })
        }

        DaemonCommand::GetOverlayProfile { profile_id } => {
            let result: rusqlite::Result<OverlayProfileData> = {
                let db = state.db.lock().await;
                let conn = db.connection();
                conn.query_row(
                    "SELECT id, name, overlay_mode, locked, duration_seconds, widget_ids \
                     FROM overlay_profiles WHERE id = ?1",
                    rusqlite::params![profile_id],
                    |row| {
                        let widget_ids_str: String = row.get(5)?;
                        let widget_ids: Vec<String> =
                            serde_json::from_str(&widget_ids_str).unwrap_or_default();
                        let mode_str: String = row.get(2)?;
                        let mode = match mode_str.as_str() {
                            "Jamah" => OverlayMode::Jamah,
                            "Eyecare" => OverlayMode::Eyecare,
                            "Zikr" => OverlayMode::Zikr,
                            _ => OverlayMode::Reminder,
                        };
                        Ok(OverlayProfileData {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            mode,
                            locked: row.get::<_, i32>(3)? != 0,
                            duration_seconds: row.get::<_, i64>(4)? as u64,
                            widget_ids,
                        })
                    },
                )
            };
            match result {
                Ok(profile) => DaemonEvent::OverlayProfile(profile),
                Err(e) => DaemonEvent::Error {
                    message: format!("profile not found: {}", e),
                },
            }
        }

        DaemonCommand::ExportBackup { out_path } => {
            let db_path = paths::db_path();
            let asset_dir = paths::asset_dir();
            let out = PathBuf::from(&out_path);
            match backup::export_backup(&db_path, &asset_dir, &out) {
                Ok(_) => DaemonEvent::BackupDone,
                Err(e) => DaemonEvent::Error {
                    message: format!("Export failed: {}", e),
                },
            }
        }

        DaemonCommand::ImportBackup { zip_path } => {
            let db_path = paths::db_path();
            let asset_dir = paths::asset_dir();
            let zip = PathBuf::from(&zip_path);
            match backup::import_backup(&zip, &db_path, &asset_dir) {
                Ok(_) => DaemonEvent::BackupDone,
                Err(e) => DaemonEvent::Error {
                    message: format!("Import failed: {}", e),
                },
            }
        }

        DaemonCommand::GetWidget { id } => {
            let result: rusqlite::Result<WidgetManifest> = {
                let db = state.db.lock().await;
                let conn = db.connection();
                conn.query_row(
                    "SELECT id, name, widget_type, config_json, created_at, updated_at \
                     FROM widgets WHERE id = ?1",
                    rusqlite::params![id],
                    |row| {
                        let wtype_str: String = row.get(2)?;
                        let widget_type: WidgetType =
                            serde_json::from_str(&format!("\"{}\"", wtype_str))
                                .unwrap_or(WidgetType::Blank);
                        let config_str: String = row.get(3)?;
                        let config: serde_json::Value =
                            serde_json::from_str(&config_str)
                                .unwrap_or(serde_json::Value::Null);
                        Ok(WidgetManifest {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            widget_type,
                            version: "1.0".to_string(),
                            config,
                            assets: Vec::new(),
                            created_at: row.get(4)?,
                            updated_at: row.get(5)?,
                        })
                    },
                )
            };
            match result {
                Ok(widget) => DaemonEvent::WidgetData(widget),
                Err(e) => DaemonEvent::Error {
                    message: format!("widget not found: {}", e),
                },
            }
        }
    }
}
