use chrono::NaiveDate;
use ratatui::style::Color;

use crate::config::IconSet;

// ---------------------------------------------------------------------------
// Large multi-line condition art (shown in the hero panel)
// ---------------------------------------------------------------------------

const SUN: [&str; 5] = [
    r"   \ | /   ",
    r"  - .-. -  ",
    r" ―(   )―   ",
    r"  - `-' -  ",
    r"   / | \   ",
];

const MOON: [&str; 5] = [
    r"   _..._   ",
    r"  .'    `.  ",
    r"  :      :  ",
    r"  `.    .'  ",
    r"    `''`    ",
];

const PARTLY: [&str; 5] = [
    r"  \ /      ",
    r" - .-.     ",
    r"  (   ).-. ",
    r"  `-'(   )) ",
    r"     `-'`  ",
];

const CLOUD: [&str; 5] = [
    r"           ",
    r"    .--.    ",
    r"  .-(    ). ",
    r" (___.__)__)",
    r"           ",
];

const RAIN: [&str; 5] = [
    r"    .--.    ",
    r"  .-(    ). ",
    r" (___.__)__)",
    r"  ' ' ' '  ",
    r"   ' ' '   ",
];

const SNOW: [&str; 5] = [
    r"    .--.    ",
    r"  .-(    ). ",
    r" (___.__)__)",
    r"  *  *  *  ",
    r"   *  *  *  ",
];

const STORM: [&str; 5] = [
    r"    .--.    ",
    r"  .-(    ). ",
    r" (___.__)__)",
    r"   /_ /_    ",
    r"   /  /     ",
];

const FOG: [&str; 5] = [
    r"           ",
    r"  _ _ _ _  ",
    r" _ _ _ _ _ ",
    r"  _ _ _ _  ",
    r"           ",
];

/// Big art for a WMO weather code, plus a base color for it.
pub fn condition_art(code: i64, is_day: bool) -> (&'static [&'static str], Color) {
    let cloudy = Color::Rgb(176, 185, 196);
    match code {
        0 if is_day => (&SUN, Color::Rgb(250, 200, 60)),
        0 => (&MOON, Color::Rgb(214, 214, 176)),
        1 | 2 => (
            &PARTLY,
            if is_day {
                Color::Rgb(240, 200, 90)
            } else {
                cloudy
            },
        ),
        3 => (&CLOUD, cloudy),
        45 | 48 => (&FOG, cloudy),
        51..=67 | 80..=82 => (&RAIN, Color::Rgb(110, 160, 232)),
        71..=77 | 85 | 86 => (&SNOW, Color::Rgb(222, 230, 245)),
        95 | 96 | 99 => (&STORM, Color::Rgb(198, 140, 240)),
        _ => (&CLOUD, cloudy),
    }
}

// ---------------------------------------------------------------------------
// 3-row block digits for the large temperature readout
// ---------------------------------------------------------------------------

fn digit(c: char) -> [&'static str; 3] {
    match c {
        '0' => ["█▀█", "█ █", "█▄█"],
        '1' => [" █ ", " █ ", " █ "],
        '2' => ["▀▀█", "█▀▀", "█▄▄"],
        '3' => ["▀▀█", " ▀█", "▄▄█"],
        '4' => ["█ █", "█▄█", "  █"],
        '5' => ["█▀▀", "▀▀█", "▄▄█"],
        '6' => ["█▀▀", "█▀█", "█▄█"],
        '7' => ["▀▀█", "  █", "  █"],
        '8' => ["█▀█", "█▀█", "█▄█"],
        '9' => ["█▀█", "▀▀█", "▄▄█"],
        '-' => ["   ", "▀▀▀", "   "],
        _ => ["   ", "   ", "   "],
    }
}

/// Render an integer as three rows of block-art digits.
pub fn big_number(n: i64) -> [String; 3] {
    let s = n.to_string();
    let mut rows = [String::new(), String::new(), String::new()];
    for ch in s.chars() {
        let d = digit(ch);
        for (r, row) in rows.iter_mut().enumerate() {
            row.push_str(d[r]);
            row.push(' ');
        }
    }
    rows
}

// ---------------------------------------------------------------------------
// Wind, moon, gradients, bars
// ---------------------------------------------------------------------------

/// Arrow pointing the way the wind blows (meteorological direction is the
/// direction it comes *from*, so the arrow is offset by 180°).
pub fn wind_arrow(deg: f64) -> &'static str {
    let to = (deg + 180.0) % 360.0;
    let i = ((to / 45.0).round() as usize) % 8;
    ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"][i]
}

pub fn wind_cardinal(deg: f64) -> &'static str {
    let i = ((deg / 45.0).round() as usize) % 8;
    ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][i]
}

fn moon_fraction(date: NaiveDate) -> f64 {
    let known = NaiveDate::from_ymd_opt(2000, 1, 6).unwrap();
    let days = (date - known).num_days() as f64 + 0.5;
    let syn = 29.530_588_853;
    let mut p = (days % syn) / syn;
    if p < 0.0 {
        p += 1.0;
    }
    p
}

pub fn moon_name(date: NaiveDate) -> &'static str {
    let idx = ((moon_fraction(date) * 8.0).round() as usize) % 8;
    [
        "New",
        "Waxing crescent",
        "First quarter",
        "Waxing gibbous",
        "Full",
        "Waning gibbous",
        "Last quarter",
        "Waning crescent",
    ][idx]
}

pub fn moon_glyph(date: NaiveDate, set: IconSet) -> &'static str {
    let idx = ((moon_fraction(date) * 8.0).round() as usize) % 8;
    match set {
        IconSet::Ascii => ["( )", "(_)", "(D", "(O", "(O)", "O)", "C)", "(_)"][idx],
        IconSet::Emoji => ["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"][idx],
        // nf-weather-moon_alt_*: outlined, single width, readable on dark backgrounds
        IconSet::Nerd => [
            "\u{e3e3}", "\u{e3ca}", "\u{e3ce}", "\u{e3d1}", "\u{e3d5}", "\u{e3d8}", "\u{e3dc}",
            "\u{e3df}",
        ][idx],
    }
}

/// Temperature heat-map color. `display` is in the active units.
pub fn temp_color(display: f64, imperial: bool) -> Color {
    let c = if imperial {
        (display - 32.0) * 5.0 / 9.0
    } else {
        display
    };
    if c < -5.0 {
        Color::Rgb(99, 155, 255)
    } else if c < 3.0 {
        Color::Rgb(120, 190, 245)
    } else if c < 10.0 {
        Color::Rgb(120, 215, 200)
    } else if c < 16.0 {
        Color::Rgb(150, 220, 130)
    } else if c < 22.0 {
        Color::Rgb(225, 210, 90)
    } else if c < 28.0 {
        Color::Rgb(240, 165, 70)
    } else if c < 34.0 {
        Color::Rgb(240, 110, 70)
    } else {
        Color::Rgb(235, 70, 70)
    }
}

/// A single vertical bar character for a 0..1 fraction.
pub fn vbar(frac: f64) -> char {
    let blocks = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let i = (frac.clamp(0.0, 1.0) * 8.0).round() as usize;
    blocks[i.min(8)]
}
