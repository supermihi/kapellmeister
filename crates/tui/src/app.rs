//! TUI state and the keyboard model (decision D24). Talks to the server only
//! through [`Client`]; drawing lives in `ui.rs`.
//!
//! The search field has focus at start. Its words are free-text words
//! (D29): the result list follows every keystroke, and the
//! suggestion list opens after a typing pause of [`SUGGEST_DELAY`] (the event
//! loop calls [`App::tick`]). Enter picks the selected suggestion, replacing
//! the words it matched (the others stay); Esc closes the list; Backspace in
//! an empty field drops the last pill. Tab/↓ (or Enter without a
//! suggestion list) moves into the results, where the cursor moves over
//! headers and rows. → opens a group (or a row's details), ← closes, or goes
//! to the parent. Enter shows details (GET the entity, cached per kind + id):
//! an album's tracklist, a performance's recordings; on other groups it is →.
//! Within a line whose details are taller than the result list, ↑/↓ and
//! PgUp/PgDn scroll before they move on to the neighbouring line. Ctrl-G opens
//! the grouping popup, Ctrl-D hides indirect results. `p` plays (stub), Esc/Tab
//! returns; printable keys there go to the search field. Requests are
//! synchronous (local server). Long search lines (many pills) are not
//! scrolled, and there is no mouse support.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use kapellmeister_api::client::Client;
use kapellmeister_api::outline::{Item, Line};
use kapellmeister_api::{
    AlbumDetail, Entity, Group, GroupKey, Node, PerformanceDetail, Pill, Query, Results, Row, Suggestion, names,
};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Search,
    Results,
}

/// The open grouping popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picker {
    /// The grouping that Esc restores.
    before: Vec<GroupKey>,
    /// No key was chosen yet: the first one replaces the grouping.
    fresh: bool,
}

/// A line's entity, as fetched for its details.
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

/// Where the result list was last drawn: scroll position and extent of the
/// selected row, in lines. Written by drawing, which alone knows the height.
#[derive(Debug, Clone, Copy, Default)]
pub struct ResultView {
    /// First visible line.
    pub scroll: usize,
    /// Visible lines.
    pub height: usize,
    /// The line of the outline that was selected, its first line and the line after its last.
    pub row: usize,
    pub top: usize,
    pub end: usize,
}

pub struct App {
    client: Client,
    pub focus: Focus,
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
    /// Outermost first.
    pub grouping: Vec<GroupKey>,
    pub picker: Option<Picker>,
    pub hide_indirect: bool,
    pub results: Results,
    /// The results as shown. The cursor (`row_index`) is never on a divider.
    pub lines: Vec<Line>,
    pub row_index: usize,
    pub view: Cell<ResultView>,
    /// Groups opened or closed by the user, by path; kept across result
    /// refreshes.
    pub opened: HashMap<String, bool>,
    /// Lines showing their details, by path; kept across result refreshes.
    pub expanded: HashSet<String>,
    /// Fetched entities, by kind and id ([`Line::entity`]).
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

impl App {
    /// Starts with no pills and no text.
    pub fn new(client: Client) -> Self {
        Self::start(client, vec![], Query::default())
    }

    /// Starts with the pills, grouping and hiding of `query`. The pills are
    /// named via the API; one whose entity does not exist shows its `kind:id`
    /// (and matches nothing).
    pub fn with_query(client: Client, query: Query) -> kapellmeister_api::client::Result<Self> {
        let mut named = vec![];
        for p in &query.pills {
            named.push((p.clone(), client.pill_name(p)?.unwrap_or_else(|| p.to_string())));
        }
        Ok(Self::start(client, named, query))
    }

    fn start(client: Client, pills: Vec<(Pill, String)>, query: Query) -> Self {
        let mut app = Self {
            client,
            focus: Focus::Search,
            pills,
            text: String::new(),
            suggestions: vec![],
            suggest_at: None,
            suggestion_index: 0,
            grouping: query.grouping,
            picker: None,
            hide_indirect: query.hide_indirect,
            results: Results { nodes: vec![], hidden: 0 },
            lines: vec![],
            row_index: 0,
            view: Cell::default(),
            opened: HashMap::new(),
            expanded: HashSet::new(),
            details: HashMap::new(),
            message: None,
            quit: false,
        };
        app.refresh_results();
        app
    }

