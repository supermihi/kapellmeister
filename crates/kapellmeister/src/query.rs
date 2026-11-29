//! The query engine: stateless requests in, complete results out (see the
//! search model in docs/mvp.md). Only the HTTP API (`serve`) calls it: every
//! client goes through the API (D27). The request/response types live in the
//! `kapellmeister-api` crate.
//!
//! Results and suggestions run on the `about` bridge table: a result matches
//! a pill iff it is entirely about it (rule 2), and suggestions are pill
//! entities that co-occur with a matching result (rule 6, by construction).

use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params_from_iter};

pub use kapellmeister_api::{
    AlbumDetail, AlbumRow, ArtistDetail, ArtistRef, Credit, Role, OwnedCopy, PerformanceDetail, PerformanceRecording, PerformanceRow, Pill, Query,
    ResultType, Row, Suggestion, Track, TrackPosition, WorkDetail, WorkRow,
};

pub struct Engine {
    conn: Connection,
}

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
            ResultType::ALL.to_vec()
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
    fn pill_name(&self, pill: &Pill) -> Result<Option<String>> {
        let (kind, id) = pill.parts();
        Ok(self
            .conn
            .query_row(&format!("SELECT display_name FROM {kind} WHERE id = ?1"), [id], |r| r.get(0))
            .optional()?)
    }

    pub fn artist(&self, id: &str) -> Result<Option<ArtistDetail>> {
        let name = self.pill_name(&Pill::Artist(id.to_string()))?;
        Ok(name.map(|name| ArtistDetail { id: id.to_string(), name }))
    }

    pub fn work(&self, id: &str) -> Result<Option<WorkDetail>> {
        let name = self.pill_name(&Pill::Work(id.to_string()))?;
        Ok(name.map(|name| WorkDetail { id: id.to_string(), name }))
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
            let (pill, composers) = if kind == "artist" {
                (Pill::Artist(id), vec![])
            } else {
                let composers = self.work_composers(&id)?;
                (Pill::Work(id), composers)
            };
            if !query.pills.contains(&pill) {
                out.push(Suggestion { pill, name, composers });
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
        let composers = |c: &[&ArtistRef]| c.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        perfs.sort_by_cached_key(|p| (composers(&p.composers()), p.work.clone(), p.year, p.id.clone()));
        albums.sort_by(|a, b| (&a.artist, a.year, &a.title).cmp(&(&b.artist, b.year, &b.title)));
        works.sort_by_cached_key(|w| (composers(&w.composers.iter().collect::<Vec<_>>()), w.title.clone()));
        // Ordered by type: works, performances, albums (mvp.md, *Result list*).
        let mut rows: Vec<Row> = works
            .into_iter()
            .map(Row::Work)
            .chain(perfs.into_iter().map(Row::Performance))
            .chain(albums.into_iter().map(Row::Album))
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
            "SELECT c.role, a.id, a.display_name FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'performance' AND c.subject_id = ?1 ORDER BY c.rowid",
        )?;
        let mut credits: Vec<Credit> = vec![];
        for row in stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))? {
            let (role, id, name) = row?;
            let role: Role = role.parse().map_err(anyhow::Error::msg)?;
            let artist = ArtistRef { id, name };
            if !credits.iter().any(|c| c.role == role && c.artist == artist) {
                credits.push(Credit { artist, role });
            }
        }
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
            credits,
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
        Ok(WorkRow { id: id.to_string(), title, composers: self.work_composers(id)? })
    }

    fn work_composers(&self, id: &str) -> Result<Vec<ArtistRef>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT a.id, a.display_name FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'work' AND c.subject_id = ?1 AND c.role = 'composer'
              GROUP BY a.id ORDER BY min(c.rowid)",
        )?;
        let composers = stmt.query_map([id], |r| Ok(ArtistRef { id: r.get(0)?, name: r.get(1)? }))?;
        Ok(composers.collect::<rusqlite::Result<_>>()?)
    }

    /// The album with id `id`, if any: summary and the tracklist of its
    /// earliest owned product (D10).
    pub fn album(&self, id: &str) -> Result<Option<AlbumDetail>> {
        let exists = self.conn.query_row("SELECT 1 FROM album WHERE id = ?1", [id], |_| Ok(())).optional()?;
        if exists.is_none() {
            return Ok(None);
        }
        let mut stmt = self.conn.prepare(
            "SELECT t.title, t.length_ms, t.disc, t.position FROM track t
              WHERE t.release = (SELECT id FROM release WHERE album = ?1 ORDER BY date IS NULL, date, id LIMIT 1)
              ORDER BY t.disc, t.position",
        )?;
        let tracks = stmt
            .query_map([id], |r| {
                Ok(Track {
                    title: r.get(0)?,
                    length_ms: r.get(1)?,
                    position: TrackPosition { disc: r.get(2)?, position: r.get(3)? },
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(AlbumDetail { summary: self.album_row(id)?, tracks }))
    }

    /// The performance with id `id`, if any: summary, its recordings once
    /// each, titled by their works as seen from the performance's work (D21),
    /// and where they are owned.
    pub fn performance(&self, id: &str) -> Result<Option<PerformanceDetail>> {
        let work: Option<Option<String>> = self
            .conn
            .query_row("SELECT work FROM performance WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        let Some(work) = work else { return Ok(None) };
        let mut recs = self.conn.prepare(
            "SELECT rec.id, rec.name, rec.length_ms FROM performance_recording pr
               JOIN recording rec ON rec.id = pr.recording
              WHERE pr.performance = ?1 ORDER BY pr.ord",
        )?;
        let recs: Vec<(String, String, Option<i64>)> =
            recs.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<rusqlite::Result<_>>()?;
        let mut works = self.conn.prepare(
            "SELECT coalesce(c.relative_name, w.display_name) AS title
               FROM recording_work rw
               JOIN work w ON w.id = rw.work
               LEFT JOIN work_closure c ON c.ancestor = ?2 AND c.descendant = rw.work
              WHERE rw.recording = ?1 ORDER BY title",
        )?;
        let mut recordings = vec![];
        for (rec, name, length_ms) in recs {
            let titles: Vec<String> =
                works.query_map((&rec, &work), |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
            let title = if titles.is_empty() { name } else { titles.join(" / ") };
            recordings.push(PerformanceRecording { title, length_ms });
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
        Ok(Some(PerformanceDetail { summary: self.performance_row(id)?, recordings, owned_on }))
    }
}

/// The text a free-text term is matched against.
fn row_text(r: &Row) -> String {
    match r {
        Row::Performance(p) => {
            let artists: Vec<&str> = p.credits.iter().map(|c| c.artist.name.as_str()).collect();
            format!("{} {} {}", p.work, artists.join(" "), p.owned_on.join(" "))
        }
        Row::Album(a) => format!("{} {}", a.title, a.artist),
        Row::Work(w) => {
            let composers: Vec<&str> = w.composers.iter().map(|a| a.name.as_str()).collect();
            format!("{} {}", w.title, composers.join(" "))
        }
    }
}

