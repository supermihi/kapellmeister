//! The query engine: stateless requests in, complete results out (see the
//! search model in docs/mvp.md). The CLI, tests and a later HTTP API are thin
//! adapters over this module.
//!
//! Iteration 0: stub. All requests return empty results.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum ResultType {
    Performance,
    Album,
    Work,
}

/// A constraint in the selection state. Identified by MBID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "id", rename_all = "lowercase")]
pub enum Pill {
    Artist(String),
    Work(String),
}

impl FromStr for Pill {
    type Err = anyhow::Error;

    /// `artist:<mbid>` or `work:<mbid>`.
    fn from_str(s: &str) -> Result<Self> {
        match s.split_once(':') {
            Some(("artist", id)) => Ok(Pill::Artist(id.to_string())),
            Some(("work", id)) => Ok(Pill::Work(id.to_string())),
            _ => bail!("pill must be `artist:<mbid>` or `work:<mbid>`, got `{s}`"),
        }
    }
}

impl fmt::Display for Pill {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Pill::Artist(id) => write!(f, "artist:{id}"),
            Pill::Work(id) => write!(f, "work:{id}"),
        }
    }
}

/// The selection state: everything a request needs.
#[derive(Debug, Clone, Default)]
pub struct Query {
    /// Empty means all result types.
    pub result_types: Vec<ResultType>,
    pub pills: Vec<Pill>,
    /// Free-text term (text not turned into a pill).
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub pill: Pill,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Row {
    Performance(PerformanceRow),
    Album(AlbumRow),
    Work(WorkRow),
}

#[derive(Debug, Clone, Serialize)]
pub struct PerformanceRow {
    pub id: String,
    pub work: String,
    /// Key performers (soloist / conductor / ensemble), display names.
    pub performers: Vec<String>,
    pub year: Option<i32>,
    pub length_ms: Option<i64>,
    /// Titles of the albums the performance is owned on.
    pub owned_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlbumRow {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<i32>,
    /// Set when the album is owned only as part of a box set.
    pub owned_via: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkRow {
    pub id: String,
    pub title: String,
    pub composer: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Expansion {
    pub tracks: Vec<ExpandedTrack>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExpandedTrack {
    pub title: String,
    pub album: String,
    pub disc: i32,
    pub position: i32,
    pub length_ms: Option<i64>,
}

pub struct Engine {
    #[allow(dead_code)]
    conn: Connection,
}

impl Engine {
    pub fn open(db_path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .with_context(|| format!("opening {}", db_path.display()))?;
        Ok(Self { conn })
    }

    /// Suggestion list for `text`, consistent with the query's pills.
    pub fn suggest(&self, _query: &Query, _text: &str) -> Result<Vec<Suggestion>> {
        Ok(vec![])
    }

    /// Result list for the query.
    pub fn results(&self, _query: &Query) -> Result<Vec<Row>> {
        Ok(vec![])
    }

    /// Row expander: the tracks behind a result row (`Row` id).
    pub fn expand(&self, row_id: &str) -> Result<Expansion> {
        bail!("no such row: {row_id}")
    }
}
