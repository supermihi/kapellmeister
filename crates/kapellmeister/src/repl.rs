//! `km repl`: an interactive session over the HTTP API (D27). The session holds
//! the selection state (result types, pills, the search field's text) and
//! the last suggestion and result lists, so walkthroughs need no copy-pasted
//! MBIDs: `rachma` → `1` (pick) → `concerto` → `1` → `expand 2`.
//!
//! A typed line is the search field's whole text: its words are free-text
//! words (search model rule 8), so it prints the result count and the
//! suggestions completing its trailing words. Picking one replaces the words
//! it matched; the other words stay free text (`rach 3 arge` → pick Argerich
//! → text `rach 3`).

use std::io::IsTerminal;

use anyhow::Result;
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

use kapellmeister_api::client::Client;
use kapellmeister_api::{Pill, Query, ResultType, Row, Suggestion, names, without_pills};

/// Result rows listed by default.
const MAX_ROWS: usize = 20;

const HELP: [(&str, &str); 11] = [
    ("[s | suggest] <text>", "set the free text, show suggestions (the default command; `s 30` for a number)"),
    ("<n>", "act on item n of the last list: pick a suggestion / expand a row"),
    ("pick <n>", "turn suggestion n into a pill (shows results)"),
    ("x [<n>]", "remove pill n (default: the last one)"),
    ("clear", "remove all pills and the free text"),
    ("type <t>…", "result types: perf, album, work, all (prefixes are fine)"),
    ("text [<text>]", "set / clear the free text, show results"),
    ("r | <enter>", "show results (`r all`: without the 20-row cap)"),
    ("e <n> | expand <n>", "expand result row n"),
    ("play <n>", "play result row n (stub)"),
    ("q | quit | Ctrl-D", "leave;  `help` / `?` shows this"),
];

fn help(c: &Colors) {
    let width = HELP.iter().map(|(cmd, _)| cmd.chars().count()).max().unwrap_or(0);
    for (cmd, desc) in HELP {
        let pad = " ".repeat(width - cmd.chars().count());
        println!("  {}{pad}  {desc}", c.bold(cmd));
    }
}

pub fn run(client: Client, initial: Query) -> Result<()> {
    let mut s = Session::new(client, initial)?;
    let mut editor = DefaultEditor::new()?;
    println!("{}", s.c.dim("Kapellmeister session. `help` lists commands."));
    s.status();
    loop {
        let line = match editor.readline("km› ") {
            Ok(line) => line,
            Err(ReadlineError::Interrupted | ReadlineError::Eof) => break,
            Err(e) => return Err(e.into()),
        };
        let line = line.trim();
        if !line.is_empty() {
            let _ = editor.add_history_entry(line);
        }
        match s.handle(line) {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => println!("{}", s.c.red(&format!("error: {e:#}"))),
        }
    }
    Ok(())
}

struct Session {
    client: Client,
    types: Vec<ResultType>,
    pills: Vec<(Pill, String)>,
    /// The search field's text.
    text: Option<String>,
    suggestions: Vec<Suggestion>,
    rows: Vec<Row>,
    c: Colors,
}

impl Session {
    fn new(client: Client, q: Query) -> Result<Self> {
        let mut pills = vec![];
        for p in q.pills {
            let name = client.pill_name(&p)?.unwrap_or_else(|| p.to_string());
            pills.push((p, name));
        }
        Ok(Self {
            client,
            types: q.result_types,
            pills,
            text: q.text,
            suggestions: vec![],
            rows: vec![],
            c: Colors::detect(),
        })
    }

    fn query(&self) -> Query {
        Query {
            result_types: self.types.clone(),
            pills: self.pills.iter().map(|(p, _)| p.clone()).collect(),
            text: self.text.clone(),
        }
    }

