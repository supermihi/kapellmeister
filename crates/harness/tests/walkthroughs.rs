//! The stories (docs/stories/) as acceptance tests against the
//! `mvp` test instance, through the HTTP API: every use case must be
//! fulfilled by the API (D27).
//!
//! Assert only what the story guarantees and what should survive
//! changes to the data and noise ("Rachmaninov is among the suggestions"),
//! never exact lists or formatting.

use std::sync::OnceLock;

use kapellmeister_api::client::Client;
use kapellmeister_api::{Entity, Group, GroupKey, Node, PerformanceRow, Pill, Query, Role, Row, Suggestion};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const RACH_PC2: &str = "aca4167a-b927-41f5-a839-99cf9ad476cc";
const PROKOFIEV_PC3: &str = "7598a5f7-825a-42ee-8641-3ed34fcf08fc";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";
const TCHAIKOVSKY: &str = "9ddd7abc-9e1b-471d-8031-583bc6bc8be9";
const WISLOCKI: &str = "661f4239-b745-4240-921b-10597af60519";
const CHOPIN: &str = "09ff1fe8-d61c-4b98-bb82-18487c74d7b7";
const CHOPIN_PC1: &str = "5f7ded0a-9869-38e5-a9fd-8612919f1a94";
const ARGERICH: &str = "3bb8b89e-5700-4d7a-aa0b-d48f8706831d";
const RACH_PRELUDES_OP23: &str = "820e42e0-a3ea-4d23-981b-16e20ccd87e9";
const RACH_PRELUDES_OP32: &str = "b1fc68bd-e444-40d7-b019-5623cce498dd";
const HARRISON: &str = "42a8f507-8412-4611-854f-926571049fa0";
const LENNON: &str = "4d5447d7-c61c-4120-ba1b-d7f471d385b9";
const NORMAN_JONES: &str = "17ee462b-d251-40f6-96dd-8605114e851a";
const MILES_DAVIS: &str = "561d854a-6a28-4aa7-8c99-323e6ce46c2a";
const COLTRANE: &str = "b625448e-bf4a-41c3-a421-72ad46cdb831";
/// Release group "Rachmaninoff 3 / Tchaikovsky 1" (Argerich, Philips).
const PHILIPS_ALBUM: &str = "a298c867-56c2-30d3-a7d8-3957db844a38";

/// Build the database from the committed snapshot and serve it, once per
/// test run.
fn client() -> Client {
    static URL: OnceLock<String> = OnceLock::new();
    Client::new(URL.get_or_init(|| harness::serve_mvp("mvp-test").1))
}

fn query(pills: &[Pill]) -> Query {
    Query { pills: pills.to_vec(), ..Query::default() }
}

fn artist(id: &str) -> Pill {
    Pill::Artist(id.into())
}

fn work(id: &str) -> Pill {
    Pill::Work(id.into())
}

/// `q` with the search field's text set to `text`.
fn typed(q: &Query, text: &str) -> Query {
    Query { text: Some(text.into()), ..q.clone() }
}

fn suggestions(e: &Client, q: &Query, text: &str) -> Vec<Suggestion> {
    e.suggest(&typed(q, text)).unwrap()
}

fn suggested(e: &Client, q: &Query, text: &str) -> Vec<Pill> {
    suggestions(e, q, text).into_iter().map(|s| s.entity.pill()).collect()
}

/// The results of `q`: rows with whether they are direct, in order.
fn results(q: &Query) -> Vec<(Row, bool)> {
    let nodes = client().results(q).unwrap().nodes;
    nodes
        .into_iter()
        .map(|n| match n {
            Node::Result(r) => (r.row, r.via.is_empty()),
            Node::Group(g) => panic!("ungrouped results have no groups: {g:?}"),
        })
        .collect()
}

