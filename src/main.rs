// Solunatus - High-precision astronomical CLI for sun and moon calculations

mod observing;

#[cfg(feature = "ai-insights")]
use solunatus::ai;
use solunatus::{
    astro, calendar, city, cli, config, events, location_source, output, time_sync, tui,
};

use anyhow::{Context, Result, anyhow};
use chrono::{Duration, Local, NaiveDate, Offset, TimeZone};
use chrono_tz::Tz;
use clap::Parser;
use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{env, fs, io};

use location_source::LocationSource;

fn main() -> Result<()> {
    let args = cli::Args::parse();

    // Generator one-shots: no location, config, or network needed.
    if let Some(shell) = args.completions {
        use clap::CommandFactory;
        let mut cmd = cli::Args::command();
        clap_complete::generate(shell, &mut cmd, "solunatus", &mut io::stdout());
        return Ok(());
    }
    if args.manpage {
        use clap::CommandFactory;
        let man = clap_mangen::Man::new(cli::Args::command());
        man.render(&mut io::stdout())?;
        return Ok(());
    }

    if args.strict {
        eprintln!(
            "warning: --strict is deprecated, has no effect, and will be removed in a future release"
        );
    }
    for (flag, reason) in ignored_location_flags(&args) {
        eprintln!("warning: {flag} is ignored: {reason}");
    }

    // Load saved configuration. An unreadable file is reported and left
    // untouched: this run won't save over it, so no preferences are lost.
    let (mut config, config_unreadable) = match config::Config::load() {
        Ok(config) => (config, false),
        Err(err) => {
            eprintln!(
                "warning: ignoring saved settings ({:#}); fix or remove ~/.solunatus.json. \
                 Settings will not be saved until then.",
                err
            );
            (None, true)
        }
    };

    let persist_settings = should_persist_settings(&args, config_unreadable);

    // Check system clock against authoritative source unless disabled by env/config.
    // Observing plans, event queries, and calendars never show the result, so
    // they skip the sync to stay offline and avoid waiting on NTP timeouts.
    let env_skips_time_sync =
        env::var("SOLUNATUS_SKIP_TIME_SYNC").is_ok() || mode_never_shows_time_sync(&args);
    let (time_sync_info, time_sync_disabled, time_sync_server) =
        resolve_time_sync_state(config.as_ref(), env_skips_time_sync);

    #[cfg(feature = "ai-insights")]
    let ai_config = ai::AiConfig::from_args_and_saved(
        &args,
        config.as_ref().map(|cfg| &cfg.ai),
        args.should_watch(),
    )?;

    // Determine location
    let (location, timezone, city_name, location_source) =
        determine_location(&args, &mut config, config_unreadable)?;

    // Determine date
    let dt = if let Some(date_str) = &args.date {
        let naive_date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d")
            .context("Invalid date format. Use YYYY-MM-DD")?;
        let naive_datetime = naive_date
            .and_hms_opt(12, 0, 0)
            .ok_or_else(|| anyhow!("Invalid time: 12:00:00"))?;
        timezone
            .from_local_datetime(&naive_datetime)
            .single()
            .ok_or_else(|| anyhow!("Invalid datetime for timezone"))?
    } else {
        Local::now().with_timezone(&timezone)
    };

    // Observing plan: print once without opening the TUI or saving settings.
    if args.night {
        print!(
            "{}",
            observing::generate(
                &location,
                timezone,
                city_name.as_deref(),
                dt.date_naive(),
                args.json
            )?
        );
        return Ok(());
    }

    // Scripting query mode: print one value and exit.
    if let Some(event) = args.next {
        return run_next_query(event, args.format, &location, &dt);
    }

    // Output mode
    if args.calendar {
        let start_str = args
            .calendar_start
            .as_ref()
            .ok_or_else(|| anyhow!("--calendar-start is required when --calendar is used"))?;
        let end_str = args
            .calendar_end
            .as_ref()
            .ok_or_else(|| anyhow!("--calendar-end is required when --calendar is used"))?;

        let start_date = NaiveDate::parse_from_str(start_str, "%Y-%m-%d")
            .with_context(|| format!("Invalid calendar start date '{}'", start_str))?;
        let end_date = NaiveDate::parse_from_str(end_str, "%Y-%m-%d")
            .with_context(|| format!("Invalid calendar end date '{}'", end_str))?;

        let format = match args.calendar_format {
            cli::CalendarFormatArg::Html => calendar::CalendarFormat::Html,
            cli::CalendarFormatArg::Json => calendar::CalendarFormat::Json,
            cli::CalendarFormatArg::Ics => calendar::CalendarFormat::Ics,
        };

        let calendar_output = calendar::generate_calendar(
            &location,
            &timezone,
            city_name.as_deref(),
            start_date,
            end_date,
            format,
        )?;

        if let Some(path) = &args.calendar_output {
            fs::write(path, calendar_output)?;
            println!("Calendar written to {}", path.display());
        } else {
            println!("{}", calendar_output);
        }

        // Calendar generation is a terminal one-shot mode; don't fall through
        // into validation/JSON/watch handling below.
        return Ok(());
    }
    #[cfg(feature = "usno-validation")]
    let run_validation = args.validate;
    #[cfg(not(feature = "usno-validation"))]
    let run_validation = false;

    if run_validation {
        // Validation mode - compare with USNO data
        #[cfg(feature = "usno-validation")]
        {
            let report = solunatus::usno_validation::generate_validation_report(
                &location,
                &timezone,
                city_name.clone(),
                &dt,
            )?;

            let html = solunatus::usno_validation::generate_html_report(&report);

            // Generate filename with timestamp
            let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let filename = format!("solunatus-usno-validation-{}.html", timestamp);
            fs::write(&filename, html)?;
            println!("✓ Validation report written to: {}", filename);
            println!("\nSummary:");
            println!(
                "  Pass:    {} (0-7 min)",
                report
                    .results
                    .iter()
                    .filter(|r| r.status == solunatus::usno_validation::ValidationStatus::Pass)
                    .count()
            );
            println!(
                "  Caution: {} (7-10 min)",
                report
                    .results
                    .iter()
                    .filter(|r| r.status == solunatus::usno_validation::ValidationStatus::Warning)
                    .count()
            );
            println!(
                "  Fail:    {} (>10 min)",
                report
                    .results
                    .iter()
                    .filter(|r| r.status == solunatus::usno_validation::ValidationStatus::Fail)
                    .count()
            );
            println!(
                "  Missing: {}",
                report
                    .results
                    .iter()
                    .filter(|r| r.status == solunatus::usno_validation::ValidationStatus::Missing)
                    .count()
            );
        }
    } else if args.json {
        // JSON output mode
        #[cfg(feature = "ai-insights")]
        let json = output::generate_json_output(
            &location,
            &timezone,
            city_name.clone(),
            &dt,
            timezone.name(),
            &time_sync_info,
            &ai_config,
        )?;
        #[cfg(not(feature = "ai-insights"))]
        let json = output::generate_json_output(
            &location,
            &timezone,
            city_name.clone(),
            &dt,
            timezone.name(),
            &time_sync_info,
        )?;
        println!("{}", json);
    } else if args.should_watch() {
        // Interactive watch mode
        #[cfg(feature = "ai-insights")]
        let app_config = tui::AppConfig {
            location,
            timezone,
            city_name: city_name.clone(),
            location_source,
            location_mode: config
                .as_ref()
                .map(|cfg| cfg.location_mode)
                .unwrap_or(solunatus::config::LocationMode::City),
            time_sync: time_sync_info.clone(),
            time_sync_disabled,
            time_sync_server: time_sync_server.clone(),
            ai_config: ai_config.clone(),
            watch_prefs: config.as_ref().map(|cfg| cfg.watch.clone()),
        };
        #[cfg(not(feature = "ai-insights"))]
        let app_config = tui::AppConfig {
            location,
            timezone,
            city_name: city_name.clone(),
            location_source,
            location_mode: config
                .as_ref()
                .map(|cfg| cfg.location_mode)
                .unwrap_or(solunatus::config::LocationMode::City),
            time_sync: time_sync_info.clone(),
            time_sync_disabled,
            time_sync_server: time_sync_server.clone(),
            watch_prefs: config.as_ref().map(|cfg| cfg.watch.clone()),
        };
        run_watch_mode(app_config, persist_settings)?;
    } else {
        // Single output mode (text)
        #[cfg(feature = "ai-insights")]
        print_text_output(
            &location,
            &timezone,
            &city_name,
            &dt,
            &time_sync_info,
            location_source,
            &ai_config,
        )?;
        #[cfg(not(feature = "ai-insights"))]
        print_text_output(
            &location,
            &timezone,
            &city_name,
            &dt,
            &time_sync_info,
            location_source,
        )?;
    }

    // Save config if requested
    if !args.should_watch() && persist_settings {
        let saved_config = build_saved_config(
            config.as_ref(),
            &location,
            &timezone,
            city_name,
            location_source,
        );
        let _ = saved_config.save();
    }

    Ok(())
}

