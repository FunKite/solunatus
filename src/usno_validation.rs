//! USNO validation module for accuracy verification.
//!
//! This module compares Solunatus astronomical calculations against the
//! U.S. Naval Observatory's official data to verify accuracy. It fetches
//! reference data from the USNO API and generates detailed comparison reports.
//!
//! # Features
//!
//! - Validates solar events (sunrise, sunset, solar noon, twilight times)
//! - Validates lunar events (moonrise, moonset)
//! - Compares times to ±1 minute precision
//! - Generates HTML validation reports
//! - Status indicators: Pass (±7 min), Warning (±10 min), Fail (>10 min)
//!
//! # Examples
//!
//! ```no_run
//! use solunatus::usno_validation::generate_validation_report;
//! use solunatus::astro::Location;
//! use chrono::Utc;
//! use chrono_tz::America::New_York;
//!
//! let location = Location::new(42.36, -71.06).unwrap();
//! let now = Utc::now().with_timezone(&New_York);
//!
//! let report = generate_validation_report(
//!     &location,
//!     &New_York,
//!     Some("Boston".to_string()),
//!     &now,
//! ).unwrap();
//!
//! println!("Validation: {}/{} events passed",
//!          report.results.iter().filter(|r| matches!(r.status, solunatus::usno_validation::ValidationStatus::Pass)).count(),
//!          report.results.len());
//! ```

use crate::astro::*;
use crate::events;
use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Duration as ChronoDuration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use serde::Deserialize;
use std::collections::HashMap;
use std::{thread, time::Duration};

const USNO_API_BASE: &str = "https://aa.usno.navy.mil/api/rstt/oneday";

#[derive(Clone, Copy)]
struct UsnoFetchPolicy {
    attempts: u32,
    timeout: Duration,
    retry_delay: Duration,
}

const USNO_PRIMARY_FETCH_POLICY: UsnoFetchPolicy = UsnoFetchPolicy {
    attempts: 3,
    timeout: Duration::from_secs(10),
    retry_delay: Duration::from_secs(1),
};

const USNO_CONTEXT_FETCH_POLICY: UsnoFetchPolicy = UsnoFetchPolicy {
    attempts: 1,
    timeout: Duration::from_secs(3),
    retry_delay: Duration::from_secs(0),
};

#[derive(Debug, Deserialize)]
struct UsnoResponse {
    apiversion: String,
    properties: UsnoProperties,
}

#[derive(Debug, Deserialize)]
struct UsnoProperties {
    data: UsnoData,
}

#[derive(Debug, Deserialize)]
struct UsnoData {
    sundata: Vec<UsnoEvent>,
    moondata: Vec<UsnoEvent>,
    #[allow(dead_code)]
    closestphase: Option<UsnoPhase>,
    #[allow(dead_code)]
    curphase: Option<String>,
    #[allow(dead_code)]
    fracillum: Option<String>,
    year: i32,
    month: u32,
    day: u32,
    #[allow(dead_code)]
    tz: f64, // Timezone offset from UTC (0.0 means UTC)
}

