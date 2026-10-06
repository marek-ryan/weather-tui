use std::path::PathBuf;
use std::time::Instant;

use chrono::{Local, Timelike};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::api::GeoResult;
use crate::config::{self, Config, GraphicsMode, IconSet, Location, Units};
use crate::model::WeatherData;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Locations,
    Hourly,
    Days,
}

impl Focus {
    fn next(self, back: bool) -> Self {
        use Focus::*;
        match (self, back) {
            (Locations, false) => Hourly,
            (Hourly, false) => Days,
            (Days, false) => Locations,
            (Locations, true) => Days,
            (Hourly, true) => Locations,
            (Days, true) => Hourly,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Focus::Locations => "location",
            Focus::Hourly => "hour",
            Focus::Days => "day",
        }
    }
}

#[derive(Debug)]
pub enum LoadState {
    Loading,
    Ready(Box<WeatherData>),
    Failed(String),
}

impl LoadState {
    pub fn data(&self) -> Option<&WeatherData> {
        match self {
            LoadState::Ready(d) => Some(d),
            _ => None,
        }
    }
}

pub struct LocationState {
    pub loc: Location,
    pub data: LoadState,
    /// A fetch is in flight; `data` stays on screen until it lands.
    pub refreshing: bool,
    /// The latest refresh failed, so `data` is from the one before.
    pub stale: bool,
}

impl LocationState {
    fn new(loc: Location) -> Self {
        LocationState {
            loc,
            data: LoadState::Loading,
            refreshing: false,
            stale: false,
        }
    }
}

#[derive(Default)]
pub struct AddModal {
    pub input: String,
    pub results: Vec<GeoResult>,
    pub selected: usize,
    pub status: String,
    pub searching: bool,
}

pub enum Modal {
    Help { query: String },
    Goto { selected: usize },
    Add(AddModal),
    Delete { idx: usize },
}

/// Side effect the event loop must carry out (all network work).
pub enum Action {
    None,
    Quit,
    Refresh,
    Fetch(usize),
    Geocode(String),
}

pub enum FetchMsg {
    Weather {
        key: String,
        round: u64,
        result: Result<Box<WeatherData>, String>,
    },
    Geo {
        query: String,
        result: Result<Vec<GeoResult>, String>,
    },
}

pub struct App {
    pub config_path: PathBuf,
    pub units: Units,
    pub icons: IconSet,
    pub graphics: GraphicsMode,
    pub refresh_minutes: u64,
    pub locations: Vec<LocationState>,
    pub main_idx: usize,
    pub compare_idx: usize,
    pub focus: Focus,
    pub selected_day: usize,
    pub hour_offset: usize,
    pub modal: Option<Modal>,
    pub last_refresh: Instant,
    /// Bumped on every refresh; replies tagged with an older round are dropped.
    pub fetch_round: u64,
    /// Why the last config save failed. Only the cheat sheet shows it.
    pub save_error: Option<String>,
    pub should_quit: bool,
}

impl App {
    pub fn new(cfg: Config, config_path: PathBuf) -> Self {
        let index_of = |key: &Option<String>| -> Option<usize> {
            key.as_ref()
                .and_then(|k| cfg.locations.iter().position(|l| &l.key == k))
        };
        let main_idx = index_of(&cfg.default).unwrap_or(0);
        let compare_idx =
            index_of(&cfg.compare).unwrap_or(if cfg.locations.len() > 1 { 1 } else { 0 });

        let locations = cfg.locations.into_iter().map(LocationState::new).collect();

        let mut app = App {
            config_path,
            units: cfg.units,
            icons: cfg.icons,
            graphics: cfg.graphics,
            refresh_minutes: cfg.refresh_minutes,
            locations,
            main_idx,
            compare_idx,
            focus: Focus::Days,
            selected_day: 0,
            hour_offset: 0,
            modal: None,
            last_refresh: Instant::now(),
            fetch_round: 0,
            save_error: None,
            should_quit: false,
        };
        if app.compare_idx == app.main_idx && app.locations.len() > 1 {
            app.compare_idx = (app.main_idx + 1) % app.locations.len();
        }
        app.reset_hours();
        app
    }

