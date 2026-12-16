# weather-tui

Keyboard-driven weather dashboard for the terminal, written in Rust. A single screen shows current conditions, an hourly strip, a 15-day forecast, air quality and, in Europe, pollen. A second location shows next to the first for comparison. Live data from Open-Meteo, no API key needed.

![Dashboard with Manchester as the main location and New York in the compare pane](images/dashboard.png)

In the Locations list, M marks the main location and C the compare one.

## What it does

- Locations list: keep as many places as you like, add them by name, jump between them, delete them and pick which ones fill the main and compare panes. Changes are saved to the config file.
- Current conditions: temperature in large digits, feels-like, wind and gusts, cloud cover, rain and the local time next to UTC.
- Hourly strip for the selected day with icon, temperature and rain chance. The current hour is highlighted.
- 15 days in the Days pane, each with high and low, rain chance and amount, max UV, wind and a bar marking the hours with rain.
- Detail pane: UV, precipitation, sunrise, sunset, daylight length and moon phase for the selected day. Below that, current humidity, dew point, pressure and air quality (European AQI), plus pollen in Europe.
- Compare pane shows the second location for the same day and how far its clock is ahead or behind.
- Metric or imperial units, switched live with `u`.
- Three text icon sets: Nerd Font, emoji and plain ASCII. Terminals with kitty, sixel or iTerm2 graphics get image weather icons instead.
- If a refresh fails, the last forecast stays on screen and the Status pane shows when it was last updated.

Selecting a day in the Days pane switches the rest of the screen to that day. Below, New York is the main location and Friday is selected.

![New York as the main location with Friday selected in the Days pane](images/days.png)

`?` opens the cheat sheet. It filters as you type.

![Searchable cheat sheet with 24 bindings laid out as cards](images/help.png)

## Run it

```bash
git clone https://github.com/marek-ryan/weather-tui.git
cd weather-tui
cargo install --path .    # installs the weather-tui binary
weather-tui

# or without installing
cargo run --release
```

Needs Rust 1.90 or newer and a terminal of at least 80x22. The default `nerd` icon set needs a Nerd Font. Without one, set `icons = "emoji"` or `icons = "ascii"` in the config file.

## Configuration

On Linux the config lives at `~/.config/weather-tui/config.toml` (or under `$XDG_CONFIG_HOME`). The first run writes one with London and New York. Add your own places with `a`.

Example with Manchester in the main pane and New York in the compare pane:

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

## Keys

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

Arrow keys work like `h`, `j`, `k` and `l`, and Home does the same as `t`.

## Data and credits

- Forecast, air quality and geocoding from [Open-Meteo](https://open-meteo.com). Free for non-commercial use, no key, data under CC BY 4.0. Pollen covers Europe only.
- Image icons are [Meteocons](https://github.com/basmilius/weather-icons) by Bas Milius, MIT licensed, bundled in `assets/icons/`.
