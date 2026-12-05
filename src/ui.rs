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
use crate::help::{self, CardLine, Entry};
use crate::icons::{self, Metric};
use crate::model::{DayPoint, HourPoint, WeatherData};
use crate::theme::palette;

// Data colors stay fixed; chrome comes from theme::palette().
const PRECIP: Color = Color::Rgb(96, 162, 232);
const SUNRISE: Color = Color::Rgb(240, 200, 90);
const SUNSET: Color = Color::Rgb(255, 142, 60);
const POLLEN: Color = Color::Rgb(120, 200, 120);

pub fn render(f: &mut Frame, app: &mut App, gfx: &mut Option<Graphics>) {
    let area = f.area();
    if area.width < 80 || area.height < 22 {
        let msg = format!(
            "terminal too small\n{}x{} — need at least 80x22",
            area.width, area.height
        );
        f.render_widget(
            Paragraph::new(msg)
                .style(Style::default().fg(palette().dim))
                .alignment(Alignment::Center),
            area,
        );
        return;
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
                LoadState::Loading => ("\u{2026}".into(), palette().dim),
                LoadState::Failed(_) => ("!".into(), palette().error),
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
                Style::default().fg(palette().accent)
            } else {
                Style::default()
            };
            Line::from(vec![
                Span::styled(format!("{:<13}", truncate(&ls.loc.name, 13)), name_style),
                Span::styled(format!("{temp:>4}"), Style::default().fg(tcolor)),
                Span::styled(
                    format!(" {marks:<2}"),
                    Style::default().fg(palette().accent),
                ),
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
    let l1 = match app.main_state() {
        None => "no location".into(),
        Some(s) => match &s.data {
            LoadState::Loading => "loading\u{2026}".into(),
            _ if s.refreshing => "refreshing\u{2026}".into(),
            LoadState::Ready(d) if s.stale => {
                format!("update failed \u{b7} {}", d.fetched_at.format("%H:%M"))
            }
            LoadState::Ready(d) => format!("updated {}", d.fetched_at.format("%H:%M")),
            LoadState::Failed(_) => "fetch failed".into(),
        },
    };
    let l2 = format!(
        "{} \u{b7} {} \u{b7} {}m",
        app.units.short(),
        app.icons.short(),
        app.refresh_minutes
    );
    let lines = vec![
        Line::from(Span::styled(l1, Style::default().fg(palette().text))),
        Line::from(Span::styled(l2, Style::default().fg(palette().dim))),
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
        .and_then(|d| {
            d.days
                .get(app.selected_day)
                .map(|day| full_day_label(day.date, Some(d)))
        })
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
                Style::default().fg(palette().error),
            )),
            inner,
        ),
        _ => f.render_widget(
            Paragraph::new(Span::styled(
                "Loading\u{2026}",
                Style::default().fg(palette().dim),
            )),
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
            Style::default().fg(palette().text),
        )
    } else {
        Span::styled("  daytime high", Style::default().fg(palette().text))
    };
    let (hi, lo) = day
        .map(|x| (ti(x.tmax), ti(x.tmin)))
        .unwrap_or((ti(value), ti(value)));
    let side2 = Span::styled(
        format!("  hi {hi}\u{b0}  lo {lo}\u{b0}"),
        Style::default().fg(palette().text),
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

    // A future day has no "current" conditions, so show its daily figures.
    let future = day.filter(|_| !is_today);
    let (wind, wind_dir) = future.map_or((d.current.wind, d.current.wind_dir), |x| {
        (x.wind, x.wind_dir)
    });
    let arrow = art::wind_arrow(wind_dir);
    let card = art::wind_cardinal(wind_dir);
    let wind_text = match future {
        Some(_) => format!(
            "wind {arrow} {}{} {card}   max",
            ti(wind),
            app.units.wind_label()
        ),
        None => format!(
            "wind {arrow} {}{} {card}   gust {}{}",
            ti(wind),
            app.units.wind_label(),
            ti(d.current.gusts),
            app.units.wind_label()
        ),
    };
    lines.push(metric_line(
        icons::metric_icon(Metric::Wind, app.icons),
        wind_text,
        palette().text,
    ));

    let mut last = Vec::new();
    if let Some(x) = future {
        last.push(Span::styled(
            format!(
                "{} rain {:.1}{} total",
                icons::metric_icon(Metric::Precip, app.icons),
                x.precip_sum,
                app.units.precip_label()
            ),
            Style::default().fg(PRECIP),
        ));
    } else if let Some(cc) = d.current.cloud_cover {
        last.push(Span::styled(
            format!(
                "{}  cloud {}%",
                icons::weather_icon(3, true, app.icons),
                ti(cc)
            ),
            Style::default().fg(palette().text),
        ));
        last.push(Span::raw("   "));
    }
    if future.is_none() {
        last.push(Span::styled(
            format!(
                "{} rain {:.1}{}",
                icons::metric_icon(Metric::Precip, app.icons),
                d.current.precip,
                app.units.precip_label()
            ),
            Style::default().fg(PRECIP),
        ));
    }
    lines.push(Line::from(last));

    lines.push(metric_line(
        icons::metric_icon(Metric::Clock, app.icons),
        format!(
            "{} {} \u{b7} {} UTC",
            local_time(d.utc_offset),
            d.tz_abbr,
            utc_time()
        ),
        palette().text,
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
            Paragraph::new(Span::styled(
                "loading\u{2026}",
                Style::default().fg(palette().dim),
            )),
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
            Paragraph::new(Span::styled(
                "no hourly data",
                Style::default().fg(palette().dim),
            )),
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

    let now = d.local_now();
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
                .fg(palette().accent)
                .add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::default().fg(palette().text)
        };
        times.push(Span::styled(
            center(&format!("{:02}", h.time.hour()), cell),
            time_style,
        ));
        symbols.push(Span::styled(
            center(icons::weather_icon(h.code, true, app.icons), cell),
            Style::default().fg(palette().accent).add_modifier(emph),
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
                Style::default()
                    .fg(palette().accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(palette().value)
            };
            let prob = day
                .precip_prob
                .map(|p| format!("{p}%"))
                .unwrap_or_else(|| "-".into());
            let (_, icon_color) = art::condition_art(day.code, true);
            let date = day.date.format("%e %b").to_string();
            let mut spans = vec![
                Span::styled(format!("{label:<5}"), label_style),
                Span::styled(format!(" {date:<6} "), Style::default().fg(palette().dim)),
                Span::styled(
                    icons::weather_icon(day.code, true, app.icons),
                    Style::default().fg(icon_color).add_modifier(Modifier::BOLD),
                ),
                Span::raw(" "),
                Span::styled(
                    format!("{:>2}", ti(day.tmax)),
                    Style::default().fg(art::temp_color(day.tmax, imperial)),
                ),
                Span::styled("/", Style::default().fg(palette().dim)),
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
                    Style::default().fg(palette().text),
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
                .bg(palette().accent)
                .fg(palette().on_accent)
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
            Style::default()
                .fg(palette().accent)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(palette().value)
        };
        let prob = day
            .precip_prob
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| "-".into());
        let date = day.date.format("%e %b").to_string();
        let line1 = Line::from(vec![
            Span::styled(
                if selected { "\u{275a} " } else { "  " },
                Style::default().fg(palette().accent),
            ),
            Span::styled(format!("{label:<5}"), label_style),
            Span::styled(format!(" {date:<6} "), Style::default().fg(palette().dim)),
            Span::styled(
                format!("{:>2}", ti(day.tmax)),
                Style::default().fg(art::temp_color(day.tmax, imperial)),
            ),
            Span::styled("/", Style::default().fg(palette().dim)),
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
                Style::default().fg(palette().text),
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
/// hours are a gray dotted baseline; rainy hours are a solid block whose blue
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
            Style::default().fg(palette().dim),
        )];
    }
    let mut spans = Vec::with_capacity(width);
    for c in 0..width {
        let h = hours[(c * num / width).min(num - 1)];
        let prob = h.precip_prob.unwrap_or(0);
        if prob <= 0 && h.precip <= 0.0 {
            spans.push(Span::styled(
                "\u{2504}".to_string(),
                Style::default().fg(palette().dim),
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
            &format!("Detail \u{b7} {}", full_day_label(day.date, Some(d))),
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
            palette().text,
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
            palette().text,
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
            palette().text,
            Some(cc / 100.0),
        ));
    }
    if let Some(p) = d.current.pressure {
        lines.push(metric_line(
            ic(Metric::Pressure),
            format!("{:<9}{p:.0} hPa", "Pressure"),
            palette().text,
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
        Style::default().fg(palette().label),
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
            Style::default().fg(palette().dim),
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
        Span::styled(format!("{icon}  "), Style::default().fg(palette().accent)),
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
                Style::default().fg(palette().text),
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
        palette().text,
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
    lines.push(metric_line(ic(Metric::Clock), time_text, palette().text));
    lines
}

// ---------------------------------------------------------------------------
// Modals
// ---------------------------------------------------------------------------

fn draw_modal(f: &mut Frame, app: &App, modal: &Modal, area: Rect) {
    match modal {
        Modal::Help { query } => draw_help(f, query, app.save_error.as_deref(), area),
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
                .highlight_style(
                    Style::default()
                        .bg(palette().accent)
                        .fg(palette().on_accent),
                )
                .highlight_symbol("\u{275a} ");
            f.render_stateful_widget(list, rect, &mut st);
        }
        Modal::Add(m) => {
            let mut lines = vec![
                Line::from(vec![
                    Span::styled("search: ", Style::default().fg(palette().dim)),
                    Span::styled(
                        format!("{}\u{2588}", m.input),
                        Style::default().fg(palette().bright),
                    ),
                ]),
                Line::from(Span::styled(
                    m.status.clone(),
                    Style::default().fg(palette().text),
                )),
                Line::from(""),
            ];
            for (i, r) in m.results.iter().enumerate() {
                let marker = if i == m.selected { "\u{275a} " } else { "  " };
                let style = if i == m.selected {
                    Style::default()
                        .fg(palette().accent)
                        .add_modifier(Modifier::BOLD)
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
                Style::default().fg(palette().dim),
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
                    Span::styled("remove ", Style::default().fg(palette().text)),
                    Span::styled(
                        ls.loc.name.clone(),
                        Style::default()
                            .fg(palette().bright)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("?", Style::default().fg(palette().text)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "y / Enter confirm \u{b7} any other key cancel",
                    Style::default().fg(palette().dim),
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

/// The cheat sheet: a search line over a grid of titled cards.
///
/// Full screen on purpose. Seeing every binding at once is the point, so
/// there is nothing to scroll and nothing to page through.
fn draw_help(f: &mut Frame, query: &str, save_error: Option<&str>, area: Rect) {
    let accent = Style::default()
        .fg(palette().accent)
        .add_modifier(Modifier::BOLD);
    let dim = Style::default().fg(palette().dim);

    f.render_widget(Clear, area);
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .horizontal_margin(2)
    .split(area);

    let width = rows[0].width;
    f.render_widget(
        Paragraph::new(split_line(
            width,
            vec![Span::styled("KEYBOARD SHORTCUTS", accent)],
            Span::styled("? esc \u{2014} close", dim),
        )),
        rows[0],
    );

    let total = help::binding_count("");
    let shown = help::binding_count(query);
    let count = if query.trim().is_empty() || shown == total {
        format!("{total} bindings")
    } else {
        format!("{shown} of {total} bindings")
    };
    let typed = if query.is_empty() {
        Span::styled(
            "\u{2588}  a key or a word, e.g. j, tab, locations",
            Style::default().fg(palette().dim),
        )
    } else {
        Span::styled(
            format!("{query}\u{2588}"),
            Style::default().fg(palette().bright),
        )
    };
    let search = vec![Span::styled("search  ", dim), typed];
    f.render_widget(
        Paragraph::new(split_line(width, search, Span::styled(count, dim))),
        rows[1],
    );

    // Kept off the dashboard: someone wondering why a change did not stick
    // finds the reason here.
    if let Some(e) = save_error {
        f.render_widget(
            Paragraph::new(Span::styled(
                format!("config not saved: {e}"),
                Style::default().fg(palette().error),
            )),
            rows[2],
        );
    }

    let sections = help::filtered(query);
    if sections.is_empty() {
        let lines: Vec<Line> = help::empty_lines(query)
            .into_iter()
            .map(|l| Line::from(Span::styled(l, dim)))
            .collect();
        f.render_widget(Paragraph::new(lines), rows[3]);
        return;
    }

    let columns = help::distribute(&sections, help::columns_for(area.width));
    let lanes = Layout::horizontal(vec![Constraint::Fill(1); columns.len()])
        .spacing(1)
        .split(rows[3]);

    // Ask for more rows than a lane has and the solver shrinks every card in
    // it, which quietly saws bindings off the bottom of a card that still
    // looks whole. Drop the cards that do not fit instead, and say so.
    let mut grid = rows[3].height;
    let mut shown = fitting(&columns, &lanes, grid);
    let dealt: usize = columns.iter().map(Vec::len).sum();
    let hidden = dealt - shown.iter().sum::<usize>();
    if hidden > 0 {
        grid = grid.saturating_sub(1);
        shown = fitting(&columns, &lanes, grid);
    }

    for ((lane, cards), fits) in lanes.iter().zip(&columns).zip(shown) {
        // The remainder is left empty rather than stretching the cards, and
        // an empty lane still holds its width so one match keeps its size.
        let inner = lane.width.saturating_sub(4) as usize;
        let cards = &cards[..fits];
        let mut heights: Vec<Constraint> = cards
            .iter()
            .map(|(_, entries)| Constraint::Length(help::card_height(entries, inner)))
            .collect();
        heights.push(Constraint::Min(0));
        let slots = Layout::vertical(heights).split(Rect {
            height: grid,
            ..*lane
        });
        for (slot, (title, entries)) in slots.iter().zip(cards) {
            draw_help_card(f, *slot, title, entries, inner);
        }
    }

    if hidden > 0 {
        let note = Rect {
            y: rows[3].y + grid,
            height: 1,
            ..rows[3]
        };
        let what = if hidden == 1 {
            "1 card does not fit".to_string()
        } else {
            format!("{hidden} cards do not fit")
        };
        f.render_widget(
            Paragraph::new(Span::styled(
                format!("{what} \u{2014} resize the terminal, or search"),
                dim,
            )),
            note,
        );
    }
}

/// How many cards from the top of each column fit their lane whole.
fn fitting(columns: &[Vec<help::Section>], lanes: &[Rect], height: u16) -> Vec<usize> {
    lanes
        .iter()
        .zip(columns)
        .map(|(lane, cards)| {
            let inner = lane.width.saturating_sub(4) as usize;
            let mut used = 0;
            cards
                .iter()
                .take_while(|(_, entries)| {
                    used += help::card_height(entries, inner);
                    used <= height
                })
                .count()
        })
        .collect()
}

fn draw_help_card(f: &mut Frame, area: Rect, title: &str, entries: &[Entry], inner: usize) {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette().border))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(palette().accent)
                .add_modifier(Modifier::BOLD),
        ));
    let body: Vec<Line> = help::card_lines(entries, inner)
        .into_iter()
        .map(|line| match line {
            CardLine::Prose(text) => {
                Line::from(Span::styled(text, Style::default().fg(palette().dim)))
            }
            CardLine::Continued(text) => {
                Line::from(Span::styled(text, Style::default().fg(palette().text)))
            }
            CardLine::Binding { chip, desc } => Line::from(vec![
                Span::styled(
                    chip,
                    Style::default().fg(palette().key_fg).bg(palette().key_bg),
                ),
                Span::raw("  "),
                Span::styled(desc, Style::default().fg(palette().text)),
            ]),
        })
        .collect();
    f.render_widget(Paragraph::new(body).block(block), area);
}

/// One line with something at each end.
fn split_line<'a>(width: u16, mut left: Vec<Span<'a>>, right: Span<'a>) -> Line<'a> {
    let used: usize = left
        .iter()
        .chain(std::iter::once(&right))
        .map(|s| s.content.chars().count())
        .sum();
    left.push(Span::raw(" ".repeat((width as usize).saturating_sub(used))));
    left.push(right);
    Line::from(left)
}

fn draw_footer(f: &mut Frame, app: &App, area: Rect) {
    let hint = format!(
        " h/l panes \u{b7} j/k {} \u{b7} t today \u{b7} s next loc \u{b7} x compare \u{b7} g goto \u{b7} a add \u{b7} d del \u{b7} r refresh \u{b7} u units \u{b7} ? help \u{b7} q quit",
        app.focus.hint()
    );
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hint,
            Style::default().fg(palette().dim),
        ))),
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
    let color = if focused {
        palette().accent
    } else {
        palette().border
    };
    let title_color = if focused {
        palette().accent
    } else {
        palette().text
    };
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
        .border_style(Style::default().fg(palette().accent))
        .padding(Padding::horizontal(1))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(palette().accent)
                .add_modifier(Modifier::BOLD),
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
        Paragraph::new(Span::styled(
            msg.to_string(),
            Style::default().fg(palette().dim),
        ))
        .block(block),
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
        Style::default().fg(palette().label),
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
        Style::default()
            .fg(palette().dim)
            .add_modifier(Modifier::ITALIC),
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

fn full_day_label(date: NaiveDate, data: Option<&WeatherData>) -> String {
    let today = data.map_or_else(|| Local::now().date_naive(), |d| d.local_now().date());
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

    fn fresh() -> App {
        App::new(
            Config::default(),
            std::env::temp_dir().join("weather-tui-ui-test.toml"),
        )
    }

    /// Draw the whole interface into a test backend and read the screen back.
    fn screen_at(app: &mut App, width: u16, height: u16) -> Vec<String> {
        let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut gfx = None;
        term.draw(|f| render(f, app, &mut gfx)).unwrap();
        let buf = term.backend().buffer().clone();
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .filter_map(|x| buf.cell((x, y)).map(|c| c.symbol()))
                    .collect()
            })
            .collect()
    }

    fn screen(app: &mut App) -> String {
        screen_at(app, 138, 40).join("\n")
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn type_query(app: &mut App, query: &str) {
        press(app, KeyCode::Char('?'));
        for c in query.chars() {
            press(app, KeyCode::Char(c));
        }
    }

    /// The sheet as it is really laid out, for a test to read a card's
    /// position or width off the screen.
    fn sheet_at(width: u16, height: u16) -> Vec<String> {
        let mut app = fresh();
        press(&mut app, KeyCode::Char('?'));
        screen_at(&mut app, width, height)
    }

    /// Box drawing is multi byte, so the screen is read as columns of
    /// characters rather than of bytes.
    fn cells(rows: &[String]) -> Vec<Vec<char>> {
        rows.iter().map(|r| r.chars().collect()).collect()
    }

    /// Where a card's top left corner sits, and how wide the card is.
    fn card_box(rows: &[String], title: &str) -> (usize, usize, usize) {
        let grid = cells(rows);
        let (y, row) = grid
            .iter()
            .enumerate()
            .find(|(_, r)| r.iter().collect::<String>().contains(title))
            .unwrap_or_else(|| panic!("no card titled {title}"));
        let flat: String = row.iter().collect();
        let at = flat[..flat.find(title).unwrap()].chars().count();
        let x = row[..at]
            .iter()
            .rposition(|c| *c == '\u{256d}')
            .expect("a rounded top-left corner");
        let width = row[x..]
            .iter()
            .position(|c| *c == '\u{256e}')
            .expect("a top-right corner")
            + 1;
        (y, x, width)
    }

    /// A card's inner lines, border and padding stripped.
    fn card_body(rows: &[String], title: &str) -> Vec<String> {
        let grid = cells(rows);
        let (y, x, width) = card_box(rows, title);
        grid[y + 1..]
            .iter()
            .take_while(|r| r.get(x) != Some(&'\u{2570}'))
            .map(|r| r[x + 2..x + width - 2].iter().collect())
            .collect()
    }

    #[test]
    fn a_stale_forecast_says_so_in_the_status_pane() {
        let mut app = fresh();
        let key = app.locations[app.main_idx].loc.key.clone();
        let reply = |app: &mut App, result: Result<_, &str>| {
            let result = result.map(Box::new).map_err(String::from);
            let (key, round) = (key.clone(), app.fetch_round);
            app.apply_msg(crate::app::FetchMsg::Weather { key, round, result });
        };
        reply(&mut app, Ok(crate::model::sample()));
        assert!(screen(&mut app).contains("updated "));

        press(&mut app, KeyCode::Char('r'));
        assert!(screen(&mut app).contains("refreshing"));
        reply(&mut app, Err("offline"));
        let shown = screen(&mut app);
        assert!(shown.contains("update failed"), "{shown}");
        assert!(!shown.contains("error: offline"), "{shown}");
    }

    #[test]
    fn a_save_error_shows_on_the_sheet_and_nowhere_else() {
        let mut app = fresh();
        app.save_error = Some("writing config.toml: permission denied".into());
        assert!(!screen(&mut app).contains("config not saved"));
        press(&mut app, KeyCode::Char('?'));
        assert!(screen(&mut app).contains("config not saved: writing config.toml"));
    }

    #[test]
    fn the_sheet_opens_filters_as_you_type_and_closes() {
        let mut app = fresh();
        assert!(!screen(&mut app).contains("GLOBAL"));

        press(&mut app, KeyCode::Char('?'));
        let open = screen(&mut app);
        assert!(open.contains("KEYBOARD SHORTCUTS"), "{open}");
        assert!(open.contains("? esc \u{2014} close"), "{open}");
        assert!(open.contains("GLOBAL"), "{open}");
        assert!(open.contains("PANES"), "{open}");
        assert!(open.contains("24 bindings"), "{open}");

        press(&mut app, KeyCode::Char('u'));
        let filtered = screen(&mut app);
        assert!(filtered.contains("search  u"), "{filtered}");
        assert!(filtered.contains("units: metric / imperial"), "{filtered}");
        assert!(filtered.contains("1 of 24 bindings"), "{filtered}");
        assert!(!filtered.contains("PANES"), "{filtered}");

        press(&mut app, KeyCode::Backspace);
        assert!(screen(&mut app).contains("PANES"));

        press(&mut app, KeyCode::Esc);
        assert!(!screen(&mut app).contains("GLOBAL"));
    }

    #[test]
    fn a_query_with_no_hits_says_so_on_screen() {
        let mut none = fresh();
        type_query(&mut none, "zzzz");
        let out = screen(&mut none);
        assert!(out.contains("nothing matches \"zzzz\""), "{out}");
        assert!(out.contains("0 of 24 bindings"), "{out}");
        assert!(!out.contains("looked up as a key"), "{out}");

        let mut single = fresh();
        type_query(&mut single, "Z");
        let out = screen(&mut single);
        assert!(out.contains("nothing matches \"Z\""), "{out}");
        assert!(out.contains("looked up as a key"), "{out}");
    }

    /// Every card drawn, titled, and whole: nothing clipped off the bottom of
    /// a column and nothing squeezed narrower than a card should be.
    #[test]
    fn every_card_is_drawn_whole_on_a_full_screen() {
        let rows = sheet_at(200, 48);
        let joined = rows.join("\n");
        for (i, (title, _)) in help::SECTIONS.iter().enumerate() {
            let (y, _, width) = card_box(&rows, title);
            let body = card_body(&rows, title);
            let wanted = help::card_height(&help::filtered("")[i].1, width - 4) as usize - 2;
            assert_eq!(body.len(), wanted, "{title} is clipped\n{joined}");
            assert!(
                y + body.len() + 1 < rows.len(),
                "{title} runs off the screen"
            );
            assert!(width >= 40, "{title} is only {width} wide\n{joined}");
        }
    }

    /// The first card leads, whatever the deal did, and the terminal's width
    /// decides how many columns there are.
    #[test]
    fn the_first_card_leads_at_every_terminal_width() {
        for (w, h, columns) in [(200u16, 48u16, 4), (138, 40, 3), (100, 30, 2)] {
            let rows = sheet_at(w, h);
            let (top, left, _) = card_box(&rows, "GLOBAL");
            let mut lanes = std::collections::BTreeSet::new();
            for (title, _) in help::SECTIONS {
                let (y, x, _) = card_box(&rows, title);
                assert!(
                    y >= top && x >= left,
                    "{title} sits above or left of GLOBAL"
                );
                lanes.insert(x);
            }
            assert_eq!(lanes.len(), columns, "{w}x{h} laid out {lanes:?}");
        }
    }

    /// A card keeps the width its column has, so one hit does not stretch
    /// across the screen.
    #[test]
    fn filtering_to_one_card_does_not_stretch_it() {
        let full = card_box(&sheet_at(200, 48), "GLOBAL").2;
        let mut app = fresh();
        type_query(&mut app, "refresh");
        let rows = screen_at(&mut app, 200, 48);
        assert_eq!(card_box(&rows, "GLOBAL").2, full);
        assert!(!rows.join("\n").contains("PANES"));
    }

    /// A description too long for its column continues under itself, never
    /// back at the card's left edge where it would collide with the next key.
    #[test]
    fn a_wrapped_description_hangs_under_itself() {
        let card = card_body(&sheet_at(100, 30), "LOCATIONS");
        let long = card
            .iter()
            .position(|l| l.contains("next main location"))
            .expect("the s binding");
        let carried = &card[long + 1];
        assert!(card[long].trim_end().ends_with("becomes"), "{card:#?}");
        assert!(carried.trim_start().starts_with("compare"), "{card:#?}");
        let indent = carried.chars().take_while(|c| *c == ' ').count();
        assert_eq!(
            indent,
            card[long].find('s').expect("the chip") + 4,
            "{card:#?}"
        );
        assert!(card[long + 2].starts_with(" x "), "{card:#?}");
    }

    /// A column too short for its cards drops the ones that do not fit and
    /// says so. Letting the layout squeeze them instead sawed bindings off
    /// the bottom of a card that still looked whole.
    #[test]
    fn a_card_that_does_not_fit_is_dropped_whole_and_counted() {
        let rows = sheet_at(80, 22);
        let joined = rows.join("\n");
        assert!(joined.contains("cards do not fit"), "{joined}");
        // What is drawn is drawn in full.
        for (i, (title, _)) in help::SECTIONS.iter().enumerate() {
            if !joined.contains(title) {
                continue;
            }
            let width = card_box(&rows, title).2;
            let wanted = help::card_height(&help::filtered("")[i].1, width - 4) as usize - 2;
            assert_eq!(card_body(&rows, title).len(), wanted, "{title}\n{joined}");
        }
    }
}
