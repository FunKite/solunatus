# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.3] - 2027-01-01

### Added
- **WebAssembly** — The Rust library now builds for `wasm32-unknown-unknown` with default features disabled. Browser builds omit the terminal dashboard and its dependencies. Native builds are unchanged.

### Security
- **CI**: Updated the pinned CodeQL actions to v4.39.7 for [GHSA-r4rr-x8p7-qv2x](https://github.com/advisories/GHSA-r4rr-x8p7-qv2x). Workflow permissions are unchanged.

### Changed
- **Dependencies**: Updated locked `chrono` from 0.4.45 to 0.4.46 and `serde` from 1.0.229 to 1.0.230 ([#142](https://github.com/FunKite/solunatus/pull/142)). No dependency constraints or feature settings changed.
- **Dependencies**: Updated the locked transitive dependency `pin-project-lite` from yanked 0.2.17 to 0.2.19.
- **CI** — Compare 2,190 geocentric lunar distances against JPL Horizons every Monday and on demand. The workflow reports peak and RMS errors for each year and fails on missing data or excessive drift.

### Fixed
- **Moon** — Correct five mismatched arguments and use all 46 nonzero distance terms in Meeus Table 47.A with eccentricity factors and Terrestrial Time. This corrects geocentric distance, apparent diameter, lunar parallax, perigee and apogee predictions, and some supermoon classifications. The apsis search also includes events in the first half hour after the requested time. Thanks to @dmdm for [reporting the discrepancy](https://github.com/FunKite/solunatus/issues/145).

## [0.8.2] - 2026-12-13

### Fixed
- **Documentation**: Correct the JSON field paths and calendar examples, and clarify which operations use the optional parallel feature.
- **Clock checks**: Changing a custom NTP port now triggers a fresh query, rather than reusing another port's result or cached failure. A bare hostname and its default port 123 still share a cache entry.

### Changed
- **Historic dates**: Lunar phases, lunar apsides and seasonal events now use the same proleptic Gregorian calendar as date inputs before October 1582, including astronomical year zero. This corrects the civil date conversion, not the accuracy of the underlying ancient ephemerides.
- **Security maintenance**: Require `serde_json` 1.0.157 or newer in the 1.x series and update the lockfile for RUSTSEC-2026-0649, RUSTSEC-2026-0650, and RUSTSEC-2026-0659. No feature or MSRV changes.
- **CI**: Refresh both CodeQL action pins to v4.39.6 and the Rust toolchain action to the current stable commit across all workflows. Permissions and allowed actions are unchanged.
- **Dashboard**: `--no-save` now keeps Settings changes in memory without writing `~/.solunatus.json`, both in explicit `--watch` mode and when the dashboard opens by default.
- **Security maintenance**: Update locked `url` 2.5.8 → 2.5.9 for RUSTSEC-2026-0592 and refresh both CodeQL SHA pins to verified v4.39.5 (`915412f`), restoring the live drift check with the CodeQL 2.27.6 bundle. Dependency constraints, features, MSRV, workflow permissions, and action allowlists are unchanged.
- **Validation**: Compare the selected local day, include missing events on either side, and report the USNO API version returned by the service instead of a hard-coded version.
- **Security maintenance**: Refresh the pinned Rust toolchain action to the current stable commit and update locked `quinn-proto`, `quinn-udp`, and `rustix` dependencies to address the November RustSec audit findings.
- **Event timeline**: Cover each local calendar date in the requested interval, including multi-day spans and daylight-saving transitions. Reuse the same dark-sky test as the next-window forecast and avoid lunar calculations in daylight.
- **Release**: Pushing a version tag now publishes to crates.io and creates the GitHub release from a workflow, using crates.io Trusted Publishing instead of a stored token. The workflow refuses tags that do not match the `Cargo.toml` version or are not on `main`, and runs a packaging dry run first.
- **Sky positions**: Compute lunar bearings before the vertical parallax correction, and rotate Sun, Moon and planet positions directly into local coordinates to preserve bearings near the poles. Compass labels now wrap negative angles.

### Removed
- **CI**: Retire the Claude review and comment workflows and their routing tests. Rust, security and CodeQL checks still run on pull requests to `main`.

## [0.8.1] - 2026-11-10

### Fixed
- **Location selection**: Ambiguous plain city names keep their historical first match but now warn with explicit alternatives. `--city` accepts comma-separated state/country codes or IANA timezones to select another matching city; ambiguous qualified queries fail rather than silently choose. Manual coordinates without `--tz` now warn that UTC is used and saved when settings are saved.
- **Settings resilience**: Failed NTP queries are cached for one minute rather than delaying every invocation; successful checks still cache for 30 minutes. Validation reports skip unused NTP checks. Enabling time sync or changing its server schedules a check on the next dashboard tick, respecting cached results.
- **AI settings**: Saving dashboard settings normalizes bare server addresses without requiring field navigation. Invalid saved refresh intervals no longer block commands that do not use AI; active AI still validates the interval, and one-shot commands preserve saved preferences.
- **Astronomical time scales**: Lunar phase and seasonal-event times now use epoch-specific TT−UTC leap-second offsets for January 1972 through June 2027. The previous polynomial estimates TT−UT1 and made 2025 results about five seconds early. Outside the verified interval, the existing approximate UT1 fallback remains, with its limitations documented. The table includes an explicit expiry instead of assuming the present offset forever.
- **Sun**: Solar events now belong to the requested civil date in zones beside the international date line. In places that keep a calendar a day away from their longitude's solar day (Apia and Nuku'alofa in the city database, Kiritimati, the Chatham Islands, the western Aleutians), `solar_event_time` and `solar_noon` returned the neighboring day's events. JSON output listed tomorrow's sunrise and sunset, iCalendar exports placed every sun event a day late, the events list missed the previous evening, and `--next` skipped an event still ahead today. All other locations are unchanged.
- **CLI**: `--next` no longer skips an occurrence that is still ahead today. With coordinates and the default UTC timezone at western longitudes, the next sunset could be reported about 26 hours away instead of 2. The search also steps by calendar date, so it no longer jumps over the 23-hour day when run late on the evening before clocks spring forward.
- **CLI**: Negative coordinates work in the ordinary form (`--lon -74.0060`, `--lat -33.87`), as the documentation shows. They previously failed with "unexpected argument" unless written as `--lon=-74.0060`. Negative (astronomical) years, which the help text advertises, are likewise accepted for `--calendar-start`, `--calendar-end` and `--date`.
- **CLI**: `--lat` without `--lon` (or the reverse) is now an error. It was silently ignored, so the report used the saved location instead. A `--tz` that has no effect (with `--city`, or without `--lat`/`--lon`) and coordinates given alongside `--city` now print a warning instead of being dropped silently.
- **Moon and planets**: Rise and set searches cover the local civil day rather than a fixed 24 hours. On a 25-hour daylight-saving day an event in the final hour was reported as not occurring (for example the 23:13 moonrise in New York on 2026-11-01), and on a 23-hour day an event from early the next morning was attributed to it.
- **Moon**: Lunar phase times use the complete Meeus chapter 49 series and are converted from Terrestrial Time to UTC. The previous abbreviated series applied new-moon coefficients to full moons, paired one planetary coefficient with the wrong argument, and reported Terrestrial Time as UTC, so phases were up to about six minutes off. They now reproduce Meeus' worked examples and published USNO times to the minute. Lunar age, supermoon flags and iCalendar phase events shift accordingly.
- **Dashboard**: In Settings, typing the letter `d` in the time server, AI server or AI model field now enters the character. It previously triggered "load defaults", which reset every setting in the form and made names such as `time.cloudflare.com` impossible to type.
- **Dashboard**: A manually entered location is now saved, as a city selection already was. It was previously lost on the next start if Settings was left with Esc.
- **Dashboard**: Key release events are ignored, so each key press acts once on Windows terminals, which report both press and release.
- **Calendar**: The HTML daylight column rounds the total before splitting it, so a day length never appears as "11 h 60 m".
- **Calendar**: `--calendar` no longer queries NTP first. Its output never shows the time-sync result, so the query only added network traffic and, when offline, seconds of timeouts.

### Changed
- **Agent safety**: Keep Claude disabled on fork pull requests pending safe live validation, and stop treating the shared `github-actions[bot]` identity as a trusted comment source. Fail closed if counting Codex calls encounters an API error, and add offline routing regression tests to the security workflow.
- **Agent collaboration**: Share repository instructions between Claude and Codex, add owner-controlled Claude assistance and comment-only cross-reviews with pinned actions, and exclude agent guidance from the published crate. Validate stacked workflow fixes with the existing Rust, security and CodeQL checks.
- **CI**: Run the existing Rust, security and CodeQL checks on follow-up pull requests targeting the review branch, so stacked fixes can be validated before any merge.
- **Testing**: CLI integration tests use isolated configuration directories on every platform. Added Windows CI for default, all-feature, and minimal builds, including synthetic key press/release regression tests (not an interactive console test).
- **Configuration**: `SOLUNATUS_CONFIG_DIR` selects an existing absolute directory for `.solunatus.json`, enabling isolated runs without changing the platform home directory. Invalid overrides never fall back to personal settings.
- **Documentation**: The CLI reference, lunar-calculation notes and accuracy summary describe the coordinate rules, the phase algorithm and the civil-day rise/set search as implemented.
- **Packaging**: The published crate no longer includes the `.github/` workflows and templates or the workflow routing tests in `scripts/tests/`. They are repository tooling, not part of the library or CLI.

### Security
- **CI**: Refreshed both CodeQL action SHA pins to the verified v4.39.3 commit (`33d7b85`), restoring agreement with the tracked `v4` tag. This includes the CodeQL 2.27.4 bundle and the upstream alert-filtering fix for paths containing spaces, special characters, or non-ASCII characters. Full SHA pinning and existing security checks remain enforced.
- **Dependencies**: Updated the locked Tokio version from 1.52.3 to 1.53.3 for [RUSTSEC-2026-0386](https://rustsec.org/advisories/RUSTSEC-2026-0386.html), an informational unsoundness advisory covering Unix `AsyncFd` constructors and file-descriptor lifetime safety. Solunatus does not call those constructors directly; Tokio is included through the optional HTTP stack. Dependency constraints, default features, and the Rust 1.91 minimum are unchanged.

## [0.8.0] - 2026-10-22

### Fixed
- **Moon**: Lunar age now searches two preceding months, so a February without a new moon no longer causes a false age of zero before the March new moon (PR #106 review follow-up).
- **Configuration**: Applying TUI settings now requests a save through the guarded watch loop instead of writing directly, preserving an unreadable settings file. The status message reports that settings were applied without claiming they were saved (PR #106 review follow-up).
- **Validation**: The USNO report now compares only the events USNO publishes. Golden-hour events (added in 0.6.0) have no USNO counterpart and were always counted as missing, so the weekly USNO drift workflow failed on every run despite all real comparisons passing; all three drift cases now report 7/7 with none missing.
- **AI insights**: Settings saved from the dashboard (server, model, refresh interval, enabled) now survive a restart. Previously only the refresh mode was restored and the rest reverted to command-line defaults. Explicit `--ai-*` flags still override saved values; a saved "enabled" applies to the interactive dashboard, while one-shot text/JSON output still requires `--ai-insights`. The `--ai-model` default is now `llama3.2:latest`, matching the saved-config default (was `llama3`).
- **Configuration**: An unreadable `~/.solunatus.json` is now reported on stderr and left untouched. Previously the parse error was swallowed, the user saw a misleading "No location specified" error, and the next run silently overwrote the file with defaults, losing display, AI, and time-sync preferences.
- **Time sync**: The 30-minute NTP cache now keys on the requested server, so a result from the pool.ntp.org fallback (when time.google.com is unreachable) also throttles the next query. Previously every run re-queried pool.ntp.org in that situation, defeating the rate limit that exists for its terms of service. Cached results also display the same source label as fresh ones.
- **Moon**: "Age" is now the time since the most recent new moon (from the Meeus phase times) instead of a phase-angle approximation that was off by up to 0.9 days.
- **CLI**: `--date` without `--json` now prints the one-shot text report for that date. It previously opened the live dashboard, which silently ignored the date. `--watch --date` is rejected as a conflict.
- **Text output**: The dark-sky window shows its date when it doesn't start today, and its duration matches the displayed minutes. The lunar-phase list shows the two most recent and two upcoming phases (as in the dashboard) instead of only the current calendar month.
- **Build**: Removed compiler warnings in builds without the optional AI feature.
- **Build**: Used `clamp` for AI refresh-minute bounds and removed a redundant observing-output closure borrow so Rust 1.99 Clippy passes, preserving existing behavior.

### Deprecated
- **CLI**: `--strict` never had any effect. It is now hidden from help and prints a deprecation warning; it will be removed in a future release. (`--next` already exits with an error when an event does not occur.)

### Added
- **Library**: `astro::moon::lunar_age_days` and `astro::moon::lunar_phases_near`; `ai::AiConfig::from_args_and_saved` layers CLI flags over saved AI settings.

### Removed
- **Library**: `ai::AiConfig::merge_with_saved`, superseded by `AiConfig::from_args_and_saved`. The `--ai-server`, `--ai-model` and `--ai-refresh-minutes` fields of `cli::Args` are now `Option`s.
- **Repository**: Deleted obsolete 0.1.x "astrotimes" artifacts from `dist/` (macOS `.pkg`, tarballs, raw binaries, and an `install.sh` that installed the 0.1.0 macOS binary), about 21 MB. Local release tarballs under `dist/` are now git-ignored.

### Changed
- **Release**: Finalized 0.8.0 for the library API changes and reliability/security fixes below. The Rust 1.91 minimum and default features are unchanged.
- **Dependencies**: Updated `serde_json` 1.0.151 → 1.0.154 in the lockfile (Dependabot PR #110), including more precise invalid-UTF-8 error locations and fixes for optional arbitrary-precision numbers and no-std ordered maps. No dependency constraints or features changed.
- **Dependencies**: Bumped `clap` from 4.6.6 to 4.6.7 and `clap_complete` from 4.6.9 to 4.6.11 via the production-dependencies group (Dependabot PR #103); fixes a zsh completion value-escaping bug in `clap_complete` and adds `clap`'s new opt-in `#[command(defer)]` attribute for lazy subcommand initialization (unused here). Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories.

### Security
- **CI**: Refreshed CodeQL init/analyze to verified v4.39.1 (`9b32540`, CodeQL bundle 2.27.3), restoring the unchanged upstream-major pin drift gate.
- **Dependencies**: Updated `rustls-webpki` 0.103.15 → 0.103.16 and `webpki-roots` 1.0.7 → 1.0.10 to reject distrusted emSign intermediates and remove the affected trust root (RUSTSEC-2026-0382 and RUSTSEC-2026-0381). Lockfile-only changes preserve dependency constraints and features.
- **Dependencies**: Updated `rustls` 0.23.45 → 0.23.46 in the lockfile to fix TLS-secret exposure in client-session debug output, buffered application data leakage after ECH rejection, excessive Brotli certificate-decompression allocation, and cross-connection key-exchange downgrades (RUSTSEC-2026-0346 through RUSTSEC-2026-0349). Dependency constraints and default features are unchanged.
- **CI**: Updated CodeQL init/analyze to the verified v4.39.0 commit (`6f2ac81`) and refreshed every Rust toolchain action pin to upstream stable (`b725eda`, Rust 1.99.1). Full SHA pinning and the existing security gates remain enforced.
- **Dependencies**: Updated `quinn-proto` 0.11.15 → 0.11.18 and its required random-number dependencies in `Cargo.lock`, fixing stream reassembly and connection-ID memory exhaustion, zero-length datagram buffer-limit bypass, and ACK-delay / unordered-stream remote panics (RUSTSEC-2026-0338 through RUSTSEC-2026-0342). Existing dependency constraints and default features are unchanged.
- **CI**: Refreshed all `dtolnay/rust-toolchain` pins to the verified upstream `stable` commit `686976e` and CodeQL init/analyze pins to v4.38.3 (`24c5418`). Full SHA pinning, RustSec auditing, and the existing pin drift gate remain enforced.
- **CI**: Refreshed all `dtolnay/rust-toolchain` pins from `6bed076` to `89b1218` after verifying the upstream `stable` ref and reviewing the action source changes. Full SHA pinning and the existing drift check remain enforced; the update adds targeted retries for release-server checksum propagation and explicit non-host toolchain support.
- **CI**: Advanced the `github/codeql-action/init` and `.../analyze` SHA pin from v4.38.1 (`1c5b675`) to v4.38.2 (`2892aa5`) in `codeql.yml` via the workflow-dependencies group (Dependabot PR #107); upstream only updates the default CodeQL bundle to 2.27.1. Full-commit pin retained and verified against the upstream `v4.38.2` tag.
- **Configuration**: Each save of `~/.solunatus.json` now writes a private `0600` sibling file on Unix and atomically replaces the previous file. This protects newly saved location, timezone, and AI-server settings even when upgrading a legacy permissive file whose old descriptor is still open, and preserves the previous config if writing fails.
- **Docs**: Corrected the config path and installation/checksum examples in `SECURITY.md` to `~/.solunatus.json` and the v0.7.0/v0.6.1 release artifacts. Documented Cargo's registry checksums accurately, supplied the macOS checksum command, and clarified that optional USNO validation and AI insights transmit location data.

## [0.7.0] - 2026-09-18

### Added
- **Observing**: New offline `--night` report and `--night --json` output for stargazers and astrophotographers: evening photography times, dusk/dawn, the first moon-free dark window, and a timed Moon/planet snapshot. Plans respect local noon-to-noon boundaries, daylight-saving changes, the date line, and polar conditions.

### Fixed
- **Observing**: Display moon-free window durations at the same minute precision as their endpoints, including daylight-saving transitions and dates before 1970; retain exact timestamps in JSON.
- **Calendar**: Normalize CRLF and bare-CR line endings in ICS text fields before escaping them, keeping multiline city names inside their calendar property. Regression coverage also verifies UTF-8 line folding and escaped punctuation.

### Security
- **CI**: Refreshed the full CodeQL action SHA pin to v4.38.1 (`1c5b675`) to satisfy the release-time Pin Drift check.
- **Dependencies**: Patched `rustls` 0.23.40 → 0.23.45 (`RUSTSEC-2026-0285`, TLS handshake encryption boundaries), its `rustls-webpki` dependency 0.103.13 → 0.103.15, and `lru` 0.18.0 → 0.18.2 (`RUSTSEC-2026-0253`, panic-safety memory corruption). Lockfile-only updates; no new dependencies.
- **CI**: Updated CodeQL to v4.38.0 (Dependabot PR #99) and refreshed the Rust toolchain action to `6bed076` (stable Rust 1.98.1), retaining full commit SHA pins across all workflows.
- **CI**: Advanced the `github/codeql-action/init` and `.../analyze` SHA pin from v4.37.6 to v4.37.9 and refreshed `dtolnay/rust-toolchain` from `4cda84d` to the current `stable` tip `4360b52` (Rust 1.98.0), clearing the repository's live Pin Drift gate while retaining full-commit supply-chain pins (Dependabot PR #98)
- **CI**: Refreshed the `dtolnay/rust-toolchain` SHA pin (used in `rust.yml`, `security.yml`, `usno-validation.yml`, and `planet-validation.yml`) from `631a55b` to the current `stable` branch tip `4cda84d`. The old pin had never been updated since it was first added and had gone stale: `dtolnay/rust-toolchain` ships no tags, only branches (`stable`, `beta`, `nightly`, version branches) that are force-pushed to a new commit on every Rust release, so an unrefreshed SHA pin eventually points at a commit unreachable from any branch tip. This was silently breaking the weekly `github-actions` Dependabot update job (`error: no such commit 631a55b...`, recurring since at least 2026-07-14) and risked a hard CI failure once GitHub garbage-collected the orphaned commit
- **CI**: Extended the `Pin Drift Check` workflow job to also track `dtolnay/rust-toolchain` against its `stable` branch (previously it only covered `actions/checkout` and `github/codeql-action`, both of which were confirmed still current), so a future rebase of the `stable` branch is caught automatically instead of failing silently in Dependabot
- **CI**: Advanced the `github/codeql-action/init` and `.../analyze` pinned SHA from `7188fc3` (v4.37.1) through `e4fba86` (v4.37.3) and `f205ea1` (v4.37.4) to `5595cca` (v4.37.6) in `codeql.yml` via the workflow-dependencies group (Dependabot PRs #92 and #96) and maintenance PR #94 to clear the Pin Drift gate; no user-facing CodeQL changes upstream

### Changed
- **Release**: Bumped the package to 0.7.0; the dashboard title bar and CLI version derive directly from this package version.
- **CLI**: Renamed the observing planner to `--night` so selected past or future dates read naturally. `--tonight` remains a compatibility alias with identical output and conflict checks. Help, completions, the man page, examples, and the README preview use the primary name.
- **Documentation**: Enforce documented public library items with `deny(missing_docs)`, build all features on docs.rs, and validate both full and minimal documentation in CI. Refreshed release, installation, and observing guides for v0.7.0.
- **Getting started**: Rebuilt the README around observing tasks with a reproducible preview from real CLI output, a dedicated observing guide, and tested source/release installation paths. Includes published night-planner installation and usage examples.
- **Validation**: Added CI tests with optional features disabled and removed the redundant second doctest run from the safe local test script; the normal `cargo test` invocation already includes doctests.
- **Dependencies**: Bumped `clap` from 4.6.4 to 4.6.6 and `clap_complete` from 4.6.8 to 4.6.9 via the production-dependencies group (Dependabot PR #97); improves optional-value help rendering, adds the overridden-usage accessor, and fixes generated Bash completion function names. Lockfile-only; no `Cargo.toml` constraints changed and the update introduces no new audit findings
- **Dependencies**: Bumped `clap` from 4.6.2 to 4.6.4 and the transitive `clap_derive` from 4.6.1 to 4.6.4 via the production-dependencies group (Dependabot PR #93); pulls in `clap_derive`'s move to `syn` 3.0. Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories
- **Dependencies**: Bumped `clap_complete` from 4.6.7 to 4.6.8 via the production-dependencies group (Dependabot PR #95); upstream exposes possible-value completers for custom completion integrations. Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories

## [0.6.1] - 2026-07-20

### Security
- **Dependencies**: Bumped the transitive `quinn-proto` from 0.11.14 to 0.11.15 to remediate **RUSTSEC-2026-0185** (CVSS 7.5, high) — a remote memory-exhaustion flaw from unbounded out-of-order QUIC stream reassembly. `quinn-proto` reaches the tree only through the optional reqwest HTTP stack (behind the `usno-validation` / `ai-insights` features); lockfile-only, no `Cargo.toml` constraints changed, and `cargo audit` is clean again
- **CI**: Advanced the `actions/checkout` pinned SHA from `df4cb1c` (v6.0.3) to `9c091bb` (v7.0.0) across all workflows and retargeted the Pin Drift Check to the `v7` tag (Dependabot PR #76). v7.0.0 hardens supply-chain safety by blocking checkout of fork pull requests under the `pull_request_target` and `workflow_run` triggers; the SHA pin and `Security Workflow Audit` / `Pin Drift Check` gates remain green
- **CI**: Advanced the `github/codeql-action/init` and `.../analyze` pinned SHA from `8aad20d` (v4.36.2) to `54f647b` (v4.36.3) in `codeql.yml` to clear the workflow Pin Drift gate (Dependabot PR #81); no user-facing CodeQL changes upstream
- **CI**: Advanced the `github/codeql-action/init` and `.../analyze` pinned SHA from `54f647b` (v4.36.3) to `99df26d` (v4.37.0) in `codeql.yml` to clear the workflow Pin Drift gate (Dependabot PR #85); upstream bumps the default CodeQL bundle to 2.26.0, no user-facing CodeQL changes for this repo
- **Dependencies**: Bumped the transitive `crossbeam-epoch` from 0.9.18 to 0.9.20 to remediate **RUSTSEC-2026-0204** — an invalid pointer dereference in the `fmt::Pointer` impl for `Atomic`/`Shared` when the underlying pointer is invalid. `crossbeam-epoch` reaches the tree only through the optional `parallel` (rayon-backed) feature; lockfile-only, no `Cargo.toml` constraints changed, and `cargo audit` is clean again
- **CI**: Advanced the `actions/checkout` pinned SHA from `9c091bb` (v7.0.0) to `3d3c42e` (v7.0.1) across all workflows to clear the workflow Pin Drift gate; no user-facing checkout behavior changes for this repo

### Changed
- **Dependencies**: Bumped `ratatui` from 0.30.1 to 0.30.2 via the production-dependencies group (Dependabot PR #77); pulls in the refreshed `ratatui-core`/`-crossterm`/`-macros`/`-widgets` 0.1.2/0.7.2/0.3.2 stack and the new optional `ratatui-termina` backend (unused here). Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories
- **Dependencies**: Bumped `anyhow` from 1.0.102 to 1.0.103 via the production-dependencies group (Dependabot PR #79); upstream fixes a Stacked Borrows violation (undefined behavior surfaced under Miri) in `Error::downcast_mut`. Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories
- **Dependencies**: Bumped `clap_complete` from 4.6.5 to 4.6.7 via the production-dependencies group (Dependabot PR #82); adds `pwsh` detection to shell-completion generation. Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories
- **Dependencies**: Bumped `clap` 4.6.1 → 4.6.2, `serde` 1.0.228 → 1.0.229, `serde_json` 1.0.150 → 1.0.151, and `anyhow` 1.0.103 → 1.0.104 via the production-dependencies group (Dependabot PR #88). Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories

## [0.6.0] - 2026-06-10

### Added
- **Planet accuracy validation**: Planet positions are validated against the JPL Horizons ephemeris (altitude/azimuth within 0.06° across 1990–2049, ≈ a few seconds of rise/set time). New offline regression tests (`tests/planet_accuracy.rs`) pin Horizons reference values at three epochs and run on every build; a new scheduled CI workflow (`planet-validation.yml`, via `scripts/planet_drift_check.py`) re-checks live Horizons data weekly with thresholds of 0.25° position, 0.8 magnitude, and 0.5% distance
- **Planets**: New `astro::planets` module computing apparent positions (altitude, azimuth, distance, approximate visual magnitude, solar elongation) and rise/set times for the seven major planets (Mercury, Venus, Mars, Jupiter, Saturn, Uranus, Neptune) from Keplerian mean elements with the major Jupiter–Saturn and Uranus perturbation terms; surfaced as a "— Planets —" text section and a `planets` array in JSON output, with a regression test anchored to the December 2020 Jupiter–Saturn great conjunction
- **Seasons**: New `astro::seasons` module computing equinoxes and solstices (Meeus ch. 27, validated against the book's worked example) with ΔT correction to UTC; the next two seasonal events appear in text and JSON output
- **Golden/blue hour**: Four new `SolarEvent` variants at the -4° and +6° photography thresholds (`GoldenDawnStart/End`, `GoldenDuskStart/End`), a `photo_periods` helper returning the morning/evening golden hour and blue hour ranges, golden hour entries in the events timeline, a "— Photography —" text section, and a `sun.photography` JSON block
- **Dark-sky window**: New `events::next_dark_window` scans 36 hours ahead for the next period with the sun below -18° and the moon down (same DSD criteria as the events timeline) and reports it in the Photography section and as `dark_sky_window` in JSON
- **Lunar apsides**: New `next_lunar_apsides` finds the next perigee and apogee (ternary-search refinement of the Meeus distance series); shown in the Moon section and as `moon.apsides` in JSON. Full moons within 360,000 km are flagged as supermoons (`is_supermoon`) in the Lunar Phases section, JSON, and ICS export
- **iCalendar export**: `--calendar-format ics` generates an RFC 5545 calendar (sunrise/sunset/moonrise/moonset per day plus quarter lunar phases, UTC times, folded lines, deterministic UIDs) for import into calendar applications; also selectable in the TUI calendar generator
- **Scripting query mode**: `--next <event>` prints the next occurrence of any solar, golden hour, or lunar event and exits; `--format iso|unix|local|human` controls the output. Skips the NTP check so cron/automation calls stay fast and offline
- **Shell completions & man page**: `--completions <shell>` (bash, zsh, fish, elvish, powershell) and `--manpage` generate to stdout via `clap_complete`/`clap_mangen`
- **TUI altitude chart**: New chart view (`g` key in watch mode) plotting sun and moon altitude across the local day with a horizon line and a "now" marker; curves are cached and respect night mode
- **TUI planets panel**: The watch view gains a "— Planets —" section with a 60-second refresh countdown showing altitude, azimuth with compass direction, visual magnitude, and rise/set times for all seven major planets; toggleable via a new "Planets" entry in the settings Panel Visibility section, persisted as `watch.show_planets` in the config file

### Fixed
- **Feature-gated builds**: Builds with `--no-default-features` produced no output at all — a misplaced `#[cfg(feature = "usno-validation")]` attribute compiled out the entire output-mode dispatch (JSON, watch, and text modes), so the binary silently exited. The gate now applies only to the `--validate` branch
- **TUI events alignment**: Widened the events label column (16→17 normal, 14→15 night mode) so the 17-character golden hour labels no longer overflow it and push their countdown durations one column out of alignment with the other events
- **ICS phase boundary**: The iCalendar export now scans one UTC month past each end of the requested range when collecting quarter lunar phases, so a phase whose UTC timestamp falls in the neighboring month but whose local date is inside the range (e.g. the 2026-12-01 06:14 UTC last quarter, which is Nov 30 in America/Los_Angeles) is no longer dropped

### Changed
- **Documentation**: API documentation coverage raised from ~86% to 100% — all public items (the `astro::units` type-safe wrappers, `ai` configuration methods, `BatchResult`/`LibraryInfo` fields, and the `coordinates`/`time_utils` modules) now carry doc comments, and `#![warn(missing_docs)]` keeps it that way; refreshed the README for the 0.6.0 feature set
- **Dependencies**: Updated `ratatui` to 0.30.1 and `chrono` to 0.4.45 via the production-dependencies group (supersedes Dependabot PR #72); `chrono` 0.4.45 rejects a TZ offset hour of 24 to avoid a `FixedOffset` overflow, and the `ratatui` bump pulls in refreshed transitive crates (`lru` 0.18.0, `strum` 0.28.0, `bitflags` 2.13.0, and the new `palette` color stack). Lockfile-only; no `Cargo.toml` constraints changed and `cargo audit` reports no known advisories

### Security
- **CI**: Advanced the `github/codeql-action` pinned SHA from `7211b7c` (v4.36.0) to `8aad20d` (v4.36.2), and the `actions/checkout` pinned SHA from `de0fac2` (v6.0.2) to `df4cb1c` (v6.0.3), to clear the workflow Pin Drift gate and keep the SHA pins aligned with their tracked `v4` / `v6` tags
- **Dependencies**: Refreshed `Cargo.lock` to the latest Rust 1.91–compatible versions as supply-chain hygiene; notable movement in the transitive TLS/HTTP stack (behind the optional `usno-validation` / `ai-insights` reqwest features): `rustls` 0.23.34 → 0.23.40, `rustls-pki-types` 1.12.0 → 1.14.1, `hyper` 1.7.0 → 1.10.1, `hyper-rustls` 0.27.7 → 0.27.9, `tokio` 1.48.0 → 1.52.3, and `webpki-roots` 1.0.4 → 1.0.7, alongside other transitive crates. Lockfile-only; no `Cargo.toml` constraints changed. `cargo audit` reports no known advisories across the dependency tree

## [0.5.0] - 2026-05-29

### Added
- **Performance**: New optional `parallel` Cargo feature parallelizes multi-day calendar generation across CPU cores via rayon, using the canonical per-day algorithm so results are identical to the single-threaded path
- **Tests**: Added a regression test that locks calendar moonrise/moonset output to the canonical `lunar_event_time` algorithm

### Changed
- **Toolchain**: Migrated the crate to the Rust 2024 edition (`edition = "2024"`); the `rust-version = "1.91"` floor already satisfies the 2024 edition requirement (Rust 1.85+)
- **Code Quality**: Collapsed nested `if let` blocks into 2024-edition let-chains across the TUI and USNO validation modules, clearing the clippy warnings surfaced by the edition bump
- **Dependencies**: Bumped `clap` to 4.6.1 and `rayon` to 1.12.0 via the production-dependencies group (Dependabot PR #58)
- **Dependencies**: Updated `serde_json` to 1.0.150 via the production-dependencies group (Dependabot PR #64)
- **CI**: Refreshed `github/codeql-action` pinned SHA progression 4.35.2 → 4.35.3 → 4.35.4 → 4.35.5 → 4.36.0 (Dependabot PRs #59, #60, #61, #63) to stay aligned with the tracked `v4` tag

### Fixed
- **Calendar**: TUI calendar export now uses the same canonical lunar algorithm as the CLI, so both report identical moonrise/moonset times (the TUI previously used a separate "optimized" path that could return a different horizon crossing)
- **CLI**: `--calendar` is now a terminal one-shot and no longer falls through into interactive watch mode after writing the file
- **TUI**: Watch mode installs a panic hook and an RAII guard so the terminal (raw mode, alternate screen, cursor) is always restored on panics and early error returns, not just on the normal exit path
- **Config**: Saved-config and city-database coordinates are validated on load; a corrupt `~/.solunatus.json` now fails fast with an actionable message instead of feeding invalid values into the calculations
- **Stability**: Error-summary truncation in AI insights and time sync now respects UTF-8 char boundaries, fixing a potential panic on multi-byte characters

### Removed
- **Code Quality**: Removed unused/mislabeled optimization modules (`simd_math`, `m1_optimizations`, `moon_batch_optimized`, `calendar_optimized`) and the excluded `src/bin/*` benchmark binaries (~3,400 lines)
- **Build**: Dropped the no-op `cpu-*` and `benchmarks` Cargo features

### Security
- **Time Sync**: Hardened the NTP client to connect the socket (source filtering), set and verify the originate timestamp to reject off-path/stale replies, and use the standard round-trip-corrected offset formula
- **Validation**: HTML-escaped externally-sourced fields (city name, USNO API values) in the USNO validation report to prevent markup injection
- **AI Insights**: Capped the per-request Ollama timeout so a long refresh interval can no longer make a single request block for many minutes
- **Dependencies**: Updated transitive `rand` 0.8.x usage to 0.8.6 to remediate GHSA-cq8v-f236-94qc / RUSTSEC-2026-0097 (supersedes Dependabot PR #55)
- **Dependencies**: Updated `rustls-webpki` to 0.103.13 (Dependabot PR #56)


## [0.4.0] - 2026-04-18

### Changed
- **CI**: Refreshed `github/codeql-action` pinned SHAs to the current `v4` tag and kept the drift gate aligned
- **CI**: Tightened Dependabot GitHub Actions updates to run daily with grouped maintainer-reviewed workflow pin PRs
- **CI**: Moved the Reykjavik USNO drift validation case off a seasonal boundary date, extracted USNO drift cases into `scripts/usno_drift_cases.sh` for easier maintenance, and hardened the workflow to fail closed if the case list cannot be loaded
- **Toolchain**: Replaced the 6-month Rust support window with an explicit `rust-version` contract: latest stable remains the active development target, the current release line supports stable Rust `1.91+`, and that floor may rise in a minor release when security, dependency compatibility, or maintainability require it
- **CLI**: Non-watch runs now honor saved time-sync settings and persist explicit `--city` / `--lat` / `--lon` location changes back to the user config
- **Validation**: Bounded USNO retry budgets so validation reuses the primary day fetch and surrounding-day probes fail fast during API outages
- **Dependencies**: Updated `clap` to 4.5.60 and `anyhow` to 1.0.102 (Dependabot PR #35)
- **Dependencies**: Updated `chrono` to 0.4.44 (supersedes Dependabot PR #36)

### Security
- **Dependencies**: Updated `quinn-proto` to 0.11.14 to remediate RustSec advisory `RUSTSEC-2026-0037`
- **Dependencies**: Updated `rustls-webpki` to 0.103.10 to remediate GHSA-pwjx-qhcg-rvj4 (supersedes Dependabot PR #43)
- **Dependencies**: Updated `rand` to 0.9.3 and `rustls-webpki` to 0.103.12 to remediate GitHub alerts `GHSA-cq8v-f236-94qc`, `GHSA-965h-392x-2mh5`, and `GHSA-xgp8-3hg3-c2mh`

## [0.3.3] - 2026-02-17

### Changed
- **Release**: Bumped crate version to `0.3.3`, which updates CLI/TUI application banners via `CARGO_PKG_VERSION`
- **Dependencies**: Updated `clap` to 4.5.56 and `chrono` to 0.4.43 (Dependabot PR #24)
- **Dependencies**: Updated `serde_json` to 1.0.149 and `reqwest` to 0.12.28
- **Dependencies**: Updated `ratatui` to 0.30.0 (brings in `lru` 0.16.3)
- **Dependencies**: Updated `bytes` to 1.11.1 (PR #25)
- **Dependencies**: Updated `time` to 0.3.47 (Dependabot PR #26)
- **Dependencies**: Updated `clap` to 4.5.57 and `anyhow` to 1.0.101 (Dependabot PR #27)
- **Dependencies**: Updated `clap` to 4.5.58 (Dependabot PR #29)
- **CI**: Added Rust CI and security workflows with SHA-pinned actions and required checks (`Build`, `Clippy`, `Rustfmt`, `Feature Tests`, `Documentation`, `Rust Security Audit`, `Security Workflow Audit`)
- **Security**: Hardened GitHub Actions policy to selected actions with SHA pinning required
- **CLI**: Improved manual timezone handling by surfacing invalid timezone values as errors instead of silently falling back to UTC
- **Time Sync**: Improved source reporting to preserve the queried server identity in sync results
- **Documentation**: Simplified and modernized `README.md` quick start, feature, and usage sections
- **Algorithm**: Refined moon batch rise/set sweep to scan the full day with contiguous crossing brackets
- **CI**: Fixed `clippy` violations in moon batch optimization code to restore Rust CI green status (PR #31)
- **CI**: Added scheduled/manual USNO drift validation workflow that runs fixed-city `--validate` checks with caution/fail/missing thresholds

### Added
- **Developer Safety**: Added `scripts/safe_local_test.sh` for safer local testing (offline by default, credential scrubbing, isolated target directory)
- **Security**: Added workflow pin drift check to verify pinned action SHAs against tracked major tags

### Security
- **Dependencies**: Updated `lru` to 0.16.3 to address GHSA-rhfx-m35p-ff5j (low severity)

## [0.3.2] - 2025-12-04

### Changed
- **Code Quality**: Refactored `print_text_output` in main.rs, reducing code duplication by ~60%
  - Created helper functions: `print_header()`, `print_location_section()`, `print_events_section()`, `print_position_section()`, `moon_size_class()`, `print_moon_section()`, `print_lunar_phases_section()`, `print_ai_section()`
- **Code Quality**: Split `tui/app.rs` into smaller, focused modules
  - New `src/tui/drafts.rs` (~600 lines): `LocationInputDraft`, `CalendarDraft`, `AiConfigDraft`, `SettingsDraft` and their field enums
  - New `src/tui/cache.rs` (~90 lines): `CachedEvents`, `CachedPositions`, `CachedMoonDetails`, `MoonAltitudeTrend`
  - Reduced `app.rs` by ~400 lines for better maintainability
- **Code Quality**: Added `#[must_use]` attributes to pure functions across astronomical modules
  - `src/astro/mod.rs`: `julian_day()`, `julian_century()`, `normalize_degrees()`, `normalize_degrees_signed()`
  - `src/astro/sun.rs`: `equation_of_time()`, `solar_noon()`, `solar_position()`
  - `src/astro/moon.rs`: `lunar_position()`, `lunar_phases()`, `phase_name()`, `phase_emoji()`
- **Accuracy**: Enhanced lunar distance calculation with additional Meeus periodic terms in `moon.rs`

### Fixed
- **Safety**: Changed `jd_to_datetime` return type from `DateTime<Utc>` to `Option<DateTime<Utc>>` to prevent potential panics
  - Uses `.single()` instead of `.unwrap()` for safe date construction
  - Updated `lunar_phases()` to handle `None` with let-else pattern

### Documentation
- **Comprehensive Module Documentation**: Significantly improved crates.io documentation coverage (from 37.5% baseline)
  - **Module-level docs**: Added detailed module documentation for `ai`, `time_sync`, `benchmark`, `location_source`, and `usno_validation`
  - **Struct documentation**: Documented all public structs in `output` (14 structs), `config` (4 structs), `ai` (9 structs), and `usno_validation` (3 structs) with field-level descriptions
  - **Function documentation**: Added comprehensive docs for:
    - `ai`: `fetch_insights`, `probe_server`, `build_ai_data`, `prepare_event_summaries`
    - `time_sync`: `check_time_sync`, `check_time_sync_with_servers`, `format_offset`, `describe_direction`, `direction_code`
    - `calendar`: `generate_calendar`
    - `output`: `generate_json_output` (both AI and non-AI variants)
    - `benchmark`: `run_benchmark`, `generate_html_report`
  - **Enum documentation**: Documented `ValidationStatus`, `TimeSyncDirection`, `LocationMode`, `AiRefreshMode`, `LocationSource`, `CalendarFormat`
  - **Usage examples**: Added practical examples for all major public functions showing real-world usage patterns
  - **Error documentation**: Documented error cases and return values for all fallible functions
  - **Configuration examples**: Added JSON configuration examples for `Config` and `AiSettings`
  - Fixed broken intra-doc links for better documentation navigation
  - Documentation now builds without warnings (0 warnings, 33 tests passing)

## [0.3.1] - 2025-11-25

### Changed
- **Binary Size Optimization**: Made `rayon` dependency optional, reducing minimal build size by 59% (#17)
  - New `parallel` feature flag for optional Rayon parallelization in calendar generation
  - Minimal build (`--no-default-features`): 2.4 MB vs 5.8 MB full build
  - `parallel` feature is disabled by default to minimize binary size
  - Calendar generation works with or without the `parallel` feature

### Documentation
- Added comprehensive library usage documentation in README
- Documented all feature flags (`cpu-portable`, `usno-validation`, `ai-insights`, `parallel`)
- Added feature flag examples for different use cases (minimal, core + parallel, full)
- Clarified binary size and compilation benefits of disabling optional features
- Updated Dependencies section to distinguish core vs optional dependencies

### Fixed
- Resolved cross-compilation issues by making `rayon` optional (addresses #17)

## [0.3.0] - 2025-11-25

### Added
- **Optional Features**: `reqwest` dependency is now optional, allowing minimal builds without OpenSSL
  - New feature flags: `usno-validation` and `ai-insights` (both enabled by default)
  - Build without reqwest: `cargo install solunatus --no-default-features`
  - Solves cross-compilation issues (#17)

### Changed
- **Security**: Switched from OpenSSL to `rustls-tls` backend for HTTP requests (pure Rust TLS)
- **Events Display**: Filter events to ±12h sliding window from current time for cleaner output
- Updated `clap` from 4.5.51 to 4.5.53 (#15)
- Updated `actions/checkout` from 5 to 6 in CI workflow (#16)

## [0.2.3] - 2025-11-14

### Changed
- **Security**: Improved HTTP client security with explicit TLS verification enforcement
- **Security**: Replaced `unsafe` code in M1 optimizations with safe explicit initialization
- **Robustness**: Replaced `.unwrap()` call in date parsing with proper error handling
- **Robustness**: Improved configuration path detection using `dirs` crate instead of manual environment variable checks
- **Code Quality**: Removed hardcoded version strings - now uses `CARGO_PKG_VERSION` throughout
- **Code Quality**: Removed hardcoded city count - now dynamically loaded from database
- **Validation**: Added CLI-level input validation for AI refresh interval (enforces 1-60 minute range)
- Updated `clap` from 4.5.50 to 4.5.51

### Documentation
- Comprehensive README improvements with expanded feature descriptions and usage examples
- Added detailed solar and lunar calculation documentation in `docs/development/`
- Enhanced troubleshooting guide with additional common issues and solutions
- Improved AI insights documentation
- Better crates.io documentation coverage
- Updated Code of Conduct

### Fixed
- Better error messages when date/time parsing fails
- More reliable home directory detection across platforms

## [0.2.2] - 2025-10-25

### Fixed
- **Actually fixed benchmark binaries being listed for installation** - removed benchmark `[[bin]]` entries from Cargo.toml
- Now only the `solunatus` binary is installed via `cargo install` (benchmarks can still be built locally with `cargo build --bin <name>`)

## [0.2.1] - 2025-10-25

### Fixed
- Fixed README.md title displaying "Astrotimes" instead of "Solunatus" on crates.io
- Fixed broken screenshot link in README.md

## [0.2.0] - 2025-10-25

### Changed
- **BREAKING**: Renamed project from "astrotimes" to "solunatus" to avoid naming conflict with existing crate
- Updated crate name, binary name, and all documentation to reflect new name "Solunatus"
- Configuration file path changed from `~/.astro_times.json` to `~/.solunatus.json`
- NTP cache file path changed from `~/.astrotimes_ntp_cache.json` to `~/.solunatus_ntp_cache.json`
- Environment variable changed from `ASTROTIMES_SKIP_TIME_SYNC` to `SOLUNATUS_SKIP_TIME_SYNC`
- Benchmark binaries now excluded from `cargo install` (only main `solunatus` binary installed)
- Updated `clap` from 4.5.48 to 4.5.50
- Updated `reqwest` from 0.12.23 to 0.12.24
- Updated `ratatui` from 0.28.1 to 0.29.0
- Updated `crossterm` from 0.28.1 to 0.29.0
- Updated `chrono-tz` from 0.9.0 to 0.10.4

### Migration Notes
- Users migrating from astrotimes 0.1.x will need to reconfigure their location settings
- Previous astrotimes versions have been yanked from crates.io
- Install with: `cargo install solunatus`

## [0.1.1] - 2025-10-24 (yanked)

### Fixed
- Fixed doctest example in `batch_calculate` function missing `TimeZone` import

### Changed
- First public release to crates.io
- Repository made public on GitHub

## [0.1.0] - 2025-10-22 (yanked)

### Added
- Initial release of AstroTimes as a Rust library and CLI application
- NOAA solar position and event calculations (sunrise, sunset, twilight times)
- Meeus lunar position and phase calculations
- Interactive terminal UI (watch mode) with keyboard controls
- City database with 570+ worldwide locations
- JSON output mode for programmatic access
- HTML calendar generation for date ranges
- AI-powered insights via local Ollama integration
- System clock synchronization verification
- Configuration persistence (~/.astro_times.json)
- Library API for integration into Rust projects

### Technical Highlights
- Pure Rust implementation with no external astronomical calculation dependencies
- Accuracy within 1-3 minutes of U.S. Naval Observatory reference data
- Cross-platform support (macOS, Linux, Windows)
- Single self-contained binary with embedded city database
- Offline-first design with optional online features

## Roadmap 
 - The roadmap is subject to change based on various factors.
   
### Planned Features
- [x] Planetary positions (Mercury, Venus, Mars, Jupiter, Saturn; shipped in v0.6.0)
- [ ] Eclipse predictions (solar and lunar)

### Future Enhancements
- Performance optimization for batch processing
- Additional city database expansion
