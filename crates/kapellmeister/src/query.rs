//! The query engine: stateless requests in, complete results out (see the
//! search model in docs/reference/search.md). Only the HTTP API (`serve`) calls it: every
//! client goes through the API (D27). The request/response types live in the
//! `kapellmeister-api` crate.
//!
//! Results and suggestions run on the `path` bridge table (D15): a result
//! matches a pill iff a qualifying path leads to it from the pill's entity, a
//! free-text word iff one does from an entity with a matching name (D29), and
//! suggestions are the entities with a path to a matching result, so picking
//! one always leaves a result.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use crate::grouping::{self, Matches};
use crate::project;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params_from_iter};

pub use kapellmeister_api::{
    AlbumDetail, AlbumRef, AlbumRow, ArtistDetail, ArtistRef, Credit, Entity, OwnedCopy, PerformanceDetail, PerformanceRecording,
    PerformanceRow, Pill, Query, Results, Role, Suggestion, Track, TrackPosition, WorkDetail, WorkRow,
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

    /// SQL common table expressions with their parameters: `w0`, `w1`, …
    /// `(kind, id)`, the entities with a name matching each of the free
    /// `words` (folded, see [`project::words`]), and `m(kind, id)`, the results
    /// matching the pills and all words. Callers write
    /// `WITH {ctes} SELECT … FROM m`.
    fn matching<S: AsRef<str>>(pills: &[Pill], words: &[S]) -> (String, Vec<String>) {
        let mut ctes = String::new();
        let mut params = vec![];
        for (i, w) in words.iter().enumerate() {
            ctes.push_str(&format!(
                "w{i}(kind, id) AS (SELECT DISTINCT entity_kind, entity_id FROM name_fts WHERE name_fts MATCH ?), "
            ));
            params.push(project::fts_query(&[w]));
        }
        let mut sql = String::from("SELECT r.kind, r.id FROM result r WHERE true");
        for pill in pills {
            let (kind, id) = pill.parts();
            sql.push_str(
                " AND EXISTS (SELECT 1 FROM path a WHERE a.result_kind = r.kind AND a.result_id = r.id
                  AND a.term_kind = ? AND a.term_id = ?)",
            );
            params.push(kind.to_string());
            params.push(id.to_string());
        }
        for i in 0..words.len() {
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM path a JOIN w{i} h ON h.kind = a.term_kind AND h.id = a.term_id
                               WHERE a.result_kind = r.kind AND a.result_id = r.id)"
            ));
        }
        (format!("{ctes}m(kind, id) AS ({sql})"), params)
    }

    /// Display name of an entity of the table `artist` or `work`, if it exists.
    fn display_name(&self, table: &str, id: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(&format!("SELECT display_name FROM {table} WHERE id = ?1"), [id], |r| r.get(0))
            .optional()?)
    }

    pub fn artist(&self, id: &str) -> Result<Option<ArtistDetail>> {
        let name = self.display_name("artist", id)?;
        Ok(name.map(|name| ArtistDetail { id: id.to_string(), name }))
    }

    pub fn work(&self, id: &str) -> Result<Option<WorkDetail>> {
        let name = self.display_name("work", id)?;
        Ok(name.map(|name| WorkDetail { id: id.to_string(), name }))
    }

    /// Suggestion list completing the trailing words of the query's text:
    /// entities matching the last k words together, consistent with the
    /// pills and the other words, for k from all words down to 1; an entity
    /// is listed once, for its largest k.
    pub fn suggest(&self, query: &Query) -> Result<Vec<Suggestion>> {
        let text = query.text.as_deref().unwrap_or("");
        let words = project::words(text);
        let folded: Vec<&str> = words.iter().map(|(_, w)| w.as_str()).collect();
        let mut out: Vec<Suggestion> = vec![];
        for k in (1..=words.len()).rev() {
            let split = words.len() - k;
            let (ctes, mut params) = Self::matching(&query.pills, &folded[..split]);
            let sql = format!(
                "WITH {ctes},
                      hit(kind, id) AS (SELECT DISTINCT entity_kind, entity_id FROM name_fts WHERE name_fts MATCH ?)
                 SELECT a.term_kind, a.term_id, count(*) AS n,
                        coalesce((SELECT display_name FROM artist WHERE id = a.term_id AND a.term_kind = 'artist'),
                                 (SELECT display_name FROM work WHERE id = a.term_id AND a.term_kind = 'work'),
                                 (SELECT title FROM album WHERE id = a.term_id AND a.term_kind = 'album')) AS name,
                        -- Side-only matches rank below main credits (D32): an
                        -- artist matches as main if it has a non-side credit on
                        -- the result, or on a performance of the album.
                        max(a.term_kind <> 'artist'
                            OR EXISTS (SELECT 1 FROM credit c
                                        WHERE c.subject_kind = m.kind AND c.subject_id = m.id
                                          AND c.artist = a.term_id AND c.role <> 'side')
                            OR (m.kind = 'album' AND EXISTS (
                                  SELECT 1 FROM release rl
                                    JOIN track t ON t.release = rl.id
                                    JOIN performance_recording pr ON pr.recording = t.recording
                                    JOIN credit c ON c.subject_kind = 'performance' AND c.subject_id = pr.performance
                                   WHERE rl.album = m.id AND c.artist = a.term_id AND c.role <> 'side'))) AS main
                   FROM m JOIN path a ON a.result_kind = m.kind AND a.result_id = m.id
                   JOIN hit h ON h.kind = a.term_kind AND h.id = a.term_id
                  WHERE a.term_kind <> 'performance'
                  GROUP BY a.term_kind, a.term_id
                  ORDER BY main DESC, n DESC, name"
            );
            params.push(project::fts_query(&folded[split..]));
            let remaining_text = text[..words[split].0].trim_end_matches(|c: char| !c.is_alphanumeric()).to_string();
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map(params_from_iter(&params), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(3)?))
            })?;
            for row in rows {
                let (kind, id, name) = row?;
                let pill = match kind.as_str() {
                    "artist" => Pill::Artist(id.clone()),
                    "work" => Pill::Work(id.clone()),
                    _ => Pill::Album(id.clone()),
                };
                if query.pills.contains(&pill) || out.iter().any(|s| s.entity.pill() == pill) {
                    continue;
                }
                let entity = match pill {
                    Pill::Artist(_) => Entity::Artist(ArtistRef { id, name }),
                    Pill::Work(_) => Entity::Work(WorkRow { composers: self.work_composers(&id)?, id, title: name }),
                    Pill::Album(_) => Entity::Album(self.album_row(&id)?),
                };
                out.push(Suggestion { entity, remaining_text: remaining_text.clone() });
            }
        }
        Ok(out)
    }

    /// The results of the query.
    pub fn results(&self, query: &Query) -> Result<Results> {
        let words: Vec<String> =
            project::words(query.text.as_deref().unwrap_or("")).into_iter().map(|(_, w)| w).collect();
        let (ctes, params) = Self::matching(&query.pills, &words);
        let mut stmt = self.conn.prepare(&format!("WITH {ctes} SELECT kind, id FROM m"))?;
        let ids: Vec<(String, String)> = stmt
            .query_map(params_from_iter(&params), |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut via = self.borrowed_via(&query.pills, &words)?;
        let mut m = Matches { performances: vec![], albums: vec![], album_rows: HashMap::new() };
        for (kind, id) in ids {
            if kind == "album" {
                m.album_rows.insert(id.clone(), self.album_row(&id)?);
                m.albums.push(self.album_match(id)?);
            } else {
                let p = self.performance_match(&id, via.remove(&id).unwrap_or_default())?;
                for a in &p.albums {
                    if !m.album_rows.contains_key(a) {
                        m.album_rows.insert(a.clone(), self.album_row(a)?);
                    }
                }
                m.performances.push(p);
            }
        }
        Ok(grouping::build(&m, query))
    }

    fn performance_match(&self, id: &str, via: Vec<AlbumRef>) -> Result<grouping::Performance> {
        let (work, recordings): (Option<String>, u32) = self.conn.query_row(
            "SELECT work, (SELECT count(*) FROM performance_recording WHERE performance = p.id) FROM performance p WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let work = work.map(|w| self.work_row(&w)).transpose()?;
        let mut stmt = self.conn.prepare_cached(
            "SELECT term_id FROM path WHERE result_kind = 'performance' AND result_id = ?1 AND term_kind = 'album'",
        )?;
        let albums = stmt.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(grouping::Performance { row: self.performance_row(id)?, work, albums, recordings, via })
    }

    /// The artists an album is grouped under: like its credits (D15), those
    /// of the MB credit who perform on it and those all its performances are
    /// grouped under. The MB credit does not tell who is a composer.
    fn album_match(&self, id: String) -> Result<grouping::Album> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT result_id FROM path WHERE term_kind = 'album' AND term_id = ?1 AND result_kind = 'performance'",
        )?;
        let performances: Vec<PerformanceRow> = stmt
            .query_map([&id], |r| r.get::<_, String>(0))?
            .map(|p| self.performance_row(&p?))
            .collect::<Result<_>>()?;
        let mut stmt = self.conn.prepare_cached(
            "SELECT a.id, a.display_name FROM credit c JOIN artist a ON a.id = c.artist
              WHERE c.subject_kind = 'album' AND c.subject_id = ?1 ORDER BY c.rowid",
        )?;
        let credited: Vec<ArtistRef> = stmt
            .query_map([&id], |r| Ok(ArtistRef { id: r.get(0)?, name: r.get(1)? }))?
            .collect::<rusqlite::Result<_>>()?;
        let composers =
            shared(performances.iter().map(|p| p.composers().into_iter().cloned().collect()).collect());
        let per_performance: Vec<Vec<ArtistRef>> = performances.iter().map(grouping::performers).collect();
        let writers: Vec<&ArtistRef> =
            performances.iter().flat_map(|p| p.artists(&[Role::Composer, Role::Lyricist])).collect();
        let performs = |a: &ArtistRef| per_performance.iter().flatten().any(|p| p == a);
        let mut performers: Vec<ArtistRef> =
            credited.iter().filter(|a| performs(a) || !writers.contains(a)).cloned().collect();
        if performers.is_empty() {
            performers = credited;
        }
        for a in shared(per_performance) {
            if !performers.contains(&a) {
                performers.push(a);
            }
        }
        Ok(grouping::Album { id, composers, performers })
    }

    /// The matching performances that borrow (D41): for some word, all
    /// qualifying paths come from albums. With these albums.
    fn borrowed_via<S: AsRef<str>>(&self, pills: &[Pill], words: &[S]) -> Result<HashMap<String, Vec<AlbumRef>>> {
        let mut out: HashMap<String, Vec<AlbumRef>> = HashMap::new();
        if words.is_empty() {
            return Ok(out);
        }
        let (ctes, params) = Self::matching(pills, words);
        let borrowed: Vec<String> = (0..words.len())
            .map(|i| {
                format!(
                    "SELECT m.id, al.id, al.title
                       FROM m JOIN path a ON a.result_kind = m.kind AND a.result_id = m.id AND a.term_kind = 'album'
                       JOIN w{i} h ON h.kind = 'album' AND h.id = a.term_id
                       JOIN album al ON al.id = a.term_id
                      WHERE m.kind = 'performance'
                        AND NOT EXISTS (SELECT 1 FROM path b JOIN w{i} g ON g.kind = b.term_kind AND g.id = b.term_id
                                         WHERE b.result_kind = m.kind AND b.result_id = m.id AND b.term_kind <> 'album')"
                )
            })
            .collect();
        let sql = format!("WITH {ctes} {} ORDER BY 3, 2", borrowed.join(" UNION "));
        let mut stmt = self.conn.prepare(&sql)?;
        for row in stmt.query_map(params_from_iter(&params), |r| {
            Ok((r.get::<_, String>(0)?, AlbumRef { id: r.get(1)?, title: r.get(2)? }))
        })? {
            let (performance, album) = row?;
            out.entry(performance).or_default().push(album);
        }
        Ok(out)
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
        Ok(self.conn.query_row(
            "SELECT title, artist_credit, year,
                    (SELECT count(*) FROM path WHERE term_kind = 'album' AND term_id = ?1 AND result_kind = 'performance')
               FROM album WHERE id = ?1",
            [id],
            |r| {
                Ok(AlbumRow {
                    id: id.to_string(),
                    title: r.get(0)?,
                    artist: r.get(1)?,
                    year: r.get(2)?,
                    performances: r.get(3)?,
                    owned_via: None,
                })
            },
        )?)
    }

    fn work_row(&self, id: &str) -> Result<WorkRow> {
        let title = self.display_name("work", id)?.with_context(|| format!("no work {id}"))?;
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

/// The artists common to all `lists`; none if there are no lists.
fn shared(mut lists: Vec<Vec<ArtistRef>>) -> Vec<ArtistRef> {
    let Some(mut first) = lists.pop() else { return vec![] };
    first.retain(|a| lists.iter().all(|l| l.contains(a)));
    first
}
