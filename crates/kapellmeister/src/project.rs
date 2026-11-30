//! Ingestion stage 2: project a [`Snapshot`] into Kapellmeister's own model,
//! stored in SQLite. Deterministic: same snapshot + settings ⇒ same database.
//!
//! Layers (see `schema.sql` and docs/reference/data-model.md):
//! - source: artists, works, albums/releases/tracks, recordings, close to MB
//! - derived: work closure, performances, credits
//! - query bridge: `about`, which result is entirely about which pill entity

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::{Connection, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::mb::{self, SPECIAL_ARTISTS};
use crate::snapshot::{KINDS, Snapshot};

/// Projection parameters that are user preferences rather than data.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Ranked alias locales for names, e.g. `["de", "en"]`.
    #[serde(default)]
    pub languages: Vec<String>,
}

#[derive(Debug)]
pub struct Stats {
    pub owned_releases: usize,
    pub snapshot_entities: usize,
    pub performances: usize,
    pub albums: usize,
}

pub use kapellmeister_api::Role;

/// Lowercases and folds the letters that FTS5's `remove_diacritics` cannot
/// (they have no Unicode decomposition). Applied identically to indexed names
/// and typed text (D17).
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ł' => out.push('l'),
            'ß' => out.push_str("ss"),
            'ø' => out.push('o'),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            'đ' | 'ð' => out.push('d'),
            'þ' => out.push_str("th"),
            'ı' => out.push('i'),
            c => out.push(c),
        }
    }
    out
}

/// The words of typed text (search model rule 8): maximal runs of
/// alphanumeric characters, as `(byte offset in text, folded word)`.
pub fn words(text: &str) -> Vec<(usize, String)> {
    let mut out = vec![];
    let mut start = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, fold(&text[s..i])));
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// FTS5 query matching names in which every one of `words` (folded, see
/// [`words`]) starts a word, in any order. A word of digits only must be a
/// whole word (`3` matches "No. 3", not "Op. 30").
pub fn fts_query<S: AsRef<str>>(words: &[S]) -> String {
    words
        .iter()
        .map(|w| {
            let w = w.as_ref();
            if w.chars().all(|c| c.is_ascii_digit()) { format!("\"{w}\"") } else { format!("\"{w}\"*") }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn project(snapshot: &Snapshot, settings: &Settings, db_path: &Path) -> Result<Stats> {
    let manifest = snapshot.manifest()?;
    let mut snapshot_entities = 0;
    for kind in KINDS {
        snapshot_entities += snapshot.entities(kind)?.len();
    }
    let src = Source::load(snapshot)?;

    if db_path.exists() {
        fs::remove_file(db_path).with_context(|| format!("removing {}", db_path.display()))?;
    }
    if let Some(dir) = db_path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut conn = Connection::open(db_path)?;
    conn.execute_batch(include_str!("schema.sql"))?;
    let tx = conn.transaction()?;
    {
        let mut put = tx.prepare("INSERT INTO meta (key, value) VALUES (?1, ?2)")?;
        put.execute(("schema", "iteration-1.2"))?;
        put.execute(("settings", serde_json::to_string(settings)?))?;
        put.execute(("snapshot_manifest", serde_json::to_string(&manifest)?))?;
    }
    let (performances, albums) = Projection::new(&src, settings).write(&tx)?;
    tx.commit()?;

    Ok(Stats { owned_releases: manifest.owned_releases.len(), snapshot_entities, performances, albums })
}

/// The snapshot, parsed.
struct Source {
    artists: BTreeMap<String, mb::Artist>,
    works: BTreeMap<String, mb::Work>,
    recordings: BTreeMap<String, mb::Recording>,
    releases: BTreeMap<String, mb::Release>,
}

impl Source {
    fn load(snapshot: &Snapshot) -> Result<Self> {
        fn load<T: serde::de::DeserializeOwned>(s: &Snapshot, kind: &str) -> Result<BTreeMap<String, T>> {
            s.entities(kind)?.into_iter().map(|(id, v)| Ok((id.clone(), mb::parse(&id, v)?))).collect()
        }
        Ok(Self {
            artists: load(snapshot, "artist")?,
            works: load(snapshot, "work")?,
            recordings: load(snapshot, "recording")?,
            releases: load(snapshot, "release")?,
        })
    }
}

/// How a recording-level performer relationship contributes, before the
/// performance context decides soloist vs. performer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PerformerKind {
    Conductor,
    Ensemble,
    Individual,
}

#[derive(Debug, Clone, Copy)]
enum PartKind {
    Movement,
    Collection,
    Plain,
}

impl PartKind {
    fn as_str(self) -> &'static str {
        match self {
            PartKind::Movement => "movement",
            PartKind::Collection => "collection",
            PartKind::Plain => "plain",
        }
    }
}

/// A performer's standing on a recording (D32).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// In the artist credit, or every performer if the credit names none.
    Main,
    /// A member of a group in the artist credit: no credit of their own.
    Folded,
    /// Anyone else: a guest, session player or sideman.
    Side,
}

