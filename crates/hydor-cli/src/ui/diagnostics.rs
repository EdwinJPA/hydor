//! Diagnostics as text, with the line that they point to.

use hydor_core::diagnostic::{Diagnostic, Severity};

use super::style::{Color, paint, safe};
use crate::app::Outcome;

/// Every diagnostic of a command, one after another.
pub(crate) fn render<T>(outcome: &Outcome<T>, color: bool) -> String {
    let shown = outcome.diagnostics.iter().take(MAX_SHOWN);
    let mut blocks: Vec<String> = shown
        .map(|found| {
            let file = found.location.as_ref().map(|location| &location.file);
            let source = file.and_then(|file| outcome.sources.get(file));
            let source = source.filter(|_| !found.hides_source);
            block(found, source.map(String::as_str), color)
        })
        .collect();
    let hidden = outcome.diagnostics.len().saturating_sub(MAX_SHOWN);
    if hidden > 0 {
        blocks.push(format!("…y {hidden} más; con `--json` se ven todos\n"));
    }
    blocks.join("\n")
}

/// Most diagnostics that a person would read.
const MAX_SHOWN: usize = 50;
/// Most characters of a line around the position of a diagnostic.
const MAX_LINE: usize = 160;

/// Part of a line around a column, and the column inside that part. Both columns start at 0.
fn excerpt(line: &str, column: usize) -> (String, usize) {
    let start = column.saturating_sub(MAX_LINE / 2);
    let part = line.chars().skip(start).take(MAX_LINE).collect();
    (part, column - start)
}

fn block(found: &Diagnostic, source: Option<&str>, color: bool) -> String {
    let (label, tone) = match found.severity {
        Severity::Error => ("error", Color::Red),
        Severity::Warning => ("aviso", Color::Yellow),
        Severity::Info => ("nota", Color::Blue),
    };
    let label = paint(label, tone, color);
    let mut text = format!("{label}: {}\n", safe(&found.message));
    let mut margin = " ".to_owned();
    if let Some(location) = &found.location {
        let file = safe(&location.file);
        let index = usize::try_from(location.line).unwrap_or(usize::MAX) - 1;
        let line = source.and_then(|source| source.lines().nth(index));
        if let Some(line) = line {
            let number = location.line.to_string();
            margin = " ".repeat(number.len());
            let column = usize::try_from(location.column).unwrap_or(usize::MAX) - 1;
            let (line, column) = excerpt(line, column);
            let before: String = line.chars().take(column).collect();
            let caret = " ".repeat(safe(&before).chars().count()) + &paint("^", tone, color);
            text.push_str(&format!(
                "{margin} ┌─ {file}:{number}:{}\n{margin} │\n{number} │ {}\n{margin} │ {caret}\n{margin} │\n",
                location.column,
                safe(&line),
            ));
        } else {
            let is_start = (location.line, location.column) == (1, 1);
            let place = format!(":{}:{}", location.line, location.column);
            let place = if is_start { "" } else { &place };
            text.push_str(&format!("{margin} ┌─ {file}{place}\n"));
        }
    }
    if let Some(help) = &found.help {
        text.push_str(&format!("{margin} = ayuda: {}\n", safe(help)));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_cut_around_the_position() {
        let line = format!("{}X{}", "a".repeat(1_000), "b".repeat(1_000));
        let (part, column) = excerpt(&line, 1_000);
        assert_eq!(part.chars().count(), MAX_LINE);
        assert_eq!(part.chars().nth(column), Some('X'));
        assert_eq!(excerpt("corta", 2), ("corta".to_owned(), 2));
    }
}
