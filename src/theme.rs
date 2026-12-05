//! UI chrome colors from the desktop theme's colors.json. Data colors
//! (precipitation, sun, moon, ramps, weather art) stay fixed in ui.rs and art.rs.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs};

use ratatui::style::Color;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub accent: Color,
    pub on_accent: Color,
    pub text: Color,
    pub bright: Color,
    pub value: Color,
    pub label: Color,
    pub dim: Color,
    pub border: Color,
    pub error: Color,
    pub key_fg: Color,
    pub key_bg: Color,
}

impl Palette {
    /// The app's own look, kept for genfukei and whenever no theme is readable.
    pub const OWN: Palette = Palette {
        accent: Color::Cyan,
        on_accent: Color::Black,
        text: Color::Gray,
        bright: Color::White,
        value: Color::Rgb(208, 214, 222),
        label: Color::Rgb(128, 138, 148),
        dim: Color::DarkGray,
        border: Color::DarkGray,
        error: Color::Red,
        // A key reads as a physical key: light text on a raised block.
        key_fg: Color::Rgb(235, 219, 178),
        key_bg: Color::Rgb(60, 56, 54),
    };
}

static PALETTE: RwLock<Palette> = RwLock::new(Palette::OWN);

pub fn palette() -> Palette {
    *PALETTE.read().unwrap_or_else(|e| e.into_inner())
}

#[derive(Deserialize)]
struct ThemeFile {
    version: u32,
    name: String,
    ui: HashMap<String, String>,
}

fn parse(json: &str) -> Option<Palette> {
    let file: ThemeFile = serde_json::from_str(json).ok()?;
    if file.version != 1 || file.name == "genfukei" {
        return None;
    }
    let ui = |role: &str| file.ui.get(role)?.parse::<Color>().ok();
    Some(Palette {
        accent: ui("accent")?,
        on_accent: ui("on_accent")?,
        text: ui("text")?,
        bright: ui("text_bright")?,
        value: ui("text_bright")?,
        label: ui("dim")?,
        dim: ui("muted")?,
        border: ui("frame")?,
        error: ui("error")?,
        key_fg: ui("text_bright")?,
        key_bg: ui("frame")?,
    })
}

/// Follows `$THEME_CURRENT/colors.json`; the theme switcher flips that
/// directory's symlink, so the resolved path and mtime tell when to re-read.
pub struct Watch {
    path: PathBuf,
    seen: Option<(PathBuf, SystemTime)>,
    checked: Instant,
}

impl Watch {
    pub fn start() -> Self {
        let dir = env::var_os("THEME_CURRENT")
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("HOME").map(|h| Path::new(&h).join(".local/state/theme/current"))
            })
            .unwrap_or_default();
        let mut watch = Watch {
            path: dir.join("colors.json"),
            seen: None,
            checked: Instant::now(),
        };
        watch.reload();
        watch
    }

    pub fn poll(&mut self) {
        if self.checked.elapsed() >= Duration::from_secs(2) {
            self.checked = Instant::now();
            self.reload();
        }
    }

    fn reload(&mut self) {
        let stamp = fs::canonicalize(&self.path).ok().and_then(|real| {
            let mtime = fs::metadata(&real).and_then(|m| m.modified()).ok()?;
            Some((real, mtime))
        });
        if stamp != self.seen {
            let themed = fs::read_to_string(&self.path).ok().and_then(|s| parse(&s));
            *PALETTE.write().unwrap_or_else(|e| e.into_inner()) = themed.unwrap_or(Palette::OWN);
            self.seen = stamp;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(name: &str, version: u32) -> String {
        format!(
            r##"{{"version": {version}, "name": "{name}", "ui": {{
                "accent": "#FF5FD7", "on_accent": "#0A0612", "text": "#E8E3F5",
                "text_bright": "#FFFFFF", "dim": "#A69CC4", "muted": "#776E96",
                "frame": "#4A2A5E", "error": "#FF3B5C"}}}}"##
        )
    }

    #[test]
    fn themed_roles_map_to_chrome() {
        let p = parse(&theme("tsuki-no-yume", 1)).unwrap();
        assert_eq!(p.accent, Color::Rgb(0xFF, 0x5F, 0xD7));
        assert_eq!(p.dim, Color::Rgb(0x77, 0x6E, 0x96));
        assert_eq!(p.key_bg, Color::Rgb(0x4A, 0x2A, 0x5E));
    }

    #[test]
    fn genfukei_wrong_version_and_junk_keep_own_look() {
        assert_eq!(parse(&theme("genfukei", 1)), None);
        assert_eq!(parse(&theme("okibi", 2)), None);
        assert_eq!(parse("not json"), None);
        assert_eq!(parse(r#"{"version": 1, "name": "okibi", "ui": {}}"#), None);
    }
}