/// A recording-level performer relationship.
struct Performer {
    artist: String,
    kind: PerformerKind,
    instrument: Option<String>,
    standing: Standing,
}

/// Main and side performers (D32): the recording's artist credit decides.
/// A performer named in `credited` is main; one who is a member of a group
/// named there is folded into it; anyone else is a side performer. If the
/// credit names none of the performers, directly or by membership (e.g. only
/// the composer is credited), all performers are main.
fn standings(performers: &[(&str, &mb::Artist)], credited: &[String]) -> Vec<Standing> {
    let standings: Vec<Standing> = performers
        .iter()
        .map(|(id, artist)| {
            if credited.iter().any(|c| c == id) {
                Standing::Main
            } else if artist.groups().any(|g| credited.iter().any(|c| c == g)) {
                Standing::Folded
            } else {
                Standing::Side
            }
        })
        .collect();
    if standings.iter().all(|s| *s == Standing::Side) {
        vec![Standing::Main; standings.len()]
    } else {
        standings
    }
}

/// What a recording contributes to performance detection and credits.
struct Rec {
    works: Vec<String>,
    /// The root work, if the recording's works have exactly one.
    root: Option<String>,
    year: Option<i32>,
    /// The artists of its artist credit, in credit order (known artists only).
    credited: Vec<String>,
    performers: Vec<Performer>,
    /// Conductor and ensemble artists, or, if there are none, the individual
    /// performers: a change of them splits a run.
    key_performers: BTreeSet<String>,
}

struct Projection<'a> {
    src: &'a Source,
    languages: &'a [String],
    /// (parent, child) → kind, both works in the snapshot.
    parts: BTreeMap<(String, String), PartKind>,
    /// work → its ancestors-or-self with depth (all `parts` links).
    ancestors: BTreeMap<String, BTreeMap<String, i32>>,
    /// work → own and inherited composer/lyricist credits.
    work_credits: BTreeMap<String, BTreeSet<(String, Role)>>,
    recs: BTreeMap<String, Rec>,
}

impl<'a> Projection<'a> {
    fn new(src: &'a Source, settings: &'a Settings) -> Self {
        let mut p = Projection {
            src,
            languages: &settings.languages,
            parts: BTreeMap::new(),
            ancestors: BTreeMap::new(),
            work_credits: BTreeMap::new(),
            recs: BTreeMap::new(),
        };
        p.derive_works();
        p.derive_recordings();
        p
    }

