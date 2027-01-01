//! Lunar calculations using Meeus algorithms.
//!
//! This module implements high-precision lunar position and phase calculations
//! based on Jean Meeus' "Astronomical Algorithms" (Chapter 47).
//!
//! # References
//!
//! - Jean Meeus, "Astronomical Algorithms", 2nd Edition
//! - Chapter 47: Position of the Moon
//! - Chapter 49: Phases of the Moon
//!
//! # Accuracy
//!
//! The algorithms provide geocentric moon positions accurate to within a few arcminutes.
//! Lunar distances use all nonzero terms of Meeus Table 47.A in TT.
//! Lunar phase and apsis times are converted from
//! Terrestrial Time to UTC using known leap-second offsets for 1972 through
//! June 2027. The current-date lunar phase sample agrees within one minute.
//! Outside the known interval, a ΔT-based UT1 approximation is used instead;
//! it is not an exact historical or future UTC conversion.

use super::*;
use chrono::{DateTime, Datelike, Duration, LocalResult, TimeZone};

/// Types of major lunar phases.
///
/// The moon goes through four major phases each lunar month (approximately 29.5 days).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LunarPhaseType {
    /// New moon (moon between Earth and Sun, not visible)
    NewMoon,
    /// First quarter (right half illuminated in Northern Hemisphere)
    FirstQuarter,
    /// Full moon (Earth between Sun and moon, fully illuminated)
    FullMoon,
    /// Last quarter (left half illuminated in Northern Hemisphere)
    LastQuarter,
}

/// Information about a specific lunar phase occurrence.
///
/// Contains the type of phase and the exact time it occurs.
#[derive(Debug, Clone)]
pub struct LunarPhase {
    /// The type of lunar phase
    pub phase_type: LunarPhaseType,
    /// The UTC date and time when this phase occurs. Outside the known
    /// leap-second interval (1972 through June 2027), this carries an
    /// approximate UT1 value; see the module accuracy notes.
    pub datetime: DateTime<chrono::Utc>,
}

/// Lunar position and appearance data.
///
/// Contains comprehensive information about the moon's position in the sky
/// and its visual appearance at a specific time and location.
#[derive(Debug, Clone, Copy)]
pub struct LunarPosition {
    /// Altitude in degrees above the horizon (negative if below horizon)
    pub altitude: f64,
    /// Azimuth in degrees from North (0=N, 90=E, 180=S, 270=W)
    pub azimuth: f64,
    /// Distance from Earth's center in kilometers
    pub distance: f64,
    /// Fraction of moon's disk that is illuminated (0.0 = new, 1.0 = full)
    pub illumination: f64,
    /// Phase angle in degrees (0° = new moon, 180° = full moon)
    pub phase_angle: f64,
    /// Angular diameter in arcminutes as seen from Earth
    pub angular_diameter: f64,
}

/// Types of lunar events that can be calculated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LunarEvent {
    /// Moonrise (moon's upper edge appears on horizon)
    Moonrise,
    /// Moonset (moon's upper edge disappears below horizon)
    Moonset,
}

const MOON_MEAN_RADIUS: f64 = 1737.4; // km

/// Calculate mean lunar longitude (Meeus formula)
fn moon_mean_longitude(t: f64) -> f64 {
    let l = 218.3164477
        + t * (481267.88123421 + t * (-0.0015786 + t * (1.0 / 538841.0 + t * (-1.0 / 65194000.0))));
    normalize_degrees(l)
}

/// Calculate mean elongation of the Moon
fn moon_mean_elongation(t: f64) -> f64 {
    let d = 297.8501921
        + t * (445267.1114034 + t * (-0.0018819 + t * (1.0 / 545868.0 + t * (-1.0 / 113065000.0))));
    normalize_degrees(d)
}

/// Calculate Sun's mean anomaly
fn sun_mean_anomaly_moon(t: f64) -> f64 {
    let m = 357.5291092 + t * (35999.0502909 + t * (-0.0001536 + t * (1.0 / 24490000.0)));
    normalize_degrees(m)
}

/// Calculate Moon's mean anomaly
fn moon_mean_anomaly(t: f64) -> f64 {
    let m_prime = 134.9633964
        + t * (477198.8675055 + t * (0.0087414 + t * (1.0 / 69699.0 + t * (-1.0 / 14712000.0))));
    normalize_degrees(m_prime)
}

/// Calculate Moon's argument of latitude
fn moon_argument_latitude(t: f64) -> f64 {
    let f = 93.2720950
        + t * (483202.0175233
            + t * (-0.0036539 + t * (-1.0 / 3526000.0 + t * (1.0 / 863310000.0))));
    normalize_degrees(f)
}

/// Calculate lunar ecliptic longitude and latitude (simplified)
fn moon_ecliptic_coords(t: f64) -> (f64, f64) {
    let l_prime = moon_mean_longitude(t);
    let d = moon_mean_elongation(t) * DEG_TO_RAD;
    let m = sun_mean_anomaly_moon(t) * DEG_TO_RAD;
    let m_prime = moon_mean_anomaly(t) * DEG_TO_RAD;
    let f = moon_argument_latitude(t) * DEG_TO_RAD;

    // Main periodic terms for longitude (Meeus Chapter 47, Table 47.A)
    // Using top 40 terms for high accuracy (coefficient > 3000)
    let sigma_l = 6288774.0 * (m_prime).sin()
        + 1274027.0 * (2.0 * d - m_prime).sin()
        + 658314.0 * (2.0 * d).sin()
        + 213618.0 * (2.0 * m_prime).sin()
        - 185116.0 * (m).sin()
        - 114332.0 * (2.0 * f).sin()
        + 58793.0 * (2.0 * d - 2.0 * m_prime).sin()
        + 57066.0 * (2.0 * d - m - m_prime).sin()
        + 53322.0 * (2.0 * d + m_prime).sin()
        + 45758.0 * (2.0 * d - m).sin()
        - 40923.0 * (m_prime - m).sin()
        - 34720.0 * d.sin()
        - 30383.0 * (m_prime + m).sin()
        + 15327.0 * (2.0 * d - 2.0 * f).sin()
        - 12528.0 * (2.0 * f + m_prime).sin()
        + 10980.0 * (2.0 * f - m_prime).sin()
        + 10675.0 * (4.0 * d - m_prime).sin()
        + 10034.0 * (3.0 * m_prime).sin()
        + 8548.0 * (4.0 * d - 2.0 * m_prime).sin()
        - 7888.0 * (2.0 * d + m - m_prime).sin()
        - 6766.0 * (d + m_prime).sin()
        - 5163.0 * (d - m_prime).sin()
        + 4987.0 * (d + m).sin()
        + 4036.0 * (2.0 * d + m_prime - m).sin()
        + 3994.0 * (2.0 * d + 2.0 * m_prime).sin()
        + 3861.0 * (4.0 * d).sin()
        + 3665.0 * (2.0 * d - 3.0 * m_prime).sin()
        - 2689.0 * (m_prime - 2.0 * m).sin()
        - 2602.0 * (2.0 * d - 2.0 * f - m_prime).sin()
        + 2390.0 * (2.0 * d - m - 2.0 * m_prime).sin()
        - 2348.0 * (d + m_prime + m).sin()
        + 2236.0 * (2.0 * d - 2.0 * m).sin()
        - 2120.0 * (m_prime + 2.0 * m).sin()
        - 2069.0 * (2.0 * m).sin()
        + 2048.0 * (2.0 * d - 2.0 * m - m_prime).sin()
        - 1773.0 * (2.0 * d + 2.0 * f - m_prime).sin()
        - 1595.0 * (2.0 * d + 2.0 * f).sin()
        + 1215.0 * (4.0 * d - m - m_prime).sin()
        - 1110.0 * (2.0 * f + 2.0 * m_prime).sin()
        - 892.0 * (3.0 * d - m_prime).sin()
        - 810.0 * (2.0 * d + m + m_prime).sin();

    let longitude = l_prime + sigma_l / 1000000.0;

    // Main periodic terms for latitude
    let sigma_b = 5128122.0 * (f).sin()
        + 280602.0 * (m_prime + f).sin()
        + 277693.0 * (m_prime - f).sin()
        + 173237.0 * (2.0 * d - f).sin()
        + 55413.0 * (2.0 * d - m_prime + f).sin()
        + 46271.0 * (2.0 * d - m_prime - f).sin();

    let latitude = sigma_b / 1000000.0;

    (normalize_degrees(longitude), latitude)
}