/// The ids of all results of `q`, in order.
fn ids(q: &Query) -> Vec<String> {
    results(q).iter().map(|(r, _)| r.id().to_string()).collect()
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

/// The performances among the direct or indirect results of `q`.
fn performances(q: &Query, direct: bool) -> Vec<PerformanceRow> {
    results(q)
        .into_iter()
        .filter_map(|(r, d)| match r {
            Row::Performance(p) if d == direct => Some(p),
            _ => None,
        })
        .collect()
}

/// The titles of the albums among the results of `q`.
fn albums(q: &Query) -> Vec<String> {
    results(q)
        .into_iter()
        .filter_map(|(r, _)| match r {
            Row::Album(a) => Some(a.title),
            Row::Performance(_) => None,
        })
        .collect()
}

// --- WP-ALL -----------------------------------------------------------------

#[test]
fn wp_all_typing_rachma_suggests_rachmaninov() {
    let e = client();
    let s = suggested(&e, &query(&[]), "rachma");
    assert!(s.contains(&artist(RACHMANINOV)), "suggestions: {s:?}");
}

#[test]
fn wp_all_concerto_after_rachmaninov_pill_suggests_only_his_concertos() {
    let e = client();
    let s = suggested(&e, &query(&[artist(RACHMANINOV)]), "concerto");
    assert!(s.contains(&work(RACH_PC3)), "suggestions: {s:?}");
    assert!(s.contains(&work(RACH_PC2)), "suggestions: {s:?}");
    assert!(!s.contains(&work(PROKOFIEV_PC3)), "Prokofiev must be excluded by the pill: {s:?}");
}

#[test]
fn wp_all_work_suggestions_name_their_composer() {
    let e = client();
    let s = suggestions(&e, &query(&[]), "concerto");
    let pc3 = s.iter().find(|s| s.entity.pill() == work(RACH_PC3)).expect("Rach 3 suggested");
    assert!(matches!(&pc3.entity, Entity::Work(w) if w.composers.iter().any(|a| a.id == RACHMANINOV)), "{pc3:?}");
}

#[test]
fn wp_all_rach3_has_the_two_owned_performances() {
    let rows = performances(&query(&[artist(RACHMANINOV), work(RACH_PC3)]), true);
    assert_eq!(rows.len(), 2, "one row per performance: {rows:#?}");

    let find = |name: &str| {
        rows.iter()
            .find(|r| r.performers().iter().any(|p| p.name.contains(name)))
            .unwrap_or_else(|| panic!("no performance with {name}: {rows:#?}"))
    };
    let argerich = find("Argerich");
    assert_eq!(argerich.year, Some(1982));
    assert_eq!(argerich.owned_on.len(), 2, "owned on the Philips CD and the Klavier Kaiser box");
    assert!(argerich.performers().iter().any(|p| p.name.contains("Chailly")));
    assert!(argerich.composers().iter().any(|a| a.id == RACHMANINOV), "the row credits the composer: {argerich:#?}");
    assert!(argerich.performers().iter().all(|a| a.id != RACHMANINOV), "the composer does not perform: {argerich:#?}");

    let gilels = find("Gilels");
    assert_eq!(gilels.year, Some(1949));
    assert_eq!(gilels.owned_on.len(), 1);
    assert!(gilels.performers().iter().any(|p| p.name.contains("Kondrashin")));
}

#[test]
fn wp_all_expanding_argerich_shows_three_movements_on_two_albums() {
    let e = client();
    let rows = performances(&query(&[artist(RACHMANINOV), work(RACH_PC3)]), true);
    let argerich = rows
        .iter()
        .find(|r| r.performers().iter().any(|p| p.name.contains("Argerich")))
        .expect("Argerich row");
    let x = e.performance(&argerich.id).unwrap();
    assert_eq!(x.recordings.len(), 3, "each movement recording once, however many copies: {x:#?}");
    assert_eq!(x.owned_on.len(), 2, "the two albums: {x:#?}");
    for c in &x.owned_on {
        assert_eq!(c.tracks.len(), 3, "track positions on {}: {x:#?}", c.album);
    }
    for t in &x.recordings {
        assert!(
            !t.title.to_lowercase().contains("op. 30"),
            "movement titles do not repeat the concerto's name: {x:#?}"
        );
    }
}

// --- WP-ALL-FREE ------------------------------------------------------------

/// Rachmaninov performances that are direct results.
fn rach_performances(text: Option<&str>, pills: &[Pill]) -> Vec<String> {
    let mut all = vec![artist(RACHMANINOV)];
    all.extend_from_slice(pills);
    let q = Query { text: text.map(String::from), ..query(&all) };
    sorted(performances(&q, true).into_iter().map(|p| p.id).collect())
}

#[test]
fn wp_all_free_concerto_finds_his_concertos_album_titles_only_indirectly() {
    let concerto = rach_performances(Some("concerto"), &[]);
    let pc2_pc3 = sorted([rach_performances(None, &[work(RACH_PC2)]), rach_performances(None, &[work(RACH_PC3)])].concat());
    assert!(!pc2_pc3.is_empty());
    assert_eq!(concerto, pc2_pc3, "the PC2 and PC3 performances, nothing else");
    for preludes in [RACH_PRELUDES_OP23, RACH_PRELUDES_OP32] {
        let preludes = rach_performances(None, &[work(preludes)]);
        assert!(!preludes.is_empty(), "the Richter preludes are owned");
        assert!(
            preludes.iter().all(|p| !concerto.contains(p)),
            "performances matching by an album title are indirect (\"Piano Concerto no. 2 / 6 Préludes\")"
        );
    }
}

#[test]
fn wp_all_free_concerto_3_is_the_two_rach3_performances() {
    let free = rach_performances(Some("concerto 3"), &[]);
    assert_eq!(free.len(), 2);
    assert_eq!(free, rach_performances(None, &[work(RACH_PC3)]), "the rows of WP-ALL step 7");
}

#[test]
fn wp_all_free_digit_words_match_whole_words_only() {
    // "3" is not in "Op. 30", nor in PC2's "op. 18"; "30" is.
    assert_eq!(rach_performances(Some("3"), &[]), rach_performances(None, &[work(RACH_PC3)]));
    assert_eq!(rach_performances(Some("30"), &[]), rach_performances(None, &[work(RACH_PC3)]));
    assert!(rach_performances(Some("0"), &[]).is_empty());
}

#[test]
fn wp_all_free_concerto_3_suggests_pc3_for_both_words() {
    let s = suggestions(&client(), &query(&[artist(RACHMANINOV)]), "concerto 3");
    let pc3 = s.iter().find(|s| s.entity.pill() == work(RACH_PC3)).expect("PC3 suggested");
    assert_eq!(pc3.remaining_text, "", "PC3 matches both words: {s:?}");
    assert!(s.iter().all(|x| x.entity.pill() != work(RACH_PC2)), "PC2 is not consistent with `3`: {s:?}");
}

#[test]
fn wp_all_free_names_of_parts_do_not_match() {
    assert!(rach_performances(Some("concerto finale"), &[]).is_empty(), "movement III is titled \"Finale\"");
}

// --- WP-ONE -------------------------------------------------------------------

/// The Argerich Rach 3 performance (WP-ALL).
fn argerich_rach3() -> String {
    let rows = performances(&query(&[artist(ARGERICH), work(RACH_PC3)]), true);
    assert_eq!(rows.len(), 1, "{rows:#?}");
    rows[0].id.clone()
}

#[test]
fn wp_one_each_word_matches_a_different_entity() {
    let q = typed(&Query::default(), "rach 3 arge");
    let perfs: Vec<String> = performances(&q, true).into_iter().map(|p| p.id).collect();
    assert_eq!(perfs, [argerich_rach3()], "only Argerich's Rach 3, not Gilels's, not her Prokofiev or Tchaikovsky");
    assert!(ids(&q).iter().any(|id| id == PHILIPS_ALBUM), "the album crediting both with a \"3\" in its title");
}

#[test]
fn wp_one_picking_argerich_keeps_the_other_words() {
    let e = client();
    let s = suggestions(&e, &Query::default(), "rach 3 arge");
    let argerich = s.iter().find(|s| s.entity.pill() == artist(ARGERICH)).expect("Argerich suggested");
    assert_eq!(argerich.remaining_text, "rach 3");
    let free = results(&typed(&Query::default(), "rach 3 arge"));
    let picked = results(&typed(&query(&[artist(ARGERICH)]), &argerich.remaining_text));
    assert_eq!(picked, free, "the same result list");
}

// --- Result list (docs/reference/ui.md) ----------------------------------------

#[test]
fn direct_results_come_first_and_indirect_ones_can_be_hidden() {
    let q = typed(&Query::default(), "concerto 3 kondrashin");
    let all = results(&q);
    let direct: Vec<(Row, bool)> = all.iter().filter(|(_, d)| *d).cloned().collect();
    assert!(all.starts_with(&direct) && direct.len() < all.len(), "{all:#?}");
    let hidden = Query { hide_indirect: true, ..q.clone() };
    assert_eq!(results(&hidden), direct);
    assert_eq!(client().results(&hidden).unwrap().hidden as usize, all.len() - direct.len());
}

/// The groups of `q`, grouped by `keys`.
fn grouped(q: &Query, keys: &[GroupKey]) -> Vec<Group> {
    let nodes = client().results(&Query { grouping: keys.to_vec(), ..q.clone() }).unwrap().nodes;
    nodes.into_iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect()
}

/// The results directly in a group.
fn leaves(g: &Group) -> Vec<kapellmeister_api::ResultNode> {
    g.nodes.iter().filter_map(|n| if let Node::Result(r) = n { Some(r.clone()) } else { None }).collect()
}

fn group<'a>(groups: &'a [Group], name: &str) -> &'a Group {
    groups.iter().find(|g| g.key.name().contains(name)).unwrap_or_else(|| panic!("no group {name}: {groups:#?}"))
}

