//! The TUI (decision D24) driven by key events against an in-process
//! server on the `mvp` instance, rendered to a test backend. Asserts the
//! keyboard model and what is on screen, not layout details.

use std::sync::OnceLock;
use std::time::Instant;

use kapellmeister_api::client::Client;
use kapellmeister_api::outline::{Item, Line};
use kapellmeister_api::{GroupKey, Pill, Query, Row};
use kapellmeister_tui::app::{App, Focus, Message, SUGGEST_DELAY};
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

/// A typing pause: the suggestion list opens.
fn pause(app: &mut App) {
    app.tick(Instant::now() + SUGGEST_DELAY);
}

/// Pause, move the suggestion cursor to `pill` and pick it with Enter.
fn pick(app: &mut App, pill: Pill) {
    pause(app);
    let i = app.suggestions.iter().position(|s| s.entity.pill() == pill).unwrap_or_else(|| panic!("{pill} not suggested: {:?}", app.suggestions));
    for _ in 0..i {
        key(app, KeyCode::Down);
    }
    key(app, KeyCode::Enter);
}

/// Move the cursor to the first line satisfying `f`.
fn select_line(app: &mut App, f: impl Fn(&Line) -> bool) {
    key(app, KeyCode::Home);
    while !f(app.selected().expect("a line")) {
        let before = app.row_index;
        key(app, KeyCode::Down);
        assert_ne!(app.row_index, before, "line listed");
    }
}

/// Move the row cursor to the first row satisfying `f`.
fn select_row(app: &mut App, f: impl Fn(&Row) -> bool) {
    select_line(app, |l| matches!(&l.item, Item::Result(r) if f(&r.row)));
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

    type_text(&mut app, "rachma");
    assert!(app.suggestions.is_empty(), "no suggestion list before a typing pause");
    pause(&mut app);
    assert!(screen(&app).contains("Sergei Rachmaninow"), "suggestion popup:\n{}", screen(&app));
    pick(&mut app, Pill::Artist(RACHMANINOV.into()));
    assert_eq!(app.text, "", "picking clears the text");
    let all_rach = app.lines.len();
    assert!(all_rach > 2);

    type_text(&mut app, "concerto");
    pick(&mut app, Pill::Work(RACH_PC3.into()));
    assert_eq!(app.pills.len(), 2);
    assert_eq!(app.lines.len(), 2, "the two owned PC3 performances update live");
    let s = screen(&app);
    assert!(s.contains("Sergei Rachmaninow") && s.contains("Argerich") && s.contains("Gilels"), "{s}");

    // Into the result list, expand the Argerich row in place.
    key(&mut app, KeyCode::Tab);
    assert_eq!(app.focus, Focus::Results);
    select_row(&mut app, |r| matches!(r, Row::Performance(p) if p.performers().iter().any(|n| n.name.contains("Argerich"))));
    key(&mut app, KeyCode::Right);
    let k = app.selected().unwrap().path.clone();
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
    assert_eq!(app.lines.len(), all_rach);
}

#[test]
fn rows_show_composers_but_not_the_pill_artist() {
    let mut app = app();
    type_text(&mut app, "argerich");
    pause(&mut app);
    let argerich = app.suggestions.first().expect("Argerich suggested").entity.pill();
    pick(&mut app, argerich);
    let s = screen(&app);
    let results = &s[s.find("Results").unwrap()..];
    assert!(results.contains("Sergei Rachmaninow: ") && results.contains("Maurice Ravel: "), "{s}");
    let performances = || results.lines().filter(|l| l.contains("perf "));
    assert!(performances().count() > 0, "{s}");
    assert!(!performances().any(|l| l.contains("Argerich")), "the pill is not repeated in the rows:\n{s}");
}

#[test]
fn pop_alb_by_keyboard() {
    let mut app = app();
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    key(&mut app, KeyCode::Down); // no suggestion list open: into the results
    assert_eq!(app.focus, Focus::Results);
    select_row(&mut app, |r| matches!(r, Row::Album(a) if a.title == "Abbey Road"));
    key(&mut app, KeyCode::Enter);
    assert!(screen(&app).contains("Come Together"), "{}", screen(&app));
}

