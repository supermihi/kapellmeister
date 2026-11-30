//! Drawing: search field with pills, result-type switch,
//! result list with expanded rows in place, footer with hints or a message;
//! the suggestion list pops up below the search field.

use kapellmeister_api::{Pill, ResultType, Row, names, without_pills};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph};

use crate::app::{App, Expansion, Focus, Message, ResultView, TYPE_CYCLE, row_key};

/// Suggestions shown at most (the popup scrolls).
const MAX_SUGGESTIONS: u16 = 10;

pub fn draw(app: &App, frame: &mut Frame) {
    let [search, switch, results, footer] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(1), Constraint::Min(3), Constraint::Length(1)])
            .areas(frame.area());
    draw_search(app, frame, search);
    draw_switch(app, frame, switch);
    draw_results(app, frame, results);
    draw_footer(app, frame, footer);
    if app.focus == Focus::Search && !app.suggestions.is_empty() {
        draw_suggestions(app, frame, search);
    }
}

fn focused_border(focused: bool) -> Style {
    if focused { Style::new().fg(Color::Cyan) } else { Style::new().fg(Color::DarkGray) }
}

fn kind_style(kind: &str) -> Style {
    match kind {
        "artist" => Style::new().fg(Color::Cyan),
        _ => Style::new().fg(Color::Yellow),
    }
}

fn pill_kind(p: &kapellmeister_api::Pill) -> &'static str {
    p.parts().0
}

fn draw_search(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.focus == Focus::Search;
    let mut spans = vec![];
    for (pill, name) in &app.pills {
        let k = pill_kind(pill);
        spans.push(Span::styled(format!(" {k} "), kind_style(k).add_modifier(Modifier::REVERSED)));
        spans.push(Span::styled(format!(" {name} "), Style::new().add_modifier(Modifier::REVERSED)));
        spans.push(Span::raw(" "));
    }
    let prefix: usize = spans.iter().map(|s| s.width()).sum();
    if app.text.is_empty() && app.pills.is_empty() {
        spans.push(Span::styled("type to search: artists, works", Style::new().dark_gray()));
    } else {
        spans.push(Span::raw(app.text.as_str()));
    }
    let block = Block::bordered().title(" Search ").border_style(focused_border(focused));
    let inner = block.inner(area);
    frame.render_widget(Paragraph::new(Line::from(spans)).block(block), area);
    if focused {
        let x = inner.x as usize + prefix + Span::raw(app.text.as_str()).width();
        let x = x.min((inner.right().saturating_sub(1)) as usize) as u16;
        frame.set_cursor_position(Position::new(x, inner.y));
    }
}

fn draw_switch(app: &App, frame: &mut Frame, area: Rect) {
    let mut spans = vec![Span::styled(" Result type ", Style::new().dark_gray())];
    for (i, t) in TYPE_CYCLE.iter().enumerate() {
        let label = t.map_or("all", ResultType::as_str);
        let style = if i == app.type_index { Style::new().reversed().bold() } else { Style::new().dark_gray() };
        spans.push(Span::styled(format!(" {label} "), style));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled("(^T)", Style::new().dark_gray()));
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_suggestions(app: &App, frame: &mut Frame, search: Rect) {
    let n = (app.suggestions.len() as u16).min(MAX_SUGGESTIONS);
    let width = search.width.saturating_sub(2).min(100);
    let pills = app.pill_list();
    let area = Rect::new(search.x + 1, search.bottom().saturating_sub(1), width, n + 2).intersection(frame.area());
    let items: Vec<ListItem> = app
        .suggestions
        .iter()
        .map(|s| {
            let k = pill_kind(&s.pill);
            let mut spans = vec![Span::raw(s.name.as_str())];
            let composers = without_pills(&s.composers, &pills);
            if !composers.is_empty() {
                spans.push(dim(format!(" ({})", names(&composers, ", "))));
            }
            spans.extend([Span::raw("  "), Span::styled(k, kind_style(k))]);
            ListItem::new(Line::from(spans))
        })
        .collect();
    let title = format!(" {} suggestion{} — Enter picks ", app.suggestions.len(), plural(app.suggestions.len()));
    let list = List::new(items)
        .block(Block::bordered().title(title).border_style(Style::new().fg(Color::Cyan)))
        .highlight_style(Style::new().reversed())
        .highlight_symbol("› ");
    let mut state = ListState::default().with_selected(Some(app.suggestion_index));
    frame.render_widget(Clear, area);
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_results(app: &App, frame: &mut Frame, area: Rect) {
    let focused = app.focus == Focus::Results;
    let n = app.rows.len();
    let title = format!(" Results: {n} ");
    let block = Block::bordered().title(title).border_style(focused_border(focused));
    let pills = app.pill_list();
    if app.rows.is_empty() {
        let hint = if app.pills.is_empty() && app.text.trim().is_empty() { "nothing owned?" } else { "no results" };
        frame.render_widget(Paragraph::new(Span::styled(hint, Style::new().dark_gray())).block(block), area);
        return;
    }
    // Drawn line by line: a `List` shows only whole items, so a row taller
    // than the area (an expanded box set) would leave it empty.
    let mut lines: Vec<Line> = vec![];
    let (mut top, mut end) = (0, 0);
    for (i, row) in app.rows.iter().enumerate() {
        let key = row_key(row);
        let expansion = app.expanded.contains(&key).then(|| app.details.get(&key)).flatten();
        let mut head = row_line(row, expansion.is_some(), &pills);
        if focused && i == app.row_index {
            head = head.patch_style(Style::new().add_modifier(Modifier::REVERSED));
        }
        let start = lines.len();
        lines.push(head);
        lines.extend(expansion.map(expansion_lines).unwrap_or_default());
        if i == app.row_index {
            (top, end) = (start, lines.len());
        }
    }
    let height = block.inner(area).height as usize;
    let scroll = scroll_to_row(app.view.get().scroll, height, top, end).min(lines.len().saturating_sub(height));
    app.view.set(ResultView { scroll, height, row: app.row_index, top, end });
    let visible: Vec<Line> = lines.into_iter().skip(scroll).take(height).collect();
    frame.render_widget(Paragraph::new(visible).block(block), area);
}

/// The scroll position closest to `scroll` at which the row (lines
/// `top..end`) is entirely visible or, if it is taller than the area, fills it.
fn scroll_to_row(scroll: usize, height: usize, top: usize, end: usize) -> usize {
    let bottom = end.saturating_sub(height);
    scroll.clamp(top.min(bottom), top.max(bottom))
}

fn dim(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::new().dark_gray())
}

fn sep() -> Span<'static> {
    dim(" — ")
}

