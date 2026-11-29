//! Name matching in the search field (decisions D9, D17), against the `mvp`
//! instance. Like the walkthroughs, assert only stable properties.

use std::path::PathBuf;
use std::sync::OnceLock;

use harness::{Instance, workspace_root};
use kapellmeister::query::{Engine, Pill, Query};

const CHOPIN: &str = "09ff1fe8-d61c-4b98-bb82-18487c74d7b7";
const WISLOCKI: &str = "661f4239-b745-4240-921b-10597af60519";
const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";

fn engine() -> Engine {
    static DB: OnceLock<PathBuf> = OnceLock::new();
    let db = DB.get_or_init(|| {
        let db = workspace_root().join("target/instances/mvp-search-test/km.sqlite");
        Instance::new("mvp").rebuild(&db).expect("rebuilding the mvp instance");
        db
    });
    Engine::open(db).unwrap()
}

fn suggests(text: &str, artist: &str) -> bool {
    let s = engine().suggest(&Query::default(), text).unwrap();
    s.iter().any(|s| s.pill == Pill::Artist(artist.into()))
}

#[test]
fn typed_text_ignores_diacritics_and_case() {
    assert!(suggests("frederic chopin", CHOPIN));
    assert!(suggests("FRÉDÉRIC", CHOPIN));
}

#[test]
fn letters_without_decomposition_are_folded() {
    assert!(suggests("wislocki", WISLOCKI), "ł → l");
    assert!(suggests("wisłocki", WISLOCKI));
}

#[test]
fn every_typed_word_is_a_prefix_in_any_order() {
    assert!(suggests("rachm serg", RACHMANINOV));
    assert!(!suggests("rachm chopin", RACHMANINOV));
}

#[test]
fn punctuation_only_suggests_nothing() {
    assert!(engine().suggest(&Query::default(), " - ").unwrap().is_empty());
}
