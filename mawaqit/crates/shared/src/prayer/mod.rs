use chrono::{Datelike, NaiveDate, NaiveTime};
use thiserror::Error;

use crate::types::{CalculationMethod, DailyPrayerTimes, Madhab, PrayerSettings};

#[cfg(test)]
mod tests;

#[derive(Debug, Error)]
pub enum PrayerError {
    #[error("polar day: sun does not set")]
    PolarDay,
    #[error("polar night: sun does not rise")]
    PolarNight,
    #[error("invalid coordinates: lat={lat}, lon={lon}")]
    InvalidCoordinates { lat: f64, lon: f64 },
}

// ── Solar geometry ─────────────────────────────────────────────────────────

pub fn julian_day(year: i32, month: u32, day: u32) -> f64 {
    let (y, m) = if month <= 2 {
        (year as f64 - 1.0, month as f64 + 12.0)
    } else {
        (year as f64, month as f64)
    };
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + day as f64 + b - 1524.5
}

pub fn julian_century(jd: f64) -> f64 {
    (jd - 2_451_545.0) / 36525.0
}

pub fn mean_solar_longitude(t: f64) -> f64 {
    (280.46646 + t * (36_000.76983 + t * 0.0003032)).rem_euclid(360.0)
}

pub fn mean_solar_anomaly(t: f64) -> f64 {
    (357.52911 + t * (35_999.05029 - 0.0001537 * t)).rem_euclid(360.0)
}

pub fn sun_equation_of_center(t: f64) -> f64 {
    let m = mean_solar_anomaly(t).to_radians();
    (1.9146 - t * (0.004817 + 0.000014 * t)) * m.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * m).sin()
        + 0.00029 * (3.0 * m).sin()
}

pub fn apparent_solar_longitude(t: f64) -> f64 {
    let longitude = mean_solar_longitude(t) + sun_equation_of_center(t);
    let omega = 125.04 - 1934.136 * t;
    (longitude - 0.00569 - 0.00478 * omega.to_radians().sin()).rem_euclid(360.0)
}

pub fn mean_obliquity_of_ecliptic(t: f64) -> f64 {
    let seconds = 21.448 - t * (46.8150 + t * (0.00059 - t * 0.001813));
    23.0 + (26.0 + seconds / 60.0) / 60.0
}

fn apparent_obliquity_of_ecliptic(t: f64) -> f64 {
    let epsilon0 = mean_obliquity_of_ecliptic(t);
    let omega = 125.04 - 1934.136 * t;
    epsilon0 + 0.00256 * omega.to_radians().cos()
}

pub fn apparent_right_ascension(t: f64) -> f64 {
    let lambda = apparent_solar_longitude(t).to_radians();
    let epsilon = apparent_obliquity_of_ecliptic(t).to_radians();
    (epsilon.cos() * lambda.sin())
        .atan2(lambda.cos())
        .to_degrees()
        .rem_euclid(360.0)
}

pub fn apparent_declination(t: f64) -> f64 {
    let lambda = apparent_solar_longitude(t).to_radians();
    let epsilon = apparent_obliquity_of_ecliptic(t).to_radians();
    (epsilon.sin() * lambda.sin()).asin().to_degrees()
}

pub fn equation_of_time(t: f64) -> f64 {
    let epsilon = apparent_obliquity_of_ecliptic(t).to_radians();
    let l0 = mean_solar_longitude(t).to_radians();
    let e = 0.016708634 - t * (0.000042037 + 0.0000001267 * t);
    let m = mean_solar_anomaly(t).to_radians();
    let y = (epsilon / 2.0).tan().powi(2);
    let eq = y * (2.0 * l0).sin()
        - 2.0 * e * m.sin()
        + 4.0 * e * y * m.sin() * (2.0 * l0).cos()
        - 0.5 * y * y * (4.0 * l0).sin()
        - 1.25 * e * e * (2.0 * m).sin();
    eq.to_degrees() * 4.0 // minutes of time
}

