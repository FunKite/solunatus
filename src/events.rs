//! Event collection and organization.
//!
//! Collects astronomical events (solar and lunar) within a time window
//! and organizes them chronologically for display.

use chrono::{DateTime, Duration, TimeZone};
use chrono_tz::Tz;

use crate::astro::{Location, moon, sun};

#[derive(Clone, Copy)]
enum EventSource {
    Solar(sun::SolarEvent),
    Moon(moon::LunarEvent),
}

#[derive(Clone, Copy)]
struct EventDefinition {
    label: &'static str,
    source: EventSource,
}

const EVENT_DEFINITIONS: &[EventDefinition] = &[
    EventDefinition {
        label: "☀️ Solar noon",
        source: EventSource::Solar(sun::SolarEvent::SolarNoon),
    },
    EventDefinition {
        label: "📸 Golden dusk beg",
        source: EventSource::Solar(sun::SolarEvent::GoldenDuskStart),
    },
    EventDefinition {
        label: "🌇 Sunset",
        source: EventSource::Solar(sun::SolarEvent::Sunset),
    },
    EventDefinition {
        label: "📸 Golden dusk end",
        source: EventSource::Solar(sun::SolarEvent::GoldenDuskEnd),
    },
    EventDefinition {
        label: "🌕 Moonrise",
        source: EventSource::Moon(moon::LunarEvent::Moonrise),
    },
    EventDefinition {
        label: "🌆 Civil dusk",
        source: EventSource::Solar(sun::SolarEvent::CivilDusk),
    },
    EventDefinition {
        label: "⛵ Nautical dusk",
        source: EventSource::Solar(sun::SolarEvent::NauticalDusk),
    },
    EventDefinition {
        label: "🌠 Astro dusk",
        source: EventSource::Solar(sun::SolarEvent::AstronomicalDusk),
    },
    EventDefinition {
        label: "🔭 Astro dawn",
        source: EventSource::Solar(sun::SolarEvent::AstronomicalDawn),
    },
    EventDefinition {
        label: "⚓ Nautical dawn",
        source: EventSource::Solar(sun::SolarEvent::NauticalDawn),
    },
    EventDefinition {
        label: "🏙️ Civil dawn",
        source: EventSource::Solar(sun::SolarEvent::CivilDawn),
    },
    EventDefinition {
        label: "📸 Golden dawn beg",
        source: EventSource::Solar(sun::SolarEvent::GoldenDawnStart),
    },
    EventDefinition {
        label: "🌅 Sunrise",
        source: EventSource::Solar(sun::SolarEvent::Sunrise),
    },
    EventDefinition {
        label: "📸 Golden dawn end",
        source: EventSource::Solar(sun::SolarEvent::GoldenDawnEnd),
    },
    EventDefinition {
        label: "🌑 Moonset",
        source: EventSource::Moon(moon::LunarEvent::Moonset),
    },
];

/// Collect events inside the inclusive interval `reference ± |window|`.
/// Costs grow with the span: dark-sky transitions are sampled every minute.
pub fn collect_events_within_window(
    location: &Location,
    reference: &DateTime<Tz>,
    window: Duration,
) -> Vec<(DateTime<Tz>, &'static str)> {
    let span = window.abs();
    let start = reference.checked_sub_signed(span).unwrap_or(*reference);
    let end = reference.checked_add_signed(span).unwrap_or(*reference);
    let mut events = Vec::new();

    // A local day can be 23 or 25 hours long. Step by civil date rather
    // than adding 24 hours, and include a guard day at either end: a solar
    // calculation can land on a neighboring date for a mismatched zone.
    let first = start.date_naive();
    let last = end.date_naive();
    let mut date = first.pred_opt().unwrap_or(first);
    let limit = last.succ_opt().unwrap_or(last);
    let timezone = reference.timezone();
    while date <= limit {
        if let Some(day) = date
            .and_hms_opt(12, 0, 0)
            .and_then(|noon| timezone.from_local_datetime(&noon).earliest())
        {
            for definition in EVENT_DEFINITIONS {
                let maybe_time = match definition.source {
                    EventSource::Solar(event) => sun::solar_event_time(location, &day, event),
                    EventSource::Moon(event) => moon::lunar_event_time(location, &day, event),
                };
                if let Some(time) = maybe_time.filter(|t| *t >= start && *t <= end) {
                    events.push((time, definition.label));
                }
            }
        }
        let Some(next) = date.succ_opt() else { break };
        date = next;
    }

    let dark_windows = calculate_dark_windows(location, start, end, &events);
    events.extend(dark_windows);
    events.sort_by_key(|(dt, _)| *dt);
    events.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    events
}

