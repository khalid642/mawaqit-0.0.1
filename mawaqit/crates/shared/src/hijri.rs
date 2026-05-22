use chrono::{Datelike, NaiveDate};

use crate::types::HijriDate;

// Islamic epoch: 1 Muharram 1 AH = JD 1948438.5
// (Julian Day at noon on Thursday 15 July 622 CE Julian calendar)
const ISLAMIC_EPOCH: f64 = 1_948_438.5;

/// Convert a Gregorian `date` to a Hijri date using the Kuwaiti tabular algorithm.
/// `adjustment` shifts the Gregorian date by that many days before conversion.
pub fn gregorian_to_hijri(date: NaiveDate, adjustment: i32) -> HijriDate {
    use chrono::Duration;
    let adjusted = date + Duration::days(adjustment as i64);

    let jd = gregorian_to_jd(adjusted);

    // Snap to start of Islamic day (noon-based JD convention)
    let jd = jd.floor() + 0.5;

    // Estimate Hijri year
    let h_year = (((30.0 * (jd - ISLAMIC_EPOCH)) + 10_646.0) / 10_631.0).floor() as i64;

    // Start of that Hijri year
    let year_start = islamic_to_jd(h_year, 1, 1);

    // Estimate Hijri month (1-based)
    let raw_month = ((jd - (29.0 + year_start)) / 29.5).ceil() + 1.0;
    let h_month = (raw_month.max(1.0) as u32).min(12);

    // Day within month
    let month_start = islamic_to_jd(h_year, h_month, 1);
    let h_day = (jd - month_start + 1.0).round() as u32;

    HijriDate {
        year: h_year as i32,
        month: h_month,
        day: h_day,
        month_name: hijri_month_name(h_month).to_string(),
    }
}

/// Return the Julian Day Number for a Gregorian calendar date.
fn gregorian_to_jd(date: NaiveDate) -> f64 {
    let year = date.year();
    let month = date.month();
    let day = date.day();

    let (y, m) = if month <= 2 {
        (year as f64 - 1.0, month as f64 + 12.0)
    } else {
        (year as f64, month as f64)
    };
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + day as f64 + b - 1524.5
}

/// Return the Julian Day of 1 `month` `year` AH using the tabular Kuwaiti algorithm.
fn islamic_to_jd(year: i64, month: u32, day: u32) -> f64 {
    day as f64
        + (29.5 * (month as f64 - 1.0)).ceil()
        + (year - 1) as f64 * 354.0
        + ((3 + 11 * year) as f64 / 30.0).floor()
        + ISLAMIC_EPOCH
}

/// Return the Arabic name of a Hijri month (1 = Muharram … 12 = Dhu al-Hijjah).
pub fn hijri_month_name(month: u32) -> &'static str {
    match month {
        1 => "Muharram",
        2 => "Safar",
        3 => "Rabi al-Awwal",
        4 => "Rabi al-Thani",
        5 => "Jumada al-Ula",
        6 => "Jumada al-Thania",
        7 => "Rajab",
        8 => "Sha'ban",
        9 => "Ramadan",
        10 => "Shawwal",
        11 => "Dhu al-Qa'dah",
        12 => "Dhu al-Hijjah",
        _ => "Unknown",
    }
}
