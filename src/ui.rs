use chrono::{Local, NaiveDate, Timelike, Utc};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, BorderType, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap,
    },
};

use crate::app::{App, Focus, LoadState, Modal};
use crate::art;
use crate::config::Units;
use crate::graphics::Graphics;
use crate::help::{self, Row};
use crate::icons::{self, Metric};
use crate::model::{DayPoint, HourPoint, WeatherData};

// Palette — one accent for focus/selection; everything else is semantic.
const ACCENT: Color = Color::Cyan;
const DIM: Color = Color::DarkGray;
const LABEL: Color = Color::Rgb(128, 138, 148);
const PRECIP: Color = Color::Rgb(96, 162, 232);
const SUNRISE: Color = Color::Rgb(240, 200, 90);
const SUNSET: Color = Color::Rgb(255, 142, 60);
const POLLEN: Color = Color::Rgb(120, 200, 120);
const VALUE: Color = Color::Rgb(208, 214, 222);

const HELP_WIDTH: u16 = 60;
// Two border rows plus the filter line.
const HELP_CHROME: u16 = 3;

pub fn render(f: &mut Frame, app: &mut App, gfx: &mut Option<Graphics>) {
    let area = f.area();
    if area.width < 80 || area.height < 22 {
        let msg = format!(
            "terminal too small\n{}x{} — need at least 80x22",
            area.width, area.height
        );
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(DIM))
                .alignment(Alignment::Center),
            area,
        );
        return;
    }

    // Only the renderer knows how much of the sheet fits, so the scroll is
    // pinned to the content here rather than in the key handler.
    if let Some(Modal::Help { query, scroll }) = &mut app.modal {
        let rows = help::sheet(query).len();
        let visible = help_rect(area, rows).height.saturating_sub(HELP_CHROME);
        *scroll = (*scroll).min(rows.saturating_sub(visible as usize) as u16);
    }

    let root = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).split(area);
    draw_body(f, app, root[0], gfx);
    draw_footer(f, app, root[1]);
    if let Some(modal) = &app.modal {
        draw_modal(f, app, modal, area);
    }
}

fn draw_body(f: &mut Frame, app: &App, area: Rect, gfx: &mut Option<Graphics>) {
    let cols = Layout::horizontal([Constraint::Length(26), Constraint::Min(0)]).split(area);
    draw_left(f, app, cols[0]);
    draw_right(f, app, cols[1], gfx);
}

fn draw_left(f: &mut Frame, app: &App, area: Rect) {
    let rows = Layout::vertical([
        Constraint::Percentage(40),
        Constraint::Min(6),
        Constraint::Length(4),
    ])
    .split(area);
    draw_locations(f, app, rows[0]);
    draw_compare(f, app, rows[1]);
    draw_status(f, app, rows[2]);
}

fn draw_right(f: &mut Frame, app: &App, area: Rect, gfx: &mut Option<Graphics>) {
    let rows = Layout::vertical([
        Constraint::Length(9),
        Constraint::Length(8),
        Constraint::Min(0),
    ])
    .split(area);
    draw_hero(f, app, rows[0], gfx);
    draw_hourly(f, app, rows[1], gfx);
    let bottom = Layout::horizontal([Constraint::Min(0), Constraint::Length(46)]).split(rows[2]);
    draw_days(f, app, bottom[0], gfx);
    draw_detail(f, app, bottom[1]);
}

// ---------------------------------------------------------------------------
// Left column
// ---------------------------------------------------------------------------

fn draw_locations(f: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Locations;
    let items: Vec<ListItem> = app
        .locations
        .iter()
        .enumerate()
        .map(|(i, ls)| {
            let (temp, tcolor) = match &ls.data {
                LoadState::Ready(d) => (
                    format!("{}\u{b0}", ti(d.current.temp)),
                    art::temp_color(d.current.temp, app.units == Units::Imperial),
                ),
                LoadState::Loading => ("\u{2026}".into(), DIM),
                LoadState::Failed(_) => ("!".into(), Color::Red),
            };
            let mut marks = String::new();
            if i == app.main_idx {
                marks.push('M');
            }
            if i == app.compare_idx {
                marks.push('C');
            }
            // Accent only the selected name; temperatures keep their heat color.
            let name_style = if i == app.main_idx {
                Style::default().fg(ACCENT)
            } else {
                Style::default()
            };
            Line::from(vec![
                Span::styled(format!("{:<13}", truncate(&ls.loc.name, 13)), name_style),
                Span::styled(format!("{temp:>4}"), Style::default().fg(tcolor)),
                Span::styled(format!(" {marks:<2}"), Style::default().fg(ACCENT)),
            ])
        })
        .map(ListItem::new)
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.main_idx));
    let list = List::new(items)
        .block(pane(&titled(app, Metric::Marker, "Locations"), focused))
        .highlight_style(Style::default().add_modifier(Modifier::BOLD))
        .highlight_symbol("\u{275a} ");
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_compare(f: &mut Frame, app: &App, area: Rect) {
    let state = app.compare_state();
    let name = state.map(|s| s.loc.name.as_str()).unwrap_or("\u{2014}");
    let block = pane(
        &titled(app, Metric::Marker, &format!("Compare: {name}")),
        false,
    );
    match state.map(|s| &s.data) {
        Some(LoadState::Ready(d)) => {
            let lines = compare_lines(app, d);
            f.render_widget(
                Paragraph::new(lines)
                    .block(block)
                    .wrap(Wrap { trim: false }),
                area,
            );
        }
        Some(LoadState::Failed(e)) => render_msg(f, area, block, &format!("error: {e}")),
        _ => render_msg(f, area, block, "loading\u{2026}"),
    }
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
    let l1 = match app.main_state().map(|s| &s.data) {
        Some(LoadState::Ready(d)) => format!("updated {}", d.fetched_at.format("%H:%M")),
        Some(LoadState::Loading) => "loading\u{2026}".into(),
        Some(LoadState::Failed(_)) => "fetch failed".into(),
        None => "no location".into(),
    };
    let l2 = format!(
        "{} \u{b7} {} \u{b7} {}m",
        app.units.short(),
        app.icons.short(),
        app.refresh_minutes
    );
    let lines = vec![
        Line::from(Span::styled(l1, Style::default().fg(Color::Gray))),
        Line::from(Span::styled(l2, Style::default().fg(DIM))),
    ];
    f.render_widget(
        Paragraph::new(lines).block(pane(&titled(app, Metric::Clock, "Status"), false)),
        area,
    );
}

