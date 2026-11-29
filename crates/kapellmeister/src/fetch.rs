//! Ingestion stage 1: walk the MusicBrainz graph from a set of owned releases
//! and write the reachable subgraph as a [`Snapshot`].
//!
//! Scope of the walk (deliberately broad and raw; filtering is the
//! projection's job):
//! - the owned releases, optionally trimmed to some media (test data only)
//! - recordings of their tracks
//! - works linked to those recordings, plus all their `parts` ancestors
//! - every artist referenced from any of the above (credits and
//!   relationships), with all aliases and their `member of band`
//!   relationships (as members; D32)
//!
//! Other relationships are kept as references (target MBID) without fetching
//! the target entity.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result, bail};
use postgres::Client;
use serde_json::Value;

use crate::snapshot::{Manifest, Snapshot};

pub fn connect(url: &str) -> Result<Client> {
    Client::connect(url, postgres::NoTls).context("connecting to the MusicBrainz database")
}

/// An owned release to fetch.
#[derive(Debug, Clone)]
pub struct OwnedRelease {
    pub mbid: String,
    /// Test-data trim: write only these media (by position) into the
    /// snapshot. The release is still owned as a whole; the other media are
    /// simply absent from the snapshot.
    pub media: Option<Vec<i32>>,
}

pub fn fetch(client: &mut Client, owned: &[OwnedRelease], snapshot: &Snapshot) -> Result<Manifest> {
    let mut releases: BTreeMap<String, Value> = BTreeMap::new();
    let sql = release_sql();
    for entry in owned {
        let fetched = query_entities(client, &sql, &[&entry.mbid, &entry.media])?;
        let Some(release) = fetched.get(&entry.mbid) else {
            bail!("owned release {} not found in MusicBrainz", entry.mbid);
        };
        let media = release["media"].as_array().map_or(0, Vec::len);
        if media == 0 {
            bail!("owned release {} has no media (left) after trimming to {:?}", entry.mbid, entry.media);
        }
        if let Some(wanted) = &entry.media {
            if media != wanted.len() {
                bail!("owned release {}: some of media {wanted:?} do not exist", entry.mbid);
            }
        }
        releases.extend(fetched);
    }
    let owned_releases: Vec<String> = releases.keys().cloned().collect();

    let recording_ids: Vec<String> = releases
        .values()
        .flat_map(|r| r["media"].as_array().into_iter().flatten())
        .flat_map(|m| m["tracks"].as_array().into_iter().flatten())
        .filter_map(|t| t["recording"].as_str().map(str::to_string))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let recordings = query_entities(client, &recording_sql(), &[&recording_ids])?;

    // Works: linked from recordings, then the `parts` ancestors to a fixpoint.
    let mut works: BTreeMap<String, Value> = BTreeMap::new();
    let mut frontier: BTreeSet<String> = recordings
        .values()
        .flat_map(|r| rel_targets(r, "work", |_| true))
        .collect();
    while !frontier.is_empty() {
        let ids: Vec<String> = frontier.iter().cloned().collect();
        let fetched = query_entities(client, &work_sql(), &[&ids])?;
        frontier = fetched
            .values()
            .flat_map(|w| rel_targets(w, "work", |rel| rel["type"] == "parts" && rel["direction"] == "backward"))
            .filter(|id| !works.contains_key(id) && !fetched.contains_key(id))
            .collect();
        works.extend(fetched);
    }

    let mut artist_ids = BTreeSet::new();
    for v in releases.values().chain(recordings.values()).chain(works.values()) {
        collect_artists(v, &mut artist_ids);
    }
    let artist_ids: Vec<String> = artist_ids.into_iter().collect();
    let artists = query_entities(client, &artist_sql(), &[&artist_ids])?;

    let seq: Option<i32> = client
        .query_opt("SELECT current_replication_sequence FROM musicbrainz.replication_control", &[])
        .ok()
        .flatten()
        .and_then(|r| r.get(0));

    snapshot.clear()?;
    let mut counts = BTreeMap::new();
    for (kind, entities) in [("release", &releases), ("recording", &recordings), ("work", &works), ("artist", &artists)] {
        for (mbid, v) in entities {
            snapshot.write_entity(kind, mbid, v)?;
        }
        counts.insert(kind.to_string(), entities.len());
    }
    let manifest = Manifest { owned_releases, mb_replication_sequence: seq, counts };
    snapshot.write_manifest(&manifest)?;
    Ok(manifest)
}

fn query_entities(
    client: &mut Client,
    sql: &str,
    params: &[&(dyn postgres::types::ToSql + Sync)],
) -> Result<BTreeMap<String, Value>> {
    let rows = client.query(sql, params).with_context(|| format!("query failed:\n{sql}"))?;
    Ok(rows.into_iter().map(|r| (r.get::<_, String>(0), r.get::<_, Value>(1))).collect())
}

