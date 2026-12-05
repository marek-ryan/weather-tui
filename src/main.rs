mod api;
mod app;
mod art;
mod config;
mod graphics;
mod help;
mod icons;
mod model;
mod theme;
mod ui;

use std::time::Duration;

use anyhow::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};
use reqwest::Client;
use tokio::sync::mpsc::{self, UnboundedSender};

use ratatui::crossterm::terminal::enable_raw_mode;

use crate::app::{Action, App, FetchMsg};
use crate::config::{GraphicsMode, Location, Units};
use crate::graphics::Graphics;

#[tokio::main]
async fn main() -> Result<()> {
    let (cfg, path) = config::load()?;
    let mut app = App::new(cfg, path);
    let mut theme = theme::Watch::start();

    let (tx, mut rx) = mpsc::unbounded_channel::<FetchMsg>();
    let client = api::client();

    fetch_all(&app, &client, &tx);

    let mut terminal = ratatui::init();

    // Draw one frame before probing so the dashboard shows up instantly. The
    // graphics probe can stall for up to a couple of seconds on terminals that
    // are slow to answer (notably under tmux); images just pop in once it
    // finishes instead of blocking the whole startup behind a blank screen.
    let mut gfx: Option<Graphics> = None;
    let _ = terminal.draw(|f| ui::render(f, &mut app, &mut gfx));

    if let GraphicsMode::Auto = app.graphics {
        gfx = Graphics::detect();
        // from_query_stdio leaves raw mode disabled; restore it for the loop.
        let _ = enable_raw_mode();
    }

    let result = run(
        &mut terminal,
        &mut app,
        &mut gfx,
        &mut theme,
        &client,
        &tx,
        &mut rx,
    );
    ratatui::restore();
    result
}

fn run(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    gfx: &mut Option<Graphics>,
    theme: &mut theme::Watch,
    client: &Client,
    tx: &UnboundedSender<FetchMsg>,
    rx: &mut mpsc::UnboundedReceiver<FetchMsg>,
) -> Result<()> {
    loop {
        while let Ok(msg) = rx.try_recv() {
            app.apply_msg(msg);
        }
        theme.poll();

        terminal.draw(|f| ui::render(f, app, gfx))?;

        if app.should_quit {
            break;
        }

        if event::poll(Duration::from_millis(250))?
            && let Event::Key(key) = event::read()?
        {
            let action = app.handle_key(key);
            dispatch(action, app, client, tx);
        }

        if app.refresh_minutes > 0
            && app.last_refresh.elapsed() >= Duration::from_secs(app.refresh_minutes * 60)
        {
            app.begin_refresh();
            fetch_all(app, client, tx);
        }

        if app.should_quit {
            break;
        }
    }
    Ok(())
}

fn dispatch(action: Action, app: &App, client: &Client, tx: &UnboundedSender<FetchMsg>) {
    match action {
        Action::Refresh => fetch_all(app, client, tx),
        Action::Fetch(idx) => {
            if let Some(ls) = app.locations.get(idx) {
                fetch_one(ls.loc.clone(), app.units, app.fetch_round, client, tx);
            }
        }
        Action::Geocode(query) => geocode(query, client, tx),
        Action::Quit | Action::None => {}
    }
}

fn fetch_all(app: &App, client: &Client, tx: &UnboundedSender<FetchMsg>) {
    for ls in &app.locations {
        fetch_one(ls.loc.clone(), app.units, app.fetch_round, client, tx);
    }
}

fn fetch_one(
    loc: Location,
    units: Units,
    round: u64,
    client: &Client,
    tx: &UnboundedSender<FetchMsg>,
) {
    let client = client.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        let result = api::fetch_weather(&client, &loc, units)
            .await
            .map(Box::new)
            .map_err(|e| e.to_string());
        let _ = tx.send(FetchMsg::Weather {
            key: loc.key,
            round,
            result,
        });
    });
}

fn geocode(query: String, client: &Client, tx: &UnboundedSender<FetchMsg>) {
    let client = client.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        let result = api::geocode(&client, &query)
            .await
            .map_err(|e| e.to_string());
        let _ = tx.send(FetchMsg::Geo { query, result });
    });
}
