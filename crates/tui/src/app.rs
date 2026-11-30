//! TUI state and the keyboard model (decision D24). Talks to the server only
//! through [`Client`]; drawing lives in `ui.rs`.
//!
//! The search field has focus at start. Its words are free-text words
//! (search model rule 8): the result list follows every keystroke, and the
//! suggestion list opens after a typing pause of [`SUGGEST_DELAY`] (the event
//! loop calls [`App::tick`]). Enter picks the selected suggestion, replacing
//! the words it matched (the others stay); Esc closes the list; Backspace in
//! an empty field drops the last pill. Ctrl-T cycles the result type (all →
//! performance → album → work) in either focus. Tab/↓ (or Enter without a
//! suggestion list) moves into the results, →/Enter expands a row (GET its
//! entity, cached per kind + id), ← collapses. Within an expanded row taller
//! than the result list, ↑/↓ and PgUp/PgDn scroll before they move on to the
//! neighbouring row. `p` plays (stub), Esc/Tab
//! returns; printable keys there go to the search field. Requests are
//! synchronous (local server). Long search lines (many pills) are not
//! scrolled, and there is no mouse support.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use kapellmeister_api::client::Client;
use kapellmeister_api::{AlbumDetail, PerformanceDetail, Pill, Query, ResultType, Row, Suggestion, names};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Search,
    Results,
}

/// A row's entity, as fetched by the row expander.
#[derive(Debug, Clone)]
pub enum Expansion {
    Performance(PerformanceDetail),
    Album(AlbumDetail),
}

/// A one-line message in the footer, shown until the next key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Info(String),
    Error(String),
}

/// The typing pause after which the suggestion list opens (docs/reference/ui.md,
/// *Suggestion list*).
pub const SUGGEST_DELAY: Duration = Duration::from_millis(250);

/// The result-type switch cycles through these; `None` is all types.
pub const TYPE_CYCLE: [Option<ResultType>; 4] =
    [None, Some(ResultType::Performance), Some(ResultType::Album), Some(ResultType::Work)];

/// Where the result list was last drawn: scroll position and extent of the
/// selected row, in lines. Written by drawing, which alone knows the height.
#[derive(Debug, Clone, Copy, Default)]
pub struct ResultView {
    /// First visible line.
    pub scroll: usize,
    /// Visible lines.
    pub height: usize,
    /// The row that was selected, its first line and the line after its last.
    pub row: usize,
    pub top: usize,
    pub end: usize,
}

pub struct App {
    client: Client,
    pub focus: Focus,
    /// Index into [`TYPE_CYCLE`].
    pub type_index: usize,
    /// Pills with their display names (of the suggestion they were picked
    /// from, or fetched for initial pills).
    pub pills: Vec<(Pill, String)>,
    /// The search field's text: free-text words, applied to the results as
    /// typed.
    pub text: String,
    pub suggestions: Vec<Suggestion>,
    /// When the suggestion list for the current text is due (a typing pause
    /// after the last edit).
    pub suggest_at: Option<Instant>,
    pub suggestion_index: usize,
    pub rows: Vec<Row>,
    pub row_index: usize,
    pub view: Cell<ResultView>,
    /// Expanded rows, by [`row_key`]; kept across result refreshes.
    pub expanded: HashSet<String>,
    /// Fetched entities, by [`row_key`].
    pub details: HashMap<String, Expansion>,
    pub message: Option<Message>,
    pub quit: bool,
}

impl App {
    /// The pills without their names.
    pub fn pill_list(&self) -> Vec<Pill> {
        self.pills.iter().map(|(p, _)| p.clone()).collect()
    }
}

/// Identifies a row's entity: kind and id.
pub fn row_key(row: &Row) -> String {
    let kind = match row {
        Row::Performance(_) => "performance",
        Row::Album(_) => "album",
        Row::Work(_) => "work",
    };
    format!("{kind}:{}", row.id())
}

impl App {
    /// Starts with no pills, all result types and no term.
    pub fn new(client: Client) -> Self {
        Self::with_pills(client, vec![])
    }

    /// Starts with `pills`, named via the API; one whose entity does not
    /// exist shows its `kind:id` (and matches nothing).
    pub fn with_initial_pills(client: Client, pills: &[Pill]) -> kapellmeister_api::client::Result<Self> {
        let mut named = vec![];
        for p in pills {
            named.push((p.clone(), client.pill_name(p)?.unwrap_or_else(|| p.to_string())));
        }
        Ok(Self::with_pills(client, named))
    }