/// Geocentric lunar distance (km) at a Julian ephemeris day in TT.
fn lunar_distance_at_jde(jde: f64) -> f64 {
    // Meeus, Astronomical Algorithms, 2nd ed., Table 47.A, in table order.
    // Multipliers of D, M, M′, F and the cosine coefficient in metres.
    // Omit only rows with a zero distance coefficient.
    const TERMS: [(i8, i8, i8, i8, i32); 46] = [
        (0, 0, 1, 0, -20_905_355),
        (2, 0, -1, 0, -3_699_111),
        (2, 0, 0, 0, -2_955_968),
        (0, 0, 2, 0, -569_925),
        (0, 1, 0, 0, 48_888),
        (0, 0, 0, 2, -3_149),
        (2, 0, -2, 0, 246_158),
        (2, -1, -1, 0, -152_138),
        (2, 0, 1, 0, -170_733),
        (2, -1, 0, 0, -204_586),
        (0, 1, -1, 0, -129_620),
        (1, 0, 0, 0, 108_743),
        (0, 1, 1, 0, 104_755),
        (2, 0, 0, -2, 10_321),
        (0, 0, 1, -2, 79_661),
        (4, 0, -1, 0, -34_782),
        (0, 0, 3, 0, -23_210),
        (4, 0, -2, 0, -21_636),
        (2, 1, -1, 0, 24_208),
        (2, 1, 0, 0, 30_824),
        (1, 0, -1, 0, -8_379),
        (1, 1, 0, 0, -16_675),
        (2, -1, 1, 0, -12_831),
        (2, 0, 2, 0, -10_445),
        (4, 0, 0, 0, -11_650),
        (2, 0, -3, 0, 14_403),
        (0, 1, -2, 0, -7_003),
        (2, -1, -2, 0, 10_056),
        (1, 0, 1, 0, 6_322),
        (2, -2, 0, 0, -9_884),
        (0, 1, 2, 0, 5_751),
        (2, -2, -1, 0, -4_950),
        (2, 0, 1, -2, 4_130),
        (4, -1, -1, 0, -3_958),
        (3, 0, -1, 0, 3_258),
        (2, 1, 1, 0, 2_616),
        (4, -1, -2, 0, -1_897),
        (0, 2, -1, 0, -2_117),
        (2, 2, -1, 0, 2_354),
        (4, 0, 1, 0, -1_423),
        (0, 0, 4, 0, -1_117),
        (4, -1, 0, 0, -1_571),
        (1, 0, -2, 0, -1_739),
        (0, 0, 2, -2, -4_421),
        (0, 2, 1, 0, 1_165),
        (2, 0, -1, -2, 8_752),
    ];

    let t = julian_century(jde);
    let d = moon_mean_elongation(t) * DEG_TO_RAD;
    let m = sun_mean_anomaly_moon(t) * DEG_TO_RAD;
    let m_prime = moon_mean_anomaly(t) * DEG_TO_RAD;
    let f = moon_argument_latitude(t) * DEG_TO_RAD;
    // Eq. 47.6: each term carries E raised to the absolute multiplier of M.
    let e = 1.0 - t * (0.002516 + 0.0000074 * t);
    let weights = [1.0, e, e * e];
    let mut sigma_r = 0.0;
    for (kd, km, km_prime, kf, coefficient) in TERMS {
        let angle = f64::from(kd) * d
            + f64::from(km) * m
            + f64::from(km_prime) * m_prime
            + f64::from(kf) * f;
        sigma_r += f64::from(coefficient) * weights[usize::from(km.unsigned_abs())] * angle.cos();
    }

    385_000.56 + sigma_r / 1000.0
}

/// Calculate the lunar position at a specific time and location.
///
/// Computes the moon's position in the sky along with phase and appearance data.
/// The calculation includes topocentric parallax correction for accurate altitude.
///
/// # Arguments
///
/// * `location` - Geographic location
/// * `dt` - Date and time for calculation
///
/// # Returns
///
/// A `LunarPosition` containing:
/// - `altitude`: Degrees above horizon (negative if below horizon)
/// - `azimuth`: Degrees from North (0=N, 90=E, 180=S, 270=W)
/// - `distance`: Distance from Earth in kilometers
/// - `illumination`: Fraction illuminated (0.0 to 1.0)
/// - `phase_angle`: Phase angle in degrees (0° = new, 180° = full)
/// - `angular_diameter`: Angular size in arcminutes
///
/// # Examples
///
/// ```
/// use solunatus::prelude::*;
/// use chrono::Local;
/// use chrono_tz::UTC;
///
/// let location = Location::new(51.5074, -0.1278).unwrap(); // London
/// let now = Local::now().with_timezone(&UTC);
/// let moon_pos = lunar_position(&location, &now);
///
/// println!("Moon altitude: {:.2}°", moon_pos.altitude);
/// println!("Moon illumination: {:.1}%", moon_pos.illumination * 100.0);
/// ```
#[must_use]
pub fn lunar_position<T: TimeZone>(location: &Location, dt: &DateTime<T>) -> LunarPosition {
    let jd = julian_day(dt);
    let t = julian_century(jd);

    // Get ecliptic coordinates
    let (lambda, beta) = moon_ecliptic_coords(t);
    let distance = lunar_distance(dt);

    // Calculate obliquity
    let epsilon = 23.439291 - 0.0130042 * t; // simplified obliquity

    // Convert to equatorial coordinates
    let lambda_rad = lambda * DEG_TO_RAD;
    let beta_rad = beta * DEG_TO_RAD;
    let epsilon_rad = epsilon * DEG_TO_RAD;

    let alpha = (lambda_rad.sin() * epsilon_rad.cos() - beta_rad.tan() * epsilon_rad.sin())
        .atan2(lambda_rad.cos());
    let delta = (beta_rad.sin() * epsilon_rad.cos()
        + beta_rad.cos() * epsilon_rad.sin() * lambda_rad.sin())
    .asin();

    // Calculate nutation in longitude for equation of equinoxes
    let omega = 125.04 - 1934.136 * t; // Longitude of ascending node
    let omega_rad = omega * DEG_TO_RAD;
    let l_sun = 280.47 + 36000.77 * t; // Sun's mean longitude
    let l_sun_rad = l_sun * DEG_TO_RAD;

    // Nutation in longitude (simplified)
    let delta_psi = -17.20 * omega_rad.sin() - 1.32 * (2.0 * l_sun_rad).sin();
    let delta_psi_deg = delta_psi / 3600.0; // Convert arcseconds to degrees

    // Equation of equinoxes
    let epsilon_rad = epsilon * DEG_TO_RAD;
    let eq_equinoxes = delta_psi_deg * epsilon_rad.cos();

    // Calculate Greenwich Mean Sidereal Time
    let gmst = 280.46061837 + 360.98564736629 * (jd - 2451545.0) + 0.000387933 * t * t
        - t * t * t / 38710000.0;

    // Greenwich Apparent Sidereal Time (includes nutation)
    let gast = normalize_degrees(gmst + eq_equinoxes);

    // Local sidereal time
    let lst = normalize_degrees(gast + location.longitude.value());

    // Hour angle (geocentric)
    let ha = normalize_degrees_signed(lst - alpha * RAD_TO_DEG);

    // Convert to horizontal coordinates
    let lat_rad = location.latitude.value() * DEG_TO_RAD;
    let ha_rad = ha * DEG_TO_RAD;

    // In the spherical Earth model, parallax acts along the vertical
    // circle. Calculate the bearing before correcting the altitude.
    let (altitude_geocentric, azimuth) =
        super::coordinates::horizontal_coordinates(lat_rad, delta, ha_rad);

    // Apply topocentric parallax correction for the moon
    // Horizontal parallax: HP = arcsin(Earth radius / moon distance)
    const EARTH_RADIUS_KM: f64 = 6378.14;
    let horizontal_parallax = (EARTH_RADIUS_KM / distance).asin(); // in radians

    // Parallax correction depends on altitude
    // At horizon: full horizontal parallax; at zenith: zero
    let altitude_geocentric_rad = altitude_geocentric * DEG_TO_RAD;
    let parallax_correction = horizontal_parallax * altitude_geocentric_rad.cos();
    let altitude = altitude_geocentric - (parallax_correction * RAD_TO_DEG);

    // Calculate phase angle and illumination
    let (phase_angle, illumination) = calculate_phase_illumination(dt);

    // Calculate angular diameter (in arcminutes)
    let angular_diameter = 2.0 * (MOON_MEAN_RADIUS / distance).atan() * RAD_TO_DEG * 60.0;

    LunarPosition {
        altitude,
        azimuth,
        distance,
        illumination,
        phase_angle,
        angular_diameter,
    }
}