/// Targets of the entity's relationships to `target_type` that satisfy `keep`.
fn rel_targets(entity: &Value, target_type: &str, keep: impl Fn(&Value) -> bool) -> Vec<String> {
    entity["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|rel| rel["target_type"] == target_type && keep(rel))
        .filter_map(|rel| rel["target"].as_str().map(str::to_string))
        .collect()
}

/// Artist MBIDs from artist credits and artist relationships, anywhere in `v`.
fn collect_artists(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(o) => {
            if o.get("target_type").is_some_and(|t| t == "artist") {
                if let Some(t) = o.get("target").and_then(Value::as_str) {
                    out.insert(t.to_string());
                }
            }
            if o.contains_key("join_phrase") {
                if let Some(a) = o.get("artist").and_then(Value::as_str) {
                    out.insert(a.to_string());
                }
            }
            o.values().for_each(|c| collect_artists(c, out));
        }
        Value::Array(a) => a.iter().for_each(|c| collect_artists(c, out)),
        _ => {}
    }
}

// --- SQL building blocks ----------------------------------------------------
//
// Entities are rendered to JSON by Postgres itself (`json_build_object`, which
// keeps key order), with nulls stripped. Every aggregate has an explicit
// ORDER BY so snapshots are byte-for-byte reproducible.

/// Partial date from `<p>_year`, `<p>_month`, `<p>_day` as `YYYY[-MM[-DD]]`.
fn date(p: &str) -> String {
    format!(
        "nullif(concat_ws('-', {p}_year::text, lpad({p}_month::text, 2, '0'), lpad({p}_day::text, 2, '0')), '')"
    )
}

fn artist_credit(id: &str) -> String {
    format!(
        "(SELECT coalesce(json_agg(json_build_object(
                'artist', ac_a.gid, 'name', ac_n.name, 'join_phrase', ac_n.join_phrase)
              ORDER BY ac_n.position), '[]')
            FROM musicbrainz.artist_credit_name ac_n
            JOIN musicbrainz.artist ac_a ON ac_a.id = ac_n.artist
           WHERE ac_n.artist_credit = {id})"
    )
}

fn link_attributes(link: &str) -> String {
    format!(
        "(SELECT coalesce(json_agg(json_strip_nulls(json_build_object(
                'name', at_t.name, 'credited_as', at_c.credited_as, 'value', at_v.text_value))
              ORDER BY at_t.name), '[]')
            FROM musicbrainz.link_attribute at_a
            JOIN musicbrainz.link_attribute_type at_t ON at_t.id = at_a.attribute_type
            LEFT JOIN musicbrainz.link_attribute_credit at_c
                   ON at_c.link = at_a.link AND at_c.attribute_type = at_a.attribute_type
            LEFT JOIN musicbrainz.link_attribute_text_value at_v
                   ON at_v.link = at_a.link AND at_v.attribute_type = at_a.attribute_type
           WHERE at_a.link = {link})"
    )
}

/// One relationship side: rows of `l_table` where the entity `self_id` sits
/// at `self_side` (0 or 1). `direction` is MB's: forward if self is entity0.
struct RelSide<'a> {
    l_table: &'a str,
    self_side: u8,
    target_table: &'a str,
    /// Only these link types; empty means all.
    types: &'a [&'a str],
}

fn relationships(self_id: &str, sides: &[RelSide]) -> String {
    let parts: Vec<String> = sides
        .iter()
        .map(|s| {
            let (me, other) = if s.self_side == 0 { (0, 1) } else { (1, 0) };
            let dir = if s.self_side == 0 { "forward" } else { "backward" };
            let types = if s.types.is_empty() {
                String::new()
            } else {
                let names: Vec<String> = s.types.iter().map(|t| format!("'{t}'")).collect();
                format!(" AND rl_t.name IN ({})", names.join(", "))
            };
            format!(
                "SELECT rl_t.name AS k1, rl_o.gid::text AS k2, rl_l.link_order AS k3, '{dir}' AS k4, rl_l.id AS k5,
                        json_strip_nulls(json_build_object(
                          'type', rl_t.name,
                          'direction', '{dir}',
                          'target_type', '{target}',
                          'target', rl_o.gid,
                          'target_credit', nullif(rl_l.entity{other}_credit, ''),
                          'source_credit', nullif(rl_l.entity{me}_credit, ''),
                          'attributes', {attrs},
                          'begin', {begin},
                          'end', {end},
                          'ended', rl_k.ended,
                          'link_order', nullif(rl_l.link_order, 0))) AS j
                   FROM musicbrainz.{l} rl_l
                   JOIN musicbrainz.link rl_k ON rl_k.id = rl_l.link
                   JOIN musicbrainz.link_type rl_t ON rl_t.id = rl_k.link_type
                   JOIN musicbrainz.{target} rl_o ON rl_o.id = rl_l.entity{other}
                  WHERE rl_l.entity{me} = {self_id}{types}",
                l = s.l_table,
                target = s.target_table,
                attrs = link_attributes("rl_k.id"),
                begin = date("rl_k.begin_date"),
                end = date("rl_k.end_date"),
            )
        })
        .collect();
    format!(
        "(SELECT coalesce(json_agg(x.j ORDER BY x.k1, x.k2, x.k3, x.k4, x.k5), '[]')
            FROM ({}) x)",
        parts.join("\n UNION ALL \n")
    )
}