// --- Subsumption (D41) -----------------------------------------------------------

#[test]
fn an_album_stands_for_its_songs_unless_a_word_singles_one_out() {
    let q = typed(&Query::default(), "beatles");
    assert!(albums(&q).contains(&"Abbey Road".to_string()));
    let songs: Vec<String> = performances(&q, true).into_iter().map(|p| p.work).collect();
    assert_eq!(songs, ["Across the Universe"], "only the song not on a matching album");
    let octopus = typed(&Query::default(), "beatles octopus");
    assert!(performances(&octopus, true).iter().any(|p| p.work.contains("Octopus")));
}

#[test]
fn concertos_are_listed_next_to_their_album() {
    let q = query(&[artist(ARGERICH)]);
    assert!(ids(&q).iter().any(|id| id == PHILIPS_ALBUM) && ids(&q).contains(&argerich_rach3()));
}

// --- ALB-ARTIST --------------------------------------------------------------------

#[test]
fn alb_artist_grouped_by_album_direct_ones_first() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Album]);
    let philips = group(&groups, "Rachmaninoff 3");
    assert!(!philips.indirect && philips.matches == 2, "{philips:#?}");
    assert!(leaves(philips).iter().all(|r| r.row.id() != PHILIPS_ALBUM), "an album does not contain itself");
    let kaiser = group(&groups, "Klavier Kaiser");
    let Entity::Album(row) = &kaiser.key else { panic!("{kaiser:#?}") };
    assert!(kaiser.indirect && kaiser.matches < row.performances, "{kaiser:#?}");
    assert!(groups.iter().map(|g| g.indirect).is_sorted(), "{groups:#?}");
}