/// Calculate phase angle and illumination fraction
fn calculate_phase_illumination<T: TimeZone>(dt: &DateTime<T>) -> (f64, f64) {
    let jd = julian_day(dt);
    let t = julian_century(jd);

    let d = moon_mean_elongation(t) * DEG_TO_RAD;
    let m = sun_mean_anomaly_moon(t) * DEG_TO_RAD;
    let m_prime = moon_mean_anomaly(t) * DEG_TO_RAD;

    // Illumination angle (0° = full moon, 180° = new moon)
    let illum_angle = 180.0 - d * RAD_TO_DEG - 6.289 * m_prime.sin() + 2.100 * m.sin()
        - 1.274 * (2.0 * d - m_prime).sin()
        - 0.658 * (2.0 * d).sin()
        - 0.214 * (2.0 * m_prime).sin()
        - 0.110 * d.sin();

    let illum_angle = normalize_degrees(illum_angle);

    // Illumination fraction
    let i = illum_angle * DEG_TO_RAD;
    let illumination = (1.0 + i.cos()) / 2.0;

    // Convert to orbital phase angle (0° = new moon, 180° = full moon)
    let phase_angle = normalize_degrees(180.0 - illum_angle);

    (phase_angle, illumination)
}

/// Calculate all major lunar phases for a given month.
///
/// Returns the times of all four major lunar phases (New, First Quarter, Full, Last Quarter)
/// that occur during the specified month.
///
/// # Arguments
///
/// * `year` - Year (can be negative for BCE years)
/// * `month` - Month (1-12)
///
/// # Returns
///
/// A vector of `LunarPhase` structs with UTC times, sorted chronologically.
/// Typically returns 4 phases per month, but may return 3-5 depending on timing.
///
/// # Examples
///
/// ```
/// use solunatus::prelude::*;
///
/// let phases = get_lunar_phases_for_month(2025, 10).unwrap();
/// for phase in phases {
///     println!("{:?}: {}", phase.phase_type, phase.datetime.format("%Y-%m-%d %H:%M UTC"));
/// }
/// ```
#[must_use]
pub fn lunar_phases(year: i32, month: u32) -> Vec<LunarPhase> {
    let approx_k = (year as f64 + (month as f64 - 0.5) / 12.0 - 2000.0) * 12.3685;
    let phase_offsets = [
        (LunarPhaseType::NewMoon, 0.0),
        (LunarPhaseType::FirstQuarter, 0.25),
        (LunarPhaseType::FullMoon, 0.5),
        (LunarPhaseType::LastQuarter, 0.75),
    ];

    let mut phases = Vec::new();

    for offset in -2..=2 {
        let k_integer = (approx_k + offset as f64).round();
        for &(phase_type, fraction) in &phase_offsets {
            let k = k_integer + fraction;
            let Some(dt) = lunar_phase_datetime(k, phase_type) else {
                continue; // Skip invalid dates (extremely rare)
            };

            if dt.year() == year && dt.month() == month {
                phases.push(LunarPhase {
                    phase_type,
                    datetime: dt,
                });
            }
        }
    }

    phases.sort_by_key(|a| a.datetime);
    phases.dedup_by(|a, b| a.datetime == b.datetime && a.phase_type == b.phase_type);
    phases
}

/// One periodic term of the phase correction: `coefficient · E^e_power ·
/// sin(m·M + m_prime·M′ + f·F + omega·Ω)`.
struct PhaseTerm {
    e_power: i32,
    m: f64,
    m_prime: f64,
    f: f64,
    omega: f64,
}

const fn term(e_power: i32, m: i32, m_prime: i32, f: i32, omega: i32) -> PhaseTerm {
    PhaseTerm {
        e_power,
        m: m as f64,
        m_prime: m_prime as f64,
        f: f as f64,
        omega: omega as f64,
    }
}

/// Periodic terms for new and full moon (Meeus ch. 49): the coefficient for
/// new moon, the coefficient for full moon, and the shared argument.
const NEW_FULL_TERMS: &[(f64, f64, PhaseTerm)] = &[
    (-0.40720, -0.40614, term(0, 0, 1, 0, 0)),
    (0.17241, 0.17302, term(1, 1, 0, 0, 0)),
    (0.01608, 0.01614, term(0, 0, 2, 0, 0)),
    (0.01039, 0.01043, term(0, 0, 0, 2, 0)),
    (0.00739, 0.00734, term(1, -1, 1, 0, 0)),
    (-0.00514, -0.00515, term(1, 1, 1, 0, 0)),
    (0.00208, 0.00209, term(2, 2, 0, 0, 0)),
    (-0.00111, -0.00111, term(0, 0, 1, -2, 0)),
    (-0.00057, -0.00057, term(0, 0, 1, 2, 0)),
    (0.00056, 0.00056, term(1, 1, 2, 0, 0)),
    (-0.00042, -0.00042, term(0, 0, 3, 0, 0)),
    (0.00042, 0.00042, term(1, 1, 0, 2, 0)),
    (0.00038, 0.00038, term(1, 1, 0, -2, 0)),
    (-0.00024, -0.00024, term(1, -1, 2, 0, 0)),
    (-0.00017, -0.00017, term(0, 0, 0, 0, 1)),
    (-0.00007, -0.00007, term(0, 2, 1, 0, 0)),
    (0.00004, 0.00004, term(0, 0, 2, -2, 0)),
    (0.00004, 0.00004, term(0, 3, 0, 0, 0)),
    (0.00003, 0.00003, term(0, 1, 1, -2, 0)),
    (0.00003, 0.00003, term(0, 0, 2, 2, 0)),
    (-0.00003, -0.00003, term(0, 1, 1, 2, 0)),
    (0.00003, 0.00003, term(0, -1, 1, 2, 0)),
    (-0.00002, -0.00002, term(0, -1, 1, -2, 0)),
    (-0.00002, -0.00002, term(0, 1, 3, 0, 0)),
    (0.00004, 0.00004, term(0, 0, 4, 0, 0)),
];

