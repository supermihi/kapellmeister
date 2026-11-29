//! `km-tui`: the keyboard-driven terminal UI (decisions D24, D25). All data
//! comes from the HTTP API (D23) through [`kapellmeister_api::client::Client`]:
//! from `--server <url>`, or from an in-process server on a random localhost
//! port started via `kapellmeister::serve::spawn`.

pub mod app;
pub mod ui;

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Result;
use clap::Parser;
use kapellmeister_api::client::Client;
use ratatui::crossterm::event::{self, Event};

pub use app::App;

/// Kapellmeister terminal UI.
#[derive(Parser)]
#[command(name = "km-tui")]
struct Cli {
    /// Base URL of a running `km serve`, e.g. http://127.0.0.1:7878.
    #[arg(long, conflicts_with = "db")]
    server: Option<String>,
    /// Database to serve in-process when no --server is given.
    #[arg(long, env = "KM_DB")]
    db: Option<PathBuf>,
}

/// Parse the command line, connect, run the UI until the user quits.
pub fn run(args: impl IntoIterator<Item = impl Into<OsString> + Clone>) -> Result<()> {
    let cli = Cli::parse_from(args);
    let url = match (cli.server, cli.db) {
        (Some(url), _) => url,
        (None, Some(db)) => format!("http://{}", kapellmeister::serve::spawn(&db, "127.0.0.1:0".parse()?)?),
        (None, None) => anyhow::bail!("no data: pass --server <url>, or --db <path> (or set KM_DB)"),
    };
    let client = Client::new(url);
    // Fail before taking over the terminal if the server is unreachable.
    client.results(&kapellmeister_api::Query::default())?;
    let mut app = App::new(client);
    ratatui::run(|terminal| -> Result<()> {
        while !app.quit {
            terminal.draw(|f| ui::draw(&app, f))?;
            if let Event::Key(key) = event::read()? {
                app.handle_key(key);
            }
        }
        Ok(())
    })
}