    // --- accessors --------------------------------------------------------

    pub fn main_state(&self) -> Option<&LocationState> {
        self.locations.get(self.main_idx)
    }

    pub fn compare_state(&self) -> Option<&LocationState> {
        self.locations.get(self.compare_idx)
    }

    pub fn main_days_len(&self) -> usize {
        self.main_state()
            .and_then(|s| s.data.data())
            .map(|d| d.days.len())
            .unwrap_or(0)
    }

    // --- state mutation ---------------------------------------------------

    /// Start a new round of fetches. Whatever is on screen stays there until
    /// the new reply lands, and a slow reply from an earlier round can no
    /// longer overwrite a newer one.
    pub fn begin_refresh(&mut self) {
        self.fetch_round += 1;
        self.last_refresh = Instant::now();
        for ls in &mut self.locations {
            ls.refreshing = true;
        }
    }

    pub fn snapshot_config(&self) -> Config {
        Config {
            units: self.units,
            icons: self.icons,
            graphics: self.graphics,
            refresh_minutes: self.refresh_minutes,
            default: self.locations.get(self.main_idx).map(|l| l.loc.key.clone()),
            compare: self
                .locations
                .get(self.compare_idx)
                .map(|l| l.loc.key.clone()),
            locations: self.locations.iter().map(|l| l.loc.clone()).collect(),
        }
    }

    fn persist(&mut self) {
        let cfg = self.snapshot_config();
        self.save_error = config::save(&cfg, &self.config_path)
            .err()
            .map(|e| format!("{e:#}"));
    }

    /// Position the hourly window: the current hour for today, midnight otherwise.
    fn reset_hours(&mut self) {
        self.hour_offset = if self.selected_day == 0 {
            // Keep a couple of hours of lead-in to the left of "now" so the
            // highlighted current hour is easy to spot rather than flush-left.
            let hour = self
                .main_state()
                .and_then(|s| s.data.data())
                .map_or_else(|| Local::now().hour(), |d| d.local_now().hour());
            (hour as usize).saturating_sub(2)
        } else {
            0
        };
    }

    pub fn apply_msg(&mut self, msg: FetchMsg) {
        match msg {
            FetchMsg::Weather { key, round, result } => {
                if round != self.fetch_round {
                    return;
                }
                if let Some(ls) = self.locations.iter_mut().find(|l| l.loc.key == key) {
                    ls.refreshing = false;
                    match result {
                        Ok(d) => {
                            ls.data = LoadState::Ready(d);
                            ls.stale = false;
                        }
                        // Keep the last good forecast rather than trade it for an error.
                        Err(_) if matches!(ls.data, LoadState::Ready(_)) => ls.stale = true,
                        Err(e) => ls.data = LoadState::Failed(e),
                    }
                }
                let max = self.main_days_len().saturating_sub(1);
                if self.selected_day > max {
                    self.selected_day = max;
                }
            }
            FetchMsg::Geo { query, result } => {
                if let Some(Modal::Add(m)) = &mut self.modal
                    && m.input == query
                {
                    m.searching = false;
                    match result {
                        Ok(rs) => {
                            m.status = if rs.is_empty() {
                                "No matches".into()
                            } else {
                                format!("{} matches — Enter to add", rs.len())
                            };
                            m.results = rs;
                            m.selected = 0;
                        }
                        Err(e) => m.status = format!("Error: {e}"),
                    }
                }
            }
        }
    }