/// One result row. Artists that are pills are left out: the search field
/// already shows them.
fn row_line(row: &Row, expanded: bool, pills: &[Pill]) -> Line<'static> {
    let marker = match row {
        Row::Work(_) => "  ",
        _ if expanded => "▾ ",
        _ => "▸ ",
    };
    let (kind, rest): (&str, Vec<Span<'static>>) = match row {
        Row::Performance(p) => {
            let mut s = vec![];
            let composers = without_pills(p.composers(), pills);
            if !composers.is_empty() {
                s.push(Span::raw(format!("{}: ", names(&composers, ", "))));
            }
            s.push(Span::styled(p.work.clone(), Style::new().bold()));
            let performers = without_pills(p.performers(), pills);
            let side = without_pills(p.side_performers(), pills).len();
            if !performers.is_empty() {
                s.extend([sep(), Span::raw(names(&performers, " / "))]);
            }
            if side > 0 {
                s.push(dim(format!(" +{side}")));
            }
            s.extend([sep(), dim(year(p.year))]);
            if let Some(l) = p.length_ms {
                s.extend([sep(), dim(duration(l))]);
            }
            let n = p.owned_on.len();
            s.extend([sep(), Span::styled(format!("on {n} album{}", plural(n)), Style::new().green())]);
            ("perf ", s)
        }
        Row::Album(a) => {
            let mut s = vec![Span::styled(a.title.clone(), Style::new().bold()), sep(), Span::raw(a.artist.clone())];
            s.extend([sep(), dim(year(a.year))]);
            if let Some(v) = &a.owned_via {
                s.extend([sep(), Span::styled(format!("via {v}"), Style::new().green())]);
            }
            ("album", s)
        }
        Row::Work(w) => {
            let mut s = vec![Span::styled(w.title.clone(), Style::new().bold())];
            let composers = without_pills(&w.composers, pills);
            if !composers.is_empty() {
                s.extend([sep(), Span::raw(names(&composers, ", "))]);
            }
            ("work ", s)
        }
    };
    let mut spans = vec![Span::raw(marker), Span::styled(kind, Style::new().magenta()), Span::raw(" ")];
    spans.extend(rest);
    Line::from(spans)
}

fn expansion_lines(e: &Expansion) -> Vec<Line<'static>> {
    let mut out = vec![];
    let len = |ms: Option<i64>| ms.map_or(String::new(), duration);
    match e {
        Expansion::Performance(p) => {
            let side = p.summary.side_performers();
            if !side.is_empty() {
                out.push(Line::from(vec![Span::raw("      "), dim("with "), Span::raw(names(&side, ", "))]));
            }
            for r in &p.recordings {
                out.push(Line::from(vec![Span::raw("        "), Span::raw(r.title.clone()), Span::raw("  "), dim(len(r.length_ms))]));
            }
            for c in &p.owned_on {
                out.push(Line::from(vec![
                    Span::raw("      "),
                    dim("on "),
                    Span::styled(c.album.clone(), Style::new().green()),
                    dim(format!(" ({})", c.track_ranges())),
                ]));
            }
        }
        Expansion::Album(a) => {
            for t in &a.tracks {
                out.push(Line::from(vec![
                    Span::raw("        "),
                    dim(format!("{}-{:<3}", t.position.disc, t.position.position)),
                    Span::raw(t.title.clone()),
                    Span::raw("  "),
                    dim(len(t.length_ms)),
                ]));
            }
        }
    }
    out
}

fn draw_footer(app: &App, frame: &mut Frame, area: Rect) {
    let line = match &app.message {
        Some(Message::Info(m)) => Line::from(Span::styled(m.clone(), Style::new().green())),
        Some(Message::Error(m)) => Line::from(Span::styled(m.clone(), Style::new().red())),
        None => {
            let keys: &[(&str, &str)] = match app.focus {
                Focus::Search if !app.suggestions.is_empty() => &[("↑↓", "choose"), ("Enter", "pick"), ("Esc", "close"), ("Tab", "results")],
                Focus::Search => &[("⌫", "drop pill"), ("Tab/↓/Enter", "results"), ("^T", "result type"), ("^C", "quit")],
                Focus::Results => &[("↑↓", "move"), ("→/Enter", "expand"), ("←", "collapse"), ("p", "play"), ("Esc", "search"), ("^T", "result type"), ("^C", "quit")],
            };
            let mut spans = vec![];
            for (k, what) in keys {
                spans.push(Span::styled(format!(" {k}"), Style::new().bold()));
                spans.push(dim(format!(" {what} ")));
            }
            Line::from(spans)
        }
    };
    frame.render_widget(Paragraph::new(line), area);
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn year(y: Option<i32>) -> String {
    y.map_or("?".into(), |y| y.to_string())
}

pub fn duration(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