/// Check if the moon is sufficiently dark with buffer for moon glow.
///
/// Returns true if:
/// - Moon is below horizon now
/// - Moon was below horizon 15 minutes ago (glow has faded)
/// - Moon will be below horizon 15 minutes from now (glow hasn't started)
fn is_moon_sufficiently_dark(
    location: &Location,
    time: &DateTime<Tz>,
    buffer_minutes: i64,
) -> bool {
    // Check moon is below horizon now
    let moon_now = moon::lunar_position(location, time);
    if moon_now.altitude >= 0.0 {
        return false;
    }

    // Check moon was below horizon at buffer time ago (glow has faded)
    if let Some(time_past) = time.checked_sub_signed(Duration::minutes(buffer_minutes)) {
        let moon_past = moon::lunar_position(location, &time_past);
        if moon_past.altitude >= 0.0 {
            return false; // Moon set less than buffer time ago
        }
    }

    // Check moon will be below horizon at buffer time from now (glow hasn't appeared)
    if let Some(time_future) = time.checked_add_signed(Duration::minutes(buffer_minutes)) {
        let moon_future = moon::lunar_position(location, &time_future);
        if moon_future.altitude >= 0.0 {
            return false; // Moon will rise within buffer time
        }
    }

    true
}

const MOON_GLOW_BUFFER_MINUTES: i64 = 15;

fn is_dark(location: &Location, time: &DateTime<Tz>) -> bool {
    // No need for up to three lunar calculations in daylight.
    sun::solar_position(location, time).altitude < -18.0
        && is_moon_sufficiently_dark(location, time, MOON_GLOW_BUFFER_MINUTES)
}