/// Periodic terms for first and last quarter (Meeus ch. 49).
const QUARTER_TERMS: &[(f64, PhaseTerm)] = &[
    (-0.62801, term(0, 0, 1, 0, 0)),
    (0.17172, term(1, 1, 0, 0, 0)),
    (-0.01183, term(1, 1, 1, 0, 0)),
    (0.00862, term(0, 0, 2, 0, 0)),
    (0.00804, term(0, 0, 0, 2, 0)),
    (0.00454, term(1, -1, 1, 0, 0)),
    (0.00204, term(2, 2, 0, 0, 0)),
    (-0.00180, term(0, 0, 1, -2, 0)),
    (-0.00070, term(0, 0, 1, 2, 0)),
    (-0.00040, term(0, 0, 3, 0, 0)),
    (-0.00034, term(1, -1, 2, 0, 0)),
    (0.00032, term(1, 1, 0, 2, 0)),
    (0.00032, term(1, 1, 0, -2, 0)),
    (-0.00028, term(2, 2, 1, 0, 0)),
    (0.00027, term(1, 1, 2, 0, 0)),
    (-0.00017, term(0, 0, 0, 0, 1)),
    (-0.00005, term(0, -1, 1, -2, 0)),
    (0.00004, term(0, 0, 2, 2, 0)),
    (-0.00004, term(0, 1, 1, 2, 0)),
    (0.00004, term(0, -2, 1, 0, 0)),
    (0.00003, term(0, 1, 1, -2, 0)),
    (0.00003, term(0, 3, 0, 0, 0)),
    (0.00002, term(0, 0, 2, -2, 0)),
    (0.00002, term(0, -1, 1, 2, 0)),
    (-0.00002, term(0, 1, 3, 0, 0)),
];

/// Planetary arguments A1–A14 (Meeus ch. 49): coefficient, constant term in
/// degrees, and rate in degrees per lunation `k`. A1 also carries a T² term.
const PLANETARY_TERMS: &[(f64, f64, f64)] = &[
    (0.000325, 299.77, 0.107408),
    (0.000165, 251.88, 0.016321),
    (0.000164, 251.83, 26.651886),
    (0.000126, 349.42, 36.412478),
    (0.000110, 84.66, 18.206239),
    (0.000062, 141.74, 53.303771),
    (0.000060, 207.14, 2.453732),
    (0.000056, 154.84, 7.306860),
    (0.000047, 34.52, 27.261239),
    (0.000042, 207.19, 0.121824),
    (0.000040, 291.34, 1.844379),
    (0.000037, 161.72, 24.198154),
    (0.000035, 239.56, 25.513099),
    (0.000023, 331.55, 3.592518),
];

/// Julian Ephemeris Day of a lunar phase (Meeus ch. 49, full series).
///
/// The result is in Terrestrial (Dynamical) Time, not UTC.
fn lunar_phase_jde(k: f64, phase_type: LunarPhaseType) -> f64 {
    let t = k / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t3 * t;

    let mean_jde =
        2451550.09766 + 29.530588861 * k + 0.00015437 * t2 - 0.000000150 * t3 + 0.00000000073 * t4;

    let e = 1.0 - 0.002516 * t - 0.0000074 * t2;
    let m = (2.5534 + 29.10535670 * k - 0.0000014 * t2 - 0.00000011 * t3) * DEG_TO_RAD;
    let m_prime = (201.5643 + 385.81693528 * k + 0.0107582 * t2 + 0.00001238 * t3
        - 0.000000058 * t4)
        * DEG_TO_RAD;
    let f = (160.7108 + 390.67050284 * k - 0.0016118 * t2 - 0.00000227 * t3 + 0.000000011 * t4)
        * DEG_TO_RAD;
    let omega = (124.7746 - 1.56375588 * k + 0.0020672 * t2 + 0.00000215 * t3) * DEG_TO_RAD;

    let evaluate = |coefficient: f64, term: &PhaseTerm| {
        let argument = term.m * m + term.m_prime * m_prime + term.f * f + term.omega * omega;
        coefficient * e.powi(term.e_power) * argument.sin()
    };

    let periodic: f64 = match phase_type {
        LunarPhaseType::NewMoon => NEW_FULL_TERMS
            .iter()
            .map(|(new, _, term)| evaluate(*new, term))
            .sum(),
        LunarPhaseType::FullMoon => NEW_FULL_TERMS
            .iter()
            .map(|(_, full, term)| evaluate(*full, term))
            .sum(),
        LunarPhaseType::FirstQuarter | LunarPhaseType::LastQuarter => {
            let sum: f64 = QUARTER_TERMS
                .iter()
                .map(|(coefficient, term)| evaluate(*coefficient, term))
                .sum();
            let w = 0.00306 - 0.00038 * e * m.cos() + 0.00026 * m_prime.cos()
                - 0.00002 * (m_prime - m).cos()
                + 0.00002 * (m_prime + m).cos()
                + 0.00002 * (2.0 * f).cos();
            if phase_type == LunarPhaseType::FirstQuarter {
                sum + w
            } else {
                sum - w
            }
        }
    };

    let planetary: f64 = PLANETARY_TERMS
        .iter()
        .enumerate()
        .map(|(index, (coefficient, constant, rate))| {
            let t2_term = if index == 0 { -0.009173 * t2 } else { 0.0 };
            coefficient * ((constant + rate * k + t2_term) * DEG_TO_RAD).sin()
        })
        .sum();

    mean_jde + periodic + planetary
}

/// UTC instant of a lunar phase: the Meeus JDE converted from Terrestrial
/// Time using the same bounded leap-second table (or approximate UT1
/// fallback) as equinoxes and solstices.
fn lunar_phase_datetime(k: f64, phase_type: LunarPhaseType) -> Option<DateTime<chrono::Utc>> {
    let jde = lunar_phase_jde(k, phase_type);
    let year = (2000.0 + (jde - 2451545.0) / 365.25).floor() as i32;
    super::time_scales::tt_jde_to_datetime(jde, year)
}

/// Invert `julian_day` on chrono's proleptic Gregorian calendar, retaining
/// whole seconds. Switching to Julian civil dates before October 1582 would
/// silently move historic events by days when read back as Gregorian.
pub(crate) fn jd_to_datetime(jd: f64) -> Option<DateTime<chrono::Utc>> {
    const UNIX_EPOCH_JD: f64 = 2_440_587.5;
    if !jd.is_finite() {
        return None;
    }
    let seconds = ((jd - UNIX_EPOCH_JD) * 86_400.0).floor();
    DateTime::from_timestamp(seconds as i64, 0)
}

pub(crate) fn resolve_local_datetime<T: TimeZone>(
    timezone: &T,
    naive: &chrono::NaiveDateTime,
) -> Option<DateTime<T>> {
    match timezone.from_local_datetime(naive) {
        LocalResult::Single(dt) => Some(dt),
        LocalResult::Ambiguous(early, _) => Some(early),
        LocalResult::None => {
            // Fall back by nudging forward one hour to recover from DST gaps
            let adjusted = *naive + Duration::hours(1);
            match timezone.from_local_datetime(&adjusted) {
                LocalResult::Single(dt) => Some(dt),
                LocalResult::Ambiguous(early, _) => Some(early),
                LocalResult::None => None,
            }
        }
    }
}

/// Start and end instants of the civil day containing `date`, in its timezone.
///
/// The end is the next local midnight rather than a fixed 24 hours after the
/// start, because days with a daylight-saving change are 23 or 25 hours long.
/// A fixed 24-hour scan misses events in the last hour of a 25-hour day and
/// attributes the first hour of the following day to a 23-hour day.
pub(crate) fn local_day_bounds<T: TimeZone>(
    date: &DateTime<T>,
) -> Option<(DateTime<T>, DateTime<T>)> {
    let tz = date.timezone();
    let civil = date.date_naive();
    let start = resolve_local_datetime(&tz, &civil.and_hms_opt(0, 0, 0)?)?;
    let end = civil
        .succ_opt()
        .and_then(|next| next.and_hms_opt(0, 0, 0))
        .and_then(|naive| resolve_local_datetime(&tz, &naive))
        .filter(|end| *end > start)
        .unwrap_or_else(|| start.clone() + Duration::hours(24));
    Some((start, end))
}

