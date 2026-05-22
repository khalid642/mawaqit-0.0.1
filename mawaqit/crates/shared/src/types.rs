use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Prayer {
    Fajr,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CalculationMethod {
    MuslimWorldLeague,
    NorthAmerica,
    UmmAlQura,
    Egyptian,
    Karachi,
    MoonsightingCommittee,
    Dubai,
    Kuwait,
    Qatar,
    Singapore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Madhab {
    Shafi,
    Hanafi,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OverlayMode {
    Jamah,
    Eyecare,
    Zikr,
    Reminder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerSettings {
    pub latitude: f64,
    pub longitude: f64,
    pub method: CalculationMethod,
    pub madhab: Madhab,
    pub hijri_adjustment: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyPrayerTimes {
    pub date: NaiveDate,
    pub fajr: NaiveTime,
    pub sunrise: NaiveTime,
    pub dhuhr: NaiveTime,
    pub asr: NaiveTime,
    pub maghrib: NaiveTime,
    pub isha: NaiveTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HijriDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub month_name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub prayer_settings: PrayerSettings,
    pub hijri_adjustment: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MuezzinConfig {
    pub prayer: Prayer,
    pub adhan_enabled: bool,
    pub iqamah_enabled: bool,
    pub adhan_offset_minutes: i32,
    pub iqamah_offset_minutes: i32,
    pub adhan_audio_path: Option<String>,
    pub iqamah_audio_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlayProfileData {
    pub id: String,
    pub name: String,
    pub mode: OverlayMode,
    pub locked: bool,
    pub duration_seconds: u64,
    pub widget_ids: Vec<String>,
}