    /// Handle one input line; `false` ends the session.
    fn handle(&mut self, line: &str) -> Result<bool> {
        let (cmd, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        let num = rest.parse::<usize>().ok();
        match (cmd, num) {
            ("quit" | "q" | "exit", _) if rest.is_empty() => return Ok(false),
            ("help" | "?", _) if rest.is_empty() => help(&self.c),
            ("" | "r" | "results", _) if rest.is_empty() => self.show_results()?,
            ("r" | "results", _) if rest == "all" => self.list_results(usize::MAX)?,
            // A bare number refers to the list printed last (D19).
            (_, _) if rest.is_empty() && cmd.parse::<usize>().is_ok() => {
                let n = cmd.parse()?;
                if self.suggestions.is_empty() { self.expand(n)? } else { self.pick(n)? }
            }
            ("suggest" | "s", _) if !rest.is_empty() => self.suggest(rest)?,
            ("pick" | "p", Some(n)) => self.pick(n)?,
            ("expand" | "e", Some(n)) => self.expand(n)?,
            ("play", Some(n)) => {
                let row = self.row(n)?;
                println!("{} {}", self.c.green("▶ playing (stub):"), row_title(row));
            }
            ("drop" | "x", Some(n)) => self.drop_pill(Some(n))?,
            ("drop" | "x", None) if rest.is_empty() => self.drop_pill(None)?,
            ("clear", None) if rest.is_empty() => {
                self.pills.clear();
                self.text = None;
                self.show_results()?;
            }
            ("type" | "t", None) if !rest.is_empty() => {
                self.types = parse_types(rest)?;
                self.show_results()?;
            }
            ("text" | "term", _) => {
                self.text = (!rest.is_empty()).then(|| rest.to_string());
                self.show_results()?;
            }
            _ => self.suggest(line)?,
        }
        Ok(true)
    }

    fn status(&self) {
        let types = if self.types.is_empty() {
            "all".to_string()
        } else {
            self.types.iter().map(|t| type_name(*t)).collect::<Vec<_>>().join(", ")
        };
        let mut line = format!("{} {}", self.c.dim("type:"), self.c.bold(&types));
        if !self.pills.is_empty() {
            line.push_str(&format!("  {}", self.c.dim("pills:")));
            for (i, (p, name)) in self.pills.iter().enumerate() {
                line.push_str(&format!(" {}", self.c.pill(&format!("{} {} ×{}", kind(p), name, i + 1))));
            }
        }
        if let Some(t) = &self.text {
            line.push_str(&format!("  {} {}", self.c.dim("text:"), self.c.bold(&format!("\"{t}\""))));
        }
        println!("{line}");
    }

    /// Sets the text; prints the state, the result count and the suggestions.
    fn suggest(&mut self, text: &str) -> Result<()> {
        self.text = Some(text.to_string());
        self.status();
        self.rows = self.client.results(&self.query())?;
        let n = self.rows.len();
        println!("{}", self.c.dim(&format!("  {n} result{} (enter lists them)", if n == 1 { "" } else { "s" })));
        self.suggestions = self.client.suggest(&self.query())?;
        if self.suggestions.is_empty() {
            println!("{}", self.c.dim("  (no suggestions)"));
        }
        for (i, s) in self.suggestions.iter().enumerate() {
            let k = kind(&s.pill);
            let k = if k == "artist" { self.c.cyan(k) } else { self.c.yellow(k) };
            let by = names(&without_pills(&s.composers, &self.query().pills), ", ");
            let by = if by.is_empty() { by } else { self.c.dim(&format!(" ({by})")) };
            let rest = if s.remaining_text.is_empty() {
                String::new()
            } else {
                self.c.dim(&format!("  + \"{}\"", s.remaining_text))
            };
            println!("{} {}{by}  {k}{rest}", self.c.dim(&format!("{:>3}.", i + 1)), s.name);
        }
        if !self.suggestions.is_empty() {
            let n = self.suggestions.len();
            let hint = format!("enter {} to add {} as a pill", range(n), if n == 1 { "it" } else { "one" });
            println!("  {}", self.c.dim(&hint));
        }
        Ok(())
    }

    fn pick(&mut self, n: usize) -> Result<()> {
        let s = self
            .suggestions
            .get(n.wrapping_sub(1))
            .ok_or_else(|| anyhow::anyhow!("no suggestion {n} (search a number with `s {n}`)"))?
            .clone();
        self.pills.push((s.pill, s.name));
        self.text = Some(s.remaining_text).filter(|t| !t.is_empty());
        self.suggestions.clear();
        self.show_results()
    }

    fn drop_pill(&mut self, n: Option<usize>) -> Result<()> {
        let i = match n {
            Some(n) if (1..=self.pills.len()).contains(&n) => n - 1,
            None if !self.pills.is_empty() => self.pills.len() - 1,
            _ => anyhow::bail!("no such pill"),
        };
        self.pills.remove(i);
        self.show_results()
    }

    fn show_results(&mut self) -> Result<()> {
        self.list_results(MAX_ROWS)
    }

    /// The state line, then the result list.
    fn list_results(&mut self, max: usize) -> Result<()> {
        self.status();
        // The result list is now the last list: bare numbers refer to it.
        self.suggestions.clear();
        self.rows = self.client.results(&self.query())?;
        let c = &self.c;
        let pills = self.query().pills;
        if self.rows.is_empty() {
            println!("{}", c.dim("  (no results)"));
        }
        for (i, r) in self.rows.iter().enumerate().take(max) {
            let n = c.dim(&format!("{:>3}.", i + 1));
            let line = match r {
                Row::Performance(p) => {
                    let mut parts = vec![c.bold(&p.title(&pills))];
                    let performers = without_pills(p.performers(), &pills);
                    let side = without_pills(p.side_performers(), &pills).len();
                    match (performers.is_empty(), side) {
                        (false, 0) => parts.push(names(&performers, " / ")),
                        (false, n) => parts.push(format!("{} {}", names(&performers, " / "), c.dim(&format!("+{n}")))),
                        (true, 0) => {}
                        (true, n) => parts.push(c.dim(&format!("+{n}"))),
                    }
                    parts.push(c.dim(&p.year.map_or("?".into(), |y| y.to_string())));
                    if let Some(l) = p.length_ms {
                        parts.push(c.dim(&duration(l)));
                    }
                    let albums = if p.owned_on.len() == 1 { "album" } else { "albums" };
                    parts.push(c.green(&format!("on {} {albums}", p.owned_on.len())));
                    parts.join(" — ")
                }
                Row::Album(a) => {
                    let mut s = format!(
                        "{} — {} — {}",
                        c.bold(&a.title),
                        a.artist,
                        c.dim(&a.year.map_or("?".into(), |y| y.to_string()))
                    );
                    if let Some(v) = &a.owned_via {
                        s.push_str(&format!(" — {}", c.green(&format!("via {v}"))));
                    }
                    s
                }
                Row::Work(w) => {
                    let composers = without_pills(&w.composers, &pills);
                    if composers.is_empty() {
                        c.bold(&w.title)
                    } else {
                        format!("{} — {}", c.bold(&w.title), names(&composers, ", "))
                    }
                }
            };
            println!("{n} {} {line}", c.magenta(row_kind(r)));
        }
        if self.rows.len() > max {
            println!("{}", c.dim(&format!("  … {} more (`r all` lists all)", self.rows.len() - max)));
        }
        let narrow = if self.pills.is_empty() { "type text to narrow down" } else { "type text to narrow down, `x` drops the last pill" };
        if self.rows.is_empty() {
            println!("  {}", c.dim(narrow));
        } else {
            println!("  {}", c.dim(&format!("enter {} to expand a row; {narrow}", range(self.rows.len()))));
        }
        Ok(())
    }

    fn row(&self, n: usize) -> Result<&Row> {
        self.rows.get(n.wrapping_sub(1)).ok_or_else(|| anyhow::anyhow!("no result row {n} (search a number with `s {n}`)"))
    }

    fn expand(&self, n: usize) -> Result<()> {
        let row = self.row(n)?;
        let dur = |ms: Option<i64>| ms.map_or(String::new(), duration);
        match row {
            Row::Performance(p) => {
                let p = self.client.performance(&p.id)?;
                println!("{}", self.c.bold(&row_title(row)));
                let side = p.summary.side_performers();
                if !side.is_empty() {
                    println!("  {} {}", self.c.dim("with"), names(&side, ", "));
                }
                for r in &p.recordings {
                    println!("    {}  {}", r.title, self.c.dim(&dur(r.length_ms)));
                }
                for c in &p.owned_on {
                    println!("  {} {} {}", self.c.dim("on"), self.c.green(&c.album), self.c.dim(&format!("({})", c.track_ranges())));
                }
            }
            Row::Album(a) => {
                let a = self.client.album(&a.id)?;
                println!("{}", self.c.bold(&row_title(row)));
                for t in &a.tracks {
                    let pos = format!("{}-{:<2} ", t.position.disc, t.position.position);
                    println!("    {}{}  {}", self.c.dim(&pos), t.title, self.c.dim(&dur(t.length_ms)));
                }
            }
            Row::Work(_) => anyhow::bail!("expanding a work row is not implemented yet"),
        }
        Ok(())
    }
}

/// "1" or "1–n": the numbers a list of n items accepts.
fn range(n: usize) -> String {
    if n == 1 { "1".into() } else { format!("1–{n}") }
}

fn parse_types(s: &str) -> Result<Vec<ResultType>> {
    let mut out = vec![];
    for w in s.split([' ', ',']).filter(|w| !w.is_empty()) {
        let t = match w {
            _ if "all".starts_with(w) => return Ok(vec![]),
            _ if "performance".starts_with(w) => ResultType::Performance,
            _ if "album".starts_with(w) && w.len() >= 2 => ResultType::Album,
            _ if "work".starts_with(w) => ResultType::Work,
            _ => anyhow::bail!("unknown result type `{w}` (perf, album, work, all)"),
        };
        if !out.contains(&t) {
            out.push(t);
        }
    }
    Ok(out)
}

fn type_name(t: ResultType) -> &'static str {
    match t {
        ResultType::Performance => "performance",
        ResultType::Album => "album",
        ResultType::Work => "work",
    }
}

