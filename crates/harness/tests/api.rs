//! The HTTP API (decisions D23) against the `mvp` test instance: the
//! walkthrough flow over HTTP, transparency of the HTTP layer, error statuses.

use std::path::PathBuf;
use std::sync::OnceLock;

use harness::{Instance, workspace_root};
use kapellmeister::query::Engine;
use kapellmeister_api::client::{Client, Error};
use kapellmeister_api::{Pill, Query, ResultType, Row};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";

/// The database (own path: test binaries run in parallel) and one server on
/// it, started once per test run.
fn setup() -> &'static (PathBuf, String) {
    static SETUP: OnceLock<(PathBuf, String)> = OnceLock::new();
    SETUP.get_or_init(|| {
        let db = workspace_root().join("target/instances/mvp-api-test/km.sqlite");
        Instance::new("mvp").rebuild(&db).expect("rebuilding the mvp instance");
        let addr = kapellmeister::serve::spawn(&db, "127.0.0.1:0".parse().unwrap()).expect("starting the server");
        (db, format!("http://{addr}"))
    })
}

fn client() -> Client {
    Client::new(&setup().1)
}

fn engine() -> Engine {
    Engine::open(&setup().0).unwrap()
}

fn query(types: &[ResultType], pills: Vec<Pill>) -> Query {
    Query { result_types: types.to_vec(), pills, text: None }
}

#[test]
fn wp_all_over_http() {
    let c = client();
    let mut q = query(&[ResultType::Performance], vec![]);

    let s = c.suggest(&q, "rachma").unwrap();
    let rach = s.iter().find(|s| s.pill == Pill::Artist(RACHMANINOV.into())).expect("Rachmaninov suggested");
    q.pills.push(rach.pill.clone());

    let s = c.suggest(&q, "concerto").unwrap();
    let pc3 = s.iter().find(|s| s.pill == Pill::Work(RACH_PC3.into())).expect("PC3 suggested");
    q.pills.push(pc3.pill.clone());

    let rows = c.results(&q).unwrap();
    assert_eq!(rows.len(), 2, "{rows:#?}");
    let argerich = rows
        .iter()
        .find_map(|r| match r {
            Row::Performance(p) if p.performers.iter().any(|n| n.contains("Argerich")) => Some(p),
            _ => None,
        })
        .expect("Argerich row");
    let x = c.performance(&argerich.id).unwrap();
    assert_eq!(&x.summary, argerich);
    assert_eq!(x.recordings.len(), 3, "{x:#?}");
    assert_eq!(x.owned_on.len(), 2, "{x:#?}");
}

#[test]
fn http_answers_exactly_what_the_engine_answers() {
    let (c, e) = (client(), engine());
    let queries = [
        Query::default(),
        query(&[ResultType::Performance], vec![Pill::Artist(RACHMANINOV.into())]),
        query(&[ResultType::Album], vec![Pill::Artist(BEATLES.into())]),
        Query { text: Some("abbey".into()), ..Query::default() },
    ];
    for q in &queries {
        assert_eq!(c.results(q).unwrap(), e.results(q).unwrap(), "results for {q:?}");
        for text in ["con", "чайковский"] {
            assert_eq!(c.suggest(q, text).unwrap(), e.suggest(q, text).unwrap(), "suggest {text} for {q:?}");
        }
    }
    for row in e.results(&Query::default()).unwrap() {
        match row {
            Row::Performance(p) => assert_eq!(c.performance(&p.id).unwrap(), e.performance(&p.id).unwrap().unwrap()),
            Row::Album(a) => assert_eq!(c.album(&a.id).unwrap(), e.album(&a.id).unwrap().unwrap()),
            Row::Work(_) => {}
        }
    }
}

#[test]
fn entity_summary_equals_its_result_row() {
    let (c, e) = (client(), engine());
    for row in e.results(&Query::default()).unwrap() {
        match &row {
            Row::Performance(p) => assert_eq!(&c.performance(&p.id).unwrap().summary, p),
            Row::Album(a) => assert_eq!(&c.album(&a.id).unwrap().summary, a),
            Row::Work(_) => {}
        }
    }
}

#[test]
fn unknown_entity_is_404_and_kinds_do_not_mix() {
    let c = client();
    let album_id = match c.results(&query(&[ResultType::Album], vec![])).unwrap().into_iter().next() {
        Some(Row::Album(a)) => a.id,
        other => panic!("expected an album row, got {other:?}"),
    };
    for result in [c.performance("no-such-id").map(|_| ()), c.performance(&album_id).map(|_| ())] {
        match result {
            Err(Error::Api { status: 404, message }) => assert!(message.contains("performance"), "{message}"),
            other => panic!("expected 404, got {other:?}"),
        }
    }
}

#[test]
fn malformed_request_is_a_client_error_with_a_message() {
    let resp = ureq_post("/api/suggest", r#"{"query": {}, "txet": "x"}"#);
    assert!((400..500).contains(&resp.0), "status {}", resp.0);
    let body: serde_json::Value = serde_json::from_str(&resp.1).expect("JSON error body");
    assert!(body["error"].as_str().is_some_and(|m| !m.is_empty()), "{body}");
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
