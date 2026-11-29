//! The MVP walkthroughs (docs/mvp.md §5) as acceptance tests against the
//! `mvp` test instance, through the HTTP API: every use case must be
//! fulfilled by the API (D27).
//!
//! Assert only what the walkthrough guarantees and what should survive
//! changes to the data and noise ("Rachmaninov is among the suggestions"),
//! never exact lists or formatting.

use std::sync::OnceLock;

use kapellmeister_api::client::Client;
use kapellmeister_api::{PerformanceRow, Pill, Query, ResultType, Row};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const RACH_PC2: &str = "aca4167a-b927-41f5-a839-99cf9ad476cc";
const PROKOFIEV_PC3: &str = "7598a5f7-825a-42ee-8641-3ed34fcf08fc";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";
const TCHAIKOVSKY: &str = "9ddd7abc-9e1b-471d-8031-583bc6bc8be9";
const WISLOCKI: &str = "661f4239-b745-4240-921b-10597af60519";
const CHOPIN: &str = "09ff1fe8-d61c-4b98-bb82-18487c74d7b7";
const CHOPIN_PC1: &str = "5f7ded0a-9869-38e5-a9fd-8612919f1a94";

/// Build the database from the committed snapshot and serve it, once per
/// test run.
fn client() -> Client {
    static URL: OnceLock<String> = OnceLock::new();
    Client::new(URL.get_or_init(|| harness::serve_mvp("mvp-test").1))
}

fn query(types: &[ResultType], pills: &[Pill]) -> Query {
    Query { result_types: types.to_vec(), pills: pills.to_vec(), text: None }
}

fn artist(id: &str) -> Pill {
    Pill::Artist(id.into())
}

fn work(id: &str) -> Pill {
    Pill::Work(id.into())
}

fn suggested(e: &Client, q: &Query, text: &str) -> Vec<Pill> {
    e.suggest(q, text).unwrap().into_iter().map(|s| s.pill).collect()
}

fn performances(rows: Vec<Row>) -> Vec<PerformanceRow> {
    rows.into_iter()
        .map(|r| match r {
            Row::Performance(p) => p,
            other => panic!("expected only performance rows, got {other:?}"),
        })
        .collect()
}

// --- WP-ALL -----------------------------------------------------------------

#[test]
fn wp_all_typing_rachma_suggests_rachmaninov() {
    let e = client();
    let s = suggested(&e, &query(&[ResultType::Performance], &[]), "rachma");
    assert!(s.contains(&artist(RACHMANINOV)), "suggestions: {s:?}");
}

#[test]
fn wp_all_concerto_after_rachmaninov_pill_suggests_only_his_concertos() {
    let e = client();
    let s = suggested(&e, &query(&[ResultType::Performance], &[artist(RACHMANINOV)]), "concerto");
    assert!(s.contains(&work(RACH_PC3)), "suggestions: {s:?}");
    assert!(s.contains(&work(RACH_PC2)), "suggestions: {s:?}");
    assert!(!s.contains(&work(PROKOFIEV_PC3)), "Prokofiev must be excluded by the pill: {s:?}");
}

#[test]
fn wp_all_work_suggestions_name_their_composer() {
    let e = client();
    let s = e.suggest(&query(&[ResultType::Performance], &[]), "concerto").unwrap();
    let pc3 = s.iter().find(|s| s.pill == work(RACH_PC3)).expect("Rach 3 suggested");
    assert!(pc3.composers.iter().any(|a| a.id == RACHMANINOV), "{pc3:?}");
    let rach = e.suggest(&query(&[], &[]), "rachma").unwrap();
    assert!(rach.iter().filter(|s| matches!(s.pill, Pill::Artist(_))).all(|s| s.composers.is_empty()), "{rach:?}");
}

#[test]
fn wp_all_rach3_has_the_two_owned_performances() {
    let e = client();
    let rows = performances(
        e.results(&query(&[ResultType::Performance], &[artist(RACHMANINOV), work(RACH_PC3)]))
            .unwrap(),
    );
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
    let rows = performances(
        e.results(&query(&[ResultType::Performance], &[artist(RACHMANINOV), work(RACH_PC3)]))
            .unwrap(),
    );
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

// --- Result list (mvp.md glossary) ----------------------------------------

#[test]
fn result_list_orders_works_then_performances_then_albums() {
    let e = client();
    let rows = e.results(&query(&[], &[artist(RACHMANINOV)])).unwrap();
    let rank = |r: &Row| match r {
        Row::Work(_) => 0,
        Row::Performance(_) => 1,
        Row::Album(_) => 2,
    };
    let ranks: Vec<i32> = rows.iter().map(rank).collect();
    assert!(ranks.is_sorted(), "{ranks:?}");
    for kind in 0..3 {
        assert!(ranks.contains(&kind), "a Rachmaninov pill has rows of every type: {ranks:?}");
    }
}

// --- POP-ALB ----------------------------------------------------------------

#[test]
fn pop_alb_typing_beat_suggests_the_beatles() {
    let e = client();
    let s = suggested(&e, &query(&[ResultType::Album], &[]), "beat");
    assert!(s.contains(&artist(BEATLES)), "suggestions: {s:?}");
}

#[test]
fn pop_alb_beatles_albums_each_once_without_compilations() {
    let e = client();
    let rows = e.results(&query(&[ResultType::Album], &[artist(BEATLES)])).unwrap();
    let titles: Vec<String> = rows
        .iter()
        .map(|r| match r {
            Row::Album(a) => a.title.clone(),
            other => panic!("expected only album rows, got {other:?}"),
        })
        .collect();
    for t in ["Abbey Road", "Revolver"] {
        assert_eq!(titles.iter().filter(|x| *x == t).count(), 1, "{t} exactly once: {titles:?}");
    }
    assert!(
        !titles.iter().any(|t| t.contains("Change Our World")),
        "VA compilation with one Beatles track must not appear: {titles:?}"
    );
}

#[test]
fn pop_alb_expanding_abbey_road_shows_its_tracks() {
    let e = client();
    let rows = e.results(&query(&[ResultType::Album], &[artist(BEATLES)])).unwrap();
    let abbey = rows
        .iter()
        .find_map(|r| match r {
            Row::Album(a) if a.title == "Abbey Road" => Some(a),
            _ => None,
        })
        .expect("Abbey Road row");
    let x = e.album(&abbey.id).unwrap();
    assert_eq!(x.tracks.len(), 17, "{x:#?}");
}

// --- ALIAS ------------------------------------------------------------------

fn suggests(text: &str, pill: Pill) -> bool {
    suggested(&client(), &query(&[], &[]), text).contains(&pill)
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
    assert!(!suggests("piano concerto e minor", work(RACH_PC3)));
}

#[test]
fn alias_punctuation_only_suggests_nothing() {
    assert!(client().suggest(&query(&[], &[]), " - ").unwrap().is_empty());
}