    fn derive_works(&mut self) {
        let works = &self.src.works;
        for w in works.values() {
            for r in &w.relationships {
                if r.kind != "parts" || r.target_type != "work" || !works.contains_key(&r.target) {
                    continue;
                }
                let edge = if r.direction.as_deref() == Some("backward") {
                    (r.target.clone(), w.mbid.clone())
                } else {
                    (w.mbid.clone(), r.target.clone())
                };
                let kind = if r.has_attr("part of collection") {
                    PartKind::Collection
                } else if r.has_attr("movement") {
                    PartKind::Movement
                } else {
                    PartKind::Plain
                };
                self.parts.insert(edge, kind);
            }
        }
        let mut parents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (parent, child) in self.parts.keys() {
            parents.entry(child.as_str()).or_default().push(parent.as_str());
        }
        for id in works.keys() {
            // Breadth-first, so each ancestor gets its minimal depth.
            let mut seen = BTreeMap::from([(id.clone(), 0)]);
            let mut frontier = vec![id.as_str()];
            let mut depth = 0;
            while !frontier.is_empty() {
                depth += 1;
                let mut next = vec![];
                for w in frontier {
                    for &p in parents.get(w).into_iter().flatten() {
                        if !seen.contains_key(p) {
                            seen.insert(p.to_string(), depth);
                            next.push(p);
                        }
                    }
                }
                frontier = next;
            }
            self.ancestors.insert(id.clone(), seen);
        }
        for id in works.keys() {
            let mut credits = BTreeSet::new();
            for anc in self.ancestors[id].keys() {
                for r in &works[anc].relationships {
                    if r.target_type != "artist" || !self.src.artists.contains_key(&r.target) {
                        continue;
                    }
                    let role = match r.kind.as_str() {
                        "composer" | "writer" => Role::Composer,
                        "lyricist" | "librettist" => Role::Lyricist,
                        _ => continue,
                    };
                    credits.insert((r.target.clone(), role));
                }
            }
            self.work_credits.insert(id.clone(), credits);
        }
    }

    /// The root work: climb `parts` links, except collection membership (D11).
    fn root(&self, work: &str) -> String {
        let mut current = work.to_string();
        let mut visited = BTreeSet::new();
        while visited.insert(current.clone()) {
            let parent = self
                .parts
                .iter()
                .filter(|((_, c), k)| *c == current && !matches!(k, PartKind::Collection))
                .map(|((p, _), _)| p.clone())
                .min();
            match parent {
                Some(p) => current = p,
                None => break,
            }
        }
        current
    }

    fn derive_recordings(&mut self) {
        const PERFORMANCE_RELS: [&str; 6] =
            ["performance", "instrument", "vocal", "performer", "conductor", "performing orchestra"];
        const FLAGS: [&str; 4] = ["guest", "solo", "additional", "minor"];
        let mut recs = BTreeMap::new();
        for r in self.src.recordings.values() {
            let mut works = vec![];
            let mut performers = vec![];
            let mut year: Option<i32> = None;
            for rel in &r.relationships {
                if PERFORMANCE_RELS.contains(&rel.kind.as_str())
                    && let Some(y) = rel.begin.as_deref().and_then(mb::year)
                {
                    year = Some(year.map_or(y, |old| old.min(y)));
                }
                if rel.kind == "performance" && rel.target_type == "work" {
                    if self.src.works.contains_key(&rel.target) && !works.contains(&rel.target) {
                        works.push(rel.target.clone());
                    }
                    continue;
                }
                if rel.target_type != "artist" {
                    continue;
                }
                let Some(artist) = self.src.artists.get(&rel.target) else { continue };
                let collective = matches!(artist.kind.as_deref(), Some("Group" | "Orchestra" | "Choir"));
                let kind = match rel.kind.as_str() {
                    "conductor" => PerformerKind::Conductor,
                    "performing orchestra" => PerformerKind::Ensemble,
                    "instrument" | "vocal" | "performer" if collective => PerformerKind::Ensemble,
                    "instrument" | "vocal" | "performer" => PerformerKind::Individual,
                    _ => continue,
                };
                let instrument: Vec<&str> = rel
                    .attributes
                    .iter()
                    .map(|a| a.name.as_str())
                    .filter(|a| !FLAGS.contains(a))
                    .collect();
                let instrument = (!instrument.is_empty()).then(|| instrument.join(", "));
                performers.push((rel.target.as_str(), artist, kind, instrument));
            }
            let roots: BTreeSet<String> = works.iter().map(|w| self.root(w)).collect();
            let root = (roots.len() == 1).then(|| roots.into_iter().next().unwrap());
            let collective: BTreeSet<String> = performers
                .iter()
                .filter(|(_, _, k, _)| *k != PerformerKind::Individual)
                .map(|(a, ..)| a.to_string())
                .collect();
            let key_performers = if collective.is_empty() {
                performers.iter().map(|(a, ..)| a.to_string()).collect()
            } else {
                collective
            };
            let mut credited: Vec<String> = vec![];
            for c in &r.artist_credit {
                if self.src.artists.contains_key(&c.artist)
                    && !SPECIAL_ARTISTS.contains(&c.artist.as_str())
                    && !credited.contains(&c.artist)
                {
                    credited.push(c.artist.clone());
                }
            }
            let artists: Vec<(&str, &mb::Artist)> = performers.iter().map(|(id, a, ..)| (*id, *a)).collect();
            let performers = standings(&artists, &credited)
                .into_iter()
                .zip(performers)
                .map(|(standing, (id, _, kind, instrument))| Performer {
                    artist: id.to_string(),
                    kind,
                    instrument,
                    standing,
                })
                .collect();
            recs.insert(r.mbid.clone(), Rec { works, root, year, credited, performers, key_performers });
        }
        self.recs = recs;
    }