#[test]
fn free_text_filters_the_results_as_typed() {
    let mut app = app();
    type_text(&mut app, "beat");
    pick(&mut app, Pill::Artist(BEATLES.into()));
    let all = app.lines.len();
    type_text(&mut app, "abbey");
    assert!(!app.lines.is_empty() && app.lines.len() < all, "typing filters without a pause");

    // Clearing the field drops the free text.
    ctrl(&mut app, 'u');
    assert_eq!(app.lines.len(), all);
}

#[test]
fn wp_one_by_keyboard() {
    let mut app = app();
    type_text(&mut app, "rach 3 arge");
    assert!(!app.lines.is_empty());
    let rows: Vec<String> = app.lines.iter().map(|l| l.path.clone()).collect();
    pick(&mut app, Pill::Artist(ARGERICH.into()));
    assert_eq!(app.text, "rach 3 ", "the other words stay, ready for the next one");
    assert_eq!(app.lines.iter().map(|l| l.path.clone()).collect::<Vec<_>>(), rows, "the same result list");
}

#[test]
fn initial_pills_are_named_and_applied() {
    let rach = Pill::Artist(RACHMANINOV.into());
    let unknown = Pill::Work("no-such-work".into());
    let mut app = App::with_query(client(), Query { pills: vec![rach.clone()], ..Query::default() }).unwrap();
    assert_eq!(app.pills.len(), 1);
    assert!(app.pills[0].1.contains("Rachmanin"), "{:?}", app.pills);
    assert!(screen(&app).contains(&app.pills[0].1), "{}", screen(&app));
    let with_pill = app.lines.len();
    assert!(with_pill > 0 && with_pill < self::app().lines.len());
    key(&mut app, KeyCode::Backspace);
    assert!(app.pills.is_empty(), "an initial pill drops like a picked one");

    let app = App::with_query(client(), Query { pills: vec![rach, unknown.clone()], ..Query::default() }).unwrap();
    assert_eq!(app.pills[1].1, unknown.to_string());
    assert!(app.lines.is_empty(), "an unknown pill matches nothing");
}

/// The Klavier Kaiser box is much taller than the screen when expanded.
#[test]
fn an_expanded_row_taller_than_the_screen_scrolls() {
    let mut app = app();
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

fn with_pill(pill: Pill) -> App {
    App::with_query(client(), Query { pills: vec![pill], ..Query::default() }).unwrap()
}

fn group_by(app: &mut App, keys: &str) {
    ctrl(app, 'g');
    type_text(app, keys);
    key(app, KeyCode::Enter);
}

fn is_album(l: &Line, title: &str) -> bool {
    matches!(&l.item, Item::Group(g) if g.by == GroupKey::Album && g.key.name().contains(title))
}

#[test]
fn alb_artist_by_keyboard() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "a");
    assert_eq!(app.grouping, [GroupKey::Album]);
    let s = screen(&app);
    assert!(s.contains("by album") && s.contains("contains 3 of 87"), "{s}");
    assert!(app.lines.iter().all(|l| matches!(l.item, Item::Group(_))), "groups start closed:\n{s}");

    key(&mut app, KeyCode::Tab);
    select_line(&mut app, |l| is_album(l, "Klavier Kaiser"));
    let closed = app.lines.len();
    key(&mut app, KeyCode::Right);
    assert_eq!(app.lines.len(), closed + 3, "its matches:\n{}", screen(&app));
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Left);
    assert!(is_album(app.selected().unwrap(), "Klavier Kaiser"), "to the parent");
    key(&mut app, KeyCode::Left);
    assert_eq!(app.lines.len(), closed);

    key(&mut app, KeyCode::Enter);
    assert!(screen(&app).contains(" 1-1 "), "its tracklist:\n{}", screen(&app));
    assert_eq!(app.lines.len(), closed, "details are independent of the tree");
    key(&mut app, KeyCode::Enter);
    assert!(!screen(&app).contains(" 1-1 "));

    // Direct only: the box is hidden, the performances only on it stay.
    ctrl(&mut app, 'd');
    let s = screen(&app);
    assert!(s.contains("1 indirect hidden") && !s.contains("Klavier Kaiser") && s.contains("Scherzo"), "{s}");
    ctrl(&mut app, 'd');
    assert_eq!(app.lines.len(), closed);
}