/// Apply the same write policy to interactive and one-shot settings.
fn should_persist_settings(args: &cli::Args, config_unreadable: bool) -> bool {
    !args.no_save && !config_unreadable
}

/// Compute the requested event's time on a given day (`None` if it doesn't occur).
fn next_query_event_time(
    event: cli::NextEventArg,
    location: &astro::Location,
    day: &chrono::DateTime<Tz>,
) -> Option<chrono::DateTime<Tz>> {
    use astro::moon::LunarEvent;
    use astro::sun::SolarEvent;
    use cli::NextEventArg;

    let solar = |e| astro::sun::solar_event_time(location, day, e);
    match event {
        NextEventArg::Sunrise => solar(SolarEvent::Sunrise),
        NextEventArg::Sunset => solar(SolarEvent::Sunset),
        NextEventArg::SolarNoon => solar(SolarEvent::SolarNoon),
        NextEventArg::CivilDawn => solar(SolarEvent::CivilDawn),
        NextEventArg::CivilDusk => solar(SolarEvent::CivilDusk),
        NextEventArg::NauticalDawn => solar(SolarEvent::NauticalDawn),
        NextEventArg::NauticalDusk => solar(SolarEvent::NauticalDusk),
        NextEventArg::AstronomicalDawn => solar(SolarEvent::AstronomicalDawn),
        NextEventArg::AstronomicalDusk => solar(SolarEvent::AstronomicalDusk),
        NextEventArg::GoldenDawnStart => solar(SolarEvent::GoldenDawnStart),
        NextEventArg::GoldenDawnEnd => solar(SolarEvent::GoldenDawnEnd),
        NextEventArg::GoldenDuskStart => solar(SolarEvent::GoldenDuskStart),
        NextEventArg::GoldenDuskEnd => solar(SolarEvent::GoldenDuskEnd),
        NextEventArg::Moonrise => {
            astro::moon::lunar_event_time(location, day, LunarEvent::Moonrise)
        }
        NextEventArg::Moonset => astro::moon::lunar_event_time(location, day, LunarEvent::Moonset),
    }
}