// ---------------------------------------------------------------------------
// Hero (current / selected-day headline)
// ---------------------------------------------------------------------------

fn draw_hero(f: &mut Frame, app: &App, area: Rect, gfx: &mut Option<Graphics>) {
    let state = app.main_state();
    let name = state.map(|s| s.loc.name.as_str()).unwrap_or("\u{2014}");
    let day_str = state
        .and_then(|s| s.data.data())
        .and_then(|d| d.days.get(app.selected_day))
        .map(|d| full_day_label(d.date))
        .unwrap_or_default();
    let block = pane(
        &titled(app, Metric::Marker, &format!("{name}  \u{2014}  {day_str}")),
        false,
    );
    let inner = block.inner(area);
    f.render_widget(block, area);

    match state.map(|s| &s.data) {
        Some(LoadState::Ready(d)) => render_hero(f, app, d, inner, gfx),
        Some(LoadState::Failed(e)) => f.render_widget(
            Paragraph::new(Span::styled(
                format!("error: {e}"),
                Style::default().fg(Color::Red),
            )),
            inner,
        ),
        _ => f.render_widget(
            Paragraph::new(Span::styled("Loading\u{2026}", Style::default().fg(DIM))),
            inner,
        ),
    }
}

fn render_hero(f: &mut Frame, app: &App, d: &WeatherData, inner: Rect, gfx: &mut Option<Graphics>) {
    let cols = Layout::horizontal([Constraint::Length(13), Constraint::Min(0)]).split(inner);
    let is_today = app.selected_day == 0;
    let day = d.days.get(app.selected_day);
    let code = if is_today {
        d.current.code
    } else {
        day.map(|x| x.code).unwrap_or(d.current.code)
    };
    let is_day = if is_today { d.current.is_day } else { true };

    let (art_lines, base) = art::condition_art(code, is_day);
    if let Some(g) = gfx.as_mut() {
        g.render(f, cols[0], code, is_day, "hero");
    } else {
        let art: Vec<Line> = art_lines
            .iter()
            .map(|l| Line::from(Span::styled(*l, Style::default().fg(base))))
            .collect();
        f.render_widget(Paragraph::new(art), cols[0]);
    }

    let imperial = app.units == Units::Imperial;
    let value = if is_today {
        d.current.temp
    } else {
        day.map(|x| x.tmax).unwrap_or(d.current.temp)
    };
    let tcolor = art::temp_color(value, imperial);
    let big = art::big_number(ti(value));
    let big_style = Style::default().fg(tcolor).add_modifier(Modifier::BOLD);

    let side0 = Span::styled(
        format!("  {}", icons::weather_desc(code)),
        Style::default().fg(base).add_modifier(Modifier::BOLD),
    );
    let side1 = if is_today {
        Span::styled(
            format!("  feels {}\u{b0}", ti(d.current.feels)),
            Style::default().fg(Color::Gray),
        )
    } else {
        Span::styled("  daytime high", Style::default().fg(Color::Gray))
    };
    let (hi, lo) = day
        .map(|x| (ti(x.tmax), ti(x.tmin)))
        .unwrap_or((ti(value), ti(value)));
    let side2 = Span::styled(
        format!("  hi {hi}\u{b0}  lo {lo}\u{b0}"),
        Style::default().fg(Color::Gray),
    );

    let mut lines = vec![
        Line::from(vec![
            Span::styled(format!("{}\u{b0}", big[0].trim_end()), big_style),
            side0,
        ]),
        Line::from(vec![Span::styled(big[1].clone(), big_style), side1]),
        Line::from(vec![Span::styled(big[2].clone(), big_style), side2]),
        Line::from(""),
    ];

    let arrow = art::wind_arrow(d.current.wind_dir);
    let card = art::wind_cardinal(d.current.wind_dir);
    lines.push(metric_line(
        icons::metric_icon(Metric::Wind, app.icons),
        format!(
            "wind {arrow} {}{} {card}   gust {}{}",
            ti(d.current.wind),
            app.units.wind_label(),
            ti(d.current.gusts),
            app.units.wind_label()
        ),
        Color::Gray,
    ));

    let mut last = Vec::new();
    if let Some(cc) = d.current.cloud_cover {
        last.push(Span::styled(
            format!(
                "{}  cloud {}%",
                icons::weather_icon(3, true, app.icons),
                ti(cc)
            ),
            Style::default().fg(Color::Gray),
        ));
        last.push(Span::raw("   "));
    }
    last.push(Span::styled(
        format!(
            "{} rain {:.1}{}",
            icons::metric_icon(Metric::Precip, app.icons),
            d.current.precip,
            app.units.precip_label()
        ),
        Style::default().fg(PRECIP),
    ));
    lines.push(Line::from(last));

    lines.push(metric_line(
        icons::metric_icon(Metric::Clock, app.icons),
        format!(
            "{} {} \u{b7} {} UTC",
            local_time(d.utc_offset),
            d.tz_abbr,
            utc_time()
        ),
        Color::Gray,
    ));

    f.render_widget(Paragraph::new(lines), cols[1]);
}