#[test]
fn hiding_an_indirect_album_keeps_its_direct_performances() {
    let q = query(&[artist(ARGERICH)]);
    let scherzo = |q: &Query| client().results(q).unwrap().rows().iter().any(|r| matches!(r, Row::Performance(p) if p.work.contains("Scherzo")));
    let hidden = Query { hide_indirect: true, grouping: vec![GroupKey::Album], ..q.clone() };
    assert!(grouped(&hidden, &[GroupKey::Album]).iter().all(|g| !g.indirect));
    assert!(scherzo(&hidden), "owned only on the box");
    assert_eq!(client().results(&hidden).unwrap().hidden, 1);
}

#[test]
fn an_album_may_match_without_any_of_its_performances() {
    let groups = grouped(&query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]), &[GroupKey::Album]);
    let philips = group(&groups, "Rachmaninoff 3");
    assert!(!philips.indirect && philips.matches == 0 && philips.nodes.is_empty(), "{philips:#?}");
}

#[test]
fn results_within_an_album_are_in_track_order() {
    let groups = grouped(&query(&[artist(BEATLES)]), &[GroupKey::Album]);
    let abbey = group(&groups, "Abbey Road");
    assert_eq!(abbey.by, GroupKey::Album);
    let rows = leaves(abbey);
    let Row::Performance(first) = &rows[0].row else { panic!("{abbey:#?}") };
    let Row::Performance(last) = &rows[rows.len() - 1].row else { panic!("{abbey:#?}") };
    assert_eq!((first.work.as_str(), last.work.as_str()), ("Come Together", "Her Majesty"));
}