    pub fn query(&self) -> Query {
        Query {
            pills: self.pill_list(),
            text: Some(self.text.trim().to_string()).filter(|t| !t.is_empty()),
            grouping: self.grouping.clone(),
            hide_indirect: self.hide_indirect,
        }
    }

    pub fn selected(&self) -> Option<&Line> {
        self.lines.get(self.row_index)
    }

    /// Groups start closed, except a single one at the top.
    pub fn is_open(&self, path: &str) -> bool {
        self.opened.get(path).copied().unwrap_or_else(|| {
            matches!(&self.results.nodes[..], [Node::Group(_)]) && !path.contains('/')
        })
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
            _ if self.picker.is_some() => self.picker_key(key, ctrl),
            KeyCode::Char('g') if ctrl => {
                self.close_suggestions();
                self.picker = Some(Picker { before: self.grouping.clone(), fresh: true });
            }
            KeyCode::Char('d') if ctrl => {
                self.hide_indirect = !self.hide_indirect;
                self.refresh_results();
            }
            _ => match self.focus {
                Focus::Search => self.search_key(key, ctrl),
                Focus::Results => self.results_key(key, ctrl),
            },
        }
    }

    /// The first key chosen replaces the grouping, further ones nest.
    fn picker_key(&mut self, key: KeyEvent, ctrl: bool) {
        let Some(picker) = &mut self.picker else { return };
        let group_key = match key.code {
            KeyCode::Enter => return self.picker = None,
            KeyCode::Char('g') if ctrl => return self.picker = None,
            KeyCode::Esc => {
                let before = std::mem::take(&mut picker.before);
                self.picker = None;
                return self.regroup(before);
            }
            KeyCode::Char(_) if ctrl => return,
            KeyCode::Char('n') => None,
            KeyCode::Char('a') => Some(GroupKey::Album),
            KeyCode::Char('w') => Some(GroupKey::Work),
            KeyCode::Char('c') => Some(GroupKey::Composer),
            KeyCode::Char('p') => Some(GroupKey::Performer),
            _ => return,
        };
        let fresh = std::mem::replace(&mut picker.fresh, false);
        let mut grouping = if fresh || group_key.is_none() { vec![] } else { self.grouping.clone() };
        grouping.extend(group_key.filter(|k| !grouping.contains(k)));
        self.regroup(grouping);
    }