// ---------------------------------------------------------------------------
// Hourly
// ---------------------------------------------------------------------------

fn draw_hourly(f: &mut Frame, app: &App, area: Rect, gfx: &mut Option<Graphics>) {
    let focused = app.focus == Focus::Hourly;
    let block = pane(&titled(app, Metric::Clock, "Hourly"), focused);
    let inner = block.inner(area);
    f.render_widget(&block, area);

    let Some(d) = app.main_state().and_then(|s| s.data.data()) else {
        f.render_widget(
            Paragraph::new(Span::styled("loading\u{2026}", Style::default().fg(DIM))),
            inner,
        );
        return;
    };
    let Some(day) = d.days.get(app.selected_day) else {
        return;
    };

    let hours: Vec<&HourPoint> = d
        .hours
        .iter()
        .filter(|h| h.time.date() == day.date)
        .collect();
    if hours.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled("no hourly data", Style::default().fg(DIM))),
            inner,
        );
        return;
    }

    let num = hours.len();
    let avail = inner.width as usize;
    let min_cell = 5usize;

    // Show the whole day at once when it fits; otherwise window to the current
    // hour and let j/k scroll within the Hourly pane.
    let (cell, start, vis) = if num * min_cell <= avail {
        ((avail / num).clamp(min_cell, 8), 0, num)
    } else {
        let cols = (avail / min_cell).max(1);
        (min_cell, app.hour_offset.min(num - cols), cols)
    };
    let visible = &hours[start..(start + vis).min(num)];

    let now = Local::now().naive_local();
    let imperial = app.units == Units::Imperial;
    let mut times = Vec::new();
    let mut symbols = Vec::new();
    let mut temps = Vec::new();
    let mut bars = Vec::new();
    let mut probs = Vec::new();
    for h in visible {
        let is_now = h.time.date() == now.date() && h.time.hour() == now.hour();
        // The current hour reads as an inverted accent block; its column is bold.
        let emph = if is_now {
            Modifier::BOLD
        } else {
            Modifier::empty()
        };
        let time_style = if is_now {
            Style::default()
                .fg(ACCENT)
                .add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        times.push(Span::styled(
            center(&format!("{:02}", h.time.hour()), cell),
            time_style,
        ));
        symbols.push(Span::styled(
            center(icons::weather_icon(h.code, true, app.icons), cell),
            Style::default().fg(ACCENT).add_modifier(emph),
        ));
        temps.push(Span::styled(
            center(&format!("{}\u{b0}", ti(h.temp)), cell),
            Style::default()
                .fg(art::temp_color(h.temp, imperial))
                .add_modifier(Modifier::BOLD),
        ));
        let frac = h.precip_prob.unwrap_or(0) as f64 / 100.0;
        bars.push(Span::styled(
            center(&art::vbar(frac).to_string(), cell),
            Style::default().fg(PRECIP).add_modifier(emph),
        ));
        probs.push(Span::styled(
            center(&prob_str(h.precip_prob), cell),
            Style::default().fg(PRECIP).add_modifier(emph),
        ));
    }

    if let Some(g) = gfx.as_mut() {
        // times row, a 2-row image strip, then temp / precip-bar / prob rows
        f.render_widget(
            Paragraph::new(Line::from(times)),
            Rect {
                x: inner.x,
                y: inner.y,
                width: inner.width,
                height: 1,
            },
        );
        for (j, h) in visible.iter().enumerate() {
            let cx = inner.x + (j * cell) as u16;
            let iw = (cell as u16).saturating_sub(2).max(1);
            let img = Rect {
                x: cx + 1,
                y: inner.y + 1,
                width: iw,
                height: 2,
            };
            g.render(f, img, h.code, true, &format!("hour:{j}"));
        }
        f.render_widget(
            Paragraph::new(vec![Line::from(temps), Line::from(bars), Line::from(probs)]),
            Rect {
                x: inner.x,
                y: inner.y + 3,
                width: inner.width,
                height: 3,
            },
        );
    } else {
        let text = vec![
            Line::from(times),
            Line::from(symbols),
            Line::from(temps),
            Line::from(bars),
            Line::from(probs),
        ];
        f.render_widget(Paragraph::new(text), inner);
    }
}

// ---------------------------------------------------------------------------
// Days
// ---------------------------------------------------------------------------