/// How far ahead `--next` searches. 366 days covers polar-region gaps where
/// an event can be absent for months.
const NEXT_SEARCH_DAYS: i64 = 366;

/// Find the first occurrence of `event` strictly after `reference`.
///
/// Candidates are computed per civil date. The search starts at the previous
/// date because a solar event belonging to yesterday's calculation date can
/// still lie ahead: with the default UTC timezone and a western longitude,
/// "yesterday's" sunset falls in the early hours of today. It also steps by
/// calendar date rather than by 24 hours, which would skip a 23-hour
/// daylight-saving day when the reference is late in the evening before it.
fn find_next_event(
    event: cli::NextEventArg,
    location: &astro::Location,
    reference: &chrono::DateTime<Tz>,
) -> Option<chrono::DateTime<Tz>> {
    let timezone = reference.timezone();
    let today = reference.date_naive();

    (-1..NEXT_SEARCH_DAYS).find_map(|offset| {
        let date = today.checked_add_signed(Duration::days(offset))?;
        // Any instant on the date identifies it; noon avoids DST transitions.
        let day = timezone
            .from_local_datetime(&date.and_hms_opt(12, 0, 0)?)
            .earliest()?;
        next_query_event_time(event, location, &day).filter(|t| t > reference)
    })
}

/// `--next` handler: find the next occurrence of an event after the reference
/// time and print it in the requested format.
fn run_next_query(
    event: cli::NextEventArg,
    format: cli::TimeFormatArg,
    location: &astro::Location,
    reference: &chrono::DateTime<Tz>,
) -> Result<()> {
    let Some(time) = find_next_event(event, location, reference) else {
        return Err(anyhow!(
            "no occurrence of the requested event within the next {} days",
            NEXT_SEARCH_DAYS
        ));
    };

    let line = match format {
        cli::TimeFormatArg::Iso => time.to_rfc3339(),
        cli::TimeFormatArg::Unix => time.timestamp().to_string(),
        cli::TimeFormatArg::Local => time.format("%Y-%m-%d %H:%M:%S").to_string(),
        cli::TimeFormatArg::Human => {
            let until = astro::time_utils::time_until(reference, &time);
            format!(
                "{} ({})",
                time.format("%Y-%m-%d %H:%M:%S %Z"),
                astro::time_utils::format_duration_detailed(until)
            )
        }
    };
    println!("{}", line);
    Ok(())
}

/// One-shot modes whose output has no time-sync line: querying NTP for them
/// would only add network traffic and, when offline, seconds of timeouts.
fn mode_never_shows_time_sync(args: &cli::Args) -> bool {
    #[cfg(feature = "usno-validation")]
    if args.validate {
        return true;
    }
    args.next.is_some() || args.night || args.calendar
}

fn resolve_time_sync_state(
    config: Option<&config::Config>,
    env_skips_time_sync: bool,
) -> (time_sync::TimeSyncInfo, bool, String) {
    let configured_server = config
        .map(|cfg| cfg.time_sync.server.trim().to_string())
        .unwrap_or_default();
    let configured_enabled = config.map(|cfg| cfg.time_sync.enabled).unwrap_or(true);

    if env_skips_time_sync {
        return (
            time_sync::TimeSyncInfo {
                source: display_time_sync_source(&configured_server),
                delta: None,
                error: Some("time sync skipped by SOLUNATUS_SKIP_TIME_SYNC".into()),
            },
            true,
            configured_server,
        );
    }

    if !configured_enabled {
        return (
            time_sync::TimeSyncInfo {
                source: display_time_sync_source(&configured_server),
                delta: None,
                error: Some("time sync disabled in saved config".into()),
            },
            true,
            configured_server,
        );
    }

    let server = if configured_server.is_empty() {
        None
    } else {
        Some(configured_server.as_str())
    };

    (
        time_sync::check_time_sync_with_servers(server),
        false,
        configured_server,
    )
}

fn display_time_sync_source(configured_server: &str) -> String {
    if configured_server.is_empty() {
        time_sync::PRIMARY_SOURCE_LABEL.to_string()
    } else {
        configured_server.to_string()
    }
}

fn build_saved_config(
    existing: Option<&config::Config>,
    location: &astro::Location,
    timezone: &Tz,
    city_name: Option<String>,
    location_source: LocationSource,
) -> config::Config {
    let mut saved = existing.cloned().unwrap_or_else(|| {
        config::Config::new(
            location.latitude.value(),
            location.longitude.value(),
            timezone.name().to_string(),
            city_name.clone(),
        )
    });

    saved.lat = location.latitude.value();
    saved.lon = location.longitude.value();
    saved.tz = timezone.name().to_string();
    saved.city = city_name;
    saved.location_mode = match location_source {
        LocationSource::ManualCli => config::LocationMode::Manual,
        LocationSource::CityDatabase => config::LocationMode::City,
        LocationSource::SavedConfig => saved.location_mode,
    };

    saved
}

