//! TUI state and the keyboard model (decision D24). Talks to the server only
//! through [`Client`]; drawing lives in `ui.rs`.
//!
//! The search field has focus at start. Typing refreshes suggestions only;
//! the text becomes the free-text term when committed (Enter without a
//! suggestion list, or leaving the field), so a half-typed `rachma` does not
//! empty the results on the way to the pill. Picking a suggestion clears text
//! and term; Backspace in an empty field drops the last pill. Ctrl-T cycles
//! the result type (all → performance → album → work) in either focus.
//! Tab/↓ moves into the results, →/Enter expands a row (GET its entity, cached
//! per kind + id), ← collapses, `p` plays (stub), Esc/Tab returns; printable
//! keys there go to the search field. Requests are synchronous (local server).

use std::collections::{HashMap, HashSet};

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

/// The result-type switch cycles through these; `None` is all types.
pub const TYPE_CYCLE: [Option<ResultType>; 4] =
    [None, Some(ResultType::Performance), Some(ResultType::Album), Some(ResultType::Work)];

pub struct App {
    client: Client,
    pub focus: Focus,
    /// Index into [`TYPE_CYCLE`].
    pub type_index: usize,
    /// Pills with their display names (of the suggestion they were picked
    /// from, or fetched for initial pills).
    pub pills: Vec<(Pill, String)>,
    /// The search field's text.
    pub text: String,
    /// The free-text term applied to the results: the search field's text as
    /// of the last time it was committed (focus left the field, or Enter
    /// without a suggestion list).
    pub term: Option<String>,
    pub suggestions: Vec<Suggestion>,
    pub suggestion_index: usize,
    pub rows: Vec<Row>,
    pub row_index: usize,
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
            term: None,
            suggestions: vec![],
            suggestion_index: 0,
            rows: vec![],
            row_index: 0,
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
            text: self.term.clone(),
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
            KeyCode::Enter => self.commit_term(),
            KeyCode::Down | KeyCode::Tab => {
                self.commit_term();
                self.focus = Focus::Results;
            }
            KeyCode::Esc => self.suggestions.clear(),
            _ => {}
        }
    }

    fn results_key(&mut self, key: KeyEvent, ctrl: bool) {
        let last = self.rows.len().saturating_sub(1);
        match key.code {
            KeyCode::Up => self.row_index = self.row_index.saturating_sub(1),
            KeyCode::Down => self.row_index = (self.row_index + 1).min(last),
            KeyCode::PageUp => self.row_index = self.row_index.saturating_sub(10),
            KeyCode::PageDown => self.row_index = (self.row_index + 10).min(last),
            KeyCode::Home => self.row_index = 0,
            KeyCode::End => self.row_index = last,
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

    /// New search field text: live suggestions; an emptied field also drops
    /// the term.
    fn set_text(&mut self, text: String) {
        self.text = text;
        self.refresh_suggestions();
        if self.text.trim().is_empty() && self.term.is_some() {
            self.term = None;
            self.refresh_results();
        }
    }

    fn commit_term(&mut self) {
        let term = Some(self.text.trim().to_string()).filter(|t| !t.is_empty());
        self.suggestions.clear();
        if term != self.term {
            self.term = term;
            self.refresh_results();
        }
    }

    fn pick(&mut self) {
        let Some(s) = self.suggestions.get(self.suggestion_index).cloned() else { return };
        self.pills.push((s.pill, s.name));
        self.text.clear();
        self.term = None;
        self.suggestions.clear();
        self.refresh_results();
    }

    fn cycle_type(&mut self) {
        self.type_index = (self.type_index + 1) % TYPE_CYCLE.len();
        self.refresh_results();
        // Suggestions depend on the result type too (D15).
        self.refresh_suggestions();
    }

    fn refresh_suggestions(&mut self) {
        self.suggestion_index = 0;
        if self.text.trim().is_empty() {
            self.suggestions.clear();
            return;
        }
        // The committed term does not constrain suggestions: it is the text
        // being edited.
        let query = Query { text: None, ..self.query() };
        match self.client.suggest(&query, &self.text) {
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