fn draw_days(f: &mut Frame, app: &App, area: Rect, gfx: &mut Option<Graphics>) {
    let focused = app.focus == Focus::Days;
    let block = pane(&titled(app, Metric::Calendar, "Days"), focused);
    let Some(d) = app.main_state().and_then(|s| s.data.data()) else {
        render_msg(f, area, block, "loading\u{2026}");
        return;
    };

    let imperial = app.units == Units::Imperial;

    if let Some(g) = gfx.as_mut() {
        let inner = block.inner(area);
        f.render_widget(block, area);
        draw_days_images(f, app, inner, d, imperial, g);
        return;
    }

    // Fixed-width prefix (44 cols); the precip line fills the rest of the row.
    let content_w = (area.width as usize).saturating_sub(2 + 2 + 2);
    let bar_w = content_w.saturating_sub(44).min(content_w * 7 / 10).max(4);
    let unit = app.units.precip_label();

    let items: Vec<ListItem> = d
        .days
        .iter()
        .enumerate()
        .map(|(i, day)| {
            let label = if i == 0 {
                "Today".to_string()
            } else {
                day.date.format("%a").to_string()
            };
            let label_style = if i == 0 {
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(VALUE)
            };
            let prob = day
                .precip_prob
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "-".into());
            let (_, icon_color) = art::condition_art(day.code, true);
            let date = day.date.format("%e %b").to_string();
            let mut spans = vec![
                Span::styled(format!("{label:<5}"), label_style),
                Span::styled(format!(" {date:<6} "), Style::default().fg(DIM)),
                Span::styled(
                    icons::weather_icon(day.code, true, app.icons),
                    Style::default().fg(icon_color).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled(
                    format!("{:>2}", ti(day.tmax)),
                    Style::default().fg(art::temp_color(day.tmax, imperial)),
                ),
                Span::styled("/", Style::default().fg(DIM)),
                Span::styled(
                    format!("{:<2}", ti(day.tmin)),
                    Style::default().fg(art::temp_color(day.tmin, imperial)),
                ),
                Span::styled(format!(" {prob:>4}"), Style::default().fg(PRECIP)),
                Span::styled(
                    format!(" {:>6}", fmt_precip(day.precip_sum, unit)),
                    Style::default().fg(PRECIP),
                ),
                Span::styled(
                    format!(" UV{:<2}", ti(day.uv_max)),
                    Style::default().fg(uv_color(day.uv_max)),
                ),
                Span::styled(
                    format!("  {} {:>2}", art::wind_arrow(day.wind_dir), ti(day.wind)),
                    Style::default().fg(Color::Gray),
                ),
                Span::raw(" "),
            ];
            let day_hours: Vec<&HourPoint> = d
                .hours
                .iter()
                .filter(|h| h.time.date() == day.date)
                .collect();
            spans.extend(precip_bar(&day_hours, bar_w));
            ListItem::new(Line::from(spans))
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.selected_day.min(d.days.len().saturating_sub(1))));
    let list = List::new(items)
        .block(block)
        .highlight_style(
            Style::default()
                .bg(ACCENT)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("\u{275a} ");
    f.render_stateful_widget(list, area, &mut state);
}

/// Image variant of the Days pane: two rows per day with a raster icon on the
/// left, scrolled so the selected day stays in view.
fn draw_days_images(
    f: &mut Frame,
    app: &App,
    inner: Rect,
    d: &WeatherData,
    imperial: bool,
    g: &mut Graphics,
) {
    if inner.height == 0 || inner.width <= 8 {
        return;
    }
    let row_h = 2u16;
    let vis = (inner.height / row_h).max(1) as usize;
    let total = d.days.len();
    let max_off = total.saturating_sub(vis);
    let offset = app.selected_day.saturating_sub(vis / 2).min(max_off);

    let icon_w = 5u16;
    let tx = inner.x + icon_w + 1;
    let tw = inner.width.saturating_sub(icon_w + 1);
    let bw = ((tw as usize) * 7 / 10).max(4);
    let unit = app.units.precip_label();

    for row in 0..vis {
        let i = offset + row;
        if i >= total {
            break;
        }
        let y = inner.y + (row as u16) * row_h;
        if y + row_h > inner.y + inner.height {
            break;
        }
        let day = &d.days[i];
        let selected = i == app.selected_day;

        g.render(
            f,
            Rect {
                x: inner.x,
                y,
                width: icon_w,
                height: row_h,
            },
            day.code,
            true,
            &format!("day:{row}"),
        );

        let label = if i == 0 {
            "Today".to_string()
        } else {
            day.date.format("%a").to_string()
        };
        let label_style = if selected {
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(VALUE)
        };
        let prob = day
            .precip_prob
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| "-".into());
        let date = day.date.format("%e %b").to_string();
        let line1 = Line::from(vec![
            Span::styled(
                if selected { "\u{275a} " } else { "  " },
                Style::default().fg(ACCENT),
            ),
            Span::styled(format!("{label:<5}"), label_style),
            Span::styled(format!(" {date:<6} "), Style::default().fg(DIM)),
            Span::styled(
                format!("{:>2}", ti(day.tmax)),
                Style::default().fg(art::temp_color(day.tmax, imperial)),
            ),
            Span::styled("/", Style::default().fg(DIM)),
            Span::styled(
                format!("{:<2}", ti(day.tmin)),
                Style::default().fg(art::temp_color(day.tmin, imperial)),
            ),
            Span::styled(format!("  {prob:>4}"), Style::default().fg(PRECIP)),
            Span::styled(
                format!(" {:>6}", fmt_precip(day.precip_sum, unit)),
                Style::default().fg(PRECIP),
            ),
            Span::styled(
                format!("  UV{:<2}", ti(day.uv_max)),
                Style::default().fg(uv_color(day.uv_max)),
            ),
            Span::styled(
                format!("  {} {:>2}", art::wind_arrow(day.wind_dir), ti(day.wind)),
                Style::default().fg(Color::Gray),
            ),
        ]);
        let day_hours: Vec<&HourPoint> = d
            .hours
            .iter()
            .filter(|h| h.time.date() == day.date)
            .collect();
        let mut bar = vec![Span::raw("  ")];
        bar.extend(precip_bar(&day_hours, bw));
        let line2 = Line::from(bar);

        f.render_widget(
            Paragraph::new(vec![line1, line2]),
            Rect {
                x: tx,
                y,
                width: tw,
                height: row_h,
            },
        );
    }
}

/// A per-day precipitation line, stretched across `width` by time of day. Dry
/// hours are a grey dotted baseline; rainy hours are a solid block whose blue
/// deepens with the chance of rain and the amount of rainfall.
fn precip_bar(hours: &[&HourPoint], width: usize) -> Vec<Span<'static>> {
    if width == 0 {
        return Vec::new();
    }
    let num = hours.len();
    let wet = hours
        .iter()
        .any(|h| h.precip_prob.unwrap_or(0) > 0 || h.precip > 0.0);
    if num == 0 || !wet {
        return vec![Span::styled(
            "\u{2504}".repeat(width),
            Style::default().fg(DIM),
        )];
    }
    let mut spans = Vec::with_capacity(width);
    for c in 0..width {
        let h = hours[(c * num / width).min(num - 1)];
        let prob = h.precip_prob.unwrap_or(0);
        if prob <= 0 && h.precip <= 0.0 {
            spans.push(Span::styled(
                "\u{2504}".to_string(),
                Style::default().fg(DIM),
            ));
        } else {
            spans.push(Span::styled(
                "\u{2501}".to_string(),
                Style::default().fg(precip_color(prob, h.precip)),
            ));
        }
    }
    spans
}