fn refine_crossing<T: TimeZone>(
    location: &Location,
    mut low: DateTime<T>,
    mut high: DateTime<T>,
    threshold: f64,
    seek_rising: bool,
) -> DateTime<T> {
    // Binary search until we reach one-second resolution.
    while (high.timestamp() - low.timestamp()).abs() > 1 {
        let span_secs = high.timestamp() - low.timestamp();
        let mid = low
            .clone()
            .checked_add_signed(Duration::seconds(span_secs / 2))
            .unwrap();
        let mid_alt = lunar_position(location, &mid).altitude - threshold;

        if seek_rising {
            if mid_alt >= 0.0 {
                high = mid;
            } else {
                low = mid;
            }
        } else if mid_alt <= 0.0 {
            high = mid;
        } else {
            low = mid;
        }
    }

    high
}

fn search_rise_or_set<T: TimeZone>(
    location: &Location,
    date: &DateTime<T>,
    threshold: f64,
    seek_rising: bool,
) -> Option<DateTime<T>> {
    let (start, end) = local_day_bounds(date)?;

    let step = Duration::minutes(5);
    let mut prev_dt = start.clone();
    let mut prev_alt = lunar_position(location, &prev_dt).altitude - threshold;

    loop {
        let current = prev_dt.clone().checked_add_signed(step)?;
        if current > end {
            break;
        }
        let alt = lunar_position(location, &current).altitude - threshold;
        let crossing = if seek_rising {
            prev_alt <= 0.0 && alt >= 0.0
        } else {
            prev_alt >= 0.0 && alt <= 0.0
        };

        if crossing {
            return Some(refine_crossing(
                location,
                prev_dt,
                current,
                threshold,
                seek_rising,
            ));
        }

        prev_dt = current;
        prev_alt = alt;
    }

    None
}

/// Calculate the time of a lunar event (moonrise or moonset) for a given date.
///
/// Finds when the moon rises above or sets below the horizon, accounting for
/// atmospheric refraction and the moon's angular diameter.
///
/// # Arguments
///
/// * `location` - Geographic location
/// * `date` - Date for calculation (time component is ignored)
/// * `event` - Type of lunar event (`Moonrise` or `Moonset`)
///
/// # Returns
///
/// - `Some(DateTime)` - The time when the event occurs in the input timezone
/// - `None` - The event doesn't occur on this date
///
/// # Examples
///
/// ```
/// use solunatus::prelude::*;
/// use solunatus::astro::moon::{lunar_event_time, LunarEvent};
/// use chrono::Local;
/// use chrono_tz::America::Chicago;
///
/// let location = Location::new(41.8781, -87.6298).unwrap(); // Chicago
/// let now = Local::now().with_timezone(&Chicago);
///
/// if let Some(moonrise) = lunar_event_time(&location, &now, LunarEvent::Moonrise) {
///     println!("Moonrise: {}", moonrise.format("%H:%M:%S"));
/// }
/// ```
pub fn lunar_event_time<T: TimeZone>(
    location: &Location,
    date: &DateTime<T>,
    event: LunarEvent,
) -> Option<DateTime<T>> {
    // Altitude threshold accounts for refraction (34') + lunar semi-diameter (~16')
    let altitude_threshold = -0.834;

    match event {
        LunarEvent::Moonrise => search_rise_or_set(location, date, altitude_threshold, true),
        LunarEvent::Moonset => search_rise_or_set(location, date, altitude_threshold, false),
    }
}

/// Kind of lunar apsis (orbital distance extremum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LunarApsisKind {
    /// Perigee (moon closest to Earth, ~356,000–370,000 km)
    Perigee,
    /// Apogee (moon farthest from Earth, ~404,000–407,000 km)
    Apogee,
}

/// A lunar apsis event: the moment the moon reaches perigee or apogee.
#[derive(Debug, Clone)]
pub struct LunarApsis {
    /// Whether this is a perigee or apogee
    pub kind: LunarApsisKind,
    /// UTC time of the distance extremum, or approximate UT1 outside the
    /// known leap-second interval (see the module accuracy notes).
    pub datetime: DateTime<chrono::Utc>,
    /// Earth–moon distance at the extremum in kilometers
    pub distance_km: f64,
}

/// Full moons at or closer than this distance are commonly called supermoons.
pub const SUPERMOON_DISTANCE_KM: f64 = 360_000.0;

fn lunar_distance<T: TimeZone>(dt: &DateTime<T>) -> f64 {
    lunar_distance_at_jde(time_scales::datetime_to_tt_jde(dt))
}

/// Refine a bracketed distance extremum with ternary search (sub-minute precision).
fn refine_apsis(mut lo_jde: f64, mut hi_jde: f64, minimize: bool) -> Option<LunarApsis> {
    for _ in 0..50 {
        let third = (hi_jde - lo_jde) / 3.0;
        let m1 = lo_jde + third;
        let m2 = hi_jde - third;
        let f1 = lunar_distance_at_jde(m1);
        let f2 = lunar_distance_at_jde(m2);
        if (f1 < f2) == minimize {
            hi_jde = m2;
        } else {
            lo_jde = m1;
        }
    }

    let jde = (lo_jde + hi_jde) / 2.0;
    Some(LunarApsis {
        kind: if minimize {
            LunarApsisKind::Perigee
        } else {
            LunarApsisKind::Apogee
        },
        datetime: time_scales::tt_jde_to_datetime(jde, jd_to_datetime(jde)?.year())?,
        distance_km: lunar_distance_at_jde(jde),
    })
}

/// Find the next lunar perigee and apogee after a given time.
///
/// Scans 30 days forward (one full anomalistic month plus margin) for the
/// distance extrema of the lunar orbit and refines each to sub-minute
/// numerical precision in TT. The physical event time is approximate.
/// This uses the same geocentric distance series as [`lunar_position`]
/// and the same TT-to-civil conversion as lunar phases.
///
/// # Returns
///
/// The first perigee and first apogee found strictly after the input,
/// in chronological order. Events outside the scan or the representable
/// date range are omitted.
///
/// # Examples
///
/// ```
/// use solunatus::astro::moon::{next_lunar_apsides, LunarApsisKind};
/// use chrono::Utc;
///
/// let apsides = next_lunar_apsides(&Utc::now());
/// for apsis in apsides {
///     println!("{:?}: {} at {:.0} km", apsis.kind, apsis.datetime, apsis.distance_km);
/// }
/// ```
#[must_use]
pub fn next_lunar_apsides<T: TimeZone>(after: &DateTime<T>) -> Vec<LunarApsis> {
    const HORIZON_HOURS: i32 = 30 * 24;
    let mut perigee: Option<LunarApsis> = None;
    let mut apogee: Option<LunarApsis> = None;

    // Use fixed TT hours so a second query refines the same bracket even
    // when the extremum is flat. Include the preceding sample to catch
    // events in the first half hour. Keep only events after the input time.
    let after_utc = after.with_timezone(&chrono::Utc);
    let start_hour = (time_scales::datetime_to_tt_jde(after) * 24.0).floor();
    let sample = |hour: i32| (start_hour + f64::from(hour)) / 24.0;
    let mut prev2 = lunar_distance_at_jde(sample(-1));
    let mut prev1 = lunar_distance_at_jde(sample(0));

    for hour in 0..=HORIZON_HOURS {
        let current = lunar_distance_at_jde(sample(hour + 1));

        if prev1 < prev2 && prev1 < current && perigee.is_none() {
            perigee = refine_apsis(sample(hour - 1), sample(hour + 1), true)
                .filter(|apsis| apsis.datetime > after_utc);
        } else if prev1 > prev2 && prev1 > current && apogee.is_none() {
            apogee = refine_apsis(sample(hour - 1), sample(hour + 1), false)
                .filter(|apsis| apsis.datetime > after_utc);
        }

        if perigee.is_some() && apogee.is_some() {
            break;
        }

        prev2 = prev1;
        prev1 = current;
    }

    let mut apsides: Vec<LunarApsis> = [perigee, apogee].into_iter().flatten().collect();
    apsides.sort_by_key(|apsis| apsis.datetime);
    apsides
}

