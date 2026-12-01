//! Drawing: search field with pills, result tree with details in place, footer with hints or a message;
//! the suggestion list pops up below the search field.

use kapellmeister_api::outline::{self, Item, count, grouping_name};
use kapellmeister_api::{Entity, Group, GroupKey, Pill, Row, names, without_pills};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, List, ListItem, ListState, Paragraph};

use crate::app::{App, Expansion, Focus, Message, ResultView};

/// Suggestions shown at most (the popup scrolls).
const MAX_SUGGESTIONS: u16 = 10;

pub fn draw(app: &App, frame: &mut Frame) {
    let [search, results, footer] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(3), Constraint::Length(1)])
            .areas(frame.area());
    draw_search(app, frame, search);
    draw_results(app, frame, results);
    draw_footer(app, frame, footer);
    if app.focus == Focus::Search && !app.suggestions.is_empty() {
        draw_suggestions(app, frame, search);
    }
    if app.picker.is_some() {
        draw_picker(app, frame, results);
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
        spans.push(Span::styled("type to search: artists, works, albums", Style::new().dark_gray()));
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

fn draw_suggestions(app: &App, frame: &mut Frame, search: Rect) {
    let n = (app.suggestions.len() as u16).min(MAX_SUGGESTIONS);
    let width = search.width.saturating_sub(2).min(100);
    let pills = app.pill_list();
    let area = Rect::new(search.x + 1, search.bottom().saturating_sub(1), width, n + 2).intersection(frame.area());
    let items: Vec<ListItem> = app
        .suggestions
        .iter()
        .map(|s| {
            let pill = s.entity.pill();
            let k = pill_kind(&pill);
            let mut spans = vec![Span::raw(s.entity.name())];
            let by = s.entity.by(&pills);
            if !by.is_empty() {
                spans.push(dim(format!(" ({by})")));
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
    let mut title = format!(" Results: {} ", app.results.summary(&app.grouping));
    if !app.grouping.is_empty() {
        title.push_str(&format!("── by {} ", grouping_name(&app.grouping)));
    }
    let hidden = app.results.hidden as usize;
    match app.results.indirect() {
        _ if app.hide_indirect => title.push_str(&format!("── {hidden} indirect hidden ")),
        0 => {}
        n => title.push_str(&format!("── {n} indirect ")),
    }
    let block = Block::bordered().title(title).border_style(focused_border(focused));
    let pills = app.pill_list();
    if app.lines.is_empty() {
        let hint = match hidden {
            0 if app.pills.is_empty() && app.text.trim().is_empty() => "nothing owned?".to_string(),
            0 => "no results".to_string(),
            n => format!("no direct results, {n} indirect hidden (^D shows)"),
        };
        frame.render_widget(Paragraph::new(Span::styled(hint, Style::new().dark_gray())).block(block), area);
        return;
    }
    let width = block.inner(area).width as usize;
    // Drawn line by line: a `List` shows only whole items, so a row taller
    // than the area (an expanded box set) would leave it empty.
    let mut lines: Vec<Line> = vec![];
    let (mut top, mut end) = (0, 0);
    for (i, line) in app.lines.iter().enumerate() {
        let expansion = app.expanded.contains(&line.path).then(|| line.entity()).flatten();
        let expansion = expansion.and_then(|e| app.details.get(&e));
        let mut head = outline_line(line, app.is_open(&line.path), expansion.is_some(), &pills, width);
        if focused && i == app.row_index {
            head = head.patch_style(Style::new().add_modifier(Modifier::REVERSED));
        }
        let start = lines.len();
        lines.push(head);
        for mut l in expansion.map(expansion_lines).unwrap_or_default() {
            l.spans.insert(0, Span::raw(INDENT.repeat(line.depth)));
            lines.push(l);
        }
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

/// Per enclosing group.
const INDENT: &str = "  ";

/// One line of the result tree. Pills and enclosing groups are not repeated.
fn outline_line(line: &outline::Line, open: bool, details: bool, pills: &[Pill], width: usize) -> Line<'static> {
    let indent = INDENT.repeat(line.depth);
    let known = line.known(pills);
    let (is_open, spans) = match &line.item {
        Item::Divider(key) => {
            let label = format!("{indent}── {} ", key.divider(pills));
            let rule = "─".repeat(width.saturating_sub(label.chars().count()));
            return Line::from(dim(label + &rule));
        }
        Item::Group(g) => (details || (open && !g.nodes.is_empty()), group_spans(g, &known)),
        Item::Result(r) => (details, row_spans(line, &r.row, &known)),
    };
    let marker = match (line.indirect(), is_open) {
        (false, false) => "▸ ",
        (false, true) => "▾ ",
        (true, false) => "▹ ",
        (true, true) => "▿ ",
    };
    let mut all = vec![Span::raw(indent), Span::raw(marker)];
    all.extend(spans);
    if let Some(via) = line.via() {
        all.extend([sep(), Span::raw(via)]);
    }
    if line.indirect() {
        all = all.into_iter().map(|s| dim(s.content.into_owned())).collect();
    }
    Line::from(all)
}

fn kind_span(kind: &'static str) -> Span<'static> {
    Span::styled(format!("{kind} "), Style::new().magenta())
}

fn group_spans(g: &Group, known: &[Pill]) -> Vec<Span<'static>> {
    let mut s = vec![];
    if matches!(g.key, Entity::Album(_)) {
        s.push(kind_span("album"));
    }
    s.push(Span::styled(g.key.name().to_string(), Style::new().bold()));
    let by = g.key.by(known);
    if !by.is_empty() {
        s.extend([sep(), Span::raw(by)]);
    }
    if let Entity::Album(a) = &g.key {
        s.extend([sep(), dim(year(a.year))]);
        if let Some(v) = &a.owned_via {
            s.extend([sep(), Span::styled(format!("via {v}"), Style::new().green())]);
        }
    }
    let note = g.note();
    if !note.is_empty() {
        s.extend([sep(), Span::styled(note, Style::new().green())]);
    }
    s
}

fn row_spans(line: &outline::Line, row: &Row, known: &[Pill]) -> Vec<Span<'static>> {
    match row {
        Row::Performance(p) => {
            let performers = without_pills(p.performers(), known);
            let mut parts: Vec<Vec<Span>> = vec![];
            // Under its work, the performers say which performance it is.
            if !line.within_kind("work") || performers.is_empty() {
                let mut title = vec![];
                let composers = without_pills(p.composers(), known);
                if !composers.is_empty() {
                    title.push(Span::raw(format!("{}: ", names(&composers, ", "))));
                }
                title.push(Span::styled(p.work.clone(), Style::new().bold()));
                parts.push(title);
            }
            if !performers.is_empty() {
                parts.push(vec![Span::raw(names(&performers, " / "))]);
            }
            let side = without_pills(p.side_performers(), known).len();
            if side > 0
                && let Some(last) = parts.last_mut()
            {
                last.push(dim(format!(" +{side}")));
            }
            parts.push(vec![dim(year(p.year))]);
            if let Some(l) = p.length_ms {
                parts.push(vec![dim(duration(l))]);
            }
            // Under its only album, the badge says nothing.
            if !(line.within_kind("album") && p.owned_on.len() == 1) {
                parts.push(vec![Span::styled(format!("on {}", count(p.owned_on.len(), "album")), Style::new().green())]);
            }
            let mut s = vec![kind_span("perf ")];
            for (i, part) in parts.into_iter().enumerate() {
                if i > 0 {
                    s.push(sep());
                }
                s.extend(part);
            }
            s
        }
        Row::Album(a) => {
            let mut s = vec![kind_span("album"), Span::styled(a.title.clone(), Style::new().bold()), sep(), Span::raw(a.artist.clone())];
            s.extend([sep(), dim(year(a.year))]);
            if let Some(v) = &a.owned_via {
                s.extend([sep(), Span::styled(format!("via {v}"), Style::new().green())]);
            }
            s
        }
    }
}

/// The grouping popup, at the right so that it does not cover what it changes.
fn draw_picker(app: &App, frame: &mut Frame, results: Rect) {
    let keys = [('a', GroupKey::Album), ('w', GroupKey::Work), ('c', GroupKey::Composer), ('p', GroupKey::Performer)];
    let mut lines: Vec<Line> = keys
        .iter()
        .map(|(c, key)| {
            let place = app.grouping.iter().position(|k| k == key).map_or(" ".into(), |i| (i + 1).to_string());
            Line::from(vec![Span::styled(format!(" {c} "), Style::new().bold()), Span::raw(format!("{:<10}", key.as_str())), dim(place)])
        })
        .collect();
    lines.push(Line::from(vec![Span::styled(" n ", Style::new().bold()), Span::raw("none")]));
    let x = results.right().saturating_sub(23).max(results.x);
    let area = Rect::new(x, results.y, 22, lines.len() as u16 + 2).intersection(frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Group by ").border_style(Style::new().fg(Color::Cyan));
    frame.render_widget(Paragraph::new(lines).block(block), area);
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
            let direct = ("^D", if app.hide_indirect { "show indirect" } else { "direct only" });
            let keys: &[(&str, &str)] = match app.focus {
                _ if app.picker.is_some() => &[("a/w/c/p", "group, again to nest"), ("n", "none"), ("Enter", "done"), ("Esc", "revert")],
                Focus::Search if !app.suggestions.is_empty() => &[("↑↓", "choose"), ("Enter", "pick"), ("Esc", "close"), ("Tab", "results")],
                Focus::Search => &[("⌫", "drop pill"), ("Tab/↓/Enter", "results"), ("^G", "group"), direct, ("^C", "quit")],
                Focus::Results => &[
                    ("↑↓", "move"), ("→", "open"), ("←", "close"), ("Enter", "details"), ("^G", "group"), direct,
                    ("p", "play"), ("Esc", "search"), ("^C", "quit"),
                ],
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