/// Blue heat ramp for rain: very pale at a low chance / little rainfall,
/// deepening to a dark, saturated blue as the probability and amount climb.
fn precip_color(prob: i64, amount: f64) -> Color {
    let p = (prob.max(0) as f64) / 100.0;
    let a = (amount / 4.0).clamp(0.0, 1.0);
    let score = ((p * 0.6 + a * 0.4) * 100.0).clamp(0.0, 100.0) as i64;
    match score {
        ..=15 => Color::Rgb(200, 222, 245),
        16..=30 => Color::Rgb(158, 196, 236),
        31..=45 => Color::Rgb(112, 166, 224),
        46..=60 => Color::Rgb(72, 132, 208),
        61..=78 => Color::Rgb(44, 92, 184),
        _ => Color::Rgb(26, 56, 150),
    }
}

// ---------------------------------------------------------------------------
// Detail
// ---------------------------------------------------------------------------

fn draw_detail(f: &mut Frame, app: &App, area: Rect) {
    let Some(d) = app.main_state().and_then(|s| s.data.data()) else {
        render_msg(f, area, pane("Detail", false), "loading\u{2026}");
        return;
    };
    let Some(day) = d.days.get(app.selected_day) else {
        return;
    };
    let block = pane(
        &titled(
            app,
            Metric::Calendar,
            &format!("Detail \u{b7} {}", full_day_label(day.date)),
        ),
        false,
    );
    f.render_widget(
        Paragraph::new(detail_lines(app, d, day))
            .block(block)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn detail_lines(app: &App, d: &WeatherData, day: &DayPoint) -> Vec<Line<'static>> {
    let u = app.units;
    let ic = |m: Metric| icons::metric_icon(m, app.icons);

    let mut lines = vec![
        metric_row(
            ic(Metric::Uv),
            "UV",
            format!("{:.0}  {}", day.uv_max, icons::uv_label(day.uv_max)),
            uv_color(day.uv_max),
            Some(day.uv_max / 11.0),
        ),
        metric_row(
            ic(Metric::Precip),
            "Precip",
            format!(
                "{:.1}{}  ({})",
                day.precip_sum,
                u.precip_label(),
                prob_str(day.precip_prob)
            ),
            PRECIP,
            day.precip_prob.map(|p| p as f64 / 100.0),
        ),
        sun_line(app, day),
        metric_line(
            art::moon_glyph(day.date, app.icons),
            format!("{:<9}{}", "Moon", art::moon_name(day.date)),
            Color::Rgb(200, 200, 170),
        ),
        section_header(app, "now"),
        metric_row(
            ic(Metric::Humidity),
            "Humidity",
            format!(
                "{:.0}%{}",
                d.current.humidity,
                d.current
                    .dew_point
                    .map(|dp| format!("  dew {}\u{b0}", ti(dp)))
                    .unwrap_or_default()
            ),
            Color::Gray,
            Some(d.current.humidity / 100.0),
        ),
        metric_line(
            ic(Metric::Wind),
            format!(
                "{:<9}{} {}{} {}  gust {}",
                "Wind",
                art::wind_arrow(d.current.wind_dir),
                ti(d.current.wind),
                u.wind_label(),
                art::wind_cardinal(d.current.wind_dir),
                ti(d.current.gusts)
            ),
            Color::Gray,
        ),
        metric_line(
            ic(Metric::Precip),
            format!(
                "{:<9}{:.1}{}",
                "Rain now",
                d.current.precip,
                u.precip_label()
            ),
            PRECIP,
        ),
    ];
    if let Some(cc) = d.current.cloud_cover {
        lines.push(metric_row(
            icons::weather_icon(3, true, app.icons),
            "Cloud",
            format!("{:.0}%", cc),
            Color::Gray,
            Some(cc / 100.0),
        ));
    }
    if let Some(p) = d.current.pressure {
        lines.push(metric_line(
            ic(Metric::Pressure),
            format!("{:<9}{p:.0} hPa", "Pressure"),
            Color::Gray,
        ));
    }
    if let Some(aqi) = d.air.aqi {
        lines.push(metric_row(
            ic(Metric::Air),
            "Air",
            format!("{:.0}  {}", aqi, icons::aqi_label(aqi)),
            aqi_color(aqi),
            Some(aqi / 100.0),
        ));
    }
    if let Some(pollen) = pollen_line(app, &d.air) {
        lines.push(pollen);
    }
    lines
}

fn sun_line(app: &App, day: &DayPoint) -> Line<'static> {
    let rise_icon = icons::metric_icon(Metric::Sunrise, app.icons);
    let set_icon = icons::metric_icon(Metric::Sunset, app.icons);
    let mut spans = Vec::new();
    if !rise_icon.is_empty() {
        spans.push(Span::styled(
            format!("{rise_icon}  "),
            Style::default().fg(SUNRISE),
        ));
    }
    spans.push(Span::styled(
        format!("{:<9}", "Sun"),
        Style::default().fg(LABEL),
    ));
    spans.push(Span::styled(
        day.sunrise.format("%H:%M").to_string(),
        Style::default().fg(SUNRISE),
    ));
    if set_icon.is_empty() {
        spans.push(Span::raw("  \u{2013}  "));
    } else {
        spans.push(Span::styled(
            format!("  {set_icon} "),
            Style::default().fg(SUNSET),
        ));
    }
    spans.push(Span::styled(
        day.sunset.format("%H:%M").to_string(),
        Style::default().fg(SUNSET),
    ));
    if let Some(secs) = day.daylight {
        spans.push(Span::styled(
            format!("  \u{b7} {}", dur_hm(secs)),
            Style::default().fg(DIM),
        ));
    }
    Line::from(spans)
}