fn kind(p: &Pill) -> &'static str {
    match p {
        Pill::Artist(_) => "artist",
        Pill::Work(_) => "work",
    }
}

fn row_kind(r: &Row) -> &'static str {
    match r {
        Row::Performance(_) => "perf ",
        Row::Album(_) => "album",
        Row::Work(_) => "work ",
    }
}

fn row_title(r: &Row) -> String {
    match r {
        Row::Performance(p) => format!("{} — {}", p.title(&[]), names(&p.performers(), " / ")),
        Row::Album(a) => format!("{} — {}", a.title, a.artist),
        Row::Work(w) => format!("{} — {}", w.title, names(&w.composers.iter().collect::<Vec<_>>(), ", ")),
    }
}

fn duration(ms: i64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// ANSI styling, off when stdout is not a terminal or `NO_COLOR` is set.
struct Colors {
    on: bool,
}

impl Colors {
    fn detect() -> Self {
        Self { on: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() }
    }

    fn paint(&self, code: &str, s: &str) -> String {
        if self.on { format!("\x1b[{code}m{s}\x1b[0m") } else { s.to_string() }
    }

    fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    fn dim(&self, s: &str) -> String {
        self.paint("2", s)
    }
    fn red(&self, s: &str) -> String {
        self.paint("31", s)
    }
    fn green(&self, s: &str) -> String {
        self.paint("32", s)
    }
    fn yellow(&self, s: &str) -> String {
        self.paint("33", s)
    }
    fn magenta(&self, s: &str) -> String {
        self.paint("35", s)
    }
    fn cyan(&self, s: &str) -> String {
        self.paint("36", s)
    }
    fn pill(&self, s: &str) -> String {
        if self.on { format!("\x1b[7m {s} \x1b[0m") } else { format!("[{s}]") }
    }
}
