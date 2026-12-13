# Solunatus v0.8.2 — Event timelines and sky positions

Release date: 2026-12-13

Multi-day forecasts now cover every requested local date, even when the clocks change. The event timeline and the next observing window use the same test for dark skies.

## What changed

- **Sky positions:** Sun, Moon and planet bearings are more reliable near the poles. Lunar altitude corrections no longer distort the bearing, and negative angles now map to the correct compass label.
- **Historic dates:** Lunar phases, nearest and farthest Moon distances, and seasonal events use the same Gregorian calendar as date inputs before October 1582. This corrects the calendar conversion, not the precision of ancient sky predictions.
- **Dashboard:** With `--no-save`, changing settings leaves the saved configuration untouched, whether the dashboard opens by default or with `--watch`.
- **Clock checks:** Switching to a different NTP port now starts a fresh check instead of reusing a previous result.
- **Validation:** USNO comparisons use the selected local day, report events missing from either source and show the API version returned by USNO.
- **Maintenance:** Updated dependencies address RustSec advisories. The JSON and calendar examples now match the CLI.

## Upgrade

The minimum Rust version remains 1.91. Install through Cargo; this release does not include prebuilt binaries.

```bash
cargo install --locked solunatus --version 0.8.2 --force
solunatus --version
solunatus --city Tucson --night --no-save
```

[Full changelog](https://github.com/FunKite/solunatus/blob/v0.8.2/CHANGELOG.md) · [Compare with v0.8.1](https://github.com/FunKite/solunatus/compare/v0.8.1...v0.8.2)