fn pollen_line(app: &App, air: &crate::model::AirNow) -> Option<Line<'static>> {
    let species = [
        ("grass", air.grass),
        ("birch", air.birch),
        ("alder", air.alder),
        ("mugwort", air.mugwort),
        ("ragweed", air.ragweed),
        ("olive", air.olive),
    ];
    let parts: Vec<String> = species
        .iter()
        .filter_map(|(name, v)| {
            v.filter(|x| *x > 0.0)
                .map(|x| format!("{name} {}", icons::pollen_label(x)))
        })
        .collect();
    if parts.is_empty() {
        return None;
    }
    Some(metric_line(
        icons::metric_icon(Metric::Pollen, app.icons),
        format!("{:<9}{}", "Pollen", parts.join(", ")),
        POLLEN,
    ))
}

fn compare_lines(app: &App, d: &WeatherData) -> Vec<Line<'static>> {
    let day = d.days.get(app.selected_day);
    let is_today = app.selected_day == 0;
    let code = if is_today {
        d.current.code
    } else {
        day.map(|x| x.code).unwrap_or(d.current.code)
    };
    let icon = icons::weather_icon(
        code,
        if is_today { d.current.is_day } else { true },
        app.icons,
    );
    let ic = |m: Metric| icons::metric_icon(m, app.icons);
    let imperial = app.units == Units::Imperial;

    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{icon}  "), Style::default().fg(ACCENT)),
        Span::styled(
            icons::weather_desc(code).to_string(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
    ])];

    if is_today {
        let tc = art::temp_color(d.current.temp, imperial);
        lines.push(Line::from(vec![
            Span::styled(format!("{}  ", ic(Metric::Temp)), Style::default().fg(tc)),
            Span::styled(
                format!(
                    "now {}\u{b0}  feels {}\u{b0}",
                    ti(d.current.temp),
                    ti(d.current.feels)
                ),
                Style::default().fg(tc).add_modifier(Modifier::BOLD),
            ),
        ]));
    }
    if let Some(x) = day {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{}  ", ic(Metric::Temp)),
                Style::default().fg(Color::Gray),
            ),
            Span::styled(
                format!("hi {}\u{b0}", ti(x.tmax)),
                Style::default().fg(art::temp_color(x.tmax, imperial)),
            ),
            Span::raw(" / "),
            Span::styled(
                format!("lo {}\u{b0}", ti(x.tmin)),
                Style::default().fg(art::temp_color(x.tmin, imperial)),
            ),
        ]));
        lines.push(metric_line(
            ic(Metric::Precip),
            format!("rain {}", prob_str(x.precip_prob)),
            PRECIP,
        ));
        lines.push(metric_line(
            ic(Metric::Uv),
            format!("UV {:.0} {}", x.uv_max, icons::uv_label(x.uv_max)),
            uv_color(x.uv_max),
        ));
    }
    lines.push(metric_line(
        ic(Metric::Wind),
        format!(
            "wind {} {}{} {}",
            art::wind_arrow(d.current.wind_dir),
            ti(d.current.wind),
            app.units.wind_label(),
            art::wind_cardinal(d.current.wind_dir)
        ),
        Color::Gray,
    ));

    let main_offset = app
        .main_state()
        .and_then(|s| s.data.data())
        .map(|m| m.utc_offset);
    let diff = main_offset.map(|mo| tz_diff_label(d.utc_offset - mo));
    let time_text = match diff {
        Some(diff) => format!("{} {} \u{b7} {diff}", local_time(d.utc_offset), d.tz_abbr),
        None => format!("{} {}", local_time(d.utc_offset), d.tz_abbr),
    };
    lines.push(metric_line(ic(Metric::Clock), time_text, Color::Gray));
    lines
}

// ---------------------------------------------------------------------------
// Modals
// ---------------------------------------------------------------------------

