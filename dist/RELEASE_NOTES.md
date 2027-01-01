# Solunatus v0.8.3 — Lunar distances and WebAssembly support

January 1, 2027

Solunatus now calculates the Moon’s distance using all 46 nonzero distance terms in Meeus Table 47.A. In the [reported example](https://github.com/FunKite/solunatus/issues/145) at 00:00 UTC on February 16, 2027, the difference from NASA/JPL Horizons fell from 551 km to about 1.4 km. Thanks to [@dmdm](https://github.com/dmdm) for identifying five mismatched arguments and providing a reproducible case.

## What changed

- **Lunar predictions** now use the corrected distance for apparent diameter, parallax, perigee, apogee and supermoon classification. A search started shortly before perigee or apogee now includes the approaching event.
- **Weekly validation** compares 2,190 distances against [JPL Horizons](https://github.com/FunKite/solunatus/actions/workflows/lunar-validation.yml) across 1950, 2027 and 2090. The [calculation notes](https://github.com/FunKite/solunatus/blob/v0.8.3/docs/development/lunar-calculations.md#weekly-jpl-distance-check) explain the limits and the uncertainty in future time offsets.
- **WebAssembly** applications can use the Rust astronomy library directly on `wasm32-unknown-unknown`. Disable default features to omit the network integrations. The browser build excludes the terminal dashboard and its dependencies.
- **Maintenance** updates the locked versions of `chrono`, `serde` and `pin-project-lite` and refreshes the CodeQL action pin.

## Upgrade

The minimum Rust version remains 1.91. This release ships through Cargo without prebuilt binaries.

```bash
cargo install --locked solunatus --version 0.8.3 --force
solunatus --version
solunatus --city Tucson --night --no-save
```

For a Rust application targeting browser WebAssembly, use this dependency and supply your own JavaScript bindings.

```toml
[dependencies]
solunatus = { version = "0.8.3", default-features = false }
```

[Full changelog](https://github.com/FunKite/solunatus/blob/v0.8.3/CHANGELOG.md) · [Compare with v0.8.2](https://github.com/FunKite/solunatus/compare/v0.8.2...v0.8.3)
