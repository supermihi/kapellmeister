//! `km`: stateless batch CLI over the HTTP API (D27). Every call carries the
//! full selection state (`--pill`, `--text`, `--group`, `--hide-indirect`), so multi-step
//! walkthroughs are a sequence of self-contained calls. `km repl` is the
//! session-stateful alternative for walking through by hand.
//!
//! Without `--server`, each call serves `--db` / `KM_DB` in-process on a
//! random port ([`crate::serve::connect`]): still real HTTP, no running
//! `km serve` needed.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use serde::Serialize;

use kapellmeister_api::client::Client;
use kapellmeister_api::outline::{Item, Line};
use kapellmeister_api::{Entity, GroupKey, Pill, Query, Row, names};

#[derive(Parser)]
#[command(name = "km", about = "Kapellmeister query CLI")]
pub struct Cli {
    /// Kapellmeister database, served in-process unless --server is given.
    #[arg(long, env = "KM_DB", global = true)]
    db: Option<PathBuf>,
    /// Base URL of a running `km serve` to use instead of --db,
    /// e.g. http://127.0.0.1:7878.
    #[arg(long, global = true)]
    server: Option<String>,
    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Suggestion list completing the trailing words of the typed text,
    /// consistent with the current pills and the other words.
    Suggest {
        #[command(flatten)]
        query: QueryArgs,
        /// The search field's text (instead of --text).
        #[arg(conflicts_with = "text")]
        typed: Option<String>,
    },
    /// Result list for the current pills and free text.
    Results {
        #[command(flatten)]
        query: QueryArgs,
    },
    /// A performance by id: its recordings and the albums it is owned on.
    Performance { id: String },
    /// An album by id: its tracklist.
    Album { id: String },
    /// An artist by MBID: its display name.
    Artist { id: String },
    /// A work by MBID: its display name.
    Work { id: String },
    /// Interactive session: pick suggestions and expand rows by number.
    Repl {
        /// Initial selection state.
        #[command(flatten)]
        query: QueryArgs,
    },
    /// Serve the HTTP API on --db (spec: `km openapi`).
    Serve {
        /// Address to listen on.
        #[arg(long, default_value = "127.0.0.1:7878")]
        addr: std::net::SocketAddr,
        /// Directory of a built web frontend to serve as well.
        #[arg(long)]
        web: Option<PathBuf>,
    },
    /// Print the OpenAPI spec of the HTTP API (as committed in
    /// crates/api/openapi.json).
    Openapi,
}

#[derive(Args)]
struct QueryArgs {
    /// Pill as `artist:<mbid>`, `work:<mbid>` or `album:<mbid>`; repeatable.
    #[arg(long = "pill")]
    pills: Vec<Pill>,
    /// The search field's text: words not turned into pills.
    #[arg(long = "text", id = "text")]
    text: Option<String>,
    /// Keys to group results by, outermost first, e.g. `composer,work`.
    #[arg(long = "group", value_delimiter = ',')]
    grouping: Vec<GroupKey>,
    /// Leave out indirect results.
    #[arg(long)]
    hide_indirect: bool,
}

impl From<QueryArgs> for Query {
    fn from(a: QueryArgs) -> Self {
        Query { pills: a.pills, text: a.text, grouping: a.grouping, hide_indirect: a.hide_indirect }
    }
}

pub fn run(args: impl IntoIterator<Item = impl Into<OsString> + Clone>) -> Result<()> {
    let cli = Cli::parse_from(args);
    let db = || cli.db.clone().ok_or_else(|| anyhow::anyhow!("no database: pass --db or set KM_DB"));
    let connect = || -> Result<Client> { crate::serve::connect(cli.server.clone(), cli.db.as_deref()) };
    match cli.command {
        Command::Suggest { query, typed } => {
            let mut query: Query = query.into();
            if typed.is_some() {
                query.text = typed;
            }
            let s = connect()?.suggest(&query)?;
            emit(cli.json, &s, |s| {
                s.iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let by = s.entity.by(&[]);
                        let by = if by.is_empty() { by } else { format!(" ({by})") };
                        let rest = if s.remaining_text.is_empty() { String::new() } else { format!(" + \"{}\"", s.remaining_text) };
                        format!("{:>3}. {}{by} — {}{rest}", i + 1, s.entity.name(), s.entity.pill().parts().0)
                    })
                    .collect()
            })
        }
        Command::Results { query } => {
            let query: Query = query.into();
            let results = connect()?.results(&query)?;
            emit(cli.json, &results, |results| {
                let mut n = 0;
                let lines = results.outline(&query.grouping, |_| true);
                let mut out: Vec<String> = lines
                    .iter()
                    .map(|l| {
                        let indent = "  ".repeat(l.depth);
                        match &l.item {
                            Item::Divider(key) => format!("     {indent}── {}", key.divider(&query.pills)),
                            _ => {
                                n += 1;
                                format!("{n:>3}. {indent}{}", outline_line(l))
                            }
                        }
                    })
                    .collect();
                if results.hidden > 0 {
                    out.push(format!("({} indirect hidden)", results.hidden));
                }
                out
            })
        }
        Command::Performance { id } => {
            let p = connect()?.performance(&id)?;
            emit(cli.json, &p, |p| {
                let side = p.summary.side_performers();
                let side = (!side.is_empty()).then(|| format!("  with: {}", names(&side, ", ")));
                let recs = p.recordings.iter().map(|r| format!("  {}", r.title));
                let owned = p.owned_on.iter().map(|c| format!("  owned on: {} ({})", c.album, c.track_ranges()));
                side.into_iter().chain(recs).chain(owned).collect()
            })
        }
        Command::Album { id } => {
            let a = connect()?.album(&id)?;
            emit(cli.json, &a, |a| {
                a.tracks.iter().map(|t| format!("  {}-{} {}", t.position.disc, t.position.position, t.title)).collect()
            })
        }
        Command::Artist { id } => emit(cli.json, &connect()?.artist(&id)?, |a| vec![a.name.clone()]),
        Command::Work { id } => emit(cli.json, &connect()?.work(&id)?, |w| vec![w.name.clone()]),
        Command::Repl { query } => crate::repl::run(connect()?, query.into()),
        Command::Serve { addr, web } => crate::serve::serve(&db()?, addr, web.as_deref()),
        Command::Openapi => {
            print!("{}", crate::serve::openapi_json());
            Ok(())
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

fn outline_line(l: &Line) -> String {
    match &l.item {
        Item::Divider(_) => String::new(),
        Item::Result(r) => {
            let via = l.via().map_or(String::new(), |v| format!(" — {v}"));
            format!("{}{via}", row_line(&r.row))
        }
        Item::Group(g) => {
            let mut parts = vec![g.key.name().to_string()];
            let year = if let Entity::Album(a) = &g.key { a.year.map(|y| y.to_string()) } else { None };
            parts.extend([g.key.by(&[]), year.unwrap_or_default(), g.note()]);
            if g.indirect {
                parts.push("indirect".into());
            }
            parts.retain(|p| !p.is_empty());
            format!("{}  [{}]", parts.join(" — "), g.key.pill())
        }
    }
}

fn row_line(r: &Row) -> String {
    let year = |y: Option<i32>| y.map_or("?".into(), |y| y.to_string());
    match r {
        Row::Performance(p) => format!(
            "{} — {}{} — {} — owned on {} album(s)  [{}]",
            p.title(&[]),
            names(&p.performers(), " / "),
            match p.side_performers().len() {
                0 => String::new(),
                n => format!(" +{n}"),
            },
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
    }
}