fn draw_modal(f: &mut Frame, app: &App, modal: &Modal, area: Rect) {
    match modal {
        Modal::Help { query, scroll } => draw_help(f, query, *scroll, area),
        Modal::Goto { selected } => {
            let items: Vec<ListItem> = app
                .locations
                .iter()
                .map(|ls| {
                    let country = ls
                        .loc
                        .country
                        .as_deref()
                        .map(|c| format!("  {c}"))
                        .unwrap_or_default();
                    ListItem::new(format!("{}{country}", ls.loc.name))
                })
                .collect();
            let h = (items.len() as u16 + 2).min(area.height.saturating_sub(2));
            let rect = centered(area, 40, h.max(3));
            f.render_widget(Clear, rect);
            let mut st = ListState::default();
            st.select(Some(*selected));
            let list = List::new(items)
                .block(modal_block("Go to location"))
                .highlight_style(Style::default().bg(ACCENT).fg(Color::Black))
                .highlight_symbol("\u{275a} ");
            f.render_stateful_widget(list, rect, &mut st);
        }
        Modal::Add(m) => {
            let mut lines = vec![
                Line::from(vec![
                    Span::styled("search: ", Style::default().fg(DIM)),
                    Span::styled(
                        format!("{}\u{2588}", m.input),
                        Style::default().fg(Color::White),
                    ),
                ]),
                Line::from(Span::styled(
                    m.status.clone(),
                    Style::default().fg(Color::Gray),
                )),
                Line::from(""),
            ];
            for (i, r) in m.results.iter().enumerate() {
                let marker = if i == m.selected { "\u{275a} " } else { "  " };
                let style = if i == m.selected {
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                lines.push(Line::from(Span::styled(
                    format!("{marker}{}", r.label()),
                    style,
                )));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "type \u{b7} Enter search/add \u{b7} j/k pick \u{b7} Esc cancel",
                Style::default().fg(DIM),
            )));
            let rect = centered(area, 52, lines.len() as u16 + 2);
            f.render_widget(Clear, rect);
            f.render_widget(
                Paragraph::new(lines).block(modal_block("Add location")),
                rect,
            );
        }
        Modal::Delete { idx } => {
            let Some(ls) = app.locations.get(*idx) else {
                return;
            };
            let lines = vec![
                Line::from(vec![
                    Span::styled("remove ", Style::default().fg(Color::Gray)),
                    Span::styled(
                        ls.loc.name.clone(),
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("?", Style::default().fg(Color::Gray)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "y / Enter confirm \u{b7} any other key cancel",
                    Style::default().fg(DIM),
                )),
            ];
            let rect = centered(area, 44, lines.len() as u16 + 2);
            f.render_widget(Clear, rect);
            f.render_widget(
                Paragraph::new(lines).block(modal_block("Delete location")),
                rect,
            );
        }
    }
}

/// The cheat sheet: a filter line above the sections that survive it.
fn draw_help(f: &mut Frame, query: &str, scroll: u16, area: Rect) {
    let head = Style::default().fg(ACCENT).add_modifier(Modifier::BOLD);
    let key = Style::default().fg(ACCENT);
    let txt = Style::default().fg(Color::Gray);
    let dim = Style::default().fg(DIM);

    let rows = help::sheet(query);
    let body: Vec<Line> = rows
        .iter()
        .map(|row| match row {
            Row::Section(title) => Line::from(Span::styled(*title, head)),
            Row::Entry { keys, desc } => Line::from(vec![
                Span::raw("  "),
                Span::styled(format!("{keys}  "), key),
                Span::styled(*desc, txt),
            ]),
            Row::Note(text) => Line::from(Span::styled(format!("  {text}"), dim)),
            Row::Blank => Line::from(""),
        })
        .collect();

    let hint = if query.is_empty() {
        "  type to filter \u{b7} esc to close"
    } else {
        "  esc to close"
    };
    let filter = vec![
        Span::styled("filter: ", dim),
        Span::styled(
            format!("{query}\u{2588}"),
            Style::default().fg(Color::White),
        ),
        Span::styled(hint, dim),
    ];

    let rect = help_rect(area, rows.len());
    let visible = rect.height.saturating_sub(HELP_CHROME) as usize;
    let mut block = modal_block("Help");
    if rows.len() > visible {
        block = block.title_bottom(Span::styled(
            format!(
                " {}/{} \u{2193}\u{2191} scroll ",
                scroll as usize + visible,
                rows.len()
            ),
            dim,
        ));
    }
    let inner = block.inner(rect);

    f.render_widget(Clear, rect);
    f.render_widget(block, rect);
    let parts = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(inner);
    f.render_widget(Paragraph::new(Line::from(filter)), parts[0]);
    f.render_widget(Paragraph::new(body).scroll((scroll, 0)), parts[1]);
}

/// Sized to the filtered sheet, clamped to the screen.
fn help_rect(area: Rect, rows: usize) -> Rect {
    let height = (rows as u16).saturating_add(HELP_CHROME).min(area.height);
    centered(area, HELP_WIDTH, height)
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let hint = format!(
        " h/l panes \u{b7} j/k {} \u{b7} t today \u{b7} s next loc \u{b7} x compare \u{b7} g goto \u{b7} a add \u{b7} d del \u{b7} r refresh \u{b7} u units \u{b7} ? help \u{b7} q quit",
        app.focus.hint()
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(hint, Style::default().fg(DIM)))),
        area,
    );
}

// ---------------------------------------------------------------------------
// Building blocks
// ---------------------------------------------------------------------------

fn titled(app: &App, m: Metric, text: &str) -> String {
    let icon = icons::metric_icon(m, app.icons);
    if icon.is_empty() {
        text.to_string()
    } else {
        format!("{icon}  {text}")
    }
}

fn pane(title: &str, focused: bool) -> Block<'static> {
    let color = if focused { ACCENT } else { DIM };
    let title_color = if focused { ACCENT } else { Color::Gray };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(color))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(title_color)
                .add_modifier(Modifier::BOLD),
        ))
}

fn modal_block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(ACCENT))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

fn render_msg(f: &mut Frame, area: Rect, block: Block, msg: &str) {
    f.render_widget(
        Paragraph::new(Span::styled(msg.to_string(), Style::default().fg(DIM))).block(block),
        area,
    );
}

fn metric_row(
    icon: &str,
    label: &str,
    value: String,
    color: Color,
    gauge: Option<f64>,
) -> Line<'static> {
    let mut spans = Vec::new();
    if !icon.is_empty() {
        spans.push(Span::styled(
            format!("{icon}  "),
            Style::default().fg(color),
        ));
    }
    spans.push(Span::styled(
        format!("{label:<9}"),
        Style::default().fg(LABEL),
    ));
    spans.push(Span::styled(value, Style::default().fg(color)));
    if let Some(fr) = gauge {
        spans.push(Span::raw("  "));
        spans.push(gauge_span(fr, color));
    }
    Line::from(spans)
}

fn metric_line(icon: &str, text: String, color: Color) -> Line<'static> {
    let mut spans = Vec::with_capacity(2);
    if !icon.is_empty() {
        spans.push(Span::styled(
            format!("{icon}  "),
            Style::default().fg(color),
        ));
    }
    spans.push(Span::styled(text, Style::default().fg(color)));
    Line::from(spans)
}