#[test]
fn pop_alb_grouped_by_album() {
    let mut app = with_pill(Pill::Artist(BEATLES.into()));
    group_by(&mut app, "a");
    let s = screen(&app);
    assert!(s.contains("contains 1 of 12"), "{s}");
    assert!(app.lines.iter().map(Line::indirect).is_sorted(), "the compilation is last:\n{s}");
    key(&mut app, KeyCode::Tab);
    select_line(&mut app, |l| is_album(l, "Abbey Road"));
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Down);
    let first = app.selected().unwrap();
    assert!(matches!(&first.item, Item::Result(r) if matches!(&r.row, Row::Performance(p) if p.work == "Come Together")), "{first:?}");
}

#[test]
fn artist_composer_by_keyboard() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "c");
    let s = screen(&app);
    assert!(s.contains("Sergei Rachmaninow") && s.contains("Chopin") && s.contains("1 performance"), "{s}");
}

#[test]
fn works_composer_by_keyboard() {
    let mut app = with_pill(Pill::Artist(RACHMANINOV.into()));
    group_by(&mut app, "w");
    assert!(screen(&app).contains("2 performances"), "{}", screen(&app));
    key(&mut app, KeyCode::Tab);
    select_line(&mut app, |l| l.entity() == Some(format!("work:{RACH_PC3}")));
    key(&mut app, KeyCode::Enter);
    let s = screen(&app);
    assert!(s.contains("Argerich") && s.contains("Gilels"), "{s}");
    assert_eq!(s.matches("Konzert für Klavier und Orchester Nr. 3").count(), 1, "rows do not repeat their work:\n{s}");
}

#[test]
fn the_grouping_popup_replaces_nests_and_reverts() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "a");
    group_by(&mut app, "cwc");
    assert_eq!(app.grouping, [GroupKey::Composer, GroupKey::Work]);
    assert!(screen(&app).contains("composer › work"), "{}", screen(&app));
    ctrl(&mut app, 'g');
    type_text(&mut app, "p");
    assert_eq!(app.grouping, [GroupKey::Performer], "applied live");
    assert!(screen(&app).contains("no other performer"), "{}", screen(&app));
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.grouping, [GroupKey::Composer, GroupKey::Work]);
    group_by(&mut app, "n");
    assert!(app.grouping.is_empty() && app.text.is_empty());
}

#[test]
fn changing_the_grouping_keeps_the_selected_entity() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    key(&mut app, KeyCode::Tab);
    select_row(&mut app, |r| matches!(r, Row::Performance(p) if p.work.contains("Scherzo")));
    let selected = app.selected().unwrap().entity();
    for keys in ["a", "cw", "p", "n"] {
        group_by(&mut app, keys);
        assert_eq!(app.selected().unwrap().entity(), selected, "by {keys}:\n{}", screen(&app));
    }
}

#[test]
fn indirect_results_name_the_album_and_can_all_be_hidden() {
    let mut app = app();
    type_text(&mut app, "octopus abbey");
    assert!(screen(&app).contains("via album Abbey Road"), "{}", screen(&app));
    ctrl(&mut app, 'd');
    assert!(screen(&app).contains("no direct results, 1 indirect hidden"), "{}", screen(&app));
    ctrl(&mut app, 'd');
    group_by(&mut app, "a");
    let s = screen(&app);
    assert!(s.contains("contains 1 of 17") && s.contains("via album"), "a single group is open:\n{s}");
}

/// The cursor passes every line in both directions, but stops on no divider.
#[test]
fn the_cursor_skips_dividers() {
    let mut app = with_pill(Pill::Artist(ARGERICH.into()));
    group_by(&mut app, "p");
    let stops = app.lines.iter().filter(|l| l.entity().is_some()).count();
    assert!(stops < app.lines.len(), "there is a divider");
    key(&mut app, KeyCode::Tab);
    for code in [KeyCode::Down, KeyCode::Up] {
        for _ in 1..stops {
            let before = app.row_index;
            key(&mut app, code);
            assert!(app.row_index != before && app.selected().unwrap().entity().is_some());
        }
    }
    assert_eq!(app.row_index, 0);
}
