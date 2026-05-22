use crate::{app_state::GuiAppState, format_time};
use chrono::{NaiveDate, NaiveTime};
use mawaqit_shared::types::DailyPrayerTimes;

fn make_prayer_times() -> DailyPrayerTimes {
    DailyPrayerTimes {
        date: NaiveDate::from_ymd_opt(2026, 5, 21).unwrap(),
        fajr: NaiveTime::from_hms_opt(5, 0, 0).unwrap(),
        sunrise: NaiveTime::from_hms_opt(6, 30, 0).unwrap(),
        dhuhr: NaiveTime::from_hms_opt(12, 30, 0).unwrap(),
        asr: NaiveTime::from_hms_opt(15, 45, 0).unwrap(),
        maghrib: NaiveTime::from_hms_opt(19, 15, 0).unwrap(),
        isha: NaiveTime::from_hms_opt(20, 30, 0).unwrap(),
    }
}

#[test]
fn gui_app_state_next_prayer() {
    let mut state = GuiAppState::new();
    let times = make_prayer_times();
    let just_before_dhuhr = NaiveTime::from_hms_opt(12, 20, 0).unwrap();
    state.update_prayer_times_at(times, just_before_dhuhr);
    let mins = state.next_prayer_in_minutes_at(just_before_dhuhr);
    assert!(mins.is_some(), "expected Some minutes until next prayer");
    let m = mins.unwrap();
    assert!(m > 0, "expected positive minutes, got {}", m);
    assert_eq!(m, 10, "12:30 - 12:20 = 10 minutes");
}

#[test]
fn gui_app_state_connected_default_false() {
    let state = GuiAppState::new();
    assert!(!state.connected, "new GuiAppState should be disconnected");
}

#[test]
fn prayer_times_to_strings() {
    let times = make_prayer_times();
    let s = format_time(times.fajr);
    assert_eq!(s, "05:00");
}
