//! `km`: stateless batch CLI over the query engine. Every call carries the
//! full selection state (`--type`, `--pill`, `--term`), so multi-step
//! walkthroughs are a sequence of self-contained calls. `km repl` is the
//! session-stateful alternative for walking through by hand.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use crate::query::{Engine, Pill, Query, ResultType, Row};

#[derive(Parser)]
#[command(name = "km", about = "Kapellmeister query CLI")]
pub struct Cli {
    /// Kapellmeister database.
    #[arg(long, env = "KM_DB", global = true)]
    db: Option<PathBuf>,
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Suggestion list for typed text, consistent with the current pills.
    Suggest {
        #[command(flatten)]
        query: QueryArgs,
        /// The typed text.
        text: String,
    },
    /// Result list for the current pills.
    Results {
        #[command(flatten)]
        query: QueryArgs,
    },
    /// A performance by id: its recordings and the albums it is owned on.
    Performance { id: String },
    /// An album by id: its tracklist.
    Album { id: String },
    /// Interactive session: pick suggestions and expand rows by number.
    Repl {
        /// Initial selection state.
        #[command(flatten)]
        query: QueryArgs,
    },
    /// Serve the HTTP API (see the kapellmeister-api crate).
    Serve {
        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:7878")]
        addr: std::net::SocketAddr,
    },
}

#[derive(Args)]
struct QueryArgs {
    /// Result type(s); repeatable. Default: all.
    #[arg(long = "type", value_enum)]
    result_types: Vec<ResultType>,
    /// Pill as `artist:<mbid>` or `work:<mbid>`; repeatable.
    #[arg(long = "pill")]
    pills: Vec<Pill>,
    /// Free-text term (typed text not turned into a pill).
    #[arg(long = "term", id = "term")]
    text: Option<String>,
}

impl From<QueryArgs> for Query {
    fn from(a: QueryArgs) -> Self {
        Query { result_types: a.result_types, pills: a.pills, text: a.text }
    }
}

pub fn run(args: impl IntoIterator<Item = impl Into<OsString> + Clone>) -> Result<()> {
    let cli = Cli::parse_from(args);
    let open = || -> Result<Engine> {
        let db = cli.db.clone().ok_or_else(|| anyhow::anyhow!("no database: pass --db or set KM_DB"))?;
        Engine::open(&db)
    };
    match cli.command {
        Command::Suggest { query, text } => {
            let s = open()?.suggest(&query.into(), &text)?;
            emit(cli.json, &s, |s| {
                s.iter()
                    .enumerate()
                    .map(|(i, s)| format!("{:>3}. {} — {}", i + 1, s.name, kind(&s.pill)))
                    .collect()
            })
        }
        Command::Results { query } => {
            let rows = open()?.results(&query.into())?;
            emit(cli.json, &rows, |rows| {
                rows.iter().enumerate().map(|(i, r)| format!("{:>3}. {}", i + 1, row_line(r))).collect()
            })
        }
        Command::Performance { id } => {
            let p = open()?.performance(&id)?.ok_or_else(|| anyhow::anyhow!("no performance with id {id}"))?;
            emit(cli.json, &p, |p| {
                let recs = p.recordings.iter().map(|r| format!("  {}", r.title));
                let owned = p.owned_on.iter().map(|c| format!("  owned on: {} ({})", c.album, c.track_ranges()));
                recs.chain(owned).collect()
            })
        }
        Command::Album { id } => {
            let a = open()?.album(&id)?.ok_or_else(|| anyhow::anyhow!("no album with id {id}"))?;
            emit(cli.json, &a, |a| {
                a.tracks.iter().map(|t| format!("  {}-{} {}", t.position.disc, t.position.position, t.title)).collect()
            })
        }
        Command::Repl { query } => crate::repl::run(open()?, query.into()),
        Command::Serve { addr } => {
            let db = cli.db.clone().ok_or_else(|| anyhow::anyhow!("no database: pass --db or set KM_DB"))?;
            crate::serve::serve(&db, addr)
        }
    }
}

fn emit<T: Serialize>(json: bool, value: &T, text: impl Fn(&T) -> Vec<String>) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        let lines = text(value);
        if lines.is_empty() {
            println!("(nothing)");
        }
        for l in lines {
            println!("{l}");
        }
    }
    Ok(())
}

fn kind(p: &Pill) -> &'static str {
    match p {
        Pill::Artist(_) => "artist",
        Pill::Work(_) => "work",
    }
}

fn row_line(r: &Row) -> String {
    let year = |y: Option<i32>| y.map_or("?".into(), |y| y.to_string());
    match r {
        Row::Performance(p) => format!(
            "{} — {} — {} — owned on {} album(s)  [{}]",
            p.work,
            p.performers.join(" / "),
            year(p.year),
            p.owned_on.len(),
            p.id
        ),
        Row::Album(a) => format!(
            "{} — {} — {}{}  [{}]",
            a.title,
            a.artist,
            year(a.year),
            a.owned_via.as_ref().map_or(String::new(), |v| format!(" — via {v}")),
            a.id
        ),
        Row::Work(w) => format!("{} — {}  [{}]", w.title, w.composer, w.id),
    }
}