/// Whether a lunar phase event is a supermoon.
///
/// Uses the common definition: a full moon whose Earth–moon distance is at
/// most [`SUPERMOON_DISTANCE_KM`] (360,000 km). Always `false` for phases
/// other than full moon.
#[must_use]
pub fn is_supermoon(phase: &LunarPhase) -> bool {
    phase.phase_type == LunarPhaseType::FullMoon
        && lunar_distance(&phase.datetime) <= SUPERMOON_DISTANCE_KM
}

/// Major lunar phases in the calendar months before, of, and after `dt`.
///
/// Returns the phases sorted chronologically (UTC). This always brackets
/// `dt` with at least the two preceding and two following phases, regardless
/// of where in the month `dt` falls.
#[must_use]
pub fn lunar_phases_near<T: TimeZone>(dt: &DateTime<T>) -> Vec<LunarPhase> {
    let utc = dt.with_timezone(&chrono::Utc);
    let (year, month) = (utc.year(), utc.month());
    let prev = if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    };
    let next = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };

    let mut phases: Vec<LunarPhase> = [prev, (year, month), next]
        .into_iter()
        .flat_map(|(y, m)| lunar_phases(y, m))
        .collect();
    phases.sort_by_key(|a| a.datetime);
    phases.dedup_by(|a, b| a.datetime == b.datetime && a.phase_type == b.phase_type);
    phases
}

/// Age of the moon in days: time elapsed since the most recent new moon.
///
/// Uses the Meeus new-moon times from [`lunar_phases`], so it agrees with the
/// phase list shown alongside it. (Scaling the current phase angle to a mean
/// 29.53-day month instead is off by up to ~0.9 days because the moon's
/// orbital speed varies.)
///
/// # Examples
///
/// ```
/// use chrono::{TimeZone, Utc};
/// use solunatus::astro::moon::lunar_age_days;
///
/// // New moon: 2025-10-21 12:25 UTC; one day later the moon is ~1 day old.
/// let dt = Utc.with_ymd_and_hms(2025, 10, 22, 12, 25, 0).unwrap();
/// assert!((lunar_age_days(&dt) - 1.0).abs() < 0.05);
/// ```
#[must_use]
pub fn lunar_age_days<T: TimeZone>(dt: &DateTime<T>) -> f64 {
    let utc = dt.with_timezone(&chrono::Utc);
    // A lunation can skip February, so include two preceding months.
    // A linear month index handles both year boundaries and negative years.
    let month_index = utc.year() * 12 + utc.month0() as i32;
    (0..=2)
        .map(|offset| month_index - offset)
        .flat_map(|month| lunar_phases(month.div_euclid(12), month.rem_euclid(12) as u32 + 1))
        .filter(|phase| phase.phase_type == LunarPhaseType::NewMoon && phase.datetime <= utc)
        .map(|phase| phase.datetime)
        .max()
        .map_or(0.0, |new_moon| {
            (utc - new_moon).num_seconds() as f64 / 86_400.0
        })
}

/// Get the descriptive name of a lunar phase from its phase angle.
///
/// Converts a numeric phase angle to a human-readable phase name.
/// Uses astronomical conventions with narrower boundaries for primary phases.
///
/// # Arguments
///
/// * `phase_angle` - Phase angle in degrees (0° = new moon, 180° = full moon)
///
/// # Returns
///
/// A string describing the lunar phase:
/// - "New Moon" (0° ± 11.25°)
/// - "Waxing Crescent" (11.25° - 78.75°)
/// - "First Quarter" (78.75° - 101.25°)
/// - "Waxing Gibbous" (101.25° - 168.75°)
/// - "Full Moon" (168.75° - 191.25°)
/// - "Waning Gibbous" (191.25° - 258.75°)
/// - "Last Quarter" (258.75° - 281.25°)
/// - "Waning Crescent" (281.25° - 348.75°)
///
/// # Examples
///
/// ```
/// use solunatus::astro::moon::phase_name;
///
/// assert_eq!(phase_name(0.0), "New Moon");
/// assert_eq!(phase_name(90.0), "First Quarter");
/// assert_eq!(phase_name(180.0), "Full Moon");
/// ```
#[must_use]
pub fn phase_name(phase_angle: f64) -> &'static str {
    match phase_angle {
        a if a < 11.25 => "New Moon",
        a if a < 78.75 => "Waxing Crescent",
        a if a < 101.25 => "First Quarter",
        a if a < 168.75 => "Waxing Gibbous",
        a if a < 191.25 => "Full Moon",
        a if a < 258.75 => "Waning Gibbous",
        a if a < 281.25 => "Last Quarter",
        a if a < 348.75 => "Waning Crescent",
        _ => "New Moon",
    }
}

