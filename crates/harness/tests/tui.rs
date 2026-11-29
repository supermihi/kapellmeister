//! The TUI (decisions D24, D25) driven by key events against an in-process
//! server on the `mvp` instance, rendered to a test backend. Asserts the
//! keyboard model and what is on screen, not layout details.

use std::sync::OnceLock;

use harness::{Instance, workspace_root};
use kapellmeister_api::client::Client;
use kapellmeister_api::{Pill, ResultType, Row};
use kapellmeister_tui::app::{App, Focus, Message, row_key};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";

fn app() -> App {
    static URL: OnceLock<String> = OnceLock::new();
    let url = URL.get_or_init(|| {
        let db = workspace_root().join("target/instances/mvp-tui-test/km.sqlite");
        Instance::new("mvp").rebuild(&db).expect("rebuilding the mvp instance");
        let addr = kapellmeister::serve::spawn(&db, "127.0.0.1:0".parse().unwrap()).expect("starting the server");
        format!("http://{addr}")
    });
    App::new(Client::new(url))
}

fn key(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn ctrl(app: &mut App, c: char) {
    app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
}

fn type_text(app: &mut App, text: &str) {
    text.chars().for_each(|c| key(app, KeyCode::Char(c)));
}

fn set_type(app: &mut App, t: ResultType) {
    while app.result_type() != Some(t) {
        ctrl(app, 't');
    }
}

/// Move the suggestion cursor to `pill` and pick it with Enter.
fn pick(app: &mut App, pill: Pill) {
    let i = app.suggestions.iter().position(|s| s.pill == pill).unwrap_or_else(|| panic!("{pill} not suggested: {:?}", app.suggestions));
    for _ in 0..i {
        key(app, KeyCode::Down);
    }
    key(app, KeyCode::Enter);
}

/// Move the row cursor to the first row satisfying `f`.
fn select_row(app: &mut App, f: impl Fn(&Row) -> bool) {
    let i = app.rows.iter().position(f).expect("row listed");
    key(app, KeyCode::Home);
    for _ in 0..i {
        key(app, KeyCode::Down);
    }
}

fn screen(app: &App) -> String {
    let mut t = Terminal::new(TestBackend::new(160, 40)).unwrap();
    t.draw(|f| kapellmeister_tui::ui::draw(app, f)).unwrap();
    let buf = t.backend().buffer();
    (0..buf.area.height)
        .map(|y| (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn wp_all_by_keyboard() {
    let mut app = app();
    assert_eq!(app.focus, Focus::Search);
    set_type(&mut app, ResultType::Performance);

    type_text(&mut app, "rachma");
    assert!(screen(&app).contains("Sergei Rachmaninow"), "suggestion popup:\n{}", screen(&app));
    pick(&mut app, Pill::Artist(RACHMANINOV.into()));
    assert_eq!(app.text, "", "picking clears the text");
    let all_rach = app.rows.len();
    assert!(all_rach > 2);

    type_text(&mut app, "concerto");
    pick(&mut app, Pill::Work(RACH_PC3.into()));
    assert_eq!(app.pills.len(), 2);
    assert_eq!(app.rows.len(), 2, "the two owned PC3 performances update live");
    let s = screen(&app);
    assert!(s.contains("Sergei Rachmaninow") && s.contains("Argerich") && s.contains("Gilels"), "{s}");

    // Into the result list, expand the Argerich row in place.
    key(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, Focus::Results);
    select_row(&mut app, |r| matches!(r, Row::Performance(p) if p.performers.iter().any(|n| n.contains("Argerich"))));
    key(&mut app, KeyCode::Right);
    let k = row_key(&app.rows[app.row_index]);
    assert!(app.expanded.contains(&k));
    let s = screen(&app);
    assert_eq!(s.to_lowercase().matches("allegro ma non tanto").count(), 1, "the first movement, once:\n{s}");
    assert!(s.contains("Klavier Kaiser"), "owned-on albums listed:\n{s}");

    key(&mut app, KeyCode::Char('p'));
    assert!(matches!(&app.message, Some(Message::Info(m)) if m.contains("playing")), "{:?}", app.message);

    key(&mut app, KeyCode::Left);
    assert!(!app.expanded.contains(&k));
    assert!(!screen(&app).to_lowercase().contains("allegro ma non tanto"));

    // Back to the search field; Backspace in the empty field drops the last pill.
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.focus, Focus::Search);
    key(&mut app, KeyCode::Backspace);
    assert_eq!(app.pills.len(), 1);
    assert_eq!(app.rows.len(), all_rach);
}

#[test]
fn pop_alb_by_keyboard() {
    let mut app = app();
    set_type(&mut app, ResultType::Album);
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    assert!(app.rows.iter().all(|r| matches!(r, Row::Album(_))));
    key(&mut app, KeyCode::Down); // no suggestion list open: into the results
    assert_eq!(app.focus, Focus::Results);
    select_row(&mut app, |r| matches!(r, Row::Album(a) if a.title == "Abbey Road"));
    key(&mut app, KeyCode::Enter);
    assert!(screen(&app).contains("Come Together"), "{}", screen(&app));
}

#[test]
fn text_left_in_the_field_becomes_the_term_when_leaving_it() {
    let mut app = app();
    set_type(&mut app, ResultType::Album);
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    let all = app.rows.len();
    type_text(&mut app, "abbey");
    assert_eq!(app.rows.len(), all, "typing alone does not filter");
    key(&mut app, KeyCode::Tab);
    assert_eq!(app.term.as_deref(), Some("abbey"));
    assert!(!app.rows.is_empty() && app.rows.len() < all);
    assert!(app.rows.iter().all(|r| matches!(r, Row::Album(a) if a.title.to_lowercase().contains("abbey"))));

    // Clearing the field drops the term.
    key(&mut app, KeyCode::Esc);
    ctrl(&mut app, 'u');
    assert_eq!(app.term, None);
    assert_eq!(app.rows.len(), all);
}