#[derive(Debug, Deserialize)]
struct UsnoEvent {
    phen: String,
    time: String,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct UsnoPhase {
    phase: String,
    year: i32,
    month: u32,
    day: u32,
    time: String,
}

/// Result of validating a single astronomical event against USNO data.
///
/// Contains the event name, both calculated and reference values,
/// the time difference, and a pass/fail status.
#[derive(Debug, Clone)]
pub struct ValidationResult {
    /// Event name (e.g., "Sunrise", "Civil Dawn")
    pub event_name: String,
    /// Solunatus calculated time
    pub astrotimes_value: Option<String>,
    /// USNO reference time
    pub usno_value: Option<String>,
    /// Time difference in minutes (negative = Solunatus earlier)
    pub difference_minutes: Option<i64>,
    /// Validation status (Pass/Warning/Fail/Missing)
    pub status: ValidationStatus,
    // Internal field for sorting - holds the datetime for chronological ordering
    _datetime: Option<DateTime<Tz>>,
}

/// Validation status indicating accuracy of calculations.
///
/// Based on time difference thresholds:
/// - Pass: ±7 minutes or less
/// - Warning: ±8-10 minutes
/// - Fail: >10 minutes
/// - Missing: Event not calculated or not in USNO data
#[derive(Debug, Clone, PartialEq)]
pub enum ValidationStatus {
    /// Calculation matches USNO within ±7 minutes
    Pass,
    /// Calculation differs by ±8-10 minutes
    Warning,
    /// Calculation differs by >10 minutes
    Fail,
    /// Event missing from either source
    Missing,
}

impl ValidationStatus {
    fn from_difference(diff_minutes: Option<i64>) -> Self {
        match diff_minutes {
            None => ValidationStatus::Missing,
            Some(d) if d.abs() <= 7 => ValidationStatus::Pass,
            Some(d) if d.abs() <= 10 => ValidationStatus::Warning,
            Some(_) => ValidationStatus::Fail,
        }
    }
}

/// Complete validation report comparing Solunatus to USNO data.
///
/// Contains location, date, version information, and a list of
/// individual event validation results.
pub struct ValidationReport {
    /// Geographic location for validation
    pub location: Location,
    /// Timezone for event times
    pub timezone: Tz,
    /// Optional city name
    pub city_name: Option<String>,
    /// Date and time of validation
    pub date: DateTime<Tz>,
    /// Solunatus version being validated
    pub version: String,
    /// USNO API version used for reference data
    pub usno_apiversion: String,
    /// Individual event validation results
    pub results: Vec<ValidationResult>,
}

/// Fetch USNO data for the given location and date using a bounded retry policy.
fn fetch_usno_data_with_policy(
    location: &Location,
    date: &DateTime<Tz>,
    policy: UsnoFetchPolicy,
) -> Result<UsnoResponse> {
    let date_str = date.format("%Y-%m-%d").to_string();
    let coords = format!(
        "{:.5},{:.5}",
        location.latitude.value(),
        location.longitude.value()
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(policy.timeout)
        .build()
        .context("Failed to build USNO HTTP client")?;

    let mut last_error = None;
    for attempt in 1..=policy.attempts {
        // Keep the endpoint fixed and attach the required query parameters via reqwest
        // so we do not manually construct a full URL containing location data.
        match client
            .request(reqwest::Method::GET, USNO_API_BASE)
            .query(&[("date", date_str.as_str()), ("coords", coords.as_str())])
            .send()
        {
            Ok(response) => {
                let status = response.status();
                if !status.is_success() {
                    if attempt < policy.attempts
                        && (status.is_server_error() || status.as_u16() == 429)
                    {
                        last_error = Some(anyhow!("USNO API returned error: {}", status));
                        if policy.retry_delay > Duration::from_secs(0) {
                            thread::sleep(policy.retry_delay);
                        }
                        continue;
                    }
                    return Err(anyhow!("USNO API returned error: {}", status));
                }

                let usno_response: UsnoResponse = response
                    .json()
                    .context("Failed to parse USNO JSON response")?;

                return Ok(usno_response);
            }
            Err(err) => {
                if attempt < policy.attempts
                    && (err.is_connect() || err.is_timeout() || err.is_request())
                {
                    last_error = Some(err.into());
                    if policy.retry_delay > Duration::from_secs(0) {
                        thread::sleep(policy.retry_delay);
                    }
                    continue;
                }
                return Err(err).context("Failed to fetch USNO data from USNO API");
            }
        }
    }

    Err(last_error.unwrap_or_else(|| anyhow!("USNO request exhausted retries")))
        .context("Failed to fetch USNO data from USNO API")
}

fn fetch_primary_usno_data(location: &Location, date: &DateTime<Tz>) -> Result<UsnoResponse> {
    fetch_usno_data_with_policy(location, date, USNO_PRIMARY_FETCH_POLICY)
}

fn fetch_context_usno_data(location: &Location, date: &DateTime<Tz>) -> Result<UsnoResponse> {
    fetch_usno_data_with_policy(location, date, USNO_CONTEXT_FETCH_POLICY)
}

/// Parse USNO time string (HH:MM) as UTC and convert to local timezone
/// Returns the DateTime in the target timezone
fn parse_usno_time_to_local(
    time_str: &str,
    usno_date: NaiveDate,
    target_tz: &Tz,
) -> Option<DateTime<Tz>> {
    let parts: Vec<&str> = time_str.split(':').collect();
    if parts.len() != 2 {
        return None;
    }

    let hours: u32 = parts[0].parse().ok()?;
    let minutes: u32 = parts[1].parse().ok()?;

    // Create NaiveTime from USNO time string
    let naive_time = NaiveTime::from_hms_opt(hours, minutes, 0)?;

    // Combine date and time into NaiveDateTime
    let naive_datetime = usno_date.and_time(naive_time);

    // USNO returns times in UTC (tz: 0.0), so create as UTC DateTime
    let utc_datetime = Utc.from_utc_datetime(&naive_datetime);

    // Convert to target timezone
    Some(utc_datetime.with_timezone(target_tz))
}

/// Map USNO event names to our event types
fn map_usno_event_name(phen: &str, is_sun: bool) -> Option<String> {
    match (phen, is_sun) {
        ("Rise", true) => Some("Sunrise".to_string()),
        ("Set", true) => Some("Sunset".to_string()),
        ("Upper Transit", true) => Some("Solar noon".to_string()),
        ("Begin Civil Twilight", true) => Some("Civil dawn".to_string()),
        ("End Civil Twilight", true) => Some("Civil dusk".to_string()),
        ("Rise", false) => Some("Moonrise".to_string()),
        ("Set", false) => Some("Moonset".to_string()),
        ("Upper Transit", false) => None, // Moon transit removed - difficult to calculate accurately
        _ => None,
    }
}

/// Events USNO's one-day API publishes (the names `map_usno_event_name` produces).
const USNO_COMPARABLE_EVENTS: &[&str] = &[
    "Sunrise",
    "Sunset",
    "Solar noon",
    "Civil dawn",
    "Civil dusk",
    "Moonrise",
    "Moonset",
];

/// Check if an event should be included in the validation report.
///
/// Only events USNO publishes are compared; nautical/astronomical twilight,
/// golden hour and dark-window events have no USNO counterpart and would
/// otherwise always be reported as missing.
fn should_include_in_report(event_name: &str) -> bool {
    USNO_COMPARABLE_EVENTS.contains(&event_name)
}

fn insert_usno_events(
    usno_events: &mut HashMap<(NaiveDate, String), DateTime<Tz>>,
    usno_data: &UsnoData,
    timezone: &Tz,
) -> Result<()> {
    let usno_date = NaiveDate::from_ymd_opt(usno_data.year, usno_data.month, usno_data.day)
        .ok_or_else(|| anyhow!("Invalid USNO date"))?;

    for event in &usno_data.sundata {
        if let Some(event_name) = map_usno_event_name(&event.phen, true)
            && let Some(dt) = parse_usno_time_to_local(&event.time, usno_date, timezone)
        {
            usno_events.insert((usno_date, event_name), dt);
        }
    }

    for event in &usno_data.moondata {
        if let Some(event_name) = map_usno_event_name(&event.phen, false)
            && let Some(dt) = parse_usno_time_to_local(&event.time, usno_date, timezone)
        {
            usno_events.insert((usno_date, event_name), dt);
        }
    }

    Ok(())
}

/// Generate validation report comparing astrotimes calculations with USNO data
pub fn generate_validation_report(
    location: &Location,
    timezone: &Tz,
    city_name: Option<String>,
    date: &DateTime<Tz>,
) -> Result<ValidationReport> {
    let local = date.with_timezone(timezone);
    let day = local.date_naive();
    let noon = timezone
        .from_local_datetime(&day.and_hms_opt(12, 0, 0).context("Invalid local noon")?)
        .earliest()
        .unwrap_or(local);
    // Cover the civil day even when validation runs before sunrise or late
    // at night. Extra hours cover DST and matches close to midnight.
    let local_events =
        events::collect_events_within_window(location, &noon, ChronoDuration::hours(16));
    let primary =
        fetch_primary_usno_data(location, &local).context("Failed to fetch USNO reference data")?;
    let mut usno_events = HashMap::new();
    insert_usno_events(&mut usno_events, &primary.properties.data, timezone)?;

    // The API returns UTC days. Shift the calendar date rather than adding
    // 24 hours, which can repeat or skip a date at a DST boundary.
    for neighbor in [day.pred_opt(), day.succ_opt()].into_iter().flatten() {
        let Some(utc_noon) = neighbor.and_hms_opt(12, 0, 0) else {
            continue;
        };
        let fetch_date = chrono_tz::UTC.from_utc_datetime(&utc_noon);
        if let Ok(context) = fetch_context_usno_data(location, &fetch_date) {
            insert_usno_events(&mut usno_events, &context.properties.data, timezone)?;
        }
    }

    Ok(ValidationReport {
        location: *location,
        timezone: *timezone,
        city_name,
        date: local,
        version: env!("CARGO_PKG_VERSION").to_string(),
        usno_apiversion: primary.apiversion,
        results: compare_events(day, local_events, usno_events),
    })
}

/// Pair each observation at most once. A match can straddle midnight, but
/// unmatched events from adjacent context days do not belong in the report.
fn compare_events(
    day: NaiveDate,
    local_events: Vec<(DateTime<Tz>, &'static str)>,
    mut reference: HashMap<(NaiveDate, String), DateTime<Tz>>,
) -> Vec<ValidationResult> {
    let mut results = Vec::new();
    for (local_time, label) in local_events {
        let name = label.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
        if !should_include_in_report(name) {
            continue;
        }
        let closest = reference
            .iter()
            .filter(|((_, event), time)| {
                event == name && (local_time - **time).abs() <= ChronoDuration::hours(2)
            })
            .min_by_key(|(_, time)| (local_time - **time).abs())
            .map(|(key, _)| key.clone());
        let matched = closest.and_then(|key| reference.remove(&key));
        // A cross-midnight pair belongs to the reference day only.
        if matched.unwrap_or(local_time).date_naive() != day {
            continue;
        }
        let difference_minutes = matched.map(|t| (local_time - t).num_minutes());
        results.push(ValidationResult {
            event_name: name.to_string(),
            astrotimes_value: Some(local_time.format("%H:%M:%S").to_string()),
            usno_value: matched.map(|t| t.format("%H:%M").to_string()),
            difference_minutes,
            status: ValidationStatus::from_difference(difference_minutes),
            _datetime: Some(local_time),
        });
    }

    // Iterating only over calculated events hides cases where an expected
    // rise or set is entirely absent, producing a misleading pass count.
    for ((_, event_name), time) in reference {
        if time.date_naive() == day && should_include_in_report(&event_name) {
            results.push(ValidationResult {
                event_name,
                astrotimes_value: None,
                usno_value: Some(time.format("%H:%M").to_string()),
                difference_minutes: None,
                status: ValidationStatus::Missing,
                _datetime: Some(time),
            });
        }
    }
    results.sort_by(|a, b| {
        a._datetime
            .cmp(&b._datetime)
            .then_with(|| a.event_name.cmp(&b.event_name))
    });
    results
}

/// Escape text for safe inclusion in HTML so that externally-sourced values
/// (city names, USNO API fields) cannot inject markup into the report.
fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Generate HTML report from validation results
pub fn generate_html_report(report: &ValidationReport) -> String {
    let mut html = String::new();

    html.push_str("<!DOCTYPE html>\n");
    html.push_str("<html lang=\"en\">\n<head>\n");
    html.push_str("<meta charset=\"UTF-8\">\n");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n");
    html.push_str("<title>Solunatus USNO Validation Report</title>\n");
    html.push_str("<style>\n");
    html.push_str("body { font-family: Arial, sans-serif; margin: 40px; background: #f5f5f5; }\n");
    html.push_str("h1 { color: #2c3e50; }\n");
    html.push_str("h2 { color: #34495e; margin-top: 30px; }\n");
    html.push_str(
        ".info { background: white; padding: 20px; border-radius: 8px; margin-bottom: 20px; }\n",
    );
    html.push_str(".info-grid { display: grid; grid-template-columns: 200px 1fr; gap: 10px; }\n");
    html.push_str(".info-label { font-weight: bold; }\n");
    html.push_str("table { border-collapse: collapse; width: 100%; background: white; border-radius: 8px; overflow: hidden; }\n");
    html.push_str("th { background: #3498db; color: white; padding: 12px; text-align: left; }\n");
    html.push_str("td { padding: 10px; border-bottom: 1px solid #ecf0f1; }\n");
    html.push_str("tr:last-child td { border-bottom: none; }\n");
    html.push_str(".pass { background: #d5f4e6; }\n");
    html.push_str(".warning { background: #fff3cd; }\n");
    html.push_str(".fail { background: #f8d7da; }\n");
    html.push_str(".missing { background: #e9ecef; }\n");
    html.push_str(".status-pass { color: #27ae60; font-weight: bold; }\n");
    html.push_str(".status-warning { color: #f39c12; font-weight: bold; }\n");
    html.push_str(".status-fail { color: #e74c3c; font-weight: bold; }\n");
    html.push_str(".status-missing { color: #95a5a6; font-weight: bold; }\n");
    html.push_str(
        ".summary { background: white; padding: 20px; border-radius: 8px; margin-bottom: 20px; }\n",
    );
    html.push_str(".summary-grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 20px; text-align: center; }\n");
    html.push_str(".summary-item { padding: 15px; border-radius: 8px; }\n");
    html.push_str("</style>\n");
    html.push_str("</head>\n<body>\n");

    html.push_str("<h1>Solunatus USNO Validation Report</h1>\n");

    // Information section
    html.push_str("<div class=\"info\">\n");
    html.push_str("<h2>Configuration</h2>\n");
    html.push_str("<div class=\"info-grid\">\n");
    html.push_str(&format!(
        "<div class=\"info-label\">Solunatus Version:</div><div>{}</div>\n",
        report.version
    ));
    html.push_str(&format!(
        "<div class=\"info-label\">USNO API Version:</div><div>{}</div>\n",
        escape_html(&report.usno_apiversion)
    ));
    html.push_str(&format!(
        "<div class=\"info-label\">Date:</div><div>{}</div>\n",
        report.date.format("%Y-%m-%d %H:%M:%S %Z")
    ));
    html.push_str(&format!(
        "<div class=\"info-label\">Timezone:</div><div>{}</div>\n",
        report.timezone.name()
    ));
    if let Some(ref city) = report.city_name {
        html.push_str(&format!(
            "<div class=\"info-label\">Location:</div><div>{}</div>\n",
            escape_html(city)
        ));
    }
    html.push_str(&format!(
        "<div class=\"info-label\">Latitude:</div><div>{:.5}°</div>\n",
        report.location.latitude.value()
    ));
    html.push_str(&format!(
        "<div class=\"info-label\">Longitude:</div><div>{:.5}°</div>\n",
        report.location.longitude.value()
    ));
    html.push_str("</div>\n");
    html.push_str("</div>\n");

    // Summary statistics
    let pass_count = report
        .results
        .iter()
        .filter(|r| r.status == ValidationStatus::Pass)
        .count();
    let warning_count = report
        .results
        .iter()
        .filter(|r| r.status == ValidationStatus::Warning)
        .count();
    let fail_count = report
        .results
        .iter()
        .filter(|r| r.status == ValidationStatus::Fail)
        .count();
    let missing_count = report
        .results
        .iter()
        .filter(|r| r.status == ValidationStatus::Missing)
        .count();

    html.push_str("<div class=\"summary\">\n");
    html.push_str("<h2>Summary</h2>\n");
    html.push_str("<div class=\"summary-grid\">\n");
    html.push_str(&format!("<div class=\"summary-item pass\"><div style=\"font-size: 32px;\">{}</div><div>Pass (0-7 min)</div></div>\n", pass_count));
    html.push_str(&format!("<div class=\"summary-item warning\"><div style=\"font-size: 32px;\">{}</div><div>Caution (8-10 min)</div></div>\n", warning_count));
    html.push_str(&format!("<div class=\"summary-item fail\"><div style=\"font-size: 32px;\">{}</div><div>Fail (>10 min)</div></div>\n", fail_count));
    html.push_str(&format!("<div class=\"summary-item missing\"><div style=\"font-size: 32px;\">{}</div><div>Missing</div></div>\n", missing_count));
    html.push_str("</div>\n");
    html.push_str("</div>\n");

    // Results table
    html.push_str("<h2>Validation Results</h2>\n");
    html.push_str("<div style=\"background: #e8f4f8; padding: 15px; border-radius: 8px; margin-bottom: 20px; border-left: 4px solid #3498db;\">\n");
    html.push_str("<p style=\"margin: 0; font-size: 13px; color: #2c3e50;\">\n");
    html.push_str("<strong>Important Notes:</strong><br>\n");
    html.push_str("• USNO API provides times in UTC with <strong>minute-level granularity only</strong> (HH:MM)<br>\n");
    html.push_str("• Solunatus calculates times with <strong>second-level precision</strong> (HH:MM:SS)<br>\n");
    html.push_str("• All USNO times below have been converted from UTC to your local timezone for comparison<br>\n");
    html.push_str("• Differences within 0-7 minutes are considered a PASS<br>\n");
    html.push_str("• Differences of 8-10 minutes are flagged as CAUTION<br>\n");
    html.push_str("• Differences over 10 minutes are considered a FAIL\n");
    html.push_str("</p>\n");
    html.push_str("</div>\n");
    html.push_str("<table>\n");
    html.push_str("<thead>\n");
    html.push_str("<tr>\n");
    html.push_str("<th>Event</th>\n");
    html.push_str("<th>Solunatus (HH:MM:SS)</th>\n");
    html.push_str("<th>USNO Local Time (HH:MM)</th>\n");
    html.push_str("<th>Difference</th>\n");
    html.push_str("<th>Status</th>\n");
    html.push_str("</tr>\n");
    html.push_str("</thead>\n");
    html.push_str("<tbody>\n");

    for result in &report.results {
        let row_class = match result.status {
            ValidationStatus::Pass => "pass",
            ValidationStatus::Warning => "warning",
            ValidationStatus::Fail => "fail",
            ValidationStatus::Missing => "missing",
        };

        let status_class = match result.status {
            ValidationStatus::Pass => "status-pass",
            ValidationStatus::Warning => "status-warning",
            ValidationStatus::Fail => "status-fail",
            ValidationStatus::Missing => "status-missing",
        };

        let status_text = match result.status {
            ValidationStatus::Pass => "✓ PASS",
            ValidationStatus::Warning => "⚠ WARNING",
            ValidationStatus::Fail => "✗ FAIL",
            ValidationStatus::Missing => "— MISSING",
        };

        let diff_text = result
            .difference_minutes
            .map(|d| format!("{:+} min", d))
            .unwrap_or_else(|| "—".to_string());

        html.push_str(&format!("<tr class=\"{}\">\n", row_class));
        html.push_str(&format!("<td>{}</td>\n", escape_html(&result.event_name)));
        html.push_str(&format!(
            "<td>{}</td>\n",
            escape_html(result.astrotimes_value.as_deref().unwrap_or("—"))
        ));
        html.push_str(&format!(
            "<td>{}</td>\n",
            escape_html(result.usno_value.as_deref().unwrap_or("—"))
        ));
        html.push_str(&format!("<td>{}</td>\n", diff_text));
        html.push_str(&format!(
            "<td class=\"{}\">{}</td>\n",
            status_class, status_text
        ));
        html.push_str("</tr>\n");
    }

    html.push_str("</tbody>\n");
    html.push_str("</table>\n");

    html.push_str("<div style=\"margin-top: 40px; color: #7f8c8d; font-size: 12px;\">\n");
    html.push_str(&format!(
        "Generated: {}<br>\n",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    ));
    html.push_str("Reference: U.S. Naval Observatory Astronomical Applications Department<br>\n");
    html.push_str("https://aa.usno.navy.mil/\n");
    html.push_str("</div>\n");

    html.push_str("</body>\n</html>\n");

    html
}

#[cfg(test)]
mod tests {
    use super::{
        USNO_CONTEXT_FETCH_POLICY, USNO_PRIMARY_FETCH_POLICY, UsnoFetchPolicy, escape_html,
        should_include_in_report,
    };
    use std::time::Duration;

    fn worst_case_wait(policy: UsnoFetchPolicy) -> Duration {
        let attempts = u64::from(policy.attempts);
        let retries = u64::from(policy.attempts.saturating_sub(1));
        Duration::from_secs(
            policy.timeout.as_secs() * attempts + policy.retry_delay.as_secs() * retries,
        )
    }

    #[test]
    fn missing_events_on_either_side_are_not_silently_dropped() {
        use chrono::TimeZone;
        let noon = chrono_tz::UTC
            .with_ymd_and_hms(2026, 12, 12, 12, 0, 0)
            .unwrap();
        let day = noon.date_naive();
        let next = noon + chrono::Duration::days(1);
        let results = super::compare_events(
            day,
            vec![
                (noon, "☀️ Sunrise"),
                (noon, "🌌 Dark win start"),
                (next, "Sunset"),
            ],
            [
                ((day, "Moonset".to_string()), noon),
                ((next.date_naive(), "Sunrise".to_string()), next),
            ]
            .into(),
        );
        assert_eq!(results.len(), 2);
        assert!(
            results
                .iter()
                .all(|r| r.status == super::ValidationStatus::Missing)
        );
        assert!(results[0].astrotimes_value.is_none());
        assert!(results[1].usno_value.is_none());
    }

    #[test]
    fn match_once_across_midnight_and_ignore_context_only_events() {
        use chrono::TimeZone;
        let start = chrono_tz::America::New_York
            .with_ymd_and_hms(2026, 11, 1, 0, 0, 0)
            .unwrap();
        let day = start.date_naive();
        let prev = start - chrono::Duration::minutes(1);
        let results = super::compare_events(
            day,
            vec![
                (prev, "Moonrise"),
                (start + chrono::Duration::hours(3), "Moonrise"),
            ],
            [((day, "Moonrise".to_string()), start)].into(),
        );
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].difference_minutes, Some(-1));
        assert_eq!(results[0].usno_value.as_deref(), Some("00:00"));
        assert!(
            super::compare_events(
                prev.date_naive(),
                vec![(prev, "Moonrise")],
                [((day, "Moonrise".to_string()), start)].into(),
            )
            .is_empty()
        );
        assert_eq!(results[0].status, super::ValidationStatus::Pass);
        assert_eq!(results[1].status, super::ValidationStatus::Missing);
    }

    #[test]
    fn context_fetch_is_fast_best_effort() {
        assert_eq!(USNO_CONTEXT_FETCH_POLICY.attempts, 1);
        assert_eq!(
            worst_case_wait(USNO_CONTEXT_FETCH_POLICY),
            Duration::from_secs(3)
        );
    }

    #[test]
    fn combined_report_budget_stays_bounded() {
        let total_budget = worst_case_wait(USNO_PRIMARY_FETCH_POLICY)
            + worst_case_wait(USNO_CONTEXT_FETCH_POLICY) * 2;
        assert_eq!(
            worst_case_wait(USNO_PRIMARY_FETCH_POLICY),
            Duration::from_secs(32)
        );
        assert!(total_budget <= Duration::from_secs(38));
    }

    #[test]
    fn escape_html_neutralizes_markup() {
        assert_eq!(
            escape_html("<script>alert('x')</script>"),
            "&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;"
        );
        assert_eq!(escape_html("A & B"), "A &amp; B");
    }

    #[test]
    fn report_only_compares_events_usno_publishes() {
        for name in [
            "Sunrise",
            "Sunset",
            "Solar noon",
            "Civil dawn",
            "Civil dusk",
            "Moonrise",
            "Moonset",
        ] {
            assert!(should_include_in_report(name), "{name} should be compared");
        }
        for name in [
            "Golden dawn beg",
            "Golden dawn end",
            "Golden dusk beg",
            "Golden dusk end",
            "Nautical dawn",
            "Astro dusk",
            "Dark win start",
        ] {
            assert!(!should_include_in_report(name), "{name} has no USNO value");
        }
    }
}