    /// Changes the grouping. In the results, the selected entity stays
    /// selected, with its parents opened.
    fn regroup(&mut self, grouping: Vec<GroupKey>) {
        if grouping == self.grouping {
            return;
        }
        let selected = self.selected().and_then(Line::entity).filter(|_| self.focus == Focus::Results);
        self.grouping = grouping;
        self.refresh_results();
        let Some(entity) = selected else { return self.row_index = self.next(0).unwrap_or(0) };
        let all = self.results.outline(&self.grouping, |_| true);
        let Some(line) = all.iter().find(|l| l.entity().as_ref() == Some(&entity)) else { return };
        let mut parent = line.parent.as_ref();
        while let Some(path) = parent {
            self.opened.insert(path.clone(), true);
            parent = all.iter().find(|l| l.path == *path).and_then(|l| l.parent.as_ref());
        }
        self.relist();
        self.select(&line.path);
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
        let last = self.lines.len().saturating_sub(1);
        match key.code {
            KeyCode::Up if self.scroll_up(1) => {}
            KeyCode::Down if self.scroll_down(1) => {}
            KeyCode::PageUp if self.scroll_up(self.view.get().height) => {}
            KeyCode::PageDown if self.scroll_down(self.view.get().height) => {}
            KeyCode::Up => self.move_up(1),
            KeyCode::Down => self.move_down(1),
            KeyCode::PageUp => self.move_up(10),
            KeyCode::PageDown => self.move_down(10),
            KeyCode::Home => {
                self.row_index = self.next(0).unwrap_or(0);
                self.set_scroll(0);
            }
            KeyCode::End => {
                self.row_index = last; // dividers are never last
                self.set_scroll(usize::MAX); // drawing clamps it
            }
            KeyCode::Right => self.open(),
            KeyCode::Enter => self.enter(),
            KeyCode::Left => self.close(),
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

    /// The first line from `i` on that is no divider.
    fn next(&self, i: usize) -> Option<usize> {
        (i..self.lines.len()).find(|i| !matches!(self.lines[*i].item, Item::Divider(_)))
    }

    fn move_up(&mut self, n: usize) {
        let to = self.row_index.saturating_sub(n);
        let previous = (0..=to).rev().find(|i| self.lines.get(*i).is_some_and(|l| !matches!(l.item, Item::Divider(_))));
        match previous.or_else(|| self.next(0)) {
            Some(i) if i < self.row_index => self.row_index = i,
            // Only a divider is above the first line.
            _ => self.set_scroll(0),
        }
    }

    fn move_down(&mut self, n: usize) {
        let to = (self.row_index + n).min(self.lines.len().saturating_sub(1));
        self.row_index = self.next(to).unwrap_or(self.row_index);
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
        self.pills.push((s.entity.pill(), s.entity.name().to_string()));
        self.text = s.remaining_text;
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        self.close_suggestions();
        self.refresh_results();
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

    /// Re-run the query, keeping the selected line if it is still listed.
    fn refresh_results(&mut self) {
        match self.client.results(&self.query()) {
            Ok(results) => self.results = results,
            Err(e) => {
                self.results = Results { nodes: vec![], hidden: 0 };
                self.message = Some(Message::Error(format!("results: {e}")));
            }
        }
        self.relist();
    }

    /// Lists the results anew, e.g. after a group was opened, keeping the
    /// selected line if it is still listed.
    fn relist(&mut self) {
        let selected = self.selected().map(|l| l.path.clone());
        self.lines = self.results.outline(&self.grouping, |path| self.is_open(path));
        if !selected.is_some_and(|path| self.select(&path)) {
            self.row_index = self.next(0).unwrap_or(0);
        }
    }

    /// Moves the cursor to the line `path`, if it is listed.
    fn select(&mut self, path: &str) -> bool {
        let found = self.lines.iter().position(|l| l.path == path);
        self.row_index = found.unwrap_or(self.row_index);
        found.is_some()
    }

    /// →: opens a group; shows the details of a row or an album without members.
    fn open(&mut self) {
        let Some(line) = self.selected() else { return };
        match &line.item {
            Item::Group(g) if !g.nodes.is_empty() => {
                let path = line.path.clone();
                self.opened.insert(path, true);
                self.relist();
            }
            _ => self.show_details(),
        }
    }

    /// Enter: shows or hides details; opens a group that has none.
    fn enter(&mut self) {
        let Some(line) = self.selected() else { return };
        if matches!(&line.item, Item::Group(Group { key: Entity::Artist(_) | Entity::Work(_), .. })) {
            return self.open();
        }
        let path = line.path.clone();
        if !self.expanded.remove(&path) {
            self.show_details();
        }
    }

    /// ←: hides the details, else closes the group, else goes to the parent.
    fn close(&mut self) {
        let Some(line) = self.selected().cloned() else { return };
        if self.expanded.remove(&line.path) {
            return;
        }
        if matches!(&line.item, Item::Group(g) if !g.nodes.is_empty()) && self.is_open(&line.path) {
            self.opened.insert(line.path, false);
            self.relist();
        } else if let Some(parent) = line.parent {
            self.select(&parent);
        }
    }

    fn show_details(&mut self) {
        let Some(line) = self.selected().cloned() else { return };
        let Some(key) = line.entity() else { return };
        if !self.details.contains_key(&key) {
            let fetched = match &line.item {
                Item::Result(r) => match &r.row {
                    Row::Performance(p) => self.client.performance(&p.id).map(Expansion::Performance),
                    Row::Album(a) => self.client.album(&a.id).map(Expansion::Album),
                },
                Item::Group(Group { key: Entity::Album(a), .. }) => self.client.album(&a.id).map(Expansion::Album),
                _ => return,
            };
            match fetched {
                Ok(d) => {
                    self.details.insert(key, d);
                }
                Err(e) => {
                    self.message = Some(Message::Error(format!("expand: {e}")));
                    return;
                }
            }
        }
        self.expanded.insert(line.path);
    }

    fn play(&mut self) {
        let title = match self.selected().map(|l| &l.item) {
            Some(Item::Result(r)) => row_title(&r.row),
            Some(Item::Group(g)) => g.key.name().to_string(),
            _ => return,
        };
        self.message = Some(Message::Info(format!("▶ playing (stub): {title}")));
    }
}

pub fn row_title(r: &Row) -> String {
    match r {
        Row::Performance(p) if p.performers().is_empty() => p.title(&[]),
        Row::Performance(p) => format!("{} — {}", p.title(&[]), names(&p.performers(), " / ")),
        Row::Album(a) => format!("{} — {}", a.title, a.artist),
    }
}
