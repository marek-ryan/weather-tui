//! Optional raster weather icons rendered through a terminal graphics protocol
//! (kitty / sixel / iTerm2). Resize+encode happens on per-slot worker threads so
//! a frame is never blocked waiting on image work — icons simply paint once the
//! worker finishes. Falls back to nothing when the terminal can only do
//! half-blocks, so the caller draws glyph art instead.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use image::DynamicImage;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui_image::StatefulImage;
use ratatui_image::errors::Errors;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::thread::{ResizeRequest, ResizeResponse, ThreadProtocol};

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

/// A live image placement: an async protocol plus the channel its worker thread
/// returns finished encodes on. Reused across frames until its condition changes.
struct Slot {
    key: &'static str,
    proto: ThreadProtocol,
    rx: Receiver<Result<ResizeResponse, Errors>>,
    fails: u8,
}

/// Consecutive encode failures before a slot gives up and stays blank.
const MAX_ENCODE_FAILS: u8 = 3;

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

    /// Spawn a slot and its dedicated resize+encode worker thread.
    fn spawn_slot(&self, key: &'static str, img: DynamicImage) -> Slot {
        let (tx_req, rx_req) = mpsc::channel::<ResizeRequest>();
        let (tx_resp, rx_resp) = mpsc::channel::<Result<ResizeResponse, Errors>>();
        thread::spawn(move || {
            while let Ok(req) = rx_req.recv() {
                if tx_resp.send(req.resize_encode()).is_err() {
                    break;
                }
            }
        });
        let proto = self.picker.new_resize_protocol(img);
        Slot {
            key,
            proto: ThreadProtocol::new(tx_req, Some(proto)),
            rx: rx_resp,
            fails: 0,
        }
    }

    /// Draw the icon for a weather code into `area`. `slot` is a stable id for a
    /// screen position (e.g. "hero", "hour:2", "day:0"). Rendering never blocks:
    /// it hands resize+encode to the slot's worker and paints whatever encode is
    /// currently ready.
    pub fn render(&mut self, f: &mut Frame, area: Rect, code: i64, is_day: bool, slot: &str) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let key = condition_key(code, is_day);

        match self.slots.get(slot).map(|s| s.key) {
            Some(k) if k == key => {}
            Some(_) => {
                // Same position, new condition: swap the image on the live worker.
                if let Some(img) = self.images.get(key).cloned() {
                    let proto = self.picker.new_resize_protocol(img);
                    if let Some(s) = self.slots.get_mut(slot) {
                        s.proto.replace_protocol(proto);
                        s.key = key;
                        s.fails = 0;
                    }
                }
            }
            None => {
                if let Some(img) = self.images.get(key).cloned() {
                    let s = self.spawn_slot(key, img);
                    self.slots.insert(slot.to_string(), s);
                }
            }
        }

        if let Some(s) = self.slots.get_mut(slot) {
            // Fold in any encodes the worker finished since the last frame.
            while let Ok(done) = s.rx.try_recv() {
                match done {
                    Ok(resp) => {
                        s.proto.update_resized_protocol(resp);
                        s.fails = 0;
                    }
                    Err(_) => {
                        // A failed encode consumes the protocol, which would leave
                        // the slot blank forever; reinstall from the cached image
                        // so the next frame retries.
                        s.fails = s.fails.saturating_add(1);
                        if s.fails < MAX_ENCODE_FAILS
                            && let Some(img) = self.images.get(s.key).cloned()
                        {
                            s.proto
                                .replace_protocol(self.picker.new_resize_protocol(img));
                        }
                    }
                }
            }
            f.render_stateful_widget(StatefulImage::<ThreadProtocol>::new(), area, &mut s.proto);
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