/// Returns UTC hours of solar transit (Dhuhr) at the given longitude.
/// Uses a two-pass refinement: first computes EoT at an estimated noon JD,
/// then refines once with the resulting noon time. This avoids the systematic
/// error of evaluating EoT at midnight instead of at actual solar noon.
pub fn solar_noon(jd: f64, longitude: f64) -> f64 {
    // Pass 1: estimate noon using T at the approximate noon JD
    // (jd is midnight; noon is near jd + 0.5 - longitude/360)
    let approx_jd = jd + 0.5 - longitude / 360.0;
    let t1 = julian_century(approx_jd);
    let eq1 = equation_of_time(t1);
    let noon1 = (720.0 - 4.0 * longitude - eq1) / 60.0;

    // Pass 2: recompute EoT at the refined noon JD
    let refined_jd = jd + noon1 / 24.0;
    let t2 = julian_century(refined_jd);
    let eq2 = equation_of_time(t2);
    (720.0 - 4.0 * longitude - eq2) / 60.0
}

/// Returns the hour offset from solar noon for a given solar elevation angle.
/// `angle`     – target elevation in degrees (negative = below horizon).
/// `direction` – -1 before noon, +1 after noon.
/// Computes declination at the prayer's own JD for higher accuracy.
pub fn time_for_solar_angle(angle: f64, jd: f64, latitude: f64, direction: i32) -> Option<f64> {
    let t = julian_century(jd);
    let decl = apparent_declination(t).to_radians();
    let lat = latitude.to_radians();
    let cos_h =
        (angle.to_radians().sin() - lat.sin() * decl.sin()) / (lat.cos() * decl.cos());
    if cos_h < -1.0 || cos_h > 1.0 {
        return None;
    }
    Some(direction as f64 * cos_h.acos().to_degrees() / 15.0)
}

/// Like `time_for_solar_angle` but iterates once using the declination at the
/// prayer's own JD (noon_jd offset by the current hour estimate). This is the
/// key accuracy improvement: Fajr and Isha occur far from noon so the
/// declination at noon differs measurably from the declination at prayer time.
fn time_for_angle_iterated(
    angle: f64,
    jd: f64,
    latitude: f64,
    direction: i32,
    noon_utc: f64,
) -> Option<f64> {
    // Initial estimate using declination at solar noon
    let mut offset = time_for_solar_angle(angle, jd, latitude, direction)?;

    // Iterate twice to refine using declination at the prayer's own time
    for _ in 0..2 {
        let prayer_jd = jd + (noon_utc + offset) / 24.0;
        let t = julian_century(prayer_jd);
        let decl = apparent_declination(t).to_radians();
        let lat = latitude.to_radians();
        let cos_h =
            (angle.to_radians().sin() - lat.sin() * decl.sin()) / (lat.cos() * decl.cos());
        if cos_h < -1.0 || cos_h > 1.0 {
            return None;
        }
        offset = direction as f64 * cos_h.acos().to_degrees() / 15.0;
    }
    Some(offset)
}

/// Returns the positive hour offset from solar noon for Asr prayer.
/// Uses the declination at the prayer's own JD for accuracy.
pub fn asr_time(shadow_factor: f64, jd: f64, latitude: f64) -> f64 {
    let t = julian_century(jd);
    let decl = apparent_declination(t).to_radians();
    let lat = latitude.to_radians();
    let target = ((shadow_factor + (lat - decl).abs().tan()).recip()).atan();
    let cos_h =
        (target.sin() - lat.sin() * decl.sin()) / (lat.cos() * decl.cos());
    cos_h.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
}

fn asr_time_iterated(shadow_factor: f64, jd: f64, latitude: f64, noon_utc: f64) -> f64 {
    let mut offset = asr_time(shadow_factor, jd, latitude);
    for _ in 0..2 {
        let prayer_jd = jd + (noon_utc + offset) / 24.0;
        let t = julian_century(prayer_jd);
        let decl = apparent_declination(t).to_radians();
        let lat = latitude.to_radians();
        let target = ((shadow_factor + (lat - decl).abs().tan()).recip()).atan();
        let cos_h =
            (target.sin() - lat.sin() * decl.sin()) / (lat.cos() * decl.cos());
        offset = cos_h.clamp(-1.0, 1.0).acos().to_degrees() / 15.0;
    }
    offset
}

// ── Private helpers ────────────────────────────────────────────────────────

fn hours_to_naive_time(hours: f64) -> NaiveTime {
    let h = hours.rem_euclid(24.0);
    let total_secs = (h * 3600.0).round() as u32;
    let hh = (total_secs / 3600) % 24;
    let mm = (total_secs % 3600) / 60;
    let ss = total_secs % 60;
    NaiveTime::from_hms_opt(hh, mm, ss).unwrap_or(NaiveTime::MIN)
}

