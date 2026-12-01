//! The HTTP API (decisions D23) against the `mvp` test instance: what is
//! specific to HTTP (transparency of the HTTP layer, error statuses) and the
//! committed OpenAPI spec (D28). The walkthroughs over HTTP are in
//! `walkthroughs.rs`.

use std::path::PathBuf;
use std::sync::OnceLock;

use harness::workspace_root;
use kapellmeister::query::Engine;
use kapellmeister_api::client::{Client, Error};
use kapellmeister_api::{GroupKey, Pill, Query, Row};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";

/// The database (own path: test binaries run in parallel) and one server on
/// it, started once per test run.
fn setup() -> &'static (PathBuf, String) {
    static SETUP: OnceLock<(PathBuf, String)> = OnceLock::new();
    SETUP.get_or_init(|| harness::serve_mvp("mvp-api-test"))
}

fn client() -> Client {
    Client::new(&setup().1)
}

fn engine() -> Engine {
    Engine::open(&setup().0).unwrap()
}

fn query(pills: Vec<Pill>) -> Query {
    Query { pills, ..Query::default() }
}

#[test]
fn http_answers_exactly_what_the_engine_answers() {
    let (c, e) = (client(), engine());
    let queries = [
        Query::default(),
        query(vec![Pill::Artist(RACHMANINOV.into())]),
        query(vec![Pill::Artist(BEATLES.into())]),
        Query { text: Some("abbey".into()), ..Query::default() },
        Query { grouping: vec![GroupKey::Composer, GroupKey::Album], ..Query::default() },
    ];
    for q in &queries {
        assert_eq!(c.results(q).unwrap(), e.results(q).unwrap(), "results for {q:?}");
        for text in ["con", "чайковский", "rach 3 arge"] {
            let q = &Query { text: Some(text.into()), ..q.clone() };
            assert_eq!(c.suggest(q).unwrap(), e.suggest(q).unwrap(), "suggest {text} for {q:?}");
        }
    }
    for row in e.results(&Query::default()).unwrap().rows() {
        match row {
            Row::Performance(p) => assert_eq!(c.performance(&p.id).unwrap(), e.performance(&p.id).unwrap().unwrap()),
            Row::Album(a) => assert_eq!(c.album(&a.id).unwrap(), e.album(&a.id).unwrap().unwrap()),
        }
    }
    assert_eq!(c.work(RACH_PC3).unwrap(), e.work(RACH_PC3).unwrap().unwrap());
    let a = c.artist(RACHMANINOV).unwrap();
    assert_eq!(a, e.artist(RACHMANINOV).unwrap().unwrap());
    assert!(a.name.contains("Rachmanin"), "{a:?}");
}

#[test]
fn entity_summary_equals_its_result_row() {
    let (c, e) = (client(), engine());
    for row in e.results(&Query::default()).unwrap().rows() {
        match row {
            Row::Performance(p) => assert_eq!(&c.performance(&p.id).unwrap().summary, p),
            Row::Album(a) => assert_eq!(&c.album(&a.id).unwrap().summary, a),
        }
    }
}

#[test]
fn unknown_entity_is_404_and_kinds_do_not_mix() {
    let c = client();
    let results = c.results(&Query::default()).unwrap();
    let album_id = results.rows().into_iter().find(|r| matches!(r, Row::Album(_))).expect("an album row").id().to_string();
    for result in [c.performance("no-such-id").map(|_| ()), c.performance(&album_id).map(|_| ())] {
        match result {
            Err(Error::Api { status: 404, message }) => assert!(message.contains("performance"), "{message}"),
            other => panic!("expected 404, got {other:?}"),
        }
    }
    for result in [c.artist(RACH_PC3).map(|_| ()), c.work(RACHMANINOV).map(|_| ())] {
        assert!(matches!(result, Err(Error::Api { status: 404, .. })), "{result:?}");
    }
}

#[test]
fn malformed_request_is_a_client_error_with_a_message() {
    let resp = ureq_post("/api/suggest", r#"{"pills": "x"}"#);
    assert!((400..500).contains(&resp.0), "status {}", resp.0);
    let body: serde_json::Value = serde_json::from_str(&resp.1).expect("JSON error body");
    assert!(body["error"].as_str().is_some_and(|m| !m.is_empty()), "{body}");
}

#[test]
fn repeated_group_key_is_rejected() {
    let q = Query { grouping: vec![GroupKey::Album, GroupKey::Work, GroupKey::Album], ..Query::default() };
    assert!(matches!(client().results(&q), Err(Error::Api { status: 400, .. })));
}

#[test]
fn committed_openapi_spec_is_current() {
    let path = workspace_root().join("crates/api/openapi.json");
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        committed == kapellmeister::serve::openapi_json(),
        "{} is stale: run `cargo km openapi > crates/api/openapi.json`",
        path.display()
    );
}

#[test]
fn served_spec_is_the_generated_one() {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut resp = agent.get(format!("{}/api/openapi.json", setup().1)).call().unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let served: serde_json::Value = resp.body_mut().read_json().unwrap();
    let generated: serde_json::Value = serde_json::from_str(&kapellmeister::serve::openapi_json()).unwrap();
    assert_eq!(served, generated);
}

/// Raw POST, bypassing the typed client: `(status, body)`.
fn ureq_post(path: &str, body: &str) -> (u16, String) {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    let mut resp = agent
        .post(format!("{}{path}", setup().1))
        .header("content-type", "application/json")
        .send(body)
        .unwrap();
    (resp.status().as_u16(), resp.body_mut().read_to_string().unwrap())
}
