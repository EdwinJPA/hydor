//! Diagnostics as text, with the line that they point to.

use hydor_core::diagnostic::{Diagnostic, Severity};

use super::style::{Color, paint, safe};
use crate::app::Outcome;

/// Every diagnostic of a command, one after another.
pub(crate) fn render<T>(outcome: &Outcome<T>, color: bool) -> String {
    let blocks: Vec<String> = outcome
        .diagnostics
        .iter()
        .map(|found| {
            let file = found.location.as_ref().map(|location| &location.file);
            let source = file.and_then(|file| outcome.sources.get(file));
            block(found, source.map(String::as_str), color)
        })
        .collect();
    blocks.join("\n")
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
            let before: String = line.chars().take(column).collect();
            let caret = " ".repeat(safe(&before).chars().count()) + &paint("^", tone, color);
            text.push_str(&format!(
                "{margin} ┌─ {file}:{number}:{}\n{margin} │\n{number} │ {}\n{margin} │ {caret}\n{margin} │\n",
                location.column,
                safe(line),
            ));
        } else {
            text.push_str(&format!("{margin} ┌─ {file}\n"));
        }
    }
    if let Some(help) = &found.help {
        text.push_str(&format!("{margin} = ayuda: {}\n", safe(help)));
    }
    text
}
