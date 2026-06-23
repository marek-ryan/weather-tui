//! Optional raster weather icons rendered through a terminal graphics protocol
//! (kitty / sixel / iTerm2). Falls back to nothing when the terminal can only
//! do half-blocks, so the caller can draw glyph art instead.

use std::collections::HashMap;

use image::DynamicImage;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::StatefulProtocol;
use ratatui_image::{Resize, StatefulImage};

/// One embedded PNG, keyed by a stable condition name.
struct Asset {
    key: &'static str,
    bytes: &'static [u8],
}

macro_rules! asset {
    ($name:literal) => {
        Asset {
            key: $name,
            bytes: include_bytes!(concat!("../assets/icons/", $name, ".png")),
        }
    };
}

const ASSETS: &[Asset] = &[
    asset!("clear-day"),
    asset!("clear-night"),
    asset!("partly-cloudy-day"),
    asset!("partly-cloudy-night"),
    asset!("overcast"),
    asset!("fog"),
    asset!("drizzle"),
    asset!("rain"),
    asset!("snow"),
    asset!("thunderstorms"),
];

/// A live image placement, reused across frames until its condition changes.
struct Slot {
    key: &'static str,
    proto: StatefulProtocol,
}

pub struct Graphics {
    picker: Picker,
    images: HashMap<&'static str, DynamicImage>,
    slots: HashMap<String, Slot>,
}

impl Graphics {
    /// Probe the terminal. Returns `None` when there is no true image protocol
    /// (half-blocks only) or no usable assets, signalling the caller to use glyphs.
    pub fn detect() -> Option<Self> {
        let picker = Picker::from_query_stdio().ok()?;
        if picker.protocol_type() == ProtocolType::Halfblocks {
            return None;
        }
        let mut images = HashMap::new();
        for a in ASSETS {
            if let Ok(img) = image::load_from_memory(a.bytes) {
                images.insert(a.key, img);
            }
        }
        if images.is_empty() {
            return None;
        }
        Some(Graphics {
            picker,
            images,
            slots: HashMap::new(),
        })
    }

    /// Draw the icon for a weather code into `area`. `slot` is a stable id for a
    /// screen position (e.g. "hero", "hour:2", "day:0") so protocols are reused
    /// frame-to-frame and only rebuilt when that position's condition changes.
    pub fn render(&mut self, f: &mut Frame, area: Rect, code: i64, is_day: bool, slot: &str) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let key = condition_key(code, is_day);
        let needs_new = self.slots.get(slot).map(|s| s.key != key).unwrap_or(true);
        if needs_new {
            let img = match self.images.get(key) {
                Some(i) => i.clone(),
                None => return,
            };
            let proto = self.picker.new_resize_protocol(img);
            self.slots.insert(slot.to_string(), Slot { key, proto });
        }
        if let Some(s) = self.slots.get_mut(slot) {
            let widget = StatefulImage::<StatefulProtocol>::default().resize(Resize::Fit(None));
            f.render_stateful_widget(widget, area, &mut s.proto);
        }
    }
}

/// Map a WMO weather code to an embedded icon key.
fn condition_key(code: i64, is_day: bool) -> &'static str {
    match code {
        0 if is_day => "clear-day",
        0 => "clear-night",
        1 | 2 if is_day => "partly-cloudy-day",
        1 | 2 => "partly-cloudy-night",
        3 => "overcast",
        45 | 48 => "fog",
        51 | 53 | 55 | 56 | 57 => "drizzle",
        61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => "rain",
        71 | 73 | 75 | 77 | 85 | 86 => "snow",
        95 | 96 | 99 => "thunderstorms",
        _ => "overcast",
    }
}