fn aliases(table: &str, fk: &str, id: &str) -> String {
    format!(
        "(SELECT coalesce(json_agg(json_strip_nulls(json_build_object(
                'name', al.name, 'sort_name', al.sort_name, 'locale', al.locale,
                'primary', al.primary_for_locale, 'type', alt.name,
                'begin', {begin}, 'end', {end}, 'ended', al.ended))
              ORDER BY al.locale NULLS LAST, al.name, al.id), '[]')
            FROM musicbrainz.{table} al
            LEFT JOIN musicbrainz.{table}_type alt ON alt.id = al.type
           WHERE al.{fk} = {id})",
        begin = date("al.begin_date"),
        end = date("al.end_date"),
    )
}

fn release_sql() -> String {
    format!(
        "SELECT r.gid::text, json_strip_nulls(json_build_object(
            'mbid', r.gid,
            'name', r.name,
            'comment', nullif(r.comment, ''),
            'status', rs.name,
            'barcode', r.barcode,
            'artist_credit', {ac},
            'release_group', json_build_object(
                'mbid', rg.gid,
                'name', rg.name,
                'comment', nullif(rg.comment, ''),
                'primary_type', rgpt.name,
                'secondary_types', (SELECT coalesce(json_agg(st.name ORDER BY st.name), '[]')
                                      FROM musicbrainz.release_group_secondary_type_join sj
                                      JOIN musicbrainz.release_group_secondary_type st ON st.id = sj.secondary_type
                                     WHERE sj.release_group = rg.id),
                'first_release_date', {rg_date},
                'artist_credit', {rg_ac}),
            'events', (SELECT coalesce(json_agg(json_strip_nulls(json_build_object('date', {ev_date}, 'country', ev_a.name))
                                ORDER BY re.date_year, re.date_month, re.date_day, ev_a.name), '[]')
                         FROM musicbrainz.release_event re
                         LEFT JOIN musicbrainz.area ev_a ON ev_a.id = re.country
                        WHERE re.release = r.id),
            'labels', (SELECT coalesce(json_agg(json_strip_nulls(json_build_object('label', lb.name, 'catalog_number', rl.catalog_number))
                                ORDER BY lb.name, rl.catalog_number), '[]')
                         FROM musicbrainz.release_label rl
                         LEFT JOIN musicbrainz.label lb ON lb.id = rl.label
                        WHERE rl.release = r.id),
            'medium_count', (SELECT count(*) FROM musicbrainz.medium mc WHERE mc.release = r.id),
            'relationships', {rels},
            'media', (SELECT coalesce(json_agg(json_strip_nulls(json_build_object(
                          'position', m.position,
                          'name', nullif(m.name, ''),
                          'format', mf.name,
                          'tracks', (SELECT json_agg(json_build_object(
                                         'mbid', t.gid,
                                         'position', t.position,
                                         'number', t.number,
                                         'name', t.name,
                                         'length_ms', t.length,
                                         'artist_credit', {t_ac},
                                         'recording', tr.gid) ORDER BY t.position)
                                       FROM musicbrainz.track t
                                       JOIN musicbrainz.recording tr ON tr.id = t.recording
                                      WHERE t.medium = m.id)))
                          ORDER BY m.position), '[]')
                        FROM musicbrainz.medium m
                        LEFT JOIN musicbrainz.medium_format mf ON mf.id = m.format
                       WHERE m.release = r.id
                         AND ($2::int[] IS NULL OR m.position = ANY($2)))))
           FROM musicbrainz.release r
           JOIN musicbrainz.release_group rg ON rg.id = r.release_group
           LEFT JOIN musicbrainz.release_group_meta rgm ON rgm.id = rg.id
           LEFT JOIN musicbrainz.release_group_primary_type rgpt ON rgpt.id = rg.type
           LEFT JOIN musicbrainz.release_status rs ON rs.id = r.status
          WHERE r.gid = $1::text::uuid",
        ac = artist_credit("r.artist_credit"),
        rg_ac = artist_credit("rg.artist_credit"),
        t_ac = artist_credit("t.artist_credit"),
        rg_date = date("rgm.first_release_date"),
        ev_date = date("re.date"),
        rels = relationships(
            "r.id",
            &[
                RelSide { l_table: "l_artist_release", self_side: 1, target_table: "artist", types: &[] },
                RelSide { l_table: "l_release_release", self_side: 0, target_table: "release", types: &[] },
                RelSide { l_table: "l_release_release", self_side: 1, target_table: "release", types: &[] },
            ]
        ),
    )
}

