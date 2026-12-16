# weather-tui

Keyboard-driven weather dashboard for the terminal, written in Rust. Current conditions, an hourly strip, a 15-day forecast, air quality and pollen where reported, on one screen of lazygit-style panes, with a second location alongside for comparison. Live data from Open-Meteo with no API key.

![Dashboard with Manchester as the main location and New York in the compare pane](images/dashboard.png)

## What it does

- Main location in full detail, a second one alongside it for comparison, as many as you like in the list.
- Current conditions: block-digit temperature, feels-like, wind and gusts, cloud cover, rain, and the location's clock against UTC.
- Hourly strip for the selected day with icon, temperature and rain chance. The current hour is highlighted.
- 15 days in the Days pane, each with high and low, rain chance and amount, max UV, wind and an hourly rain line.
- Detail pane for the selected day: UV, precipitation, sunrise, sunset and daylight length, moon phase. Below that, current humidity, dew point and pressure, European AQI, and pollen when any is reported.
- Compare pane shows the other location for the same day, plus how far its clock is ahead or behind.
- Add a place by name, jump to one, delete one, cycle main and compare. Every change is written back to the config file.
- Metric and imperial, switched live. Three icon sets: Nerd Font, emoji and plain ASCII.
- Raster weather icons over the kitty, sixel or iTerm2 graphics protocols where the terminal supports one, text glyphs everywhere else.

Moving through the Days pane moves the rest of the screen with it. Here New York is the main location with Friday selected, and the header, hourly strip, detail pane and compare pane all show Friday.

![New York as the main location with Friday selected in the Days pane](images/days.png)

`?` opens the cheat sheet. It filters as you type.

![Searchable cheat sheet with 24 bindings laid out as cards](images/help.png)

## How it works

- Runs on tokio. Each location is fetched in its own task and results come back to the UI loop over a channel, so the UI never waits on the network.
- Air quality is optional. If that request fails the forecast still renders.
- A refresh leaves the last forecast on screen until the new one lands. If it fails, the old forecast stays up and the Status pane shows when it is from.
- Timezone comes from the API (`timezone=auto`). Each location shows its own clock.
- CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` on every push.

## Run it

```bash
git clone https://github.com/marek-ryan/weather-tui.git
cd weather-tui
cargo install --path .    # installs the weather-tui binary
weather-tui

# or without installing
cargo run --release
```

Needs Rust 1.90 or newer (the highest `rust-version` in the locked dependencies) and a terminal of at least 80x22. The default `nerd` icon set needs a Nerd Font; `emoji` and `ascii` work anywhere.

On Linux the config lives at `~/.config/weather-tui/config.toml` (or under `$XDG_CONFIG_HOME`). The first run writes one with London and New York; add your own places with `a`. The screenshots use this config with London added as a third place:

```toml
units = "metric"        # metric | imperial
icons = "nerd"          # nerd | emoji | ascii
graphics = "auto"       # auto uses image icons where the terminal supports them, off is glyphs only
refresh_minutes = 30    # 0 turns auto-refresh off
default = "manchester"  # main pane
compare = "new-york"    # compare pane

[[locations]]
key = "manchester"
name = "Manchester"
lat = 53.48095
lon = -2.23743
country = "United Kingdom"

[[locations]]
key = "new-york"
name = "New York"
lat = 40.71427
lon = -74.00597
country = "United States"
```

Keys:

```
tab, shift-tab, h, l    switch pane (Locations, Hourly, Days)
j, k                    move in the focused pane
t                       back to today and the current hour
s                       next main location, the old one becomes compare
x                       cycle the compare location
g, a, d                 go to, add, delete a location
u                       metric / imperial
r                       refresh now
?                       cheat sheet
q, ctrl+c               quit
```

Arrow keys and home work as well.

### Theme

The UI can follow a desktop theme. It reads `colors.json` from the folder in `$THEME_CURRENT`, or from `~/.local/state/theme/current/` when that is unset, and colors the frames, text and highlights from its `ui` map. Weather colors stay fixed. If the file is missing or not valid, the built-in look is used.

## Stack

Rust 2024, ratatui 0.30 on crossterm, tokio, reqwest with rustls, serde and toml, chrono, directories, and ratatui-image for the terminal graphics protocols.

## Data and credits

- Forecast, air quality and geocoding from [Open-Meteo](https://open-meteo.com). Free for non-commercial use, no key, data under CC BY 4.0. Pollen covers Europe only.
- Image icons are [Meteocons](https://github.com/basmilius/weather-icons) by Bas Milius, MIT licensed, bundled in `assets/icons/`.