// --- ARTIST-COMPOSER -----------------------------------------------------------------

#[test]
fn artist_composer_grouped_by_composer() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Composer]);
    for id in [RACHMANINOV, TCHAIKOVSKY, CHOPIN] {
        assert!(groups.iter().any(|g| g.key.pill() == artist(id)), "{id}: {groups:#?}");
    }
}

#[test]
fn nested_groups_judge_albums_by_the_query() {
    let groups = grouped(&query(&[artist(ARGERICH)]), &[GroupKey::Composer, GroupKey::Album]);
    let rach = groups.iter().find(|g| g.key.pill() == artist(RACHMANINOV)).expect("Rachmaninov");
    let inner: Vec<&Group> = rach.nodes.iter().filter_map(|n| if let Node::Group(g) = n { Some(g) } else { None }).collect();
    let philips = inner.iter().find(|g| g.key.pill() == Pill::Album(PHILIPS_ALBUM.into())).expect("the album");
    assert!(!philips.indirect && philips.matches == 1, "{philips:#?}");
}

#[test]
fn performers_do_not_include_pills_or_mere_composers() {
    let groups = grouped(&query(&[artist(ARGERICH), work(RACH_PC3)]), &[GroupKey::Performer]);
    assert!(groups.iter().any(|g| g.key.name().contains("Chailly")), "{groups:#?}");
    assert!(groups.iter().all(|g| ![artist(ARGERICH), artist(RACHMANINOV)].contains(&g.key.pill())), "{groups:#?}");
}

#[test]
fn grouped_without_the_album_key_performances_stand_for_their_albums() {
    let albums = |q: &Query, keys: &[GroupKey]| -> Vec<String> {
        let r = client().results(&Query { grouping: keys.to_vec(), ..q.clone() }).unwrap();
        r.rows().into_iter().filter(|r| matches!(r, Row::Album(_))).map(|r| r.id().to_string()).collect()
    };
    assert!(albums(&query(&[artist(ARGERICH)]), &[GroupKey::Composer]).is_empty());
    let both = query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]);
    assert_eq!(albums(&both, &[GroupKey::Composer]), [PHILIPS_ALBUM], "no performance matches both");
    let abbey = typed(&Query::default(), "abbey road");
    assert_eq!(albums(&abbey, &[GroupKey::Composer]).len(), 1, "its performances are only indirect");
}

#[test]
fn results_without_a_composer_are_still_grouped_by_album() {
    let q = typed(&Query::default(), "beat happening");
    let nodes = client().results(&Query { grouping: vec![GroupKey::Composer, GroupKey::Album], ..q }).unwrap().nodes;
    assert!(nodes.iter().all(|n| matches!(n, Node::Group(_))), "{nodes:#?}");
    assert!(nodes.iter().any(|n| matches!(n, Node::Group(g) if g.key.name() == "Beat Happening")), "{nodes:#?}");
}

// --- WORKS-COMPOSER --------------------------------------------------------------------

#[test]
fn works_composer_grouped_by_work_with_counts() {
    let groups = grouped(&query(&[artist(RACHMANINOV)]), &[GroupKey::Work]);
    let pc3 = groups.iter().find(|g| g.key.pill() == work(RACH_PC3)).expect("PC3");
    assert_eq!((pc3.matches, leaves(pc3).len()), (2, 2), "{pc3:#?}");
}

// --- Matching (D15) -------------------------------------------------------------