fn recording_sql() -> String {
    format!(
        "SELECT rec.gid::text, json_strip_nulls(json_build_object(
            'mbid', rec.gid,
            'name', rec.name,
            'comment', nullif(rec.comment, ''),
            'length_ms', rec.length,
            'video', rec.video,
            'artist_credit', {ac},
            'relationships', {rels}))
           FROM musicbrainz.recording rec
          WHERE rec.gid = ANY($1::text[]::uuid[])",
        ac = artist_credit("rec.artist_credit"),
        rels = relationships(
            "rec.id",
            &[
                RelSide { l_table: "l_artist_recording", self_side: 1, target_table: "artist", types: &[] },
                RelSide { l_table: "l_recording_work", self_side: 0, target_table: "work", types: &[] },
            ]
        ),
    )
}

fn work_sql() -> String {
    format!(
        "SELECT w.gid::text, json_strip_nulls(json_build_object(
            'mbid', w.gid,
            'name', w.name,
            'comment', nullif(w.comment, ''),
            'type', wt.name,
            'languages', (SELECT coalesce(json_agg(lg.iso_code_3 ORDER BY lg.iso_code_3), '[]')
                            FROM musicbrainz.work_language wl
                            JOIN musicbrainz.language lg ON lg.id = wl.language
                           WHERE wl.work = w.id),
            'attributes', (SELECT coalesce(json_agg(json_build_object(
                                   'type', wat.name,
                                   'value', coalesce(wav.value, wa.work_attribute_text))
                                 ORDER BY wat.name, coalesce(wav.value, wa.work_attribute_text)), '[]')
                             FROM musicbrainz.work_attribute wa
                             JOIN musicbrainz.work_attribute_type wat ON wat.id = wa.work_attribute_type
                             LEFT JOIN musicbrainz.work_attribute_type_allowed_value wav
                                    ON wav.id = wa.work_attribute_type_allowed_value
                            WHERE wa.work = w.id),
            'iswcs', (SELECT coalesce(json_agg(i.iswc ORDER BY i.iswc), '[]')
                        FROM musicbrainz.iswc i WHERE i.work = w.id),
            'aliases', {aliases},
            'relationships', {rels}))
           FROM musicbrainz.work w
           LEFT JOIN musicbrainz.work_type wt ON wt.id = w.type
          WHERE w.gid = ANY($1::text[]::uuid[])",
        aliases = aliases("work_alias", "work", "w.id"),
        rels = relationships(
            "w.id",
            &[
                RelSide { l_table: "l_artist_work", self_side: 1, target_table: "artist", types: &[] },
                RelSide { l_table: "l_work_work", self_side: 0, target_table: "work", types: &[] },
                RelSide { l_table: "l_work_work", self_side: 1, target_table: "work", types: &[] },
            ]
        ),
    )
}

fn artist_sql() -> String {
    format!(
        "SELECT a.gid::text, json_strip_nulls(json_build_object(
            'mbid', a.gid,
            'name', a.name,
            'sort_name', a.sort_name,
            'comment', nullif(a.comment, ''),
            'type', at.name,
            'gender', g.name,
            'area', ar.name,
            'begin', {begin},
            'end', {end},
            'ended', a.ended,
            'aliases', {aliases},
            'relationships', {rels}))
           FROM musicbrainz.artist a
           LEFT JOIN musicbrainz.artist_type at ON at.id = a.type
           LEFT JOIN musicbrainz.gender g ON g.id = a.gender
           LEFT JOIN musicbrainz.area ar ON ar.id = a.area
          WHERE a.gid = ANY($1::text[]::uuid[])",
        begin = date("a.begin_date"),
        end = date("a.end_date"),
        aliases = aliases("artist_alias", "artist", "a.id"),
        rels = relationships(
            "a.id",
            &[RelSide { l_table: "l_artist_artist", self_side: 0, target_table: "artist", types: &["member of band"] }]
        ),
    )
}