/// Get an emoji representing a lunar phase from its phase angle.
///
/// Converts a numeric phase angle to a moon emoji character.
/// Uses astronomical conventions with narrower boundaries for primary phases.
///
/// # Arguments
///
/// * `phase_angle` - Phase angle in degrees (0° = new moon, 180° = full moon)
///
/// # Returns
///
/// A moon emoji:
/// - 🌑 New Moon (0° ± 11.25°)
/// - 🌒 Waxing Crescent (11.25° - 78.75°)
/// - 🌓 First Quarter (78.75° - 101.25°)
/// - 🌔 Waxing Gibbous (101.25° - 168.75°)
/// - 🌕 Full Moon (168.75° - 191.25°)
/// - 🌖 Waning Gibbous (191.25° - 258.75°)
/// - 🌗 Last Quarter (258.75° - 281.25°)
/// - 🌘 Waning Crescent (281.25° - 348.75°)
///
/// # Examples
///
/// ```
/// use solunatus::astro::moon::phase_emoji;
///
/// assert_eq!(phase_emoji(0.0), "🌑");
/// assert_eq!(phase_emoji(180.0), "🌕");
/// ```
#[must_use]
pub fn phase_emoji(phase_angle: f64) -> &'static str {
    match phase_angle {
        a if a < 11.25 => "🌑",
        a if a < 78.75 => "🌒",
        a if a < 101.25 => "🌓",
        a if a < 168.75 => "🌔",
        a if a < 191.25 => "🌕",
        a if a < 258.75 => "🌖",
        a if a < 281.25 => "🌗",
        a if a < 348.75 => "🌘",
        _ => "🌑",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use std::collections::HashSet;

    #[test]
    fn moon_bearing_projects_consistently_at_mid_latitudes() {
        // At fixed longitude east is independent of latitude. North is a
        // linear combination of cos(latitude) and sin(latitude). Hence the
        // sum of north/east at ±45° cancels its sine term.
        let dt = Utc.with_ymd_and_hms(2026, 9, 18, 20, 0, 0).unwrap();
        let cot = |lat| {
            let pos = lunar_position(&Location::new(lat, -71.0).unwrap(), &dt);
            1.0 / pos.azimuth.to_radians().tan()
        };
        assert!((cot(45.0) + cot(-45.0) - std::f64::consts::SQRT_2 * cot(0.0)).abs() < 1e-9);
    }

    #[test]
    fn polar_moon_bearing_tracks_local_meridian() {
        // At either pole the same sky is seen from each longitude. Only
        // the reference meridian for the horizontal axes changes.
        let dt = Utc.with_ymd_and_hms(2026, 9, 18, 20, 0, 0).unwrap();
        for latitude in [90.0_f64, -90.0] {
            let bearing = |lon| lunar_position(&Location::new(latitude, lon).unwrap(), &dt).azimuth;
            let rotation = normalize_degrees_signed(bearing(90.0) - bearing(0.0));
            assert!((rotation - latitude).abs() < 1e-8, "rotation = {rotation}");
        }
    }

    #[test]
    fn distance_matches_meeus_example_47a() {
        // Astronomical Algorithms, 2nd ed., Example 47.a, 1992-04-12 00:00 TT.
        let distance = lunar_distance_at_jde(2_448_724.5);
        assert!((distance - 368_409.7).abs() < 0.05, "{distance} km");
    }

    // JPL Horizons DE441, retrieved 2027-01-01 via https://ssd.jpl.nasa.gov/api/horizons.api
    // COMMAND=301, CENTER=500@399, EPHEM_TYPE=VECTORS, VEC_TABLE=6,
    // VEC_CORR=NONE, OUT_UNITS=KM-S. RG is the geometric center-to-center
    // range in km. Use TIME_TYPE=UT for civil timestamps, TDB for raw JDEs.
    #[test]
    fn geocentric_distance_matches_horizons() {
        // Compare the series directly at dynamical epochs to avoid assumptions
        // about historical UT1 and future leap seconds. TDB and TT differ by
        // less than 2 ms, negligible at this tolerance.
        for (jde, expected) in [
            (2_433_447.0, 403_864.053), // 1950-06-14 12:00
            (2_461_452.5, 368_551.010), // 2027-02-16 00:00
            (2_484_487.0, 369_114.680), // 2090-03-11 12:00
        ] {
            let km = lunar_distance_at_jde(jde);
            assert!((km - expected).abs() < 10.0, "{jde}: {km} km");
        }

        for (month, day, hour, expected) in [(2, 16, 0, 368_547.840), (4, 5, 12, 389_728.544)] {
            let utc = Utc.with_ymd_and_hms(2027, month, day, hour, 0, 0).unwrap();
            let pos = lunar_position(&Location::new(0.0, 0.0).unwrap(), &utc);
            let other = lunar_position(&Location::new(-33.9, 151.2).unwrap(), &utc);
            assert_eq!(pos.distance, other.distance);
            assert!(
                (pos.distance - expected).abs() < 10.0,
                "{utc}: {} km",
                pos.distance
            );
        }
    }

    #[test]
    fn february_2027_apsides_match_horizons() {
        // Same Horizons settings, one-minute steps. RR changes sign between
        // 13:30 and 13:31 UTC on Feb 3, and 07:30 and 07:31 UTC on Feb 19.
        let after = Utc.with_ymd_and_hms(2027, 2, 1, 0, 0, 0).unwrap();
        let apsides = next_lunar_apsides(&after);
        let expected = [
            (LunarApsisKind::Apogee, 3, 13, 31, 406_189.485),
            (LunarApsisKind::Perigee, 19, 7, 31, 361_016.556),
        ];
        assert_eq!(apsides.len(), expected.len());
        for (apsis, (kind, day, hour, minute, km)) in apsides.iter().zip(expected) {
            let utc = Utc.with_ymd_and_hms(2027, 2, day, hour, minute, 0).unwrap();
            assert_eq!(apsis.kind, kind);
            assert!(
                (apsis.datetime - utc).num_seconds().abs() < 180,
                "{apsis:?}"
            );
            assert!((apsis.distance_km - km).abs() < 10.0, "{apsis:?}");
        }
    }

    #[test]
    fn apsis_in_the_first_half_hour_is_not_skipped_or_repeated() {
        // Start within one sample of the Feb 19 perigee (Horizons above).
        let after = Utc.with_ymd_and_hms(2027, 2, 19, 7, 15, 0).unwrap();
        let first = next_lunar_apsides(&after);
        assert_eq!(first[0].kind, LunarApsisKind::Perigee);
        assert!(first[0].datetime > after);
        assert!(first[0].datetime - after < Duration::minutes(30));
        let following = next_lunar_apsides(&first[0].datetime);
        assert_eq!(following[0].kind, LunarApsisKind::Apogee);
        assert!(following.iter().all(|a| a.datetime > first[0].datetime));
    }

    #[test]
    fn supermoon_uses_the_corrected_range() {
        // USNO gives 03:39 UT (https://aa.usno.navy.mil/api/moon/phases/date?date=1994-05-24&nump=2).
        // Horizons RG = 359786.336 km at 03:39:22, just inside the
        // 360000 km threshold. The former series put it outside.
        let full = LunarPhase {
            phase_type: LunarPhaseType::FullMoon,
            datetime: Utc.with_ymd_and_hms(1994, 5, 25, 3, 39, 22).unwrap(),
        };
        assert!(is_supermoon(&full));
    }

    #[test]
    fn apsides_have_physical_distances_and_ordering() {
        let after = Utc.with_ymd_and_hms(2025, 10, 1, 0, 0, 0).unwrap();
        let apsides = next_lunar_apsides(&after);

        assert_eq!(apsides.len(), 2, "expected one perigee and one apogee");

        let perigee = apsides
            .iter()
            .find(|a| a.kind == LunarApsisKind::Perigee)
            .expect("perigee");
        let apogee = apsides
            .iter()
            .find(|a| a.kind == LunarApsisKind::Apogee)
            .expect("apogee");

        // Physical bounds of the lunar orbit (with margin for the truncated series).
        assert!(
            (354_000.0..=372_000.0).contains(&perigee.distance_km),
            "perigee distance {} km out of range",
            perigee.distance_km
        );
        assert!(
            (402_000.0..=408_000.0).contains(&apogee.distance_km),
            "apogee distance {} km out of range",
            apogee.distance_km
        );

        for apsis in &apsides {
            assert!(apsis.datetime > after);
            let days_ahead = apsis.datetime.signed_duration_since(after).num_days();
            assert!(days_ahead <= 30, "apsis {} days ahead", days_ahead);
        }
    }

    #[test]
    fn nov_2025_full_moon_is_supermoon() {
        // The November 2025 full moon (Nov 5) was the closest of the year
        // (~356,980 km), well inside the 360,000 km supermoon threshold.
        let phases = lunar_phases(2025, 11);
        let full = phases
            .iter()
            .find(|p| p.phase_type == LunarPhaseType::FullMoon)
            .expect("full moon in Nov 2025");
        assert!(
            is_supermoon(full),
            "Nov 2025 full moon should be a supermoon"
        );

        // A full moon near apogee must not be flagged: April 2025 (micro moon).
        let phases = lunar_phases(2025, 4);
        let full = phases
            .iter()
            .find(|p| p.phase_type == LunarPhaseType::FullMoon)
            .expect("full moon in Apr 2025");
        assert!(!is_supermoon(full), "Apr 2025 full moon is a micromoon");
    }

    /// Meeus, "Astronomical Algorithms", Example 49.a: the new moon of
    /// February 1977 falls at JDE 2443192.65118 (February 18, 03:37:42 TD).
    #[test]
    fn meeus_example_49a_new_moon_february_1977() {
        let jde = lunar_phase_jde(-283.0, LunarPhaseType::NewMoon);
        assert!(
            (jde - 2443192.65118).abs() < 0.00002,
            "JDE {jde:.5} differs from Meeus reference 2443192.65118"
        );
    }

    /// Meeus Example 49.b: the last quarter of January 2044 falls at
    /// JDE 2467636.49186 (January 21, 23:47:07 TD).
    #[test]
    fn meeus_example_49b_last_quarter_january_2044() {
        let jde = lunar_phase_jde(544.75, LunarPhaseType::LastQuarter);
        assert!(
            (jde - 2467636.49186).abs() < 0.00002,
            "JDE {jde:.5} differs from Meeus reference 2467636.49186"
        );
    }

    /// USNO publishes Universal Time rounded to the minute:
    /// https://aa.usno.navy.mil/calculated/moon/phases?date=2025-10-06&format=p&nump=50&submit=Get+Data
    /// Independently checked 2026-11-09. UT1 and UTC differ by less than
    /// one second in this sample; these are not second-precision fixtures. Each phase
    /// type must match its published time, which requires the complete series
    /// and the Terrestrial Time to UTC conversion.
    #[test]
    fn phase_times_match_published_universal_time_minutes() {
        use LunarPhaseType::{FirstQuarter, FullMoon, LastQuarter, NewMoon};

        let published = [
            (FullMoon, (2025, 10, 7, 3, 47)),
            (NewMoon, (2025, 10, 21, 12, 25)),
            (FirstQuarter, (2025, 10, 29, 16, 21)),
            (FullMoon, (2025, 11, 5, 13, 19)),
            (LastQuarter, (2025, 11, 12, 5, 28)),
            (NewMoon, (2025, 11, 20, 6, 47)),
            (FirstQuarter, (2025, 11, 28, 6, 59)),
            (FullMoon, (2025, 12, 4, 23, 14)),
            (LastQuarter, (2025, 12, 11, 20, 52)),
            (NewMoon, (2025, 12, 20, 1, 43)),
            (FirstQuarter, (2025, 12, 27, 19, 10)),
        ];

        for (phase_type, (year, month, day, hour, minute)) in published {
            let expected = Utc
                .with_ymd_and_hms(year, month, day, hour, minute, 0)
                .unwrap();
            let computed = lunar_phases(year, month)
                .into_iter()
                .filter(|phase| phase.phase_type == phase_type)
                .min_by_key(|phase| (phase.datetime - expected).num_seconds().abs())
                .unwrap_or_else(|| panic!("no {phase_type:?} in {year}-{month}"));
            // Published times are rounded to the minute; allow a few seconds
            // more for the phase-series approximation and UT1−UTC difference.
            let off = (computed.datetime - expected).num_seconds();
            assert!(
                off.abs() <= 40,
                "{phase_type:?} {} is {off} s from published {expected}",
                computed.datetime
            );
        }
    }

    #[test]
    fn oct_2025_full_moon_matches_usno() {
        let phases = lunar_phases(2025, 10);
        let full = phases
            .iter()
            .find(|phase| matches!(phase.phase_type, LunarPhaseType::FullMoon))
            .expect("full moon not returned for October 2025");

        let expected = Utc.with_ymd_and_hms(2025, 10, 7, 3, 47, 0).unwrap();

        let diff = full
            .datetime
            .signed_duration_since(expected)
            .num_seconds()
            .abs();
        assert!(
            diff <= 300,
            "Full Moon differs by {diff} seconds (expected {expected:?}, got {:?})",
            full.datetime
        );
    }

    #[test]
    fn oct_2025_phase_set_complete_and_sorted() {
        let phases = lunar_phases(2025, 10);
        assert!(
            phases
                .windows(2)
                .all(|pair| pair[0].datetime < pair[1].datetime),
            "phases are not strictly increasing chronologically"
        );

        assert!(
            phases.len() >= 4,
            "expected at least four phase entries for October 2025"
        );

        let types: HashSet<LunarPhaseType> = phases.iter().map(|phase| phase.phase_type).collect();
        assert_eq!(
            types.len(),
            4,
            "expected one instance of each primary phase for October 2025"
        );
    }

    /// Days with a daylight-saving change are 23 or 25 hours long; the
    /// rise/set scan must cover exactly the civil day.
    #[test]
    fn rise_and_set_scan_the_whole_civil_day_across_dst_changes() {
        use chrono_tz::America::New_York;

        let location = Location::new(40.7128, -74.0060).unwrap();
        let midday = |y, m, d| New_York.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap();

        // 25-hour day: the moon rose at 23:13 EST, in the final hour.
        let fall_back = midday(2026, 11, 1);
        let moonrise = lunar_event_time(&location, &fall_back, LunarEvent::Moonrise)
            .expect("moonrise late on the 25-hour day");
        assert_eq!(moonrise.date_naive(), fall_back.date_naive());
        assert_eq!(moonrise.format("%H:%M %Z").to_string(), "23:13 EST");

        // 23-hour day: the next moonrise is 00:41 EDT on March 9 and must not
        // be reported as an event of March 8.
        let spring_forward = midday(2026, 3, 8);
        assert_eq!(
            lunar_event_time(&location, &spring_forward, LunarEvent::Moonrise),
            None
        );
        let next_day = lunar_event_time(&location, &midday(2026, 3, 9), LunarEvent::Moonrise)
            .expect("moonrise shortly after midnight on March 9");
        assert_eq!(next_day.format("%m-%d %H:%M").to_string(), "03-09 00:41");

        let (start, end) = local_day_bounds(&fall_back).unwrap();
        assert_eq!((end - start).num_hours(), 25);
        let (start, end) = local_day_bounds(&spring_forward).unwrap();
        assert_eq!((end - start).num_hours(), 23);
    }

    #[test]
    fn lunar_age_after_a_month_without_new_moon() {
        // February 2014 had no new moon. Before the March 1 new moon,
        // the preceding new moon was January 30, about 29.1 days earlier.
        let before = Utc.with_ymd_and_hms(2014, 3, 1, 0, 0, 0).unwrap();
        let age = lunar_age_days(&before);
        assert!((29.0..29.3).contains(&age), "age {age}");

        let after = Utc.with_ymd_and_hms(2014, 3, 1, 12, 0, 0).unwrap();
        let age = lunar_age_days(&after);
        assert!((0.0..0.3).contains(&age), "age {age}");
    }

    #[test]
    fn lunar_age_counts_from_previous_new_moon() {
        // New moon 2025-10-21 12:25 UTC (USNO); first quarter 2025-10-29 16:21.
        let first_quarter = Utc.with_ymd_and_hms(2025, 10, 29, 16, 21, 0).unwrap();
        let age = lunar_age_days(&first_quarter);
        assert!((age - 8.16).abs() < 0.05, "age {age}");

        // Just before a new moon the age approaches a full lunation, and
        // January reaches back into the previous year's December.
        let jan = Utc.with_ymd_and_hms(2026, 1, 2, 0, 0, 0).unwrap();
        let age = lunar_age_days(&jan);
        assert!((12.0..14.5).contains(&age), "age {age}");
    }

    #[test]
    fn invalid_julian_days_are_rejected() {
        for jd in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
            f64::MIN,
        ] {
            assert!(jd_to_datetime(jd).is_none());
        }
    }

    #[test]
    fn julian_day_round_trip_keeps_proleptic_gregorian_dates() {
        for (year, month, day) in [
            (-999, 1, 1),
            (-44, 3, 15),
            (0, 2, 29),
            (1000, 1, 1),
            (1500, 3, 15),
            (1582, 10, 4),
            (1582, 10, 14),
            (1582, 10, 15),
            (1970, 1, 1),
            (2000, 2, 29),
            (3000, 12, 31),
        ] {
            // Exact fractions of a day keep this a test of the calendar,
            // independent of sub-second floating point precision.
            for hour in [0, 6, 12, 18] {
                let original = Utc.with_ymd_and_hms(year, month, day, hour, 0, 0).unwrap();
                assert_eq!(jd_to_datetime(julian_day(&original)), Some(original));
            }
        }
    }
}