/// Location flags that have no effect for this invocation, with the reason,
/// so they are reported instead of being silently ignored.
///
/// `--city` takes its coordinates and timezone from the built-in database,
/// and `--tz` only applies together with `--lat`/`--lon`.
fn ignored_location_flags(args: &cli::Args) -> Vec<(&'static str, &'static str)> {
    let mut ignored = Vec::new();
    let has_coordinates = args.lat.is_some() && args.lon.is_some();
    if args.city.is_some() {
        if has_coordinates {
            ignored.push(("--lat/--lon", "--city selects the location"));
        }
        if args.tz.is_some() {
            ignored.push(("--tz", "--city uses the city's own timezone"));
        }
    } else if args.tz.is_some() && !has_coordinates {
        ignored.push(("--tz", "it only applies together with --lat and --lon"));
    }
    ignored
}

fn determine_location(
    args: &cli::Args,
    config: &mut Option<config::Config>,
    config_unreadable: bool,
) -> Result<(astro::Location, Tz, Option<String>, LocationSource)> {
    // Priority: CLI args > Config file > Auto-detection

    // Check if city is specified
    if let Some(city_name) = &args.city {
        let db = city::CityDatabase::load()?;
        let matches = db.find_qualified(city_name);
        let city = matches
            .first()
            .ok_or_else(|| anyhow!("City '{}' not found in database", city_name))?;
        if matches.len() > 1 {
            let alternatives = matches
                .iter()
                .map(|city| match &city.state {
                    Some(state) => format!("{}, {}, {}", city.name, state, city.country),
                    None => format!("{}, {}", city.name, city.country),
                })
                .collect::<Vec<_>>()
                .join("; ");
            if city_name.contains(',') {
                return Err(anyhow!(
                    "City '{}' is ambiguous; use --city with one of: {}",
                    city_name,
                    alternatives
                ));
            }
            eprintln!(
                "warning: city '{}' is ambiguous; using the first match ({}, {}). \
                 Select explicitly with --city: {}",
                city_name,
                city.state.as_deref().unwrap_or(&city.country),
                city.tz,
                alternatives
            );
        }

        let location = astro::Location::new(city.lat, city.lon)
            .map_err(|e| anyhow!("City '{}' has invalid coordinates: {}", city.name, e))?;
        let tz: Tz = city.tz.parse()?;
        return Ok((
            location,
            tz,
            Some(city.name.clone()),
            LocationSource::CityDatabase,
        ));
    }

    // Check CLI arguments
    if let (Some(lat), Some(lon)) = (args.lat, args.lon) {
        let tz_str = args.tz.clone().unwrap_or_else(|| "UTC".to_string());
        let tz: Tz = tz_str
            .parse()
            .with_context(|| format!("Invalid timezone '{}'", tz_str))?;
        let location =
            astro::Location::new(lat, lon).map_err(|e| anyhow!("Invalid location: {}", e))?;
        if args.tz.is_none() {
            eprintln!(
                "warning: --lat/--lon without --tz uses UTC, not the location's local timezone. \
                 Pass --tz <IANA_TIMEZONE> for local times or --tz UTC to select UTC explicitly. \
                 If settings are saved, UTC is saved too."
            );
        }
        return Ok((location, tz, None, LocationSource::ManualCli));
    }

    // Check config file
    if let Some(cfg) = config {
        let location = astro::Location::new(cfg.lat, cfg.lon).map_err(|e| {
            anyhow!(
                "Saved configuration has invalid coordinates ({}); \
                 fix or delete ~/.solunatus.json, or pass --lat/--lon/--tz or --city",
                e
            )
        })?;
        let tz: Tz = cfg.tz.parse()?;
        return Ok((location, tz, cfg.city.clone(), LocationSource::SavedConfig));
    }

    if config_unreadable {
        return Err(anyhow!(
            "No usable location: ~/.solunatus.json could not be read (see warning above). \
             Fix or remove it, or pass --lat/--lon/--tz or --city \"City Name\""
        ));
    }
    Err(anyhow!(
        "No location specified. Use --lat/--lon/--tz or --city \"City Name\""
    ))
}

/// Restore the terminal to its normal state (leave raw mode / alternate screen).
///
/// Safe to call multiple times and on a terminal that is already restored.
fn restore_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show)?;
    Ok(())
}

/// RAII guard that restores the terminal on every exit path of `run_watch_mode`,
/// including early `?` returns.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = restore_terminal();
    }
}