    /// A performance's credits in display order (D32): main performers in
    /// artist-credit order (each followed by its relationship roles), main
    /// performers outside the credit (the fallback of [`standings`]) by role,
    /// then side performers, then the works' composers and lyricists. An
    /// artist who is main on one recording is not also side on another.
    fn performance_credits<'s>(&'s self, recs: &'s [String]) -> Vec<(&'s str, Role, Option<&'s str>)> {
        let recs: Vec<&Rec> = recs.iter().map(|r| &self.recs[r]).collect();
        let main = |r: &'s Rec| r.performers.iter().filter(|p| p.standing == Standing::Main);
        let has_ensemble = recs.iter().any(|r| main(r).any(|p| p.kind != PerformerKind::Individual));
        let role = |p: &Performer| match p.kind {
            PerformerKind::Conductor => Role::Conductor,
            PerformerKind::Ensemble => Role::Ensemble,
            PerformerKind::Individual if has_ensemble => Role::Soloist,
            PerformerKind::Individual => Role::Performer,
        };
        let mut out: Vec<(&str, Role, Option<&str>)> = vec![];
        for r in &recs {
            for a in &r.credited {
                out.push((a, Role::Credited, None));
                for p in main(r).filter(|p| p.artist == *a) {
                    out.push((a, role(p), p.instrument.as_deref()));
                }
            }
        }
        for wanted in [Role::Soloist, Role::Conductor, Role::Ensemble, Role::Performer] {
            for r in &recs {
                for p in main(r).filter(|p| role(p) == wanted && !r.credited.contains(&p.artist)) {
                    out.push((&p.artist, wanted, p.instrument.as_deref()));
                }
            }
        }
        let main_artists: BTreeSet<&str> = out.iter().map(|(a, ..)| *a).collect();
        for r in &recs {
            for p in r.performers.iter().filter(|p| p.standing == Standing::Side) {
                if !main_artists.contains(p.artist.as_str()) {
                    out.push((&p.artist, Role::Side, p.instrument.as_deref()));
                }
            }
        }
        for r in &recs {
            for w in &r.works {
                for (a, role) in &self.work_credits[w] {
                    out.push((a, *role, None));
                }
            }
        }
        out
    }

    fn display_name(&self, name: &str, aliases: &[mb::Alias]) -> String {
        for lang in self.languages {
            if let Some(a) = aliases.iter().find(|a| a.primary && a.locale.as_deref() == Some(lang)) {
                return a.name.clone();
            }
        }
        name.to_string()
    }

    fn localized<'b>(&self, aliases: &'b [mb::Alias]) -> impl Iterator<Item = &'b str> {
        aliases
            .iter()
            .filter(|a| a.locale.as_ref().is_some_and(|l| self.languages.contains(l)))
            .map(|a| a.name.as_str())
    }

    /// Group owned recordings into performances (D12). Returns the
    /// performances as ordered recording lists, sorted by id.
    fn detect_performances(&self) -> BTreeMap<String, Vec<String>> {
        let mut uf = UnionFind::default();
        let mut first_seen: HashMap<String, usize> = HashMap::new();
        for release in self.src.releases.values() {
            let mut run: Vec<&str> = vec![];
            let mut run_leaves: BTreeSet<&str> = BTreeSet::new();
            for t in tracks_in_order(release) {
                let id = t.recording.as_str();
                let Some(rec) = self.recs.get(id) else { continue };
                let n = first_seen.len();
                first_seen.entry(id.to_string()).or_insert(n);
                uf.add(id);
                // A work repeated from the previous track is one movement
                // split over tracks; repeated from further back, it starts a
                // new performance.
                let continues = run.last().is_some_and(|&last| {
                    let prev = &self.recs[last];
                    rec.root.is_some()
                        && rec.root == prev.root
                        && rec.key_performers == prev.key_performers
                        && rec.works.iter().all(|w| prev.works.contains(w) || !run_leaves.contains(w.as_str()))
                });
                if !continues {
                    run.clear();
                    run_leaves.clear();
                }
                if let Some(&first) = run.first() {
                    uf.union(first, id);
                }
                run.push(id);
                run_leaves.extend(rec.works.iter().map(String::as_str));
            }
        }
        let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for id in first_seen.keys() {
            groups.entry(uf.find(id)).or_default().push(id.clone());
        }
        groups
            .into_values()
            .map(|mut recs| {
                recs.sort_by_key(|r| first_seen[r]);
                let mut sorted = recs.clone();
                sorted.sort();
                (format!("p{:016x}", fnv1a(sorted.join(",").as_bytes())), recs)
            })
            .collect()
    }

    fn write(&self, tx: &Transaction) -> Result<(usize, usize)> {
        let src = self.src;
        let mut names: BTreeSet<(&str, String, String)> = BTreeSet::new();
        let known_artist = |id: &str| src.artists.contains_key(id) && !SPECIAL_ARTISTS.contains(&id);

        // --- artists, works
        {
            let mut ins = tx.prepare("INSERT INTO artist (id, kind, display_name) VALUES (?1, ?2, ?3)")?;
            for a in src.artists.values() {
                let kind = match a.kind.as_deref() {
                    Some("Person") => "person",
                    Some("Group") => "group",
                    Some("Orchestra") => "orchestra",
                    Some("Choir") => "choir",
                    _ => "other",
                };
                ins.execute((&a.mbid, kind, self.display_name(&a.name, &a.aliases)))?;
                names.insert(("artist", a.mbid.clone(), a.name.clone()));
                for n in self.localized(&a.aliases) {
                    names.insert(("artist", a.mbid.clone(), n.to_string()));
                }
            }
            let mut ins = tx.prepare("INSERT INTO work (id, display_name) VALUES (?1, ?2)")?;
            for w in src.works.values() {
                ins.execute((&w.mbid, self.display_name(&w.name, &w.aliases)))?;
                names.insert(("work", w.mbid.clone(), w.name.clone()));
                for n in self.localized(&w.aliases) {
                    names.insert(("work", w.mbid.clone(), n.to_string()));
                }
                for r in &w.relationships {
                    if let Some(c) = &r.target_credit
                        && r.target_type == "artist"
                    {
                        names.insert(("artist", r.target.clone(), c.clone()));
                    }
                }
            }
            let mut ins = tx.prepare("INSERT INTO work_part (parent, child, kind) VALUES (?1, ?2, ?3)")?;
            for ((p, c), k) in &self.parts {
                ins.execute((p, c, k.as_str()))?;
            }
            let mut ins = tx.prepare(
                "INSERT INTO work_closure (ancestor, descendant, depth, relative_name) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (w, ancs) in &self.ancestors {
                let work = &src.works[w];
                let display = self.display_name(&work.name, &work.aliases);
                for (a, d) in ancs {
                    let relative = (a != w).then(|| {
                        let anc = &src.works[a];
                        let mut names = vec![self.display_name(&anc.name, &anc.aliases), anc.name.clone()];
                        names.extend(self.localized(&anc.aliases).map(String::from));
                        relative_name(&display, &names)
                    });
                    ins.execute((a, w, d, relative))?;
                }
            }
        }

        // --- recordings
        {
            let mut ins =
                tx.prepare("INSERT INTO recording (id, name, length_ms, year) VALUES (?1, ?2, ?3, ?4)")?;
            let mut ins_w = tx.prepare(
                "INSERT OR IGNORE INTO recording_work (recording, work, partial, live) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for r in src.recordings.values() {
                ins.execute((&r.mbid, &r.name, r.length_ms, self.recs[&r.mbid].year))?;
                for rel in &r.relationships {
                    if rel.kind == "performance" && rel.target_type == "work" && src.works.contains_key(&rel.target)
                    {
                        ins_w.execute((&r.mbid, &rel.target, rel.has_attr("partial"), rel.has_attr("live")))?;
                    }
                    if let Some(c) = &rel.target_credit
                        && rel.target_type == "artist"
                    {
                        names.insert(("artist", rel.target.clone(), c.clone()));
                    }
                }
                for c in &r.artist_credit {
                    names.insert(("artist", c.artist.clone(), c.name.clone()));
                }
            }
        }

        // --- albums, releases, tracks
        let mut album_releases: BTreeMap<&str, Vec<&mb::Release>> = BTreeMap::new();
        {
            let mut ins_a = tx.prepare(
                "INSERT OR IGNORE INTO album (id, title, year, artist_credit) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut ins_r = tx.prepare("INSERT INTO release (id, album, title, date) VALUES (?1, ?2, ?3, ?4)")?;
            let mut ins_t = tx.prepare(
                "INSERT INTO track (id, release, disc, position, recording, title, length_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for rel in src.releases.values() {
                let rg = &rel.release_group;
                let year = rg.first_release_date.as_deref().and_then(mb::year);
                ins_a.execute((&rg.mbid, &rg.name, year, mb::credit_string(&rg.artist_credit)))?;
                let date = rel.events.iter().filter_map(|e| e.date.clone()).min();
                ins_r.execute((&rel.mbid, &rg.mbid, &rel.name, date))?;
                // An album's own names (search model rule 8): its title and
                // its owned products' titles.
                names.insert(("album", rg.mbid.clone(), rg.name.clone()));
                names.insert(("album", rg.mbid.clone(), rel.name.clone()));
                album_releases.entry(rg.mbid.as_str()).or_default().push(rel);
                for m in &rel.media {
                    for t in &m.tracks {
                        ins_t.execute(params![
                            t.mbid, rel.mbid, m.position, t.position, t.recording, t.name, t.length_ms
                        ])?;
                        for c in &t.artist_credit {
                            names.insert(("artist", c.artist.clone(), c.name.clone()));
                        }
                    }
                }
                for c in rel.artist_credit.iter().chain(&rg.artist_credit) {
                    names.insert(("artist", c.artist.clone(), c.name.clone()));
                }
            }
        }

        // --- performances and their credits
        let mut ins_credit = tx.prepare(
            "INSERT OR IGNORE INTO credit (subject_kind, subject_id, artist, role, instrument)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        let mut ins_about = tx.prepare(
            "INSERT OR IGNORE INTO about (result_kind, result_id, pill_kind, pill_id) VALUES (?1, ?2, ?3, ?4)",
        )?;
        let performances = self.detect_performances();
        let mut perf_of_rec: HashMap<&str, &str> = HashMap::new();
        let mut perf_root: BTreeMap<&str, Option<&str>> = BTreeMap::new();
        let mut perf_artists: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        {
            let mut ins_p =
                tx.prepare("INSERT INTO performance (id, work, year, length_ms) VALUES (?1, ?2, ?3, ?4)")?;
            let mut ins_pr = tx
                .prepare("INSERT INTO performance_recording (performance, recording, ord) VALUES (?1, ?2, ?3)")?;
            for (pid, recs) in &performances {
                let root = self.recs[&recs[0]].root.as_deref();
                let year = recs.iter().filter_map(|r| self.recs[r].year).min();
                let lengths: Vec<i64> = recs.iter().filter_map(|r| src.recordings[r].length_ms).collect();
                let length = (!lengths.is_empty()).then(|| lengths.iter().sum::<i64>());
                ins_p.execute((pid, root, year, length))?;
                for (i, r) in recs.iter().enumerate() {
                    ins_pr.execute((pid, r, i as i64))?;
                    perf_of_rec.insert(r, pid);
                }
                perf_root.insert(pid, root);
                // A work-less performance's own name is its recording's
                // (rule 8); others are named only by the works they are about.
                if root.is_none() {
                    for r in recs {
                        names.insert(("performance", pid.to_string(), src.recordings[r].name.clone()));
                    }
                }

                let credits = self.performance_credits(recs);
                let artists = perf_artists.entry(pid).or_default();
                for (a, role, instrument) in credits {
                    ins_credit.execute(("performance", pid, a, role.as_str(), instrument))?;
                    ins_about.execute(("performance", pid, "artist", a))?;
                    artists.insert(a);
                }
                if let Some(root) = root {
                    for anc in self.ancestors[root].keys() {
                        ins_about.execute(("performance", pid, "work", anc))?;
                    }
                }
            }
        }

        // --- albums: credited with their MB credit and what all their
        // performances share (D15)
        for (album, releases) in &album_releases {
            let perfs: BTreeSet<&str> = releases
                .iter()
                .flat_map(|r| r.media.iter().flat_map(|m| &m.tracks))
                .filter_map(|t| perf_of_rec.get(t.recording.as_str()).copied())
                .collect();
            let mut artists: BTreeSet<&str> = BTreeSet::new();
            for c in &releases[0].release_group.artist_credit {
                if known_artist(&c.artist) {
                    ins_credit.execute(("album", album, &c.artist, Role::Credited.as_str(), None::<&str>))?;
                    artists.insert(&c.artist);
                }
            }
            let shared_artists = intersect(perfs.iter().map(|p| perf_artists[p].clone()));
            artists.extend(shared_artists);
            for a in artists {
                ins_about.execute(("album", album, "artist", a))?;
            }
            let roots: Option<Vec<&str>> = perfs.iter().map(|p| perf_root[p]).collect();
            if let Some(roots) = roots {
                let shared_works =
                    intersect(roots.iter().map(|w| self.ancestors[*w].keys().map(String::as_str).collect()));
                for w in shared_works {
                    ins_about.execute(("album", album, "work", w))?;
                }
            }
        }

        // --- works as results: the roots of owned performances
        let roots: BTreeSet<&str> = perf_root.values().flatten().copied().collect();
        for (w, credits) in &self.work_credits {
            for (a, role) in credits {
                ins_credit.execute(("work", w, a, role.as_str(), None::<&str>))?;
                if roots.contains(w.as_str()) {
                    ins_about.execute(("work", w, "artist", a))?;
                }
            }
        }
        for w in &roots {
            for anc in self.ancestors[*w].keys() {
                ins_about.execute(("work", w, "work", anc))?;
            }
        }

        // --- searchable names (D9), for entities we have, and results' own names
        {
            let mut ins = tx.prepare("INSERT INTO name (entity_kind, entity_id, name) VALUES (?1, ?2, ?3)")?;
            let mut ins_fts =
                tx.prepare("INSERT INTO name_fts (norm, entity_kind, entity_id) VALUES (?1, ?2, ?3)")?;
            for (kind, id, name) in &names {
                let known = match *kind {
                    "artist" => known_artist(id),
                    "work" => src.works.contains_key(id),
                    _ => true,
                };
                if known {
                    ins.execute((kind, id, name))?;
                    ins_fts.execute((fold(name), kind, id))?;
                }
            }
        }

        Ok((performances.len(), album_releases.len()))
    }
}