/// Calculate dark window periods when observing conditions are optimal.
///
/// Implements the DSD (Deep Sky Darkness) standard used by astrophotographers:
/// - Sun is below astronomical twilight (-18°)
/// - Moon is below the horizon with a 15-minute buffer to account for moon glow
///
/// The 15-minute buffer after moonset and before moonrise accounts for atmospheric
/// reflection and scattering of moonlight, which can brighten the sky even when
/// the moon is technically below the horizon.
///
/// Reference: APT (Astro Photography Tool) Deep Sky Darkness Calculator
fn calculate_dark_windows(
    location: &Location,
    start: DateTime<Tz>,
    end: DateTime<Tz>,
    events: &[(DateTime<Tz>, &'static str)],
) -> Vec<(DateTime<Tz>, &'static str)> {
    let mut transitions = Vec::new();
    let mut prev = start;
    let mut was_dark = is_dark(location, &prev);
    while prev < end {
        let current = prev
            .checked_add_signed(Duration::minutes(1))
            .unwrap_or(end)
            .min(end);
        let dark = is_dark(location, &current);
        if dark != was_dark {
            let (label, twilight, light_side) = if dark {
                ("🌌 Dark win start", "Astro dusk", prev)
            } else {
                ("🌄 Dark win end", "Astro dawn", current)
            };
            // If the Moon did not limit the transition, use this night's
            // twilight event when nearby, not just the first in the window.
            let snap = if is_moon_sufficiently_dark(location, &light_side, MOON_GLOW_BUFFER_MINUTES)
            {
                events
                    .iter()
                    .find(|(time, name)| {
                        name.contains(twilight) && (*time - prev).abs() <= Duration::minutes(2)
                    })
                    .map(|(time, _)| *time)
            } else {
                None
            };
            let time = snap
                .unwrap_or_else(|| refine_dark_window_transition(location, &prev, &current, dark));
            transitions.push((time, label));
        }
        was_dark = dark;
        prev = current;
    }
    transitions
}

/// Find the next dark-sky window at or after `reference`.
///
/// A dark-sky window is a period where the sun is below astronomical twilight
/// (-18°) and the moon is below the horizon, using the same 15-minute moon-glow
/// buffer as the events timeline (the DSD standard used by astrophotographers).
///
/// Scans forward up to 36 hours. If `reference` is already inside a dark window,
/// the returned window starts at `reference`. The end time is `None` when the
/// window extends beyond the scan horizon (possible at polar latitudes).
pub fn next_dark_window(
    location: &Location,
    reference: &DateTime<Tz>,
) -> Option<(DateTime<Tz>, Option<DateTime<Tz>>)> {
    const STEP_MINUTES: i64 = 5;
    const HORIZON_HOURS: i64 = 36;

    let scan_end = reference.checked_add_signed(Duration::hours(HORIZON_HOURS))?;

    let mut prev = *reference;
    let mut prev_dark = is_dark(location, &prev);
    let mut window_start: Option<DateTime<Tz>> = if prev_dark { Some(prev) } else { None };

    let mut current = prev;
    while current < scan_end {
        current = current.checked_add_signed(Duration::minutes(STEP_MINUTES))?;
        let dark = is_dark(location, &current);

        if dark && !prev_dark && window_start.is_none() {
            window_start = Some(refine_dark_window_transition(
                location, &prev, &current, true,
            ));
        } else if !dark
            && prev_dark
            && let Some(start) = window_start
        {
            let end = refine_dark_window_transition(location, &prev, &current, false);
            return Some((start, Some(end)));
        }

        prev = current;
        prev_dark = dark;
    }

    window_start.map(|start| (start, None))
}

/// Refine dark window transition time using bisection
fn refine_dark_window_transition(
    location: &Location,
    start: &DateTime<Tz>,
    end: &DateTime<Tz>,
    looking_for_start: bool,
) -> DateTime<Tz> {
    const TOLERANCE_SECONDS: i64 = 5; // 5-second precision

    let mut left = *start;
    let mut right = *end;

    while right.signed_duration_since(left).num_seconds() > TOLERANCE_SECONDS {
        let mid = left + (right - left) / 2;
        if is_dark(location, &mid) == looking_for_start {
            right = mid;
        } else {
            left = mid;
        }
    }

    left + (right - left) / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_day_window_keeps_all_events_across_fall_back() {
        let location = Location::new(40.7, -74.0).unwrap();
        let reference = chrono_tz::America::New_York
            .with_ymd_and_hms(2026, 11, 1, 0, 30, 0)
            .unwrap();
        let span = Duration::hours(48);
        let events = collect_events_within_window(&location, &reference, span);
        let rises: Vec<_> = events
            .iter()
            .filter(|(_, name)| name.contains("Sunrise"))
            .map(|(time, _)| time.format("%m-%d").to_string())
            .collect();
        assert_eq!(rises, ["10-30", "10-31", "11-01", "11-02"]);
        assert!(events.iter().all(|(t, _)| (*t - reference).abs() <= span));
        assert!(events.windows(2).all(|w| w[0].0 <= w[1].0 && w[0] != w[1]));
        assert_eq!(
            events,
            collect_events_within_window(&location, &reference, -span)
        );
    }

    #[test]
    fn exact_window_does_not_round_away_partial_seconds() {
        let location = Location::new(40.7, -74.0).unwrap();
        let day = chrono_tz::UTC
            .with_ymd_and_hms(2026, 6, 2, 12, 0, 0)
            .unwrap();
        let sunrise = sun::solar_event_time(&location, &day, sun::SolarEvent::Sunrise).unwrap();
        let shifted = sunrise + Duration::milliseconds(250);
        assert!(collect_events_within_window(&location, &shifted, Duration::zero()).is_empty());
        assert!(
            collect_events_within_window(&location, &shifted, Duration::milliseconds(250))
                .iter()
                .any(|(t, label)| *t == sunrise && label.contains("Sunrise"))
        );
    }

    /// Apia keeps UTC+13 at 171.8°W. Early in the morning, the previous
    /// evening's sunset and dusk are within the 12-hour window and must be
    /// listed alongside the coming sunrise.
    #[test]
    fn date_line_window_includes_the_previous_evening() {
        let location = Location::new(-13.8333, -171.7667).unwrap();
        let reference = chrono_tz::Pacific::Apia
            .with_ymd_and_hms(2026, 11, 10, 2, 0, 0)
            .unwrap();

        let events = collect_events_within_window(&location, &reference, Duration::hours(12));
        let time_of = |name: &str| {
            events
                .iter()
                .find(|(_, label)| label.contains(name))
                .map(|(time, _)| time.format("%m-%d %H:%M").to_string())
        };

        assert_eq!(time_of("Sunset").as_deref(), Some("11-09 18:31"));
        assert_eq!(time_of("Astro dusk").as_deref(), Some("11-09 19:46"));
        assert!(time_of("Sunrise").is_some_and(|t| t.starts_with("11-10 05:5")));
        assert!(
            events.windows(2).all(|pair| pair[0].0 <= pair[1].0),
            "events must be chronological"
        );
    }
}
