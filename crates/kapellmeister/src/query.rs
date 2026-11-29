//! The query engine: stateless requests in, complete results out (see the
//! search model in docs/mvp.md). The CLI, tests and a later HTTP API are thin
//! adapters over this module.
//!
//! Results and suggestions run on the `about` bridge table: a result matches
//! a pill iff it is entirely about it (rule 2), and suggestions are pill
//! entities that co-occur with a matching result (rule 6, by construction).

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params_from_iter};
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

/// What the row expander shows.
#[derive(Debug, Clone, Serialize)]
pub struct Expansion {
    /// The row's children: a performance's recordings (once each, however
    /// many copies are owned), or an album's tracklist.
    pub items: Vec<ExpandedItem>,
    /// Performances only: the albums they are owned on, with track positions.
    pub owned_on: Vec<OwnedCopy>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExpandedItem {
    /// For a recording: its work's name without the performance's work
    /// name ("I. Allegro ma non tanto"); for a track: as printed on the album.
    pub title: String,
    pub length_ms: Option<i64>,
    /// Album tracks only.
    pub position: Option<TrackPosition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TrackPosition {
    pub disc: i32,
    pub position: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnedCopy {
    pub album: String,
    pub tracks: Vec<TrackPosition>,
}

impl OwnedCopy {
    /// Track positions as consecutive ranges per disc: "5-2–4, 6-1".
    pub fn track_ranges(&self) -> String {
        let mut ranges: Vec<(i32, i32, i32)> = vec![];
        for t in &self.tracks {
            match ranges.last_mut() {
                Some((disc, _, end)) if *disc == t.disc && *end + 1 == t.position => *end = t.position,
                _ => ranges.push((t.disc, t.position, t.position)),
            }
        }
        ranges
            .iter()
            .map(|(d, a, b)| if a == b { format!("{d}-{a}") } else { format!("{d}-{a}–{b}") })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

pub struct Engine {
    conn: Connection,
}

impl ResultType {
    fn as_str(self) -> &'static str {
        match self {
            ResultType::Performance => "performance",
            ResultType::Album => "album",
            ResultType::Work => "work",
        }
    }
}

impl Pill {
    fn parts(&self) -> (&'static str, &str) {
        match self {
            Pill::Artist(id) => ("artist", id),
            Pill::Work(id) => ("work", id),
        }
    }
}

/// How many performers a performance row shows (D16).
const MAX_PERFORMERS: usize = 4;

impl Engine {
    pub fn open(db_path: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .with_context(|| format!("opening {}", db_path.display()))?;
        Ok(Self { conn })
    }

    /// SQL selecting `(kind, id)` of all results matching the query's result
    /// types and pills, with its parameters.
    fn matching(query: &Query) -> (String, Vec<String>) {
        let types: Vec<ResultType> = if query.result_types.is_empty() {
            vec![ResultType::Performance, ResultType::Album, ResultType::Work]
        } else {
            query.result_types.clone()
        };
        let types: Vec<String> = types.iter().map(|t| format!("'{}'", t.as_str())).collect();
        let mut sql = format!("SELECT r.kind, r.id FROM result r WHERE r.kind IN ({})", types.join(", "));
        let mut params = vec![];
        for pill in &query.pills {
            let (kind, id) = pill.parts();
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM about a WHERE a.result_kind = r.kind AND a.result_id = r.id
                  AND a.pill_kind = ? AND a.pill_id = ?)",
            );
            params.push(kind.to_string());
            params.push(id.to_string());
        }
        (sql, params)
    }

    /// Display name of a pill's entity, if it exists.
    pub fn pill_name(&self, pill: &Pill) -> Result<Option<String>> {
        let (kind, id) = pill.parts();
        Ok(self
            .conn
            .query_row(&format!("SELECT display_name FROM {kind} WHERE id = ?1"), [id], |r| r.get(0))
            .optional()?)
    }

    /// Suggestion list for `text`, consistent with the query's pills.
    pub fn suggest(&self, query: &Query, text: &str) -> Result<Vec<Suggestion>> {
        let Some(fts) = crate::project::fts_query(text) else { return Ok(vec![]) };
        let (matching, mut params) = Self::matching(query);
        let sql = format!(
            "WITH m(kind, id) AS ({matching}),
                  hit(kind, id) AS (SELECT DISTINCT entity_kind, entity_id FROM name_fts WHERE name_fts MATCH ?)
             SELECT a.pill_kind, a.pill_id, count(*) AS n,
                    coalesce((SELECT display_name FROM artist WHERE id = a.pill_id AND a.pill_kind = 'artist'),
                             (SELECT display_name FROM work WHERE id = a.pill_id AND a.pill_kind = 'work')) AS name
               FROM m JOIN about a ON a.result_kind = m.kind AND a.result_id = m.id
               JOIN hit h ON h.kind = a.pill_kind AND h.id = a.pill_id
              GROUP BY a.pill_kind, a.pill_id
              ORDER BY n DESC, name"
        );
        params.push(fts);
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(&params), |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(3)?))
        })?;
        let mut out = vec![];
        for row in rows {
            let (kind, id, name) = row?;
            let pill = if kind == "artist" { Pill::Artist(id) } else { Pill::Work(id) };
            if !query.pills.contains(&pill) {
                out.push(Suggestion { pill, name });
            }
        }
        Ok(out)
    }

    /// Result list for the query.
    pub fn results(&self, query: &Query) -> Result<Vec<Row>> {
        let (matching, params) = Self::matching(query);
        let mut stmt = self.conn.prepare(&matching)?;
        let ids: Vec<(String, String)> = stmt
            .query_map(params_from_iter(&params), |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut perfs = vec![];
        let mut albums = vec![];
        let mut works = vec![];
        for (kind, id) in ids {
            match kind.as_str() {
                "performance" => perfs.push(self.performance_row(&id)?),
                "album" => albums.push(self.album_row(&id)?),
                _ => works.push(self.work_row(&id)?),
            }
        }
        perfs.sort_by(|a, b| (&a.work, a.year, &a.performers).cmp(&(&b.work, b.year, &b.performers)));
        albums.sort_by(|a, b| (&a.artist, a.year, &a.title).cmp(&(&b.artist, b.year, &b.title)));
        works.sort_by(|a, b| (&a.composer, &a.title).cmp(&(&b.composer, &b.title)));
        let mut rows: Vec<Row> = perfs
            .into_iter()
            .map(Row::Performance)
            .chain(albums.into_iter().map(Row::Album))
            .chain(works.into_iter().map(Row::Work))
            .collect();
        if let Some(term) = query.text.as_deref().map(crate::project::fold) {
            rows.retain(|r| crate::project::fold(&row_text(r)).contains(&term));
        }
        Ok(rows)
    }

    fn performance_row(&self, id: &str) -> Result<PerformanceRow> {
        let (work, year, length_ms): (Option<String>, Option<i32>, Option<i64>) = self.conn.query_row(
            "SELECT coalesce(w.display_name,
                             (SELECT rec.name FROM performance_recording pr JOIN recording rec ON rec.id = pr.recording
                               WHERE pr.performance = p.id ORDER BY pr.ord LIMIT 1)),
                    p.year, p.length_ms
               FROM performance p LEFT JOIN work w ON w.id = p.work WHERE p.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT c.role, a.display_name FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'performance' AND c.subject_id = ?1 ORDER BY c.rowid",
        )?;
        let credits: Vec<(String, String)> =
            stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        let names = |roles: &[&str]| -> Vec<String> {
            let mut out: Vec<String> = vec![];
            for role in roles {
                for (r, n) in &credits {
                    if r == role && !out.contains(n) {
                        out.push(n.clone());
                    }
                }
            }
            out
        };
        // Key performers (D16): soloist, conductor, ensemble; else the
        // artist credit; else whoever performs.
        let mut performers = names(&["soloist", "conductor", "ensemble"]);
        if performers.is_empty() {
            performers = names(&["credited"]);
        }
        if performers.is_empty() {
            performers = names(&["performer"]);
        }
        performers.truncate(MAX_PERFORMERS);
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT al.title FROM performance_recording pr
               JOIN track t ON t.recording = pr.recording
               JOIN release rl ON rl.id = t.release
               JOIN album al ON al.id = rl.album
              WHERE pr.performance = ?1 ORDER BY al.title",
        )?;
        let owned_on = stmt.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(PerformanceRow {
            id: id.to_string(),
            work: work.unwrap_or_default(),
            performers,
            year,
            length_ms,
            owned_on,
        })
    }

    fn album_row(&self, id: &str) -> Result<AlbumRow> {
        Ok(self.conn.query_row("SELECT title, artist_credit, year FROM album WHERE id = ?1", [id], |r| {
            Ok(AlbumRow { id: id.to_string(), title: r.get(0)?, artist: r.get(1)?, year: r.get(2)?, owned_via: None })
        })?)
    }

    fn work_row(&self, id: &str) -> Result<WorkRow> {
        let title: String = self.conn.query_row("SELECT display_name FROM work WHERE id = ?1", [id], |r| r.get(0))?;
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT a.display_name FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'work' AND c.subject_id = ?1 AND c.role = 'composer' ORDER BY c.rowid",
        )?;
        let composers: Vec<String> = stmt.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(WorkRow { id: id.to_string(), title, composer: composers.join(", ") })
    }

    /// Row expander: the children behind a result row (`Row` id).
    pub fn expand(&self, row_id: &str) -> Result<Expansion> {
        let work: Option<Option<String>> = self
            .conn
            .query_row("SELECT work FROM performance WHERE id = ?1", [row_id], |r| r.get(0))
            .optional()?;
        if let Some(work) = work {
            return self.expand_performance(row_id, work.as_deref());
        }
        let is_album = self
            .conn
            .query_row("SELECT 1 FROM album WHERE id = ?1", [row_id], |_| Ok(()))
            .optional()?
            .is_some();
        if !is_album {
            bail!("no such row: {row_id}");
        }
        // The tracklist of one owned product: the earliest (D10).
        let mut stmt = self.conn.prepare(
            "SELECT t.title, t.length_ms, t.disc, t.position FROM track t
              WHERE t.release = (SELECT id FROM release WHERE album = ?1 ORDER BY date IS NULL, date, id LIMIT 1)
              ORDER BY t.disc, t.position",
        )?;
        let items = stmt
            .query_map([row_id], |r| {
                Ok(ExpandedItem {
                    title: r.get(0)?,
                    length_ms: r.get(1)?,
                    position: Some(TrackPosition { disc: r.get(2)?, position: r.get(3)? }),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Expansion { items, owned_on: vec![] })
    }

    /// A performance's recordings once each, titled by their works (album
    /// independent), plus where they are owned.
    fn expand_performance(&self, id: &str, work: Option<&str>) -> Result<Expansion> {
        // Every name of the performance's work, to strip from movement titles.
        let mut root_names: Vec<String> = vec![];
        if let Some(work) = work {
            let mut stmt = self.conn.prepare(
                "SELECT display_name FROM work WHERE id = ?1
                 UNION SELECT name FROM name WHERE entity_kind = 'work' AND entity_id = ?1",
            )?;
            root_names = stmt.query_map([work], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        }
        let mut recs = self.conn.prepare(
            "SELECT rec.id, rec.name, rec.length_ms FROM performance_recording pr
               JOIN recording rec ON rec.id = pr.recording
              WHERE pr.performance = ?1 ORDER BY pr.ord",
        )?;
        let recs: Vec<(String, String, Option<i64>)> =
            recs.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut works = self.conn.prepare(
            "SELECT w.display_name FROM recording_work rw JOIN work w ON w.id = rw.work
              WHERE rw.recording = ?1 ORDER BY w.display_name",
        )?;
        let mut items = vec![];
        for (rec, name, length_ms) in recs {
            let titles: Vec<String> = works
                .query_map([&rec], |r| r.get::<_, String>(0))?
                .map(|t| t.map(|t| strip_work_name(&t, &root_names)))
                .collect::<rusqlite::Result<_>>()?;
            let title = if titles.is_empty() { strip_work_name(&name, &root_names) } else { titles.join(" / ") };
            items.push(ExpandedItem { title, length_ms, position: None });
        }

        let mut stmt = self.conn.prepare(
            "SELECT al.title, t.disc, t.position FROM performance_recording pr
               JOIN track t ON t.recording = pr.recording
               JOIN release rl ON rl.id = t.release
               JOIN album al ON al.id = rl.album
              WHERE pr.performance = ?1
              ORDER BY al.title, rl.id, t.disc, t.position",
        )?;
        let mut owned_on: Vec<OwnedCopy> = vec![];
        for row in stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))? {
            let (album, disc, position) = row?;
            let pos = TrackPosition { disc, position };
            match owned_on.last_mut() {
                Some(c) if c.album == album => c.tracks.push(pos),
                _ => owned_on.push(OwnedCopy { album, tracks: vec![pos] }),
            }
        }
        Ok(Expansion { items, owned_on })
    }
}

/// `title` without a leading name of the parent work: "Piano Concerto no. 3
/// in D minor, op. 30: I. Allegro ma non tanto" → "I. Allegro ma non tanto".
/// Case-insensitive; the longest matching name wins; only at a word boundary.
fn strip_work_name(title: &str, parent_names: &[String]) -> String {
    let lower = title.to_lowercase();
    let best = parent_names
        .iter()
        .filter(|n| !n.is_empty() && lower.starts_with(&n.to_lowercase()))
        .max_by_key(|n| n.chars().count());
    if let Some(n) = best {
        let rest: String = title.chars().skip(n.chars().count()).collect();
        if rest.chars().next().is_some_and(|c| !c.is_alphanumeric()) {
            let rest = rest.trim_start_matches(|c: char| matches!(c, ':' | ',' | '-' | '–' | '—') || c.is_whitespace());
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    title.to_string()
}

/// The text a free-text term is matched against.
fn row_text(r: &Row) -> String {
    match r {
        Row::Performance(p) => format!("{} {} {}", p.work, p.performers.join(" "), p.owned_on.join(" ")),
        Row::Album(a) => format!("{} {}", a.title, a.artist),
        Row::Work(w) => format!("{} {}", w.title, w.composer),
    }
}

