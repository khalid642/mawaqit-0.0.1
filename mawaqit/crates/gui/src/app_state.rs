use chrono::NaiveTime;
use mawaqit_shared::types::{DailyPrayerTimes, HijriDate, Prayer, PrayerSettings};

pub struct GuiAppState {
    pub prayer_times: Option<DailyPrayerTimes>,
    pub prayer_settings: Option<PrayerSettings>,
    pub hijri_date: Option<HijriDate>,
    pub next_prayer: Option<(Prayer, NaiveTime)>,
    pub connected: bool,
}

impl GuiAppState {
    pub fn new() -> Self {
        Self {
            prayer_times: None,
            prayer_settings: None,
            hijri_date: None,
            next_prayer: None,
            connected: false,
        }
    }

    pub fn update_prayer_times(&mut self, times: DailyPrayerTimes) {
        let now = chrono::Local::now().time();
        self.update_prayer_times_at(times, now);
    }

    pub(crate) fn update_prayer_times_at(&mut self, times: DailyPrayerTimes, now: NaiveTime) {
        let prayers = [
            (Prayer::Fajr, times.fajr),
            (Prayer::Dhuhr, times.dhuhr),
            (Prayer::Asr, times.asr),
            (Prayer::Maghrib, times.maghrib),
            (Prayer::Isha, times.isha),
        ];
        self.next_prayer = prayers.iter().find(|(_, t)| *t > now).cloned();
        self.prayer_times = Some(times);
    }

    pub fn update_settings(&mut self, settings: PrayerSettings) {
        self.prayer_settings = Some(settings);
    }

    pub fn next_prayer_in_minutes(&self) -> Option<i64> {
        let now = chrono::Local::now().time();
        self.next_prayer_in_minutes_at(now)
    }

    pub(crate) fn next_prayer_in_minutes_at(&self, now: NaiveTime) -> Option<i64> {
        let (_, time) = self.next_prayer.as_ref()?;
        let duration = time.signed_duration_since(now);
        Some(duration.num_minutes())
    }
}