/// The Préludes borrow the "Piano Concerto" of their album's title.
#[test]
fn borrowing_results_name_the_album() {
    let q = typed(&query(&[artist(RACHMANINOV)]), "concerto");
    let groups = grouped(&q, &[GroupKey::Album]);
    let borrowing: Vec<_> = groups.iter().flat_map(leaves).filter(|r| !r.via.is_empty()).collect();
    assert!(!borrowing.is_empty(), "{groups:#?}");
    assert!(borrowing.iter().all(|r| r.via.iter().all(|a| a.title.contains("Concerto"))), "{borrowing:#?}");
}

#[test]
fn words_may_match_a_song_and_its_album() {
    let q = typed(&Query::default(), "octopus abbey");
    let perfs = performances(&q, false);
    assert!(perfs.len() == 1 && perfs[0].work.contains("Octopus"), "{perfs:#?}");
    assert!(albums(&q).is_empty(), "the album has no \"octopus\" of its own");
}

/// An album credit holds for some of its performances, not for each.
#[test]
fn album_credits_do_not_match_its_performances() {
    assert!(performances(&query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]), true).is_empty());
    let rows = results(&query(&[artist(RACHMANINOV), artist(TCHAIKOVSKY)]));
    assert!(rows.iter().any(|(r, _)| r.id() == PHILIPS_ALBUM), "but the album is a result: {rows:#?}");
}

// --- BOX-RESTRICT ----------------------------------------------------------------

#[test]
fn box_restrict_album_is_suggested_and_restricts() {
    let s = suggestions(&client(), &Query::default(), "klavier kaiser");
    let kaiser = s.iter().find(|s| matches!(&s.entity, Entity::Album(_))).expect("the box is suggested");
    let Entity::Album(row) = &kaiser.entity else { unreachable!() };
    let pill = kaiser.entity.pill();
    assert_eq!(albums(&query(std::slice::from_ref(&pill))), [row.title.clone()]);
    assert!(performances(&query(std::slice::from_ref(&pill)), true).is_empty(), "the album stands for its contents");
    let groups = grouped(&typed(&query(std::slice::from_ref(&pill)), "concerto"), &[GroupKey::Album]);
    assert_eq!(groups.iter().map(|g| g.key.name()).collect::<Vec<_>>(), [row.title.as_str()], "no other album is a group");
    let concertos = performances(&typed(&query(std::slice::from_ref(&pill)), "concerto"), true);
    assert!(!concertos.is_empty() && concertos.len() < row.performances as usize);
    assert!(concertos.iter().all(|p| p.owned_on.contains(&row.title)), "{concertos:#?}");
}

// --- POP-ALB ----------------------------------------------------------------

#[test]
fn pop_alb_typing_beat_suggests_the_beatles() {
    let e = client();
    let s = suggested(&e, &query(&[]), "beat");
    assert!(s.contains(&artist(BEATLES)), "suggestions: {s:?}");
}

#[test]
fn pop_alb_beatles_albums_each_once_without_compilations() {
    let titles = albums(&query(&[artist(BEATLES)]));
    for t in ["Abbey Road", "Revolver"] {
        assert_eq!(titles.iter().filter(|x| *x == t).count(), 1, "{t} exactly once: {titles:?}");
    }
    assert!(
        !titles.iter().any(|t| t.contains("Change Our World")),
        "a VA compilation with one Beatles track is not a direct result: {titles:?}"
    );
}

#[test]
fn pop_alb_expanding_abbey_road_shows_its_tracks() {
    let rows = results(&query(&[artist(BEATLES)]));
    let abbey = rows
        .iter()
        .find_map(|(r, _)| match r {
            Row::Album(a) if a.title == "Abbey Road" => Some(a),
            _ => None,
        })
        .expect("Abbey Road row");
    let x = client().album(&abbey.id).unwrap();
    assert_eq!(x.tracks.len(), 17, "{x:#?}");
}

// --- Main and side performers (D32) ------------------------------------------

/// The performance row whose work (or recording name) is `name`, found by
/// typing it.
fn performance_named(name: &str) -> PerformanceRow {
    let rows = performances(&typed(&query(&[]), name), true);
    rows.into_iter().find(|r| r.work == name).unwrap_or_else(|| panic!("no performance {name}"))
}