fn run_watch_mode(config: tui::AppConfig, persist_settings: bool) -> Result<()> {
    // Restore the terminal before the default panic handler prints, so a panic
    // inside the render/event loop can't leave the user's shell in raw mode.
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = restore_terminal();
        original_hook(info);
    }));

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    // From here on, the guard guarantees the terminal is restored on any return.
    let _guard = TerminalGuard;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let mut app = tui::App::new(config);

    #[cfg(feature = "ai-insights")]
    if app.ai_config.enabled {
        app.refresh_ai_insights();
    }

    // Main loop
    let tick_rate = std::time::Duration::from_millis(250);
    let mut last_time_update = std::time::Instant::now();

    loop {
        // Update time periodically
        if last_time_update.elapsed() >= std::time::Duration::from_secs(1) {
            app.update_time();
            last_time_update = std::time::Instant::now();
        }

        app.refresh_scheduled_data();

        #[cfg(feature = "ai-insights")]
        if app.should_refresh_ai() {
            app.refresh_ai_insights();
        }

        // Render
        terminal.draw(|f| tui::render(f, &app))?;

        // Handle events
        tui::handle_events(&mut app, tick_rate)?;

        // Save if requested
        if app.should_save {
            if persist_settings {
                let _ = app.build_config().save();
            }
            app.should_save = false;
        }

        // Check if should quit
        if app.should_quit {
            break;
        }
    }

    // `_guard` restores the terminal (raw mode, alternate screen, cursor) on drop.
    Ok(())
}

// ============================================================================
// Text Output Helper Functions
// ============================================================================

fn print_header() {
    println!(
        "Solunatus {} — github.com/FunKite/solunatus",
        env!("CARGO_PKG_VERSION")
    );
}

fn print_location_section(
    location: &astro::Location,
    timezone: &Tz,
    city_name: &Option<String>,
    dt: &chrono::DateTime<Tz>,
    time_sync_info: &time_sync::TimeSyncInfo,
    location_source: LocationSource,
) {
    println!("— Location & Date —");
    println!(
        "📍 Lat,Lon~{:.3},{:.3} {}",
        location.latitude.value(),
        location.longitude.value(),
        location_source.short_label()
    );
    if let Some(city) = city_name {
        println!("🏙️ Place: {}", city);
    }

    let offset_seconds = dt.offset().fix().local_minus_utc();
    let offset_minutes = offset_seconds / 60;
    let sign = if offset_minutes >= 0 { '+' } else { '-' };
    let abs_minutes = offset_minutes.abs();
    let offset_hours = abs_minutes / 60;
    let offset_remaining_minutes = abs_minutes % 60;
    let offset_label = if offset_remaining_minutes == 0 {
        format!("UTC{}{:02}", sign, offset_hours)
    } else {
        format!(
            "UTC{}{:02}:{:02}",
            sign, offset_hours, offset_remaining_minutes
        )
    };
    println!(
        "📅 {} ⌚{}@{}",
        dt.format("%b %d %H:%M:%S"),
        timezone.name(),
        offset_label
    );

    match (
        time_sync_info.delta,
        time_sync_info.direction(),
        time_sync_info.error_summary(),
    ) {
        (Some(delta), Some(direction), _) => {
            println!(
                "🕒 Time sync ({}): {} ({})",
                time_sync_info.source,
                time_sync::format_offset(delta),
                time_sync::describe_direction(direction)
            );
        }
        (Some(delta), None, _) => {
            println!(
                "🕒 Time sync ({}): {}",
                time_sync_info.source,
                time_sync::format_offset(delta)
            );
        }
        (None, _, Some(err)) => {
            println!(
                "🕒 Time sync ({}): unavailable ({})",
                time_sync_info.source, err
            );
        }
        _ => {
            println!("🕒 Time sync ({}): unavailable", time_sync_info.source);
        }
    }
}

