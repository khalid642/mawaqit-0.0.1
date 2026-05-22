use serde::{Deserialize, Serialize};

use crate::types::{
    AppConfig, DailyPrayerTimes, MuezzinConfig, OverlayMode, OverlayProfileData, Prayer,
    PrayerSettings,
};
use crate::widget::WidgetManifest;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DaemonCommand {
    GetPrayerTimes { date: String },
    GetConfig,
    UpdatePrayerSettings(PrayerSettings),
    UpdateMuezzinConfig(MuezzinConfig),
    UpdateJamahTime { prayer: Prayer, time: String },
    PlayAudio { path: String },
    StopAudio,
    TriggerOverlay { profile_id: String },
    DismissOverlay,
    Shutdown,
    GetOverlayProfile { profile_id: String },
    GetWidget { id: String },
    ExportBackup { out_path: String },
    ImportBackup { zip_path: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DaemonEvent {
    PrayerTimes(DailyPrayerTimes),
    Config(AppConfig),
    OverlayTrigger { profile_id: String, mode: OverlayMode },
    OverlayDismiss,
    AudioStarted { path: String },
    AudioStopped,
    Error { message: String },
    OverlayProfile(OverlayProfileData),
    WidgetData(WidgetManifest),
    BackupDone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcMessage {
    pub id: String,
    pub payload: IpcPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpcPayload {
    Command(DaemonCommand),
    Event(DaemonEvent),
    Ack { id: String },
    Error { id: String, message: String },
}