/// A part's name as seen from an ancestor work (D21): `title` without a
/// leading name of the ancestor. "Piano Concerto no. 3 in D minor, op. 30: I.
/// Allegro ma non tanto" → "I. Allegro ma non tanto". Any of the ancestor's
/// names counts, case-insensitively, the longest first; only at a word
/// boundary, and only if something remains. Otherwise `title` unchanged.
fn relative_name(title: &str, ancestor_names: &[String]) -> String {
    let lower = title.to_lowercase();
    let mut names: Vec<&String> =
        ancestor_names.iter().filter(|n| !n.is_empty() && lower.starts_with(&n.to_lowercase())).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.chars().count()));
    for n in names {
        let rest: String = title.chars().skip(n.chars().count()).collect();
        if rest.chars().next().is_some_and(|c| !c.is_alphanumeric()) {
            let rest =
                rest.trim_start_matches(|c: char| matches!(c, ':' | ',' | '-' | '–' | '—') || c.is_whitespace());
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    title.to_string()
}

fn tracks_in_order(release: &mb::Release) -> Vec<&mb::Track> {
    let mut media: Vec<&mb::Medium> = release.media.iter().collect();
    media.sort_by_key(|m| m.position);
    media
        .into_iter()
        .flat_map(|m| {
            let mut ts: Vec<&mb::Track> = m.tracks.iter().collect();
            ts.sort_by_key(|t| t.position);
            ts
        })
        .collect()
}

/// Intersection of all sets; empty if there are none.
fn intersect<'s>(mut sets: impl Iterator<Item = BTreeSet<&'s str>>) -> BTreeSet<&'s str> {
    let Some(first) = sets.next() else { return BTreeSet::new() };
    sets.fold(first, |acc, s| acc.intersection(&s).copied().collect())
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

