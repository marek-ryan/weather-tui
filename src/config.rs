use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    Metric,
    Imperial,
}

impl Units {
    pub fn toggle(self) -> Self {
        match self {
            Units::Metric => Units::Imperial,
            Units::Imperial => Units::Metric,
        }
    }

    pub fn temp_param(self) -> &'static str {
        match self {
            Units::Metric => "celsius",
            Units::Imperial => "fahrenheit",
        }
    }

    pub fn wind_param(self) -> &'static str {
        match self {
            Units::Metric => "kmh",
            Units::Imperial => "mph",
        }
    }

    pub fn precip_param(self) -> &'static str {
        match self {
            Units::Metric => "mm",
            Units::Imperial => "inch",
        }
    }

    pub fn wind_label(self) -> &'static str {
        match self {
            Units::Metric => "km/h",
            Units::Imperial => "mph",
        }
    }

    pub fn precip_label(self) -> &'static str {
        match self {
            Units::Metric => "mm",
            Units::Imperial => "in",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Units::Metric => "metric",
            Units::Imperial => "imperial",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconSet {
    Nerd,
    Emoji,
    Ascii,
}

impl IconSet {
    pub fn short(self) -> &'static str {
        match self {
            IconSet::Nerd => "nerd",
            IconSet::Emoji => "emoji",
            IconSet::Ascii => "ascii",
        }
    }
}

/// Whether to draw raster weather icons via a terminal graphics protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsMode {
    /// Detect kitty/sixel/iTerm2 support and use images when available.
    Auto,
    /// Always use text glyphs.
    Off,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Location {
    pub key: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
}

fn default_units() -> Units {
    Units::Metric
}

fn default_icons() -> IconSet {
    IconSet::Nerd
}

fn default_refresh() -> u64 {
    30
}

fn default_graphics() -> GraphicsMode {
    GraphicsMode::Auto
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_units")]
    pub units: Units,
    #[serde(default = "default_icons")]
    pub icons: IconSet,
    #[serde(default = "default_graphics")]
    pub graphics: GraphicsMode,
    #[serde(default = "default_refresh")]
    pub refresh_minutes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compare: Option<String>,
    #[serde(default)]
    pub locations: Vec<Location>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            units: Units::Metric,
            icons: IconSet::Nerd,
            graphics: GraphicsMode::Auto,
            refresh_minutes: 30,
            default: Some("london".into()),
            compare: Some("new-york".into()),
            locations: vec![
                Location {
                    key: "london".into(),
                    name: "London".into(),
                    lat: 51.50853,
                    lon: -0.12574,
                    country: Some("United Kingdom".into()),
                },
                Location {
                    key: "new-york".into(),
                    name: "New York".into(),
                    lat: 40.71427,
                    lon: -74.00597,
                    country: Some("United States".into()),
                },
            ],
        }
    }
}

pub fn config_path() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("", "", "weather-tui")
        .context("could not determine a config directory")?;
    let path = dirs.config_dir().join("config.toml");
    if !path.exists() {
        adopt_legacy_config(&path);
    }
    Ok(path)
}

/// Releases before the rename kept the config under "weather-app". Copy it over
/// once so saved locations survive; the old file is left in place.
fn adopt_legacy_config(path: &Path) {
    let Some(old) = ProjectDirs::from("", "", "weather-app") else {
        return;
    };
    let old = old.config_dir().join("config.toml");
    if old.exists() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::copy(&old, path);
    }
}

/// Load the config, writing a default file on first run.
pub fn load() -> Result<(Config, PathBuf)> {
    let path = config_path()?;
    if path.exists() {
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let cfg = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        Ok((cfg, path))
    } else {
        let cfg = Config::default();
        save(&cfg, &path)?;
        Ok((cfg, path))
    }
}

pub fn save(cfg: &Config, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let text = toml::to_string_pretty(cfg).context("serializing config")?;
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

/// Build a unique location key from a place name, avoiding collisions.
pub fn unique_key(name: &str, existing: &[Location]) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { "loc".into() } else { base };

    if !existing.iter().any(|l| l.key == base) {
        return base;
    }
    let mut n = 2;
    loop {
        let candidate = format!("{base}-{n}");
        if !existing.iter().any(|l| l.key == candidate) {
            return candidate;
        }
        n += 1;
    }
}
