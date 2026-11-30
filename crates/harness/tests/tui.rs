//! The TUI (decision D24) driven by key events against an in-process
//! server on the `mvp` instance, rendered to a test backend. Asserts the
//! keyboard model and what is on screen, not layout details.

use std::sync::OnceLock;
use std::time::Instant;

use kapellmeister_api::client::Client;
use kapellmeister_api::{Pill, ResultType, Row};
use kapellmeister_tui::app::{App, Focus, Message, SUGGEST_DELAY, row_key};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

const RACHMANINOV: &str = "44b16e44-da77-4580-b851-0d765904573e";
const RACH_PC3: &str = "21b5596b-5b70-320c-bf3f-c7285f770783";
const BEATLES: &str = "b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d";
const ARGERICH: &str = "3bb8b89e-5700-4d7a-aa0b-d48f8706831d";

fn client() -> Client {
    static URL: OnceLock<String> = OnceLock::new();
    Client::new(URL.get_or_init(|| harness::serve_mvp("mvp-tui-test").1))
}

fn app() -> App {
    App::new(client())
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

/// A typing pause: the suggestion list opens.
fn pause(app: &mut App) {
    app.tick(Instant::now() + SUGGEST_DELAY);
}

/// Pause, move the suggestion cursor to `pill` and pick it with Enter.
fn pick(app: &mut App, pill: Pill) {
    pause(app);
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
    assert!(app.suggestions.is_empty(), "no suggestion list before a typing pause");
    pause(&mut app);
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
    select_row(&mut app, |r| matches!(r, Row::Performance(p) if p.performers().iter().any(|n| n.name.contains("Argerich"))));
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
fn rows_show_composers_but_not_the_pill_artist() {
    let mut app = app();
    set_type(&mut app, ResultType::Performance);
    type_text(&mut app, "argerich");
    pause(&mut app);
    let argerich = app.suggestions.first().expect("Argerich suggested").pill.clone();
    pick(&mut app, argerich);
    let s = screen(&app);
    let results = &s[s.find("Results").unwrap()..];
    assert!(results.contains("Sergei Rachmaninow: ") && results.contains("Maurice Ravel: "), "{s}");
    assert!(!results.contains("Argerich"), "the pill is not repeated in the rows:\n{s}");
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
fn free_text_filters_the_results_as_typed() {
    let mut app = app();
    set_type(&mut app, ResultType::Album);
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    let all = app.rows.len();
    type_text(&mut app, "abbey");
    assert!(!app.rows.is_empty() && app.rows.len() < all, "typing filters without a pause");
    assert!(app.rows.iter().all(|r| matches!(r, Row::Album(a) if a.title.to_lowercase().contains("abbey"))));

    // Clearing the field drops the free text.
    ctrl(&mut app, 'u');
    assert_eq!(app.rows.len(), all);
}

#[test]
fn wp_one_by_keyboard() {
    let mut app = app();
    type_text(&mut app, "rach 3 arge");
    let perfs = app.rows.iter().filter(|r| matches!(r, Row::Performance(_))).count();
    assert_eq!(perfs, 1, "{:#?}", app.rows);
    let rows: Vec<String> = app.rows.iter().map(row_key).collect();
    pick(&mut app, Pill::Artist(ARGERICH.into()));
    assert_eq!(app.text, "rach 3 ", "the other words stay, ready for the next one");
    assert_eq!(app.rows.iter().map(row_key).collect::<Vec<_>>(), rows, "the same result list");
}

#[test]
fn initial_pills_are_named_and_applied() {
    let rach = Pill::Artist(RACHMANINOV.into());
    let unknown = Pill::Work("no-such-work".into());
    let mut app = App::with_initial_pills(client(), std::slice::from_ref(&rach)).unwrap();
    assert_eq!(app.pills.len(), 1);
    assert!(app.pills[0].1.contains("Rachmanin"), "{:?}", app.pills);
    assert!(screen(&app).contains(&app.pills[0].1), "{}", screen(&app));
    let with_pill = app.rows.len();
    assert!(with_pill > 0 && with_pill < self::app().rows.len());
    key(&mut app, KeyCode::Backspace);
    assert!(app.pills.is_empty(), "an initial pill drops like a picked one");

    let app = App::with_initial_pills(client(), &[rach, unknown.clone()]).unwrap();
    assert_eq!(app.pills[1].1, unknown.to_string());
    assert!(app.rows.is_empty(), "an unknown pill matches nothing");
}

/// The Klavier Kaiser box is much taller than the screen when expanded.
#[test]
fn an_expanded_row_taller_than_the_screen_scrolls() {
    let mut app = app();
    set_type(&mut app, ResultType::Album);
    key(&mut app, KeyCode::Tab);
    select_row(&mut app, |r| matches!(r, Row::Album(a) if a.title.contains("Klavier Kaiser")));
    let row = app.row_index;
    key(&mut app, KeyCode::Enter);
    let s = screen(&app);
    assert!(s.contains("Klavier Kaiser") && s.contains(" 1-1 "), "the row and its first tracks:\n{s}");

    // Down reaches the last track before the next row is selected.
    for _ in 0..1000 {
        if screen(&app).contains(" 20-9 ") {
            break;
        }
        key(&mut app, KeyCode::Down);
        assert_eq!(app.row_index, row, "still within the box");
    }
    assert!(screen(&app).contains(" 20-9 "), "{}", screen(&app));

    // Page up leads back to its first line, without leaving the row.
    for _ in 0..100 {
        if screen(&app).contains("▾") {
            break;
        }
        key(&mut app, KeyCode::PageUp);
        assert_eq!(app.row_index, row);
    }
    assert!(screen(&app).contains(" 1-1 "), "{}", screen(&app));

    // Page down pages through it too, and then moves on.
    key(&mut app, KeyCode::PageDown);
    assert_eq!(app.row_index, row);
    assert!(!screen(&app).contains(" 1-1 "));

    // Collapsing from the middle shows the row again.
    key(&mut app, KeyCode::Left);
    let s = screen(&app);
    assert!(s.contains("▸") && s.contains("Klavier Kaiser"), "{s}");
}
