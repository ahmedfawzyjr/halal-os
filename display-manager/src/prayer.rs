//! Real NOAA/PrayTimes astronomical prayer calculation engine (12 methods, Shafi/Hanafi Asr, high-latitude fallback).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalculationMethod {
    Egyptian,
    MuslimWorldLeague,
    Isna,
    UmmAlQura,
    Karachi,
    Tehran,
    Jafari,
    Gulf,
    Kuwait,
    Qatar,
    Singapore,
    Turkey,
}

impl CalculationMethod {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_lowercase().replace('-', "_").as_str() {
            "mwl" | "muslim_world_league" => Self::MuslimWorldLeague,
            "isna" => Self::Isna,
            "umm_al_qura" | "makkah" | "mecca" => Self::UmmAlQura,
            "karachi" => Self::Karachi,
            "tehran" => Self::Tehran,
            "jafari" => Self::Jafari,
            "gulf" => Self::Gulf,
            "kuwait" => Self::Kuwait,
            "qatar" => Self::Qatar,
            "singapore" => Self::Singapore,
            "turkey" | "diyanet" => Self::Turkey,
            _ => Self::Egyptian,
        }
    }

    pub fn params(self) -> (f64, Option<f64>, Option<f64>, f64) {
        // (fajr_angle, isha_angle, isha_minutes, maghrib_angle)
        match self {
            Self::Egyptian => (19.5, Some(17.5), None, 0.8333),
            Self::MuslimWorldLeague => (18.0, Some(17.0), None, 0.8333),
            Self::Isna => (15.0, Some(15.0), None, 0.8333),
            Self::UmmAlQura => (18.5, None, Some(90.0), 0.8333),
            Self::Karachi => (18.0, Some(18.0), None, 0.8333),
            Self::Tehran => (17.7, Some(14.0), None, 4.5),
            Self::Jafari => (16.0, Some(14.0), None, 4.0),
            Self::Gulf => (19.5, None, Some(90.0), 0.8333),
            Self::Kuwait => (18.0, Some(17.5), None, 0.8333),
            Self::Qatar => (18.0, None, Some(90.0), 0.8333),
            Self::Singapore => (20.0, Some(18.0), None, 0.8333),
            Self::Turkey => (18.0, Some(17.0), None, 0.8333),
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PrayerSchedule {
    pub fajr: (u32, u32),
    pub sunrise: (u32, u32),
    pub dhuhr: (u32, u32),
    pub asr: (u32, u32),
    pub maghrib: (u32, u32),
    pub isha: (u32, u32),
    pub qibla_bearing_deg: f64,
}

fn fix_angle(a: f64) -> f64 {
    let r = a - 360.0 * (a / 360.0).floor();
    if r < 0.0 {
        r + 360.0
    } else {
        r
    }
}

fn fix_hour(h: f64) -> f64 {
    let r = h - 24.0 * (h / 24.0).floor();
    if r < 0.0 {
        r + 24.0
    } else {
        r
    }
}

fn julian_day(year: i32, month: u32, day: u32) -> f64 {
    let (mut y, mut m) = (year as f64, month as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + (day as f64) + b - 1524.5
}

fn sun_position(jd: f64) -> (f64, f64) {
    let d = jd - 2_451_545.0;
    let g = fix_angle(357.529 + 0.985_600_28 * d);
    let q = fix_angle(280.459 + 0.985_647_36 * d);
    let l_sun = fix_angle(q + 1.915 * g.to_radians().sin() + 0.020 * (2.0 * g).to_radians().sin());
    let e = 23.439 - 0.000_000_36 * d;
    let ra = fix_hour(
        (e.to_radians().cos() * l_sun.to_radians().sin())
            .atan2(l_sun.to_radians().cos())
            .to_degrees()
            / 15.0,
    );
    let decl = (e.to_radians().sin() * l_sun.to_radians().sin())
        .asin()
        .to_degrees();
    let mut eqt = q / 15.0 - ra;
    if eqt > 12.0 {
        eqt -= 24.0;
    } else if eqt < -12.0 {
        eqt += 24.0;
    }
    (decl, eqt)
}

fn hour_angle(lat: f64, altitude_deg: f64, decl_deg: f64) -> Option<f64> {
    let num =
        altitude_deg.to_radians().sin() - lat.to_radians().sin() * decl_deg.to_radians().sin();
    let den = lat.to_radians().cos() * decl_deg.to_radians().cos();
    if den.abs() < 1e-12 {
        return None;
    }
    let cos_h = num / den;
    if !(-1.0..=1.0).contains(&cos_h) {
        return None;
    }
    Some(cos_h.acos().to_degrees() / 15.0)
}

fn to_hm(hours: f64) -> (u32, u32) {
    let h = fix_hour(hours);
    let total = (h * 60.0).round() as u32 % 1440;
    (total / 60, total % 60)
}

pub fn calculate_qibla(lat: f64, lon: f64) -> f64 {
    let kaaba_lat = 21.422_487_f64.to_radians();
    let kaaba_lon = 39.826_206_f64.to_radians();
    let user_lat = lat.to_radians();
    let user_lon = lon.to_radians();
    let d_lon = kaaba_lon - user_lon;
    let y = d_lon.sin() * kaaba_lat.cos();
    let x = user_lat.cos() * kaaba_lat.sin() - user_lat.sin() * kaaba_lat.cos() * d_lon.cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

#[allow(clippy::too_many_arguments)]
pub fn calculate_prayer_times(
    lat: f64,
    lon: f64,
    tz: f64,
    year: i32,
    month: u32,
    day: u32,
    method: CalculationMethod,
    hanafi: bool,
) -> PrayerSchedule {
    let jd_base = julian_day(year, month, day) - lon / 360.0;
    let (fajr_angle, isha_angle, isha_min, maghrib_angle) = method.params();
    let asr_factor = if hanafi { 2.0 } else { 1.0 };

    let mut t = [
        5.0 / 24.0,
        6.0 / 24.0,
        12.0 / 24.0,
        15.0 / 24.0,
        18.0 / 24.0,
        18.0 / 24.0,
        19.5 / 24.0,
    ];
    let mut out = [0.0_f64; 7];

    for _ in 0..2 {
        let (_, eqt_d) = sun_position(jd_base + t[2]);
        let dhuhr = fix_hour(12.0 - eqt_d);

        let (decl_sr, eqt_sr) = sun_position(jd_base + t[1]);
        let sunrise = hour_angle(lat, -0.8333, decl_sr)
            .map(|ha| fix_hour(12.0 - eqt_sr) - ha)
            .unwrap_or(dhuhr - 6.0);

        let (decl_ss, eqt_ss) = sun_position(jd_base + t[4]);
        let sunset = hour_angle(lat, -0.8333, decl_ss)
            .map(|ha| fix_hour(12.0 - eqt_ss) + ha)
            .unwrap_or(dhuhr + 6.0);

        let night = fix_hour(sunrise - sunset);

        let (decl_f, eqt_f) = sun_position(jd_base + t[0]);
        let mut fajr = hour_angle(lat, -fajr_angle, decl_f)
            .map(|ha| fix_hour(12.0 - eqt_f) - ha)
            .unwrap_or_else(|| sunrise - night * (fajr_angle / 60.0).min(0.5));

        let (decl_a, eqt_a) = sun_position(jd_base + t[3]);
        let asr_alt = (1.0 / (asr_factor + (lat - decl_a).abs().to_radians().tan()))
            .atan()
            .to_degrees();
        let asr = hour_angle(lat, asr_alt, decl_a)
            .map(|ha| fix_hour(12.0 - eqt_a) + ha)
            .unwrap_or(dhuhr + 3.0);

        let maghrib = if maghrib_angle > 1.0 {
            let (decl_m, eqt_m) = sun_position(jd_base + t[5]);
            hour_angle(lat, -maghrib_angle, decl_m)
                .map(|ha| fix_hour(12.0 - eqt_m) + ha)
                .unwrap_or(sunset + 0.25)
        } else {
            sunset
        };

        let mut isha = if let Some(mins) = isha_min {
            maghrib + mins / 60.0
        } else {
            let ia = isha_angle.unwrap_or(17.0);
            let (decl_i, eqt_i) = sun_position(jd_base + t[6]);
            hour_angle(lat, -ia, decl_i)
                .map(|ha| fix_hour(12.0 - eqt_i) + ha)
                .unwrap_or_else(|| sunset + night * (ia / 60.0).min(0.5))
        };

        let max_diff = night * 0.5;
        if fix_hour(sunrise - fajr) > max_diff {
            fajr = sunrise - night * (fajr_angle / 60.0);
        }
        if isha_min.is_none() && fix_hour(isha - sunset) > max_diff {
            isha = sunset + night * (isha_angle.unwrap_or(17.0) / 60.0);
        }

        out = [fajr, sunrise, dhuhr, asr, sunset, maghrib, isha];
        for i in 0..7 {
            t[i] = fix_hour(out[i]) / 24.0;
        }
    }

    let offset = tz - lon / 15.0;
    PrayerSchedule {
        fajr: to_hm(out[0] + offset),
        sunrise: to_hm(out[1] + offset),
        dhuhr: to_hm(out[2] + offset),
        asr: to_hm(out[3] + offset),
        maghrib: to_hm(out[5] + offset),
        isha: to_hm(out[6] + offset),
        qibla_bearing_deg: calculate_qibla(lat, lon),
    }
}
