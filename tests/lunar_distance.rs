//! Live geocentric distance regression for issue #145. The network test runs
//! only on explicit request. See .github/workflows/lunar-validation.yml.
#![cfg(feature = "usno-validation")] // Reuse the existing optional HTTP client.

use anyhow::{Context, Result, ensure};
use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use reqwest::blocking::Client;
use solunatus::{Location, lunar_position};
use std::{thread, time::Duration};

// Horizons vector table 6 includes geometric range (RG) in km.
// https://ssd-api.jpl.nasa.gov/doc/horizons.html
fn horizons(client: &Client, year: i32) -> Result<String> {
    let start = format!("'{year}-01-01 00:00'");
    let end = format!("'{year}-12-31 12:00'");
    let mut attempts = 0;
    loop {
        attempts += 1;
        let result = client
            .get("https://ssd.jpl.nasa.gov/api/horizons.api")
            .query(&[
                ("format", "text"),
                ("COMMAND", "'301'"),
                ("CENTER", "'500@399'"),
                ("OBJ_DATA", "'NO'"),
                ("EPHEM_TYPE", "'VECTORS'"),
                ("VEC_TABLE", "'6'"),
                ("VEC_CORR", "'NONE'"),
                ("OUT_UNITS", "'KM-S'"),
                ("TIME_TYPE", "'UT'"),
                ("START_TIME", &start),
                ("STOP_TIME", &end),
                ("STEP_SIZE", "'12 h'"),
                ("CSV_FORMAT", "'YES'"),
            ])
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.text());
        match result {
            Ok(text) => return Ok(text),
            Err(err) if attempts < 3 => {
                eprintln!("Horizons request {attempts} for {year} failed, retrying: {err}");
                thread::sleep(Duration::from_secs(5 * attempts));
            }
            Err(err) => return Err(err).context("Horizons request failed"),
        }
    }
}

struct Errors {
    peak: f64,
    worst: DateTime<Utc>,
    rms: f64,
}

fn compare(text: &str, start: DateTime<Utc>, samples: usize) -> Result<Errors> {
    let (header, rest) = text.split_once("$$SOE").context("missing Horizons data")?;
    let (rows, _) = rest
        .split_once("$$EOE")
        .context("incomplete Horizons data")?;
    for field in [
        "Target body name: Moon (301)",
        "Center body name: Earth (399)",
        "BODY CENTER",
        "KM-S",
        "GEOMETRIC",
    ] {
        ensure!(header.contains(field), "missing Horizons metadata: {field}");
    }
    let columns = header
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("JDUT"))
        .context("expected Horizons UT vector table")?;
    ensure!(
        columns.split(',').nth(3).map(str::trim) == Some("RG"),
        "expected RG in column 4"
    );
    let location = Location::new(0.0, 0.0).unwrap();
    let mut peak = 0.0;
    let mut worst = start;
    let mut sum_sq = 0.0;
    let mut lines = rows.trim().lines();
    for i in 0..samples {
        let dt = start + TimeDelta::hours(12 * i as i64);
        let row = lines
            .next()
            .with_context(|| format!("missing sample at {dt}"))?;
        // JDUT, calendar label, light time, range, range rate. Check the
        // returned JD independently so missing or repeated rows cannot shift dates.
        let fields: Vec<_> = row.split(',').map(str::trim).collect();
        let jd: f64 = fields[0].parse().context("invalid JDUT")?;
        let expected = 2_440_587.5 + dt.timestamp() as f64 / 86_400.0;
        ensure!(jd == expected, "expected JDUT {expected} at {dt}, got {jd}");
        let km: f64 = fields
            .get(3)
            .context("missing range")?
            .parse()
            .context("invalid range")?;
        ensure!(km.is_finite() && km > 0.0, "invalid Horizons range at {dt}");
        let error = (lunar_position(&location, &dt).distance - km).abs();
        ensure!(error.is_finite(), "non-finite Solunatus distance at {dt}");
        if error > peak {
            peak = error;
            worst = dt;
        }
        sum_sq += error * error;
    }
    ensure!(lines.next().is_none(), "unexpected extra Horizons samples");
    Ok(Errors {
        peak,
        worst,
        rms: (sum_sq / samples as f64).sqrt(),
    })
}

#[test]
#[ignore = "requires live NASA/JPL Horizons"]
fn lunar_range_against_horizons() -> Result<()> {
    let client = Client::builder().timeout(Duration::from_secs(60)).build()?;
    let mut passed = true;
    println!("\n| Year | Samples | Peak km / limit | RMS km / limit | Worst epoch (UT) | Result |");
    println!("| --- | ---: | ---: | ---: | --- | --- |");
    // Same civil labels as #145. In 2090 Horizons holds leap seconds fixed
    // while Solunatus estimates UT1, so this year needs a wider tolerance.
    for (year, max_peak, max_rms) in [(1950, 10.0, 4.0), (2027, 10.0, 4.0), (2090, 20.0, 7.0)] {
        let start = Utc.with_ymd_and_hms(year, 1, 1, 0, 0, 0).unwrap();
        let next = Utc.with_ymd_and_hms(year + 1, 1, 1, 0, 0, 0).unwrap();
        let samples = (next - start).num_days() as usize * 2;
        let data = horizons(&client, year).with_context(|| format!("fetching {year}"))?;
        let Errors { peak, worst, rms } =
            compare(&data, start, samples).with_context(|| format!("checking {year}"))?;
        let ok = peak <= max_peak && rms <= max_rms;
        let status = if ok { "PASS" } else { "FAIL" };
        println!(
            "| {year} | {samples} | {peak:.3} / {max_peak} | {rms:.3} / {max_rms} | {} | {status} |",
            worst.format("%Y-%m-%d %H:%M")
        );
        passed &= ok;
    }
    ensure!(passed, "lunar distance exceeded the peak or RMS limit");
    Ok(())
}

// Extract from JPL Horizons DE441, 2027-01-01 retrieval, using the request
// above for February 16, 2027. Keep these parser and failure checks offline.
#[test]
fn horizons_requires_complete_ordered_geometric_ranges() {
    let start = Utc.with_ymd_and_hms(2027, 2, 16, 0, 0, 0).unwrap();
    let data = "Target body name: Moon (301)
Center body name: Earth (399)
Center-site name: BODY CENTER
Output units    : KM-S
Output type     : GEOMETRIC cartesian states
JDUT , Calendar Date (UT ), LT, RG, RR,
$$SOE
2461452.500000000, A.D. 2027-Feb-16 00:00:00.0000, 1.229343268889048E+00, 3.685478403060028E+05, -4.581479667307459E-02,
2461453.000000000, A.D. 2027-Feb-16 12:00:00.0000, 1.223023172372399E+00, 3.666531230364792E+05, -4.172079422558460E-02,
$$EOE";
    let errors = compare(data, start, 2).unwrap();
    assert!(errors.rms <= errors.peak && errors.peak < 10.0);
    assert!(compare(data, start, 1).is_err());
    assert!(compare(data, start, 3).is_err());
    for (from, to) in [
        ("$$EOE", ""),
        ("GEOMETRIC", "APPARENT"),
        ("JDUT", "JDTDB"),
        ("KM-S", "AU-D"),
        ("RG", "LT"),
        ("2461453.000000000", "2461452.500000000"),
        ("3.685478403060028E+05", "NaN"),
    ] {
        assert!(
            compare(&data.replace(from, to), start, 2).is_err(),
            "{from}"
        );
    }
}
