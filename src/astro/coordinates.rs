//! Coordinate system transformation utilities.
//!
//! Helpers for converting between astronomical coordinate representations,
//! such as azimuth angles to compass directions.

/// Rotate equatorial coordinates (radians, hour angle positive west) into
/// altitude and clockwise-from-north azimuth (degrees). Use the components
/// directly: dividing by cos(latitude) loses the bearing near either pole.
pub(super) fn horizontal_coordinates(
    latitude: f64,
    declination: f64,
    hour_angle: f64,
) -> (f64, f64) {
    let (sin_lat, cos_lat) = latitude.sin_cos();
    let (sin_dec, cos_dec) = declination.sin_cos();
    let (sin_ha, cos_ha) = hour_angle.sin_cos();
    let east = -cos_dec * sin_ha;
    let north = cos_lat * sin_dec - sin_lat * cos_dec * cos_ha;
    let up = sin_lat * sin_dec + cos_lat * cos_dec * cos_ha;
    let altitude = up.atan2(east.hypot(north)).to_degrees();
    let azimuth = east.atan2(north).to_degrees().rem_euclid(360.0);
    (altitude, if azimuth == 360.0 { 0.0 } else { azimuth })
}

/// Convert altitude-azimuth to compass bearing
pub fn azimuth_to_compass(azimuth: f64) -> &'static str {
    let idx = ((azimuth.rem_euclid(360.0) + 11.25) / 22.5) as usize % 16;
    const COMPASS: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW",
        "NW", "NNW",
    ];
    COMPASS[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizon_rotation_preserves_cardinal_directions() {
        use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};
        for (hour_angle, expected) in [(-FRAC_PI_2, 90.0), (FRAC_PI_2, 270.0)] {
            let (altitude, azimuth) = horizontal_coordinates(FRAC_PI_4, 0.0, hour_angle);
            assert!(altitude.abs() < 1e-10);
            assert!((azimuth - expected).abs() < 1e-10);
        }
        let (altitude, azimuth) = horizontal_coordinates(FRAC_PI_4, 0.0, 0.0);
        assert!((altitude - 45.0).abs() < 1e-10);
        assert!((azimuth - 180.0).abs() < 1e-10);
    }

    #[test]
    fn test_azimuth_to_compass() {
        assert_eq!(azimuth_to_compass(-90.0), "W");
        assert_eq!(azimuth_to_compass(0.0), "N");
        assert_eq!(azimuth_to_compass(45.0), "NE");
        assert_eq!(azimuth_to_compass(90.0), "E");
        assert_eq!(azimuth_to_compass(180.0), "S");
        assert_eq!(azimuth_to_compass(270.0), "W");
    }
}