#[derive(Default)]
struct UnionFind {
    parent: HashMap<String, String>,
}

impl UnionFind {
    fn add(&mut self, x: &str) {
        self.parent.entry(x.to_string()).or_insert_with(|| x.to_string());
    }

    fn find(&mut self, x: &str) -> String {
        let p = self.parent[x].clone();
        if p == x {
            return p;
        }
        let root = self.find(&p);
        self.parent.insert(x.to_string(), root.clone());
        root
    }

    fn union(&mut self, a: &str, b: &str) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            // Deterministic: the smaller id becomes the representative.
            let (keep, merge) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent.insert(merge, keep);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Standing, relative_name, standings};
    use crate::mb;

    fn artist(id: &str, groups: &[&str]) -> mb::Artist {
        let rels: Vec<_> = groups
            .iter()
            .map(|g| serde_json::json!({"type": "member of band", "direction": "forward", "target_type": "artist", "target": g}))
            .collect();
        mb::parse(id, serde_json::json!({"mbid": id, "name": id, "relationships": rels})).unwrap()
    }

    #[test]
    fn credit_decides_main_folded_and_side() {
        let (member, guest, band) = (artist("member", &["band"]), artist("guest", &[]), artist("band", &[]));
        let performers = [("member", &member), ("guest", &guest), ("band", &band)];
        assert_eq!(
            standings(&performers, &["band".into()]),
            [Standing::Folded, Standing::Side, Standing::Main]
        );
    }

    #[test]
    fn credit_naming_no_performer_makes_all_main() {
        let (soloist, orchestra) = (artist("soloist", &[]), artist("orchestra", &[]));
        let performers = [("soloist", &soloist), ("orchestra", &orchestra)];
        assert_eq!(standings(&performers, &["composer".into()]), [Standing::Main, Standing::Main]);
    }

    fn names(ns: &[&str]) -> Vec<String> {
        ns.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn strips_any_ancestor_name_case_insensitively() {
        let anc = names(&["Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30", "Piano Concerto no. 3 in D minor, op. 30"]);
        assert_eq!(relative_name("Piano Concerto No. 3 in D minor, Op. 30: I. Allegro", &anc), "I. Allegro");
        assert_eq!(relative_name("Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30: II. Intermezzo", &anc), "II. Intermezzo");
    }

    #[test]
    fn only_at_a_word_boundary_and_never_to_nothing() {
        let anc = names(&["Sonata op. 3"]);
        assert_eq!(relative_name("Sonata op. 31: I. Allegro", &anc), "Sonata op. 31: I. Allegro");
        assert_eq!(relative_name("Sonata op. 3", &anc), "Sonata op. 3");
        assert_eq!(relative_name("I. Allegro", &anc), "I. Allegro");
    }
}
