use mawaqit_shared::{prayer::calculate, types::{CalculationMethod, Madhab, PrayerSettings}};
use chrono::{NaiveDate, Timelike};

fn settings(lat: f64, lon: f64, method: CalculationMethod) -> PrayerSettings {
    PrayerSettings { latitude: lat, longitude: lon, method, madhab: Madhab::Shafi, hijri_adjustment: 0 }
}
fn local(utc_h: u32, utc_m: u32, tz: i64) -> String {
    let mins = utc_h as i64 * 60 + utc_m as i64 + tz * 60;
    let mins = ((mins % (24*60)) + 24*60) % (24*60);
    format!("{:02}:{:02}", mins/60, mins%60)
}

fn main() {
    let cases: Vec<(&str, PrayerSettings, NaiveDate, i64)> = vec![
        ("Mecca",       settings(21.3891, 39.8579, CalculationMethod::UmmAlQura),             NaiveDate::from_ymd_opt(2024,1,15).unwrap(),  3),
        ("London",      settings(51.5074,-0.1278,  CalculationMethod::MuslimWorldLeague),     NaiveDate::from_ymd_opt(2024,6,15).unwrap(),  1),
        ("New York",    settings(40.7128,-74.006,  CalculationMethod::NorthAmerica),          NaiveDate::from_ymd_opt(2024,3,15).unwrap(), -4),
        ("Karachi",     settings(24.8607, 67.0011, CalculationMethod::Karachi),               NaiveDate::from_ymd_opt(2024,9,15).unwrap(),  5),
        ("Dhaka",       settings(23.8103, 90.4125, CalculationMethod::MuslimWorldLeague),     NaiveDate::from_ymd_opt(2024,12,15).unwrap(), 6),
        ("Dubai",       settings(25.2048, 55.2708, CalculationMethod::Dubai),                 NaiveDate::from_ymd_opt(2024,4,15).unwrap(),  4),
        ("KualaLumpur", settings(3.1390, 101.6869, CalculationMethod::MoonsightingCommittee), NaiveDate::from_ymd_opt(2024,7,15).unwrap(),  8),
        ("Cairo",       settings(30.0444, 31.2357, CalculationMethod::Egyptian),              NaiveDate::from_ymd_opt(2024,11,15).unwrap(), 2),
        ("Istanbul",    settings(41.0082, 28.9784, CalculationMethod::MuslimWorldLeague),     NaiveDate::from_ymd_opt(2024,2,15).unwrap(),  3),
        ("Singapore",   settings(1.3521, 103.8198, CalculationMethod::Singapore),             NaiveDate::from_ymd_opt(2024,5,15).unwrap(),  8),
    ];
    println!("{:<14} {:>5} {:>5} {:>5} {:>5} {:>5}", "City", "Fajr", "Dhuhr", "Asr", "Maghr", "Isha");
    for (name, s, date, tz) in &cases {
        let t = calculate(s, *date).expect("calculate failed");
        let fajr  = local(t.fajr.hour(),    t.fajr.minute(),    *tz);
        let dhuhr = local(t.dhuhr.hour(),   t.dhuhr.minute(),   *tz);
        let asr   = local(t.asr.hour(),     t.asr.minute(),     *tz);
        let maghr = local(t.maghrib.hour(), t.maghrib.minute(),  *tz);
        let isha  = local(t.isha.hour(),    t.isha.minute(),     *tz);
        println!("{:<14} {:>5} {:>5} {:>5} {:>5} {:>5}", name, fajr, dhuhr, asr, maghr, isha);
    }
}