fn method_params(method: &CalculationMethod) -> (f64, Option<f64>, Option<u32>) {
    // (fajr_angle°, isha_angle°, isha_interval_min)
    match method {
        CalculationMethod::MuslimWorldLeague => (18.0, Some(17.0), None),
        CalculationMethod::NorthAmerica => (15.0, Some(15.0), None),
        CalculationMethod::UmmAlQura => (18.5, None, Some(90)),
        CalculationMethod::Egyptian => (19.5, Some(17.5), None),
        CalculationMethod::Karachi => (18.0, Some(18.0), None),
        CalculationMethod::MoonsightingCommittee => (18.0, Some(18.0), None),
        CalculationMethod::Dubai => (18.2, Some(18.2), None),
        CalculationMethod::Kuwait => (18.0, Some(17.5), None),
        CalculationMethod::Qatar => (18.0, None, Some(90)),
        CalculationMethod::Singapore => (20.0, Some(18.0), None),
    }
}

fn polar_error(lat: f64) -> PrayerError {
    if lat >= 0.0 {
        PrayerError::PolarNight
    } else {
        PrayerError::PolarDay
    }
}

// ── Public API ─────────────────────────────────────────────────────────────

/// Calculate prayer times for a given date and settings.
/// All `NaiveTime` values in the result are **UTC**.
/// Convert to local time by adding the location's UTC offset.
pub fn calculate(
    settings: &PrayerSettings,
    date: NaiveDate,
) -> Result<DailyPrayerTimes, PrayerError> {
    let lat = settings.latitude;
    let lon = settings.longitude;

    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err(PrayerError::InvalidCoordinates { lat, lon });
    }

    let jd = julian_day(date.year(), date.month(), date.day());
    let noon_utc = solar_noon(jd, lon);

    let (fajr_angle, isha_angle_opt, isha_interval_opt) = method_params(&settings.method);
    let shadow_factor = match settings.madhab {
        Madhab::Shafi => 1.0,
        Madhab::Hanafi => 2.0,
    };

    // Sunrise / sunset with iterative refinement
    let sunrise_offset =
        time_for_angle_iterated(-0.8333, jd, lat, -1, noon_utc).ok_or(PrayerError::PolarDay)?;
    let sunrise_utc = noon_utc + sunrise_offset;

    let sunset_offset =
        time_for_angle_iterated(-0.8333, jd, lat, 1, noon_utc)
            .ok_or_else(|| polar_error(lat))?;
    let sunset_utc = noon_utc + sunset_offset;

    // Night duration = sunset (today) → sunrise (next day)
    let night_duration = (sunrise_utc + 24.0) - sunset_utc;

    // Fajr with iterative refinement; high-latitude night-fraction fallback
    let fajr_utc = match time_for_angle_iterated(-fajr_angle, jd, lat, -1, noon_utc) {
        Some(offset) => noon_utc + offset,
        None => sunrise_utc - (fajr_angle / 70.0) * night_duration,
    };

    // Dhuhr = solar noon
    let dhuhr_utc = noon_utc;

    // Asr with iterative refinement
    let asr_utc = noon_utc + asr_time_iterated(shadow_factor, jd, lat, noon_utc);

    // Maghrib = sunset
    let maghrib_utc = sunset_utc;

    // Isha with iterative refinement; high-latitude fallback
    let isha_utc = if let Some(angle) = isha_angle_opt {
        match time_for_angle_iterated(-angle, jd, lat, 1, noon_utc) {
            Some(offset) => noon_utc + offset,
            None => sunset_utc + (angle / 65.0) * night_duration,
        }
    } else if let Some(interval) = isha_interval_opt {
        sunset_utc + interval as f64 / 60.0
    } else {
        unreachable!()
    };

    Ok(DailyPrayerTimes {
        date,
        fajr: hours_to_naive_time(fajr_utc),
        sunrise: hours_to_naive_time(sunrise_utc),
        dhuhr: hours_to_naive_time(dhuhr_utc),
        asr: hours_to_naive_time(asr_utc),
        maghrib: hours_to_naive_time(maghrib_utc),
        isha: hours_to_naive_time(isha_utc),
    })
}