fn print_events_section(
    events: &[(chrono::DateTime<Tz>, &'static str)],
    dt: &chrono::DateTime<Tz>,
    next_idx: Option<usize>,
) {
    println!("— Events —");

    for (idx, (event_time, event_name)) in events.iter().enumerate() {
        let diff = astro::time_utils::time_until(dt, event_time);
        let mut diff_str = astro::time_utils::format_duration_detailed(diff);

        // Add leading space for events with wide emojis to maintain alignment
        if event_name.contains("Civil dawn") || event_name.contains("Solar noon") {
            diff_str = format!(" {}", diff_str);
        }

        let marker = if Some(idx) == next_idx { " (next)" } else { "" };

        println!(
            "{}  {:<18}   {:<18}{}",
            event_time.format("%H:%M:%S"),
            event_name,
            diff_str,
            marker
        );
    }
}

fn print_position_section(
    sun_pos: &astro::sun::SolarPosition,
    moon_pos: &astro::moon::LunarPosition,
) {
    println!("— Position —");
    println!(
        "☀️ Sun:  Alt {:>5.1}°, Az {:>3.0}° {}",
        sun_pos.altitude,
        sun_pos.azimuth,
        astro::coordinates::azimuth_to_compass(sun_pos.azimuth)
    );
    println!(
        "🌕 Moon: Alt {:>5.1}°, Az {:>3.0}° {}",
        moon_pos.altitude,
        moon_pos.azimuth,
        astro::coordinates::azimuth_to_compass(moon_pos.azimuth)
    );
}

fn moon_size_class(angular_diameter: f64) -> &'static str {
    if angular_diameter > 33.0 {
        "Near Perigee"
    } else if angular_diameter > 32.0 {
        "Larger than Average"
    } else if angular_diameter > 30.5 {
        "Average"
    } else if angular_diameter > 29.5 {
        "Smaller than Average"
    } else {
        "Near Apogee"
    }
}

fn print_moon_section(moon_pos: &astro::moon::LunarPosition, dt: &chrono::DateTime<Tz>) {
    println!("— Moon —");
    println!(
        "{} Phase:           {} (Age {:.1} days)",
        astro::moon::phase_emoji(moon_pos.phase_angle),
        astro::moon::phase_name(moon_pos.phase_angle),
        astro::moon::lunar_age_days(dt)
    );
    println!("💡 Fraction Illum.: {:.0}%", moon_pos.illumination * 100.0);
    println!(
        "🔭 Apparent size:   {:.1}' ({})",
        moon_pos.angular_diameter,
        moon_size_class(moon_pos.angular_diameter)
    );
}

fn print_moon_apsides(apsides: &[astro::moon::LunarApsis], timezone: &Tz) {
    for apsis in apsides {
        let (label, marker) = match apsis.kind {
            astro::moon::LunarApsisKind::Perigee => ("Next perigee:", "🔻"),
            astro::moon::LunarApsisKind::Apogee => ("Next apogee:", "🔺"),
        };
        let local = apsis.datetime.with_timezone(timezone);
        println!(
            "{} {:<16}{} ({:.0} km)",
            marker,
            label,
            local.format("%b %d %H:%M"),
            apsis.distance_km
        );
    }
}

/// Print the two most recent and two upcoming major phases (matching the TUI).
fn print_lunar_phases_section(dt: &chrono::DateTime<Tz>, timezone: &Tz) {
    let phases = astro::moon::lunar_phases_near(dt);
    let future_start = phases
        .iter()
        .position(|phase| phase.datetime > *dt)
        .unwrap_or(phases.len());
    let shown = &phases[future_start.saturating_sub(2)..(future_start + 2).min(phases.len())];
    if shown.is_empty() {
        return;
    }

    println!("— Lunar Phases —");
    for phase in shown {
        let emoji = match phase.phase_type {
            astro::moon::LunarPhaseType::NewMoon => "🌑",
            astro::moon::LunarPhaseType::FirstQuarter => "🌓",
            astro::moon::LunarPhaseType::FullMoon => "🌕",
            astro::moon::LunarPhaseType::LastQuarter => "🌗",
        };
        let name = match phase.phase_type {
            astro::moon::LunarPhaseType::NewMoon => "New:",
            astro::moon::LunarPhaseType::FirstQuarter => "First quarter:",
            astro::moon::LunarPhaseType::FullMoon => "Full:",
            astro::moon::LunarPhaseType::LastQuarter => "Last quarter:",
        };
        let supermoon = if astro::moon::is_supermoon(phase) {
            " (Supermoon)"
        } else {
            ""
        };
        let phase_dt = phase.datetime.with_timezone(timezone);
        println!(
            "{} {:<18} {}{}",
            emoji,
            name,
            phase_dt.format("%b %d %H:%M"),
            supermoon
        );
    }
}

fn format_period(period: &Option<(chrono::DateTime<Tz>, chrono::DateTime<Tz>)>) -> String {
    match period {
        Some((start, end)) => format!("{}–{}", start.format("%H:%M"), end.format("%H:%M")),
        None => "—".to_string(),
    }
}

fn print_photography_section(location: &astro::Location, dt: &chrono::DateTime<Tz>) {
    let periods = astro::sun::photo_periods(location, dt);

    println!("— Photography —");
    println!(
        "📸 Golden hour:    {}, {}",
        format_period(&periods.morning_golden),
        format_period(&periods.evening_golden)
    );
    println!(
        "🔵 Blue hour:      {}, {}",
        format_period(&periods.morning_blue),
        format_period(&periods.evening_blue)
    );

    match events::next_dark_window(location, dt) {
        Some((start, Some(end))) => {
            // Label a window that doesn't start today with its date, and match
            // the duration to the minute precision of the displayed endpoints.
            let fmt = if start.date_naive() == dt.date_naive() {
                "%H:%M"
            } else {
                "%b %d %H:%M"
            };
            let minutes = end.timestamp().div_euclid(60) - start.timestamp().div_euclid(60);
            println!(
                "🌌 Dark sky:       {} → {} ({}h {:02}m)",
                start.format(fmt),
                end.format("%H:%M"),
                minutes / 60,
                minutes % 60
            );
        }
        Some((start, None)) => {
            println!(
                "🌌 Dark sky:       from {} (beyond 36h scan)",
                start.format("%b %d %H:%M")
            );
        }
        None => {
            println!("🌌 Dark sky:       none within 36h (moon or twilight interferes)");
        }
    }
}

fn print_planets_section(location: &astro::Location, dt: &chrono::DateTime<Tz>) {
    println!("— Planets —");
    for planet in astro::planets::Planet::ALL {
        let pos = astro::planets::planet_position(planet, location, dt);
        let rise = astro::planets::planet_event_time(
            planet,
            location,
            dt,
            astro::planets::PlanetEvent::Rise,
        );
        let set = astro::planets::planet_event_time(
            planet,
            location,
            dt,
            astro::planets::PlanetEvent::Set,
        );
        let rise_str = rise.map_or("—".to_string(), |t| t.format("%H:%M").to_string());
        let set_str = set.map_or("—".to_string(), |t| t.format("%H:%M").to_string());

        println!(
            "{} {:<9}Alt {:>5.1}°, Az {:>3.0}° {:<3} mag {:>5.1}  ↑{} ↓{}",
            planet.symbol(),
            format!("{}:", planet.name()),
            pos.altitude,
            pos.azimuth,
            astro::coordinates::azimuth_to_compass(pos.azimuth),
            pos.magnitude,
            rise_str,
            set_str
        );
    }
}

fn print_seasons_section(dt: &chrono::DateTime<Tz>, timezone: &Tz) {
    let upcoming = astro::seasons::next_seasonal_events(dt, 2);
    if upcoming.is_empty() {
        return;
    }

    println!("— Seasons —");
    for event in upcoming {
        let emoji = match event.kind {
            astro::seasons::SeasonalEventKind::MarchEquinox => "🌱",
            astro::seasons::SeasonalEventKind::JuneSolstice => "☀️",
            astro::seasons::SeasonalEventKind::SeptemberEquinox => "🍂",
            astro::seasons::SeasonalEventKind::DecemberSolstice => "❄️",
        };
        let local = event.datetime.with_timezone(timezone);
        println!(
            "{} {:<18} {}",
            emoji,
            format!("{}:", event.kind.name()),
            local.format("%b %d %H:%M")
        );
    }
}

#[cfg(feature = "ai-insights")]
fn print_ai_section(ai_config: &ai::AiConfig, ai_data: &ai::AiData) {
    let ai_outcome = match ai::fetch_insights(ai_config, ai_data) {
        Ok(outcome) => outcome,
        Err(err) => ai::AiOutcome::from_error(&ai_config.model, err),
    };

    println!("— AI Insights —");

    if let Some(content) = &ai_outcome.content {
        for line in content.lines() {
            println!("{}", line.trim_end());
        }
    } else {
        println!("No insights available.");
    }

    if let Some(err) = &ai_outcome.error {
        println!("⚠️ {}", err);
    }

    let elapsed = chrono::Utc::now().signed_duration_since(ai_outcome.updated_at);
    let elapsed_secs = elapsed.num_seconds().max(0);
    let minutes = elapsed_secs / 60;
    let seconds = elapsed_secs % 60;
    println!(
        "Model: {}  Updated {:02}:{:02} ago",
        ai_outcome.model, minutes, seconds
    );
}

// ============================================================================
// Main Text Output Function
// ============================================================================

#[cfg(feature = "ai-insights")]
fn print_text_output(
    location: &astro::Location,
    timezone: &Tz,
    city_name: &Option<String>,
    dt: &chrono::DateTime<Tz>,
    time_sync_info: &time_sync::TimeSyncInfo,
    location_source: LocationSource,
    ai_config: &ai::AiConfig,
) -> Result<()> {
    print_header();
    print_location_section(
        location,
        timezone,
        city_name,
        dt,
        time_sync_info,
        location_source,
    );

    let events = events::collect_events_within_window(location, dt, Duration::hours(12));
    let next_idx = events.iter().position(|(time, _)| *time > *dt);
    print_events_section(&events, dt, next_idx);

    let sun_pos = astro::sun::solar_position(location, dt);
    let moon_pos = astro::moon::lunar_position(location, dt);
    print_position_section(&sun_pos, &moon_pos);
    print_moon_section(&moon_pos, dt);
    print_moon_apsides(&astro::moon::next_lunar_apsides(dt), timezone);

    let phases = {
        use chrono::Datelike;
        astro::moon::lunar_phases(dt.year(), dt.month())
    };
    print_lunar_phases_section(dt, timezone);

    print_photography_section(location, dt);
    print_planets_section(location, dt);
    print_seasons_section(dt, timezone);

    if ai_config.enabled {
        let ai_events = ai::prepare_event_summaries(&events, dt, next_idx);
        let ai_data = ai::build_ai_data(ai::AiDataContext {
            location,
            timezone,
            dt,
            city_name: city_name.as_deref(),
            sun_pos: &sun_pos,
            moon_pos: &moon_pos,
            events: ai_events,
            time_sync_info,
            lunar_phases: &phases,
        });
        print_ai_section(ai_config, &ai_data);
    }

    Ok(())
}

#[cfg(not(feature = "ai-insights"))]
fn print_text_output(
    location: &astro::Location,
    timezone: &Tz,
    city_name: &Option<String>,
    dt: &chrono::DateTime<Tz>,
    time_sync_info: &time_sync::TimeSyncInfo,
    location_source: LocationSource,
) -> Result<()> {
    print_header();
    print_location_section(
        location,
        timezone,
        city_name,
        dt,
        time_sync_info,
        location_source,
    );

    let events = events::collect_events_within_window(location, dt, Duration::hours(12));
    let next_idx = events.iter().position(|(time, _)| *time > *dt);
    print_events_section(&events, dt, next_idx);

    let sun_pos = astro::sun::solar_position(location, dt);
    let moon_pos = astro::moon::lunar_position(location, dt);
    print_position_section(&sun_pos, &moon_pos);
    print_moon_section(&moon_pos, dt);
    print_moon_apsides(&astro::moon::next_lunar_apsides(dt), timezone);

    print_lunar_phases_section(dt, timezone);

    print_photography_section(location, dt);
    print_planets_section(location, dt);
    print_seasons_section(dt, timezone);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;

    /// With coordinates but no `--tz`, times are in UTC. Los Angeles' sunset
    /// is then around 03:00 UTC and belongs to the previous calculation date,
    /// so at 01:00 UTC the next sunset is two hours away, not twenty-six.
    #[test]
    fn next_finds_an_event_from_the_previous_calculation_date() {
        let location = astro::Location::new(34.0522, -118.2437).unwrap();
        let reference = chrono_tz::UTC
            .with_ymd_and_hms(2026, 6, 15, 1, 0, 0)
            .unwrap();

        let sunset = find_next_event(cli::NextEventArg::Sunset, &location, &reference).unwrap();
        assert_eq!(
            sunset.format("%Y-%m-%d %H").to_string(),
            "2026-06-15 03",
            "{sunset}"
        );

        // Once that sunset has passed, the following one is returned.
        let later = chrono_tz::UTC
            .with_ymd_and_hms(2026, 6, 15, 4, 0, 0)
            .unwrap();
        let sunset = find_next_event(cli::NextEventArg::Sunset, &location, &later).unwrap();
        assert_eq!(sunset.format("%Y-%m-%d %H").to_string(), "2026-06-16 03");
    }

    /// Late on the evening before clocks spring forward, stepping 24 hours at
    /// a time jumps over the 23-hour day and skips its events.
    #[test]
    fn next_does_not_skip_the_short_daylight_saving_day() {
        let location = astro::Location::new(40.7128, -74.0060).unwrap();
        let reference = chrono_tz::America::New_York
            .with_ymd_and_hms(2026, 3, 7, 23, 30, 0)
            .unwrap();

        let sunset = find_next_event(cli::NextEventArg::Sunset, &location, &reference).unwrap();
        assert_eq!(sunset.format("%Y-%m-%d").to_string(), "2026-03-08");
        assert_eq!(sunset.hour(), 18);

        let moonset = find_next_event(cli::NextEventArg::Moonset, &location, &reference).unwrap();
        assert!(moonset > reference);
        assert!(moonset - reference < Duration::hours(26), "{moonset}");
    }

    /// Every result is strictly in the future and no earlier occurrence exists
    /// between the reference and the result.
    #[test]
    fn next_returns_the_earliest_future_occurrence() {
        let location = astro::Location::new(-13.8333, -171.7667).unwrap(); // Apia
        let tz = chrono_tz::Pacific::Apia;
        for hour in [0, 5, 6, 12, 18, 19, 23] {
            let reference = tz.with_ymd_and_hms(2026, 11, 9, hour, 15, 0).unwrap();
            for event in [cli::NextEventArg::Sunrise, cli::NextEventArg::Sunset] {
                let found = find_next_event(event, &location, &reference).unwrap();
                assert!(found > reference);
                assert!(
                    found - reference <= Duration::hours(24) + Duration::minutes(5),
                    "{event:?} from {reference}: {found}"
                );
            }
        }
    }

    #[test]
    fn no_save_and_unreadable_configs_block_writes_in_all_modes() {
        for mode in [None, Some("--watch"), Some("--json"), Some("--no-prompt")] {
            for disable_saving in [false, true] {
                let args = cli::Args::try_parse_from(
                    ["solunatus", "--city", "Boston"]
                        .into_iter()
                        .chain(mode)
                        .chain(disable_saving.then_some("--no-save")),
                )
                .unwrap();
                assert_eq!(should_persist_settings(&args, false), !disable_saving);
                assert!(!should_persist_settings(&args, true));
            }
        }
    }

    #[test]
    fn offline_one_shot_modes_skip_the_time_sync_query() {
        let skips = |extra: &[&str]| {
            let args = cli::Args::try_parse_from(["solunatus"].iter().chain(extra)).unwrap();
            mode_never_shows_time_sync(&args)
        };

        #[cfg(feature = "usno-validation")]
        assert!(skips(&["--validate"]));
        assert!(skips(&["--night"]));
        assert!(skips(&["--next", "sunrise"]));
        assert!(skips(&[
            "--calendar",
            "--calendar-start",
            "2026-01-01",
            "--calendar-end",
            "2026-01-31"
        ]));
        // The text, JSON, and dashboard views display the sync status.
        assert!(!skips(&["--no-prompt"]));
        assert!(!skips(&["--json"]));
        assert!(!skips(&[]));
    }

    #[test]
    fn ignored_location_flags_are_reported() {
        let flags = |extra: &[&str]| -> Vec<&'static str> {
            let args = cli::Args::try_parse_from(["solunatus"].iter().chain(extra)).unwrap();
            ignored_location_flags(&args)
                .into_iter()
                .map(|(flag, _)| flag)
                .collect()
        };

        assert!(flags(&["--city", "Boston"]).is_empty());
        assert!(flags(&["--lat", "1", "--lon", "2", "--tz", "UTC"]).is_empty());
        assert!(flags(&[]).is_empty());

        assert_eq!(flags(&["--tz", "Asia/Tokyo"]), ["--tz"]);
        assert_eq!(flags(&["--city", "Boston", "--tz", "Asia/Tokyo"]), ["--tz"]);
        assert_eq!(
            flags(&["--city", "Boston", "--lat", "1", "--lon", "2"]),
            ["--lat/--lon"]
        );
    }
}
