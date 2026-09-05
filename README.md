# weather-app

A keyboard-driven terminal weather dashboard. One window, lazygit-style panes:
a focused main location with full detail, a second location alongside it for
quick comparison, and a 15-day forecast you scrub through with the keyboard.

Data comes from [Open-Meteo](https://open-meteo.com) — no API key, no account.

## Layout

```
╭ Locations ──────╮╭ London — Today · Tue 23 Jun ─────────────────────────────╮
│❚ London    29°M ││              ▀▀█ █▀█°  Overcast                           │
│ New York   27°C ││     .--.     █▀▀ ▀▀█   feels 26°                          │
│                 ││   .-(    ).  █▄▄ ▄▄█   hi 31°  lo 21°                     │
╭ Compare: New Y ─╮│  (___.__)__)  wind ↓ 21 N   cloud 100%   rain 0.0mm      │
│ Mainly clear    │╰──────────────────────────────────────────────────────────╯
│ now 27° feels29°│╭ Hourly ──────────────────────────────────────────────────╮
│ hi 29° / lo 15° ││ 16:00  17:00  18:00  19:00  20:00  21:00                  │
│ rain 88%        ││   ☀      ☀      ⛅     ⛅     🌙     🌙       (icons)      │
│ UV 6 High       ││  30°    29°    29°    28°    27°    24°    heat-colored   │
│ wind → 18 W     ││  ▂      ▁      ▃      ▁      ▁      ▁      precip bars     │
╭ Status ─────────╮╰──────────────────────────────────────────────────────────╯
│ updated 16:55   │╭ Days ───────────────╮╭ Detail · Today ───────────────────╮
│ metric·nerd·30m ││❚Today 31/21 3% ┄━━━┄││ UV       7 High   ████░░          │
╰─────────────────╯│ Wed   32/20 0% ┄━━━┄││ Sun      04:43 21:21 · 16h38m     │
                   │ Thu   33/20 0% ┄━━━┄││ 🌓 Moon  First quarter            │
                   │ Sat   37/24 0% ┄━━━━││ Humidity 31% dew10°  ██░░░░        │
                   │ ...                 ││ Air      39 Fair  ██░░░░           │
                   ╰─────────────────────╯╰───────────────────────────────────╯
```

The hero panel shows a big block-digit temperature and large condition art.
Numbers are heat-colored (blue cold → red hot); each Days row carries an hourly
rain line (dotted when dry, the blue deepening with rain chance and amount); the
Detail pane has inline gauges for UV, humidity, cloud and air
quality, plus wind direction, moon phase and daylight length. The selected day
appears in the Main and Detail titles, so the day you read is never ambiguous.

## Install

```bash
cargo install --path .
# or just run it
cargo run --release
```

Requires a recent Rust toolchain.

## Keys

```
tab / shift-tab   cycle panes (Locations / Hourly / Days)
h / l   ←/→       previous / next pane
j / k   ↓/↑       move within the focused pane
t / home          jump to today + current hour
s                 next main location, the old one becomes compare
x                 cycle the compare location
g                 go to a location (picker)
a                 add a location (search by name)
d                 delete the current location (confirm)
u                 toggle metric / imperial
r                 refresh now
?                 cheat sheet — type to filter it, ? or esc closes
q / ctrl+c        quit
```

## Configuration

Config lives at `~/.config/weather-app/config.toml` and is created on first run.

```toml
units = "metric"        # metric | imperial
icons = "nerd"          # nerd | emoji | ascii
graphics = "auto"       # auto = raster icons where supported; off = glyphs only
refresh_minutes = 30    # auto-refresh interval; 0 disables
default = "london"      # location shown in the main pane
compare = "new-york"   # location shown in the compare pane

[[locations]]
key = "london"
name = "London"
lat = 51.50853
lon = -0.12574
country = "United Kingdom"
```

Locations added or deleted in-app (`a` / `d`) are written back here. The `nerd` icon set needs a
Nerd Font in your terminal; `emoji` and `ascii` work anywhere.

With `graphics = "auto"`, the hero, hourly and days panes render real image icons
in terminals that speak the kitty graphics, sixel or iTerm2 protocol (including
inside tmux with passthrough enabled). Anywhere else it transparently falls back
to the text glyph set, so nothing breaks.

## Data

- Current, hourly and 15-day daily forecast: Open-Meteo Forecast API
  (temperature, feels-like, wind speed/gusts/direction, cloud cover, pressure,
  humidity, dew point, UV, precipitation amount/probability, daylight duration)
- Air quality and pollen: Open-Meteo Air Quality API (European coverage)
- Location search: Open-Meteo Geocoding API
- Moon phase is computed locally from the date
- Image icons: [Meteocons](https://github.com/basmilius/weather-icons) by Bas
  Milius (MIT), bundled under `assets/icons/`

All free for non-commercial use, no key required.
