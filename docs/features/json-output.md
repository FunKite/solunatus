# JSON Output Guide

Use JSON format for machine-readable output and scripting.

## Basic Usage

```bash
solunatus --city "New York" --no-save --json
```

## Output Structure

The standard one-shot report uses the fields below. `--night --json`,
`--next … --json` and `--calendar --calendar-format json` have different schemas.

- `location` - Latitude, longitude, timezone and optional city name
- `datetime` - Local and UTC timestamps, offset and time-sync status
- `sun.position`, `moon.position` - Altitude, azimuth and other position data
- `sun.events`, `moon.events` - Named local times; an absent event (such as sunrise during polar night) is `null`
- `moon.phase` - Phase name, angle and illumination
- `lunar_phases` - Monthly phase calendar with UTC timestamps
- `dark_sky_window`, `planets`, `seasons` - Observing window, planets and seasonal events

## Piping to Other Tools

### Parse with `jq`

```bash
# Get just events
solunatus --city "Tokyo" --no-save --json | jq '{sun: .sun.events, moon: .moon.events}'

# Get sunrise time
solunatus --city "Boston" --no-save --json | jq -r '.sun.events.sunrise // "No sunrise"'

# Get moon phase
solunatus --city "Paris" --no-save --json | jq -r '.moon.phase.name'
```

### Export to File

```bash
solunatus --city "London" --no-save --json > london_astronomy.json
```

### Use in Shell Scripts

```bash
#!/bin/bash
DATA=$(solunatus --city "Sydney" --no-save --json)
SUNRISE=$(printf '%s\n' "$DATA" | jq -r '.sun.events.sunrise // "No sunrise"')
echo "Sunrise in Sydney: $SUNRISE"
```

## Use Cases

- Integrate with other applications
- Build custom visualizations
- Automate astronomical alerts
- Store historical data
- Web application backends

## See Also

- **[CLI Reference](cli-reference.md)** - All command options
- **[Features](README.md)** - Available data