    fn with_pills(client: Client, pills: Vec<(Pill, String)>) -> Self {
        let mut app = Self {
            client,
            focus: Focus::Search,
            type_index: 0,
            pills,
            text: String::new(),
            suggestions: vec![],
            suggest_at: None,
            suggestion_index: 0,
            rows: vec![],
            row_index: 0,
            view: Cell::default(),
            expanded: HashSet::new(),
            details: HashMap::new(),
            message: None,
            quit: false,
        };
        app.refresh_results();
        app
    }

    pub fn result_type(&self) -> Option<ResultType> {
        TYPE_CYCLE[self.type_index]
    }

    pub fn query(&self) -> Query {
        Query {
            result_types: self.result_type().into_iter().collect(),
            pills: self.pills.iter().map(|(p, _)| p.clone()).collect(),
            text: Some(self.text.trim().to_string()).filter(|t| !t.is_empty()),
        }
    }

    /// Opens the suggestion list if its typing pause is over at `now`.
    pub fn tick(&mut self, now: Instant) {
        if self.suggest_at.is_some_and(|t| t <= now) {
            self.suggest_at = None;
            self.refresh_suggestions();
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        self.message = None;
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('c' | 'q') if ctrl => self.quit = true,
            KeyCode::Char('t') if ctrl => self.cycle_type(),
            _ => match self.focus {
                Focus::Search => self.search_key(key, ctrl),
                Focus::Results => self.results_key(key, ctrl),
            },
        }
    }

    fn search_key(&mut self, key: KeyEvent, ctrl: bool) {
        match key.code {
            KeyCode::Char('u') if ctrl => self.set_text(String::new()),
            KeyCode::Char(c) if !ctrl => {
                let mut t = self.text.clone();
                t.push(c);
                self.set_text(t);
            }
            KeyCode::Backspace if self.text.is_empty() => {
                if self.pills.pop().is_some() {
                    self.refresh_results();
                }
            }
            KeyCode::Backspace => {
                let mut t = self.text.clone();
                t.pop();
                self.set_text(t);
            }
            KeyCode::Up if !self.suggestions.is_empty() => self.suggestion_index = self.suggestion_index.saturating_sub(1),
            KeyCode::Down if !self.suggestions.is_empty() => {
                self.suggestion_index = (self.suggestion_index + 1).min(self.suggestions.len() - 1)
            }
            KeyCode::Enter if !self.suggestions.is_empty() => self.pick(),
            KeyCode::Down | KeyCode::Tab | KeyCode::Enter => {
                self.close_suggestions();
                self.focus = Focus::Results;
            }
            KeyCode::Esc => self.close_suggestions(),
            _ => {}
        }
    }

    fn results_key(&mut self, key: KeyEvent, ctrl: bool) {
        let last = self.rows.len().saturating_sub(1);
        match key.code {
            KeyCode::Up if self.scroll_up(1) => {}
            KeyCode::Down if self.scroll_down(1) => {}
            KeyCode::PageUp if self.scroll_up(self.view.get().height) => {}
            KeyCode::PageDown if self.scroll_down(self.view.get().height) => {}
            KeyCode::Up => self.row_index = self.row_index.saturating_sub(1),
            KeyCode::Down => self.row_index = (self.row_index + 1).min(last),
            KeyCode::PageUp => self.row_index = self.row_index.saturating_sub(10),
            KeyCode::PageDown => self.row_index = (self.row_index + 10).min(last),
            KeyCode::Home => {
                self.row_index = 0;
                self.set_scroll(0);
            }
            KeyCode::End => {
                self.row_index = last;
                self.set_scroll(usize::MAX); // drawing clamps it
            }
            KeyCode::Right | KeyCode::Enter => self.expand(),
            KeyCode::Left => {
                if let Some(row) = self.rows.get(self.row_index) {
                    self.expanded.remove(&row_key(row));
                }
            }
            KeyCode::Char('p') if !ctrl => self.play(),
            KeyCode::Esc | KeyCode::BackTab | KeyCode::Tab => self.focus = Focus::Search,
            // Typing in the result list goes to the search field.
            KeyCode::Char(_) | KeyCode::Backspace if !ctrl => {
                self.focus = Focus::Search;
                self.search_key(key, ctrl);
            }
            _ => {}
        }
    }

