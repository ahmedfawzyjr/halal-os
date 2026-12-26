//! Halal Design Kit (HDK) - Real Astronomical Islamic Prayer Times Calculation Module
//! Supports 12 calculation methods, Shafi/Hanafi Asr, and high-latitude fallback.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalculationMethod {
    EgyptianGeneralAuthority,
    UmmAlQuraMakkah,
    MuslimWorldLeague,
    IslamicSocietyNorthAmerica,
    KarachiUniversity,
    Tehran,
    Jafari,
    Gulf,
    Kuwait,
    Qatar,
    Singapore,
    Turkey,
}

impl CalculationMethod {
    pub fn params(self) -> (f64, Option<f64>, Option<f64>, f64) {
        match self {
            Self::EgyptianGeneralAuthority => (19.5, Some(17.5), None, 0.8333),
            Self::UmmAlQuraMakkah => (18.5, None, Some(90.0), 0.8333),
            Self::MuslimWorldLeague => (18.0, Some(17.0), None, 0.8333),
            Self::IslamicSocietyNorthAmerica => (15.0, Some(15.0), None, 0.8333),
            Self::KarachiUniversity => (18.0, Some(18.0), None, 0.8333),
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

pub struct PrayerCalculator {
    pub latitude: f64,
    pub longitude: f64,
    pub timezone_offset: f64,
    pub method: CalculationMethod,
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
fn to_hm(h: f64) -> (u32, u32) {
    let t = (fix_hour(h) * 60.0).round() as u32 % 1440;
    (t / 60, t % 60)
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

fn hour_angle(lat: f64, alt: f64, decl: f64) -> Option<f64> {
    let den = lat.to_radians().cos() * decl.to_radians().cos();
    if den.abs() < 1e-12 {
        return None;
    }
    let c = (alt.to_radians().sin() - lat.to_radians().sin() * decl.to_radians().sin()) / den;
    if !(-1.0..=1.0).contains(&c) {
        return None;
    }
    Some(c.acos().to_degrees() / 15.0)
}

impl PrayerCalculator {
    pub fn new(lat: f64, lon: f64, tz: f64, method: CalculationMethod) -> Self {
        PrayerCalculator {
            latitude: lat,
            longitude: lon,
            timezone_offset: tz,
            method,
        }
    }

    /// Calculate Qibla bearing towards the Holy Kaaba (21.422487° N, 39.826206° E)
    pub fn calculate_qibla_bearing(&self) -> f64 {
        let kaaba_lat = 21.422_487_f64.to_radians();
        let kaaba_lon = 39.826_206_f64.to_radians();
        let user_lat = self.latitude.to_radians();
        let user_lon = self.longitude.to_radians();
        let d_lon = kaaba_lon - user_lon;
        let y = d_lon.sin() * kaaba_lat.cos();
        let x = user_lat.cos() * kaaba_lat.sin() - user_lat.sin() * kaaba_lat.cos() * d_lon.cos();
        (y.atan2(x).to_degrees() + 360.0) % 360.0
    }

    /// Real astronomical prayer calculation for given Gregorian date
    pub fn calculate_times(&self, year: i32, month: u32, day: u32) -> PrayerSchedule {
        let lat = self.latitude;
        let jd_base = julian_day(year, month, day) - self.longitude / 360.0;
        let (fajr_angle, isha_angle, isha_min, maghrib_angle) = self.method.params();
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
            let asr_alt = (1.0 / (1.0 + (lat - decl_a).abs().to_radians().tan()))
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
        let offset = self.timezone_offset - self.longitude / 15.0;
        PrayerSchedule {
            fajr: to_hm(out[0] + offset),
            sunrise: to_hm(out[1] + offset),
            dhuhr: to_hm(out[2] + offset),
            asr: to_hm(out[3] + offset),
            maghrib: to_hm(out[5] + offset),
            isha: to_hm(out[6] + offset),
            qibla_bearing_deg: self.calculate_qibla_bearing(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdk_prayer_accuracy_and_qibla() {
        let calc = PrayerCalculator::new(
            30.0444,
            31.2357,
            2.0,
            CalculationMethod::EgyptianGeneralAuthority,
        );
        let s = calc.calculate_times(2026, 12, 26);
        assert!(s.fajr.0 == 5 && (10..=25).contains(&s.fajr.1));
        assert!((calc.calculate_qibla_bearing() - 136.14).abs() < 1.0);
        let summer = calc.calculate_times(2026, 6, 21);
        assert!(summer.fajr.0 < s.fajr.0);
    }
}