fn gauge_span(frac: f64, color: Color) -> Span<'static> {
    let width = 6usize;
    let filled = (frac.clamp(0.0, 1.0) * width as f64).round() as usize;
    let mut s = String::new();
    for i in 0..width {
        s.push(if i < filled { '\u{2588}' } else { '\u{2591}' });
    }
    Span::styled(s, Style::default().fg(color))
}

fn section_header(app: &App, text: &str) -> Line<'static> {
    let clk = icons::metric_icon(Metric::Clock, app.icons);
    let prefix = if clk.is_empty() {
        String::new()
    } else {
        format!("{clk}  ")
    };
    Line::from(Span::styled(
        format!("{prefix}{text}"),
        Style::default().fg(DIM).add_modifier(Modifier::ITALIC),
    ))
}

fn ti(v: f64) -> i64 {
    v.round() as i64
}

fn prob_str(p: Option<i64>) -> String {
    p.map(|x| format!("{x}%")).unwrap_or_else(|| "-".into())
}

/// Compact precipitation amount with its unit, e.g. "0mm", "3.2mm", "12mm".
fn fmt_precip(v: f64, unit: &str) -> String {
    if v < 0.05 {
        format!("0{unit}")
    } else if v < 10.0 {
        format!("{v:.1}{unit}")
    } else {
        format!("{v:.0}{unit}")
    }
}

fn dur_hm(secs: f64) -> String {
    let m = (secs / 60.0).round() as i64;
    format!("{}h{:02}m", m / 60, m % 60)
}

/// Wall-clock time at a location given its seconds-east-of-UTC offset.
fn local_time(offset_secs: i64) -> String {
    let t = Utc::now() + chrono::TimeDelta::seconds(offset_secs);
    t.format("%H:%M").to_string()
}

fn utc_time() -> String {
    Utc::now().format("%H:%M").to_string()
}

/// How a location's clock relates to the main location's (e.g. "1h behind").
fn tz_diff_label(diff_secs: i64) -> String {
    if diff_secs == 0 {
        return "same time".to_string();
    }
    let ahead = diff_secs > 0;
    let s = diff_secs.unsigned_abs();
    let (h, m) = (s / 3600, (s % 3600) / 60);
    let mag = if m == 0 {
        format!("{h}h")
    } else {
        format!("{h}h{m:02}m")
    };
    format!("{mag} {}", if ahead { "ahead" } else { "behind" })
}

fn center(s: &str, width: usize) -> String {
    let len = s.chars().count();
    if len >= width {
        return s.to_string();
    }
    let total = width - len;
    let left = total / 2;
    format!("{}{}{}", " ".repeat(left), s, " ".repeat(total - left))
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let t: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{t}\u{2026}")
    }
}

fn full_day_label(date: NaiveDate) -> String {
    let today = Local::now().date_naive();
    let base = date.format("%a %-d %b").to_string();
    if date == today {
        format!("Today \u{b7} {base}")
    } else {
        base
    }
}

fn uv_color(uv: f64) -> Color {
    match uv.round() as i64 {
        i64::MIN..=2 => Color::Rgb(120, 200, 120),
        3..=5 => Color::Rgb(225, 210, 90),
        6..=7 => Color::Rgb(240, 150, 70),
        8..=10 => Color::Rgb(235, 90, 70),
        _ => Color::Rgb(200, 100, 220),
    }
}

fn aqi_color(aqi: f64) -> Color {
    match aqi.round() as i64 {
        i64::MIN..=20 => Color::Rgb(120, 200, 120),
        21..=40 => Color::Rgb(170, 210, 100),
        41..=60 => Color::Rgb(225, 210, 90),
        61..=80 => Color::Rgb(240, 150, 70),
        _ => Color::Rgb(235, 90, 70),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    /// Draw the whole interface into a test backend and read the screen back.
    fn screen(app: &mut App) -> String {
        let mut term = Terminal::new(TestBackend::new(100, 44)).unwrap();
        let mut gfx = None;
        term.draw(|f| render(f, app, &mut gfx)).unwrap();
        let buf = term.backend().buffer().clone();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .filter_map(|x| buf.cell((x, y)).map(|c| c.symbol()))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    #[test]
    fn the_sheet_opens_filters_as_you_type_and_closes() {
        let mut app = App::new(
            Config::default(),
            std::env::temp_dir().join("weather-app-ui-test.toml"),
        );
        assert!(!screen(&mut app).contains("GLOBAL"));

        press(&mut app, KeyCode::Char('?'));
        let open = screen(&mut app);
        assert!(open.contains("GLOBAL"), "{open}");
        assert!(open.contains("PANES"), "{open}");
        assert!(open.contains("type to filter"), "{open}");

        press(&mut app, KeyCode::Char('u'));
        let filtered = screen(&mut app);
        assert!(filtered.contains("filter: u"), "{filtered}");
        assert!(filtered.contains("units: metric / imperial"), "{filtered}");
        assert!(!filtered.contains("PANES"), "{filtered}");

        press(&mut app, KeyCode::Backspace);
        assert!(screen(&mut app).contains("PANES"));

        press(&mut app, KeyCode::Esc);
        assert!(!screen(&mut app).contains("GLOBAL"));
    }

    #[test]
    fn a_query_with_no_hits_says_so_on_screen() {
        let mut app = App::new(
            Config::default(),
            std::env::temp_dir().join("weather-app-ui-test.toml"),
        );
        press(&mut app, KeyCode::Char('?'));
        for c in "zzzz".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        let out = screen(&mut app);
        assert!(out.contains("nothing matches"), "{out}");
    }
}
