use std::io::{BufWriter, Write};

use anyhow::Result;
use serde_json::Value;

use crate::cli::Format;
use crate::db::Rows;

/// Columns wider than this get truncated in table output unless --wide.
const MAX_CELL: usize = 60;

pub fn render(rows: &Rows, format: Format, wide: bool) -> Result<()> {
    let stdout = std::io::stdout();
    let mut out = BufWriter::new(stdout.lock());

    match format {
        Format::Table => table(&mut out, rows, wide)?,
        Format::Json => json(&mut out, rows)?,
        Format::Jsonl => jsonl(&mut out, rows)?,
        Format::Tsv => tsv(&mut out, rows)?,
    }

    out.flush()?;

    // Written after the flush so it cannot overtake the buffered table, and to
    // stderr so `mb list ... | head` stays machine-readable.
    if format == Format::Table {
        let n = rows.rows.len();
        eprintln!("\n{n} row{}", if n == 1 { "" } else { "s" });
    }

    Ok(())
}

/// NULL is spelled out so it stays distinguishable from the empty string, which
/// several MusicBrainz columns use as a real value.
fn cell(value: &Value) -> String {
    match value {
        Value::Null => "NULL".into(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn width(s: &str) -> usize {
    s.chars().count()
}

fn truncate(s: &str, max: usize) -> String {
    if width(s) <= max {
        return s.to_string();
    }
    let kept: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn table(out: &mut impl Write, rows: &Rows, wide: bool) -> Result<()> {
    let max = if wide { usize::MAX } else { MAX_CELL };

    let body: Vec<Vec<String>> = rows
        .rows
        .iter()
        .map(|row| row.iter().map(|v| truncate(&cell(v), max)).collect())
        .collect();

    let widths: Vec<usize> = rows
        .columns
        .iter()
        .enumerate()
        .map(|(i, name)| {
            body.iter()
                .filter_map(|row| row.get(i))
                .map(|c| width(c))
                .chain(std::iter::once(width(name)))
                .max()
                .unwrap_or(0)
        })
        .collect();

    let line = |out: &mut dyn Write, cells: &[String]| -> std::io::Result<()> {
        let mut rendered = String::new();
        for (i, c) in cells.iter().enumerate() {
            if i + 1 == cells.len() {
                rendered.push_str(c);
            } else {
                rendered.push_str(&format!("{:<width$}  ", c, width = widths[i]));
            }
        }
        writeln!(out, "{}", rendered.trim_end())
    };

    line(out, &rows.columns)?;
    line(
        out,
        &widths.iter().map(|w| "-".repeat(*w)).collect::<Vec<_>>(),
    )?;
    for row in &body {
        line(out, row)?;
    }

    Ok(())
}

fn objects(rows: &Rows) -> Vec<Value> {
    rows.rows
        .iter()
        .map(|row| {
            let pairs = rows
                .columns
                .iter()
                .cloned()
                .zip(row.iter().cloned())
                .collect::<serde_json::Map<_, _>>();
            Value::Object(pairs)
        })
        .collect()
}

fn json(out: &mut impl Write, rows: &Rows) -> Result<()> {
    writeln!(out, "{}", serde_json::to_string_pretty(&objects(rows))?)?;
    Ok(())
}

fn jsonl(out: &mut impl Write, rows: &Rows) -> Result<()> {
    for object in objects(rows) {
        writeln!(out, "{}", serde_json::to_string(&object)?)?;
    }
    Ok(())
}

/// Tabs and newlines inside values are collapsed to spaces so each row stays on
/// one line for cut/awk.
fn tsv(out: &mut impl Write, rows: &Rows) -> Result<()> {
    writeln!(out, "{}", rows.columns.join("\t"))?;
    for row in &rows.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|v| cell(v).replace(['\t', '\n', '\r'], " "))
            .collect();
        writeln!(out, "{}", cells.join("\t"))?;
    }
    Ok(())
}