    // --- key handling -----------------------------------------------------

    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        if key.kind == KeyEventKind::Release {
            return Action::None;
        }
        // The terminal delivers ctrl chords in raw mode, so ctrl+c has to be
        // answered here or it does nothing. Every other chord is dropped:
        // without this ctrl+j reads as a bare j and steers the dashboard, and
        // in the search fields it types the letter.
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('c') {
                self.should_quit = true;
                return Action::Quit;
            }
            return Action::None;
        }
        if self.modal.is_some() {
            return self.handle_modal_key(key);
        }

        match key.code {
            KeyCode::Char('q') => {
                self.should_quit = true;
                Action::Quit
            }
            KeyCode::Char('?') => {
                self.modal = Some(Modal::Help {
                    query: String::new(),
                });
                Action::None
            }
            KeyCode::Tab | KeyCode::Char('l') | KeyCode::Right => {
                self.focus = self.focus.next(false);
                Action::None
            }
            KeyCode::BackTab | KeyCode::Char('h') | KeyCode::Left => {
                self.focus = self.focus.next(true);
                Action::None
            }
            KeyCode::Char('s') => {
                // Cycle the main location through all of them; the location we
                // just left becomes the compare. 'x' then re-picks the compare.
                let n = self.locations.len();
                if n > 1 {
                    let prev = self.main_idx;
                    self.main_idx = (self.main_idx + 1) % n;
                    self.compare_idx = prev;
                    self.reset_hours();
                    self.persist();
                }
                Action::None
            }
            KeyCode::Char('x') => {
                self.cycle_compare();
                self.persist();
                Action::None
            }
            KeyCode::Char('g') => {
                self.modal = Some(Modal::Goto {
                    selected: self.main_idx,
                });
                Action::None
            }
            KeyCode::Char('a') => {
                self.modal = Some(Modal::Add(AddModal::default()));
                Action::None
            }
            KeyCode::Char('d') => {
                // Keep at least one location; there is nothing to show without one.
                if self.locations.len() > 1 {
                    self.modal = Some(Modal::Delete { idx: self.main_idx });
                }
                Action::None
            }
            KeyCode::Char('r') => {
                self.begin_refresh();
                Action::Refresh
            }
            KeyCode::Char('u') => {
                self.units = self.units.toggle();
                // Numbers in the old units can't stay up under the new labels.
                for ls in &mut self.locations {
                    ls.data = LoadState::Loading;
                }
                self.begin_refresh();
                self.persist();
                Action::Refresh
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.move_down();
                Action::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.move_up();
                Action::None
            }
            KeyCode::Char('t') | KeyCode::Home => {
                self.selected_day = 0;
                self.reset_hours();
                Action::None
            }
            _ => Action::None,
        }
    }

    fn move_down(&mut self) {
        match self.focus {
            Focus::Locations => {
                if !self.locations.is_empty() {
                    let old = self.main_idx;
                    self.main_idx = (self.main_idx + 1) % self.locations.len();
                    if self.compare_idx == self.main_idx {
                        self.compare_idx = old;
                    }
                    self.reset_hours();
                    self.persist();
                }
            }
            Focus::Days => {
                let max = self.main_days_len().saturating_sub(1);
                if self.selected_day < max {
                    self.selected_day += 1;
                    self.reset_hours();
                }
            }
            Focus::Hourly => {
                self.hour_offset = (self.hour_offset + 1).min(23);
            }
        }
    }

    fn move_up(&mut self) {
        match self.focus {
            Focus::Locations => {
                if !self.locations.is_empty() {
                    let old = self.main_idx;
                    self.main_idx =
                        (self.main_idx + self.locations.len() - 1) % self.locations.len();
                    if self.compare_idx == self.main_idx {
                        self.compare_idx = old;
                    }
                    self.reset_hours();
                    self.persist();
                }
            }
            Focus::Days => {
                if self.selected_day > 0 {
                    self.selected_day -= 1;
                    self.reset_hours();
                }
            }
            Focus::Hourly => {
                self.hour_offset = self.hour_offset.saturating_sub(1);
            }
        }
    }

    fn cycle_compare(&mut self) {
        let n = self.locations.len();
        if n <= 1 {
            return;
        }
        let mut next = (self.compare_idx + 1) % n;
        if next == self.main_idx {
            next = (next + 1) % n;
        }
        self.compare_idx = next;
    }

    fn handle_modal_key(&mut self, key: KeyEvent) -> Action {
        match self.modal.as_mut() {
            Some(Modal::Help { query }) => {
                match key.code {
                    // ? opened the sheet, so ? closes it again.
                    KeyCode::Esc | KeyCode::Char('?') => self.modal = None,
                    // Every other printable key is search input: the sheet
                    // filters as you type instead of hiding behind a mode.
                    KeyCode::Char(c) => query.push(c),
                    KeyCode::Backspace => {
                        query.pop();
                    }
                    _ => {}
                }
                Action::None
            }
            Some(Modal::Goto { selected }) => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    self.modal = None;
                    Action::None
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    if !self.locations.is_empty() {
                        *selected = (*selected + 1) % self.locations.len();
                    }
                    Action::None
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    if !self.locations.is_empty() {
                        *selected = (*selected + self.locations.len() - 1) % self.locations.len();
                    }
                    Action::None
                }
                KeyCode::Enter => {
                    self.main_idx = *selected;
                    self.modal = None;
                    self.reset_hours();
                    self.persist();
                    Action::None
                }
                _ => Action::None,
            },
            Some(Modal::Add(m)) => match key.code {
                KeyCode::Esc => {
                    self.modal = None;
                    Action::None
                }
                KeyCode::Char(c) if m.results.is_empty() => {
                    m.input.push(c);
                    Action::None
                }
                KeyCode::Backspace => {
                    m.input.pop();
                    m.results.clear();
                    m.status.clear();
                    Action::None
                }
                KeyCode::Down | KeyCode::Char('j') if !m.results.is_empty() => {
                    m.selected = (m.selected + 1) % m.results.len();
                    Action::None
                }
                KeyCode::Up | KeyCode::Char('k') if !m.results.is_empty() => {
                    m.selected = (m.selected + m.results.len() - 1) % m.results.len();
                    Action::None
                }
                KeyCode::Enter => {
                    if m.results.is_empty() {
                        let q = m.input.trim().to_string();
                        if q.is_empty() {
                            return Action::None;
                        }
                        m.searching = true;
                        m.status = "Searching…".into();
                        Action::Geocode(q)
                    } else {
                        let r = m.results[m.selected].clone();
                        self.add_location(r)
                    }
                }
                _ => Action::None,
            },
            Some(Modal::Delete { idx }) => {
                let idx = *idx;
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('d') | KeyCode::Enter => {
                        self.modal = None;
                        self.remove_location(idx);
                    }
                    _ => self.modal = None,
                }
                Action::None
            }
            None => Action::None,
        }
    }

    fn remove_location(&mut self, idx: usize) {
        if self.locations.len() <= 1 || idx >= self.locations.len() {
            return;
        }
        self.locations.remove(idx);
        let last = self.locations.len() - 1;
        let shift = |i: usize| if i > idx { i - 1 } else { i.min(last) };
        self.main_idx = shift(self.main_idx);
        self.compare_idx = shift(self.compare_idx);
        if self.compare_idx == self.main_idx && self.locations.len() > 1 {
            self.compare_idx = (self.main_idx + 1) % self.locations.len();
        }
        let max = self.main_days_len().saturating_sub(1);
        if self.selected_day > max {
            self.selected_day = max;
        }
        self.reset_hours();
        self.persist();
    }

    fn add_location(&mut self, r: GeoResult) -> Action {
        let existing: Vec<Location> = self.locations.iter().map(|l| l.loc.clone()).collect();
        let key = config::unique_key(&r.name, &existing);
        let loc = Location {
            key: key.clone(),
            name: r.name,
            lat: r.latitude,
            lon: r.longitude,
            country: r.country,
        };
        self.locations.push(LocationState::new(loc));
        let idx = self.locations.len() - 1;
        self.main_idx = idx;
        self.modal = None;
        self.reset_hours();
        self.persist();
        Action::Fetch(idx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::model;

    fn app() -> App {
        App::new(
            Config::default(),
            std::env::temp_dir().join("weather-tui-key-test.toml"),
        )
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn query(app: &App) -> &str {
        match &app.modal {
            Some(Modal::Help { query, .. }) => query,
            _ => panic!("the cheat sheet is not open"),
        }
    }

    #[test]
    fn the_sheet_opens_on_question_and_closes_on_esc() {
        let mut app = app();
        press(&mut app, KeyCode::Char('?'));
        assert_eq!(query(&app), "");
        press(&mut app, KeyCode::Esc);
        assert!(app.modal.is_none());
    }

    #[test]
    fn typing_builds_the_query_and_backspace_takes_it_back() {
        let mut app = app();
        press(&mut app, KeyCode::Char('?'));
        for c in "rain".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert_eq!(query(&app), "rain");
        press(&mut app, KeyCode::Backspace);
        assert_eq!(query(&app), "rai");
    }

    /// The keys that normally act on the dashboard have to reach the filter
    /// instead, or half the alphabet would close the sheet under you.
    #[test]
    fn a_dashboard_key_only_filters() {
        let mut app = app();
        let before = app.main_idx;
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('s'));
        assert_eq!(query(&app), "s");
        assert_eq!(app.main_idx, before);
    }

    /// The terminal hands ctrl+c to the app in raw mode, so every screen has
    /// to answer it: from a modal it used to be swallowed or typed.
    #[test]
    fn ctrl_c_quits_from_the_dashboard_and_from_every_modal() {
        for opener in [None, Some('?'), Some('g'), Some('a'), Some('d')] {
            let mut app = app();
            if let Some(c) = opener {
                press(&mut app, KeyCode::Char(c));
                assert!(app.modal.is_some(), "{c} did not open a modal");
            }
            app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
            assert!(app.should_quit, "ctrl+c did not quit from {opener:?}");
        }
    }

    /// Any other chord is inert. Without that, ctrl+j drove the dashboard and
    /// ctrl+anything typed a letter into the search fields.
    #[test]
    fn another_ctrl_chord_does_nothing() {
        let mut app = app();
        let before = app.main_idx;
        app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
        assert_eq!(app.main_idx, before);
        assert!(!app.should_quit);

        press(&mut app, KeyCode::Char('?'));
        app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
        assert_eq!(query(&app), "");
    }

    fn reply(app: &mut App, round: u64, result: Result<WeatherData, &str>) {
        let key = app.locations[0].loc.key.clone();
        let result = result.map(Box::new).map_err(String::from);
        app.apply_msg(FetchMsg::Weather { key, round, result });
    }

    fn ready(app: &App) -> bool {
        matches!(app.locations[0].data, LoadState::Ready(_))
    }

    /// A refresh used to blank every pane to "loading", and a failed one
    /// traded a good forecast for an error.
    #[test]
    fn a_refresh_keeps_the_forecast_and_a_failed_one_marks_it_stale() {
        let mut app = app();
        reply(&mut app, 0, Ok(model::sample()));

        press(&mut app, KeyCode::Char('r'));
        assert!(ready(&app) && app.locations[0].refreshing);
        reply(&mut app, 1, Err("offline"));
        assert!(ready(&app) && app.locations[0].stale);
        assert!(!app.locations[0].refreshing);

        press(&mut app, KeyCode::Char('r'));
        reply(&mut app, 2, Ok(model::sample()));
        assert!(!app.locations[0].stale);
    }

    /// A reply still on its way when the units switch would put metric
    /// numbers under imperial labels. It is dropped instead.
    #[test]
    fn a_reply_from_before_a_units_switch_is_dropped() {
        let mut app = app();
        press(&mut app, KeyCode::Char('u'));
        reply(&mut app, 0, Ok(model::sample()));
        assert!(matches!(app.locations[0].data, LoadState::Loading));
        reply(&mut app, 1, Ok(model::sample()));
        assert!(ready(&app));
    }

    #[test]
    fn a_failed_save_is_kept_for_the_sheet() {
        // A plain file where the config directory should be makes the save fail.
        let blocker = std::env::temp_dir().join("weather-tui-save-blocker");
        std::fs::write(&blocker, "").unwrap();
        let mut app = App::new(Config::default(), blocker.join("config.toml"));
        press(&mut app, KeyCode::Char('s'));
        let error = app.save_error.as_deref().unwrap_or_default();
        assert!(error.contains("weather-tui-save-blocker"), "{error}");
    }

    #[test]
    fn question_mark_toggles_the_sheet_shut_again() {
        let mut app = app();
        press(&mut app, KeyCode::Char('?'));
        press(&mut app, KeyCode::Char('?'));
        assert!(app.modal.is_none());
    }
}
