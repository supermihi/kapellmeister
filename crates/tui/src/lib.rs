//! `km-tui`: the keyboard-driven terminal UI (decision D24). All data
//! comes from the HTTP API (D23) through [`kapellmeister_api::client::Client`]:
//! from `--server <url>`, or from an in-process server on a random localhost
//! port (`kapellmeister::serve::connect`, as `km` does).

pub mod app;
pub mod ui;

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::Parser;
use kapellmeister_api::Pill;
use ratatui::crossterm::event::{self, Event};

pub use app::App;

/// Kapellmeister terminal UI.
#[derive(Parser)]
#[command(name = "km-tui")]
struct Cli {
    /// Base URL of a running `km serve` to use instead of --db,
    /// e.g. http://127.0.0.1:7878.
    #[arg(long)]
    server: Option<String>,
    /// Database to serve in-process when no --server is given.
    #[arg(long, env = "KM_DB")]
    db: Option<PathBuf>,
    /// Initial pill as `artist:<mbid>` or `work:<mbid>`; repeatable.
    #[arg(long = "pill")]
    pills: Vec<Pill>,
}

/// Parse the command line, connect, run the UI until the user quits.
pub fn run(args: impl IntoIterator<Item = impl Into<OsString> + Clone>) -> Result<()> {
    let cli = Cli::parse_from(args);
    let client = kapellmeister::serve::connect(cli.server, cli.db.as_deref())?;
    // Fail before taking over the terminal if the server is unreachable.
    client.results(&kapellmeister_api::Query::default())?;
    let mut app = App::with_initial_pills(client, &cli.pills)?;
    ratatui::run(|terminal| -> Result<()> {
        while !app.quit {
            terminal.draw(|f| ui::draw(&app, f))?;
            // Wait for a key, or until the suggestion list is due.
            let timeout = app.suggest_at.map_or(Duration::from_secs(60), |t| t.saturating_duration_since(Instant::now()));
            if event::poll(timeout)?
                && let Event::Key(key) = event::read()?
            {
                app.handle_key(key);
            }
            app.tick(Instant::now());
        }
        Ok(())
    })
}
