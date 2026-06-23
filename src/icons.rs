use crate::config::IconSet;

/// Map a WMO weather code to a glyph in the requested icon set.
pub fn weather_icon(code: i64, is_day: bool, set: IconSet) -> &'static str {
    match set {
        IconSet::Nerd => nerd(code, is_day),
        IconSet::Emoji => emoji(code, is_day),
        IconSet::Ascii => ascii(code),
    }
}

pub fn weather_desc(code: i64) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 => "Fog",
        48 => "Rime fog",
        51 => "Light drizzle",
        53 => "Drizzle",
        55 => "Dense drizzle",
        56 | 57 => "Freezing drizzle",
        61 => "Light rain",
        63 => "Rain",
        65 => "Heavy rain",
        66 | 67 => "Freezing rain",
        71 => "Light snow",
        73 => "Snow",
        75 => "Heavy snow",
        77 => "Snow grains",
        80 => "Light showers",
        81 => "Showers",
        82 => "Violent showers",
        85 => "Light snow showers",
        86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm, hail",
        _ => "Unknown",
    }
}

fn nerd(code: i64, day: bool) -> &'static str {
    match code {
        0 => {
            if day {
                "\u{e30d}"
            } else {
                "\u{e32b}"
            }
        }
        1 | 2 => {
            if day {
                "\u{e302}"
            } else {
                "\u{e37e}"
            }
        }
        3 => "\u{e312}",
        45 | 48 => "\u{e313}",
        51 | 53 | 55 | 56 | 57 => "\u{e319}",
        61 | 63 | 65 | 80 | 81 | 82 => "\u{e318}",
        66 | 67 => "\u{e3ad}",
        71 | 73 | 75 | 77 | 85 | 86 => "\u{e31a}",
        95 | 96 | 99 => "\u{e31d}",
        _ => "\u{e374}",
    }
}

fn emoji(code: i64, day: bool) -> &'static str {
    match code {
        0 => {
            if day {
                "\u{2600}\u{fe0f}"
            } else {
                "\u{1f319}"
            }
        }
        1 | 2 => {
            if day {
                "\u{26c5}"
            } else {
                "\u{2601}\u{fe0f}"
            }
        }
        3 => "\u{2601}\u{fe0f}",
        45 | 48 => "\u{1f32b}\u{fe0f}",
        51 | 53 | 55 | 56 | 57 => "\u{1f326}\u{fe0f}",
        61 | 63 | 65 | 80 | 81 | 82 => "\u{1f327}\u{fe0f}",
        66 | 67 => "\u{1f328}\u{fe0f}",
        71 | 73 | 75 | 77 | 85 | 86 => "\u{1f328}\u{fe0f}",
        95 | 96 | 99 => "\u{26c8}\u{fe0f}",
        _ => "\u{2753}",
    }
}

fn ascii(code: i64) -> &'static str {
    match code {
        0 => "(o)",
        1 | 2 => "(~)",
        3 => "===",
        45 | 48 => ":::",
        51 | 53 | 55 | 56 | 57 => "'.'",
        61 | 63 | 65 | 80 | 81 | 82 => "///",
        66 | 67 => "//*",
        71 | 73 | 75 | 77 | 85 | 86 => "***",
        95 | 96 | 99 => "/!\\",
        _ => "???",
    }
}

/// A measurement type that gets its own glyph in the detail and compare panes.
#[derive(Clone, Copy)]
pub enum Metric {
    Uv,
    Precip,
    Humidity,
    Wind,
    Pressure,
    Air,
    Pollen,
    Sunrise,
    Sunset,
    Temp,
    Marker,
    Clock,
    Calendar,
}

pub fn metric_icon(m: Metric, set: IconSet) -> &'static str {
    use Metric::*;
    match set {
        IconSet::Nerd => match m {
            Uv => "\u{f185}",
            Precip => "\u{e371}",
            Humidity => "\u{e373}",
            Wind => "\u{e34b}",
            Pressure => "\u{e372}",
            Air => "\u{e35d}",
            Pollen => "\u{f06c}",
            Sunrise => "\u{e34c}",
            Sunset => "\u{e34d}",
            Temp => "\u{e350}",
            Marker => "\u{f041}",
            Clock => "\u{f017}",
            Calendar => "\u{f073}",
        },
        IconSet::Emoji => match m {
            Uv => "\u{2600}\u{fe0f}",
            Precip => "\u{1f4a7}",
            Humidity => "\u{1f4a6}",
            Wind => "\u{1f32c}\u{fe0f}",
            Pressure => "\u{1f39a}\u{fe0f}",
            Air => "\u{1f32b}\u{fe0f}",
            Pollen => "\u{1f33f}",
            Sunrise => "\u{1f305}",
            Sunset => "\u{1f307}",
            Temp => "\u{1f321}\u{fe0f}",
            Marker => "\u{1f4cd}",
            Clock => "\u{1f550}",
            Calendar => "\u{1f4c5}",
        },
        IconSet::Ascii => "",
    }
}

pub fn uv_label(uv: f64) -> &'static str {
    match uv.round() as i64 {
        i64::MIN..=2 => "Low",
        3..=5 => "Moderate",
        6..=7 => "High",
        8..=10 => "Very High",
        _ => "Extreme",
    }
}

pub fn aqi_label(aqi: f64) -> &'static str {
    match aqi.round() as i64 {
        i64::MIN..=20 => "Good",
        21..=40 => "Fair",
        41..=60 => "Moderate",
        61..=80 => "Poor",
        81..=100 => "Very Poor",
        _ => "Extremely Poor",
    }
}

/// Pollen severity from grains/m³ (CAMS thresholds, approximate).
pub fn pollen_label(v: f64) -> &'static str {
    if v <= 0.0 {
        "None"
    } else if v < 20.0 {
        "Low"
    } else if v < 50.0 {
        "Moderate"
    } else if v < 100.0 {
        "High"
    } else {
        "Very High"
    }
}
