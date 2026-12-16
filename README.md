# weather-tui

Keyboard-driven weather dashboard for the terminal, written in Rust. Current conditions, an hourly strip, a 15-day forecast, air quality and pollen where reported, on one screen of lazygit-style panes, with a second location alongside for comparison. Live data from Open-Meteo with no API key.

![Dashboard with Manchester as the main location and New York in the compare pane](images/dashboard.png)

## What it does

- Main location in full detail, a second one alongside it for comparison, as many as you like in the list.
- Current conditions: block-digit temperature, feels-like, wind and gusts, cloud cover, rain, and the location's clock against UTC.
- Hourly strip for the selected day with icon, temperature, rain-chance bar and percentage. The current hour is highlighted.
- 15 days in the Days pane. Each row has high and low, rain chance and amount, max UV, wind, and an hourly rain line that turns a deeper blue as chance and amount go up.
- Detail pane for the selected day: UV, precipitation, sunrise, sunset and daylight length, moon phase. Below that, current humidity and dew point, wind, rain, cloud, pressure, European AQI, and pollen when any is reported.
- Compare pane shows the other location for the same day, plus how far its clock is ahead or behind.
- Add a place by name (geocoding search), jump to one, delete one, cycle main and compare. Every change is written back to the config file. If a save fails, the reason shows at the top of the cheat sheet, out of the way of the dashboard.
- Metric and imperial, switched live. Three icon sets: Nerd Font, emoji and plain ASCII.
- Raster weather icons over the kitty, sixel or iTerm2 graphics protocols where the terminal supports one, text glyphs everywhere else.

Moving through the Days pane moves the rest of the screen with it. Here New York is the main location with Friday selected: the header switches to Friday's high and conditions, the hourly strip and detail pane show Friday, and the compare pane shows London's Friday.

![New York as the main location with Friday selected in the Days pane](images/days.png)

`?` opens the cheat sheet. It filters as you type: one character looks up that exact key, two or more search the keys and descriptions.

![Searchable cheat sheet with 24 bindings laid out as cards](images/help.png)

## How it works

- Runs on tokio. Each location is fetched in its own task, forecast and air quality go out together with `tokio::join!`, and results come back to the UI loop over a channel. The UI never waits on the network.
- Air quality is optional. If that request fails the forecast still renders.
- A refresh leaves the last forecast on screen until the new one lands. If it fails, the old forecast stays up and the Status pane shows when it is from. Each refresh is numbered and replies from an older one are dropped, so a slow reply can't bring metric numbers back after a switch to imperial. Requests time out after 10 seconds.
- Three Open-Meteo endpoints: forecast (12 current, 4 hourly and 11 daily fields), air quality (European AQI, PM2.5, PM10, six pollen species) and geocoding for the add-location search.
- The forecast asks for 16 days. The 16th comes back incomplete, with a null daily max and the hourly series running out partway, so the model drops it and the Days pane shows 15: today plus 14.
- Timezone comes from the API (`timezone=auto`). Each location shows its own clock, and the compare pane works out the offset to the main one.
- Moon phase is computed locally from the date against a 29.53-day synodic month.
- The first frame is drawn before the terminal graphics probe, which can stall for a couple of seconds under tmux. Icons pop in once the terminal answers.
- Image resize and encode run on one worker thread per screen slot, so a frame never blocks on image work. A slot gives up after three failed encodes in a row and the rest of the screen carries on.
- The cheat sheet is structured data, not a formatted block. One test pulls every `KeyCode` the app matches on out of `app.rs` and fails if any of them is missing from the sheet.
- 41 unit tests: key handling, refresh and out-of-date replies, location clocks, forecast parsing against a recorded Open-Meteo reply, the cheat sheet filter, and the card layout read back from full-frame renders into a ratatui `TestBackend`. CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` on every push.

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

The UI can follow a desktop theme. It reads `colors.json` from the folder in `$THEME_CURRENT`, or from `~/.local/state/theme/current/` when that is unset. The file needs `"version": 1`, a `name` and a `ui` map with `accent`, `on_accent`, `text`, `text_bright`, `dim`, `muted`, `frame` and `error` colors. These color the frames, text, labels, highlights, key hints and errors. Weather colors stay fixed: rain, sun, moon, the temperature, UV and air quality scales, pollen and the weather art. Changes show within about 2 seconds. If the file is missing or not valid, the built-in look is used.

## Stack

Rust 2024, ratatui 0.30 on crossterm, tokio, reqwest with rustls, serde and toml, chrono, directories, and ratatui-image for the terminal graphics protocols. 4,923 lines over 11 modules, tests included.

## Data and credits

- Forecast, air quality and geocoding from [Open-Meteo](https://open-meteo.com). Free for non-commercial use, no key, data under CC BY 4.0. Pollen covers Europe only.
- Image icons are [Meteocons](https://github.com/basmilius/weather-icons) by Bas Milius, MIT licensed, bundled in `assets/icons/`.