    fn set_scroll(&self, scroll: usize) {
        self.view.set(ResultView { scroll, ..self.view.get() });
    }

    /// Scrolls up within the selected row; false if its start is visible.
    fn scroll_up(&self, n: usize) -> bool {
        let v = self.view.get();
        let can = v.row == self.row_index && v.scroll > v.top;
        if can {
            self.set_scroll(v.scroll.saturating_sub(n).max(v.top));
        }
        can
    }

    /// Scrolls down within the selected row; false if its end is visible.
    fn scroll_down(&self, n: usize) -> bool {
        let v = self.view.get();
        let max = v.end.saturating_sub(v.height);
        let can = v.row == self.row_index && v.scroll < max;
        if can {
            self.set_scroll((v.scroll + n).min(max));
        }
        can
    }

    /// New search field text: results now, suggestions after a pause.
    fn set_text(&mut self, text: String) {
        let changed = self.query().text != Some(text.trim().to_string()).filter(|t| !t.is_empty());
        self.text = text;
        self.suggestions.clear();
        self.suggest_at = Some(Instant::now() + SUGGEST_DELAY);
        if changed {
            self.refresh_results();
        }
    }

    fn close_suggestions(&mut self) {
        self.suggestions.clear();
        self.suggest_at = None;
    }

    /// Turns the selected suggestion into a pill; the words it did not
    /// match stay in the field.
    fn pick(&mut self) {
        let Some(s) = self.suggestions.get(self.suggestion_index).cloned() else { return };
        self.pills.push((s.pill, s.name));
        self.text = s.remaining_text;
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        self.close_suggestions();
        self.refresh_results();
    }

    fn cycle_type(&mut self) {
        self.type_index = (self.type_index + 1) % TYPE_CYCLE.len();
        self.refresh_results();
        // Suggestions depend on the result type too (D15).
        if !self.suggestions.is_empty() {
            self.refresh_suggestions();
        }
    }

    fn refresh_suggestions(&mut self) {
        self.suggestion_index = 0;
        if self.text.trim().is_empty() {
            self.suggestions.clear();
            return;
        }
        match self.client.suggest(&self.query()) {
            Ok(s) => self.suggestions = s,
            Err(e) => {
                self.suggestions.clear();
                self.message = Some(Message::Error(format!("suggest: {e}")));
            }
        }
    }

    /// Re-run the query, keeping the selected row if it is still listed.
    fn refresh_results(&mut self) {
        let selected = self.rows.get(self.row_index).map(row_key);
        match self.client.results(&self.query()) {
            Ok(rows) => self.rows = rows,
            Err(e) => {
                self.rows.clear();
                self.message = Some(Message::Error(format!("results: {e}")));
            }
        }
        self.row_index = selected.and_then(|k| self.rows.iter().position(|r| row_key(r) == k)).unwrap_or(0);
    }

    fn expand(&mut self) {
        let Some(row) = self.rows.get(self.row_index) else { return };
        let key = row_key(row);
        if !self.details.contains_key(&key) {
            let fetched = match row {
                Row::Performance(p) => self.client.performance(&p.id).map(Expansion::Performance),
                Row::Album(a) => self.client.album(&a.id).map(Expansion::Album),
                Row::Work(_) => {
                    self.message = Some(Message::Info("work rows are not expandable yet".into()));
                    return;
                }
            };
            match fetched {
                Ok(d) => {
                    self.details.insert(key.clone(), d);
                }
                Err(e) => {
                    self.message = Some(Message::Error(format!("expand: {e}")));
                    return;
                }
            }
        }
        self.expanded.insert(key);
    }

    fn play(&mut self) {
        if let Some(row) = self.rows.get(self.row_index) {
            self.message = Some(Message::Info(format!("▶ playing (stub): {}", row_title(row))));
        }
    }
}

pub fn row_title(r: &Row) -> String {
    match r {
        Row::Performance(p) if p.performers().is_empty() => p.title(&[]),
        Row::Performance(p) => format!("{} — {}", p.title(&[]), names(&p.performers(), " / ")),
        Row::Album(a) => format!("{} — {}", a.title, a.artist),
        Row::Work(w) => format!("{} — {}", w.title, names(&w.composers.iter().collect::<Vec<_>>(), ", ")),
    }
}