fn roles_of(row: &PerformanceRow, artist: &str) -> Vec<Role> {
    row.credits.iter().filter(|c| c.artist.id == artist).map(|c| c.role).collect()
}

#[test]
fn band_members_are_folded_into_the_credited_band() {
    let row = performance_named("Yellow Submarine");
    assert_eq!(row.performers().first().map(|a| a.id.as_str()), Some(BEATLES), "{row:#?}");
    assert!(roles_of(&row, HARRISON).is_empty(), "Harrison plays as a Beatle, not individually: {row:#?}");
}

#[test]
fn session_players_are_side_performers() {
    let row = performance_named("Eleanor Rigby");
    assert_eq!(roles_of(&row, NORMAN_JONES), [Role::Side], "{row:#?}");
    assert!(row.side_performers().iter().any(|a| a.id == NORMAN_JONES));
    assert!(row.performers().iter().all(|a| a.id != NORMAN_JONES));
}

#[test]
fn jazz_sidemen_stay_searchable_as_side_performers() {
    let row = performance_named("So What");
    assert_eq!(row.performers().first().map(|a| a.id.as_str()), Some(MILES_DAVIS), "{row:#?}");
    assert_eq!(roles_of(&row, COLTRANE), [Role::Side], "{row:#?}");
    let rows = performances(&query(&[artist(COLTRANE)]), true);
    assert!(rows.iter().any(|r| r.id == row.id), "a side performer is still a pill: {rows:#?}");
}

#[test]
fn classical_main_performers_in_credit_order() {
    let rows = performances(&query(&[work(RACH_PC3), artist(ARGERICH)]), true);
    let [row] = rows.as_slice() else { panic!("one Argerich Rach 3: {rows:#?}") };
    let performers = row.performers();
    assert_eq!(performers.first().map(|a| a.id.as_str()), Some(ARGERICH), "{row:#?}");
    assert!(performers.iter().any(|a| a.name.contains("Chailly")), "{row:#?}");
    assert!(row.side_performers().is_empty(), "{row:#?}");
}

#[test]
fn side_only_matches_rank_below_main_credits() {
    let s = suggested(&client(), &query(&[]), "jo");
    let pos = |id: &str| s.iter().position(|p| *p == artist(id)).unwrap_or_else(|| panic!("{id} suggested: {s:?}"));
    assert!(pos(LENNON) < pos(COLTRANE), "{s:?}");
}

// --- ALIAS ------------------------------------------------------------------

fn suggests(text: &str, pill: Pill) -> bool {
    suggested(&client(), &query(&[]), text).contains(&pill)
}

#[test]
fn alias_any_spelling_of_tchaikovsky() {
    for t in ["tschaikowski", "tchaikovsky", "чайковский"] {
        assert!(suggests(t, artist(TCHAIKOVSKY)), "{t}");
    }
}

#[test]
fn alias_case_and_diacritics_never_matter() {
    assert!(suggests("wislocki", artist(WISLOCKI)), "ł → l");
    assert!(suggests("wisłocki", artist(WISLOCKI)));
    assert!(suggests("FRÉDÉRIC", artist(CHOPIN)));
}

#[test]
fn alias_german_and_english_work_names_words_in_any_order() {
    assert!(suggests("klavierkonzert e-moll", work(CHOPIN_PC1)));
    assert!(suggests("piano concerto e minor", work(CHOPIN_PC1)));
    // All typed words match the name together: listed first, replacing all
    // of them. The Rach 3 (D minor) may follow, matching only `minor`.
    let s = suggestions(&client(), &query(&[]), "piano concerto e minor");
    assert_eq!((s[0].entity.pill(), s[0].remaining_text.as_str()), (work(CHOPIN_PC1), ""), "{s:?}");
    assert!(s.iter().filter(|x| x.entity.pill() == work(RACH_PC3)).all(|x| x.remaining_text == "piano concerto e"), "{s:?}");
}

#[test]
fn alias_punctuation_only_suggests_nothing() {
    assert!(suggestions(&client(), &query(&[]), " - ").is_empty());
}
