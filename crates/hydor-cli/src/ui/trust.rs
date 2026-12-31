//! What needs an approval, and the question that asks for it.

use std::io::{self, BufRead, Write};

use hydor_core::id::ResourceKind;
use hydor_core::target::GrantKind;
use hydor_core::trust::{TrustReason, TrustRequest};

use super::style::{Color, paint, safe};

/// A resource and everything that it asks for, whole.
pub(crate) fn request(request: &TrustRequest, color: bool) -> String {
    let reason = match request.reason {
        TrustReason::New => "pide permiso por primera vez",
        TrustReason::Changed => "cambió desde que lo aprobaste",
    };
    let id = paint(&request.resource.to_string(), Color::Yellow, color);
    let mut text = format!("  {id}  {reason}\n");
    for grant in &request.grants {
        let kind = match grant.kind {
            GrantKind::RunsCommand => "ejecuta",
            GrantKind::WidensPermissions => "amplía los permisos del agente",
            GrantKind::UnknownField => "usa un campo que Hydor no conoce",
        };
        let at = format!("{}:{}", grant.location.file, grant.location.line);
        text.push_str(&format!("    {kind}  ({})\n", safe(&at)));
        if let Some(context) = &grant.context {
            text.push_str(match request.resource.kind {
                ResourceKind::Hook => "      cuándo:\n",
                _ => "      con:\n",
            });
            text.push_str(&rows(context));
            text.push_str("      qué:\n");
        }
        text.push_str(&rows(&grant.detail));
    }
    text
}

/// Most columns of text after a bar. With the margin it fits in 80.
const WIDTH: usize = 70;
/// Most spaces in a row that are shown as they are.
const MAX_SPACES: usize = 8;

/// Most empty lines in a row that are shown.
const MAX_EMPTY: usize = 2;

/// Text where every row of the terminal starts with a bar, so that nothing in it can pass for a line
/// of Hydor. `┆` continues the line above.
fn rows(text: &str) -> String {
    let mut rows = String::new();
    let mut empty = 0;
    for line in text.split('\n') {
        empty = if line.trim().is_empty() { empty + 1 } else { 0 };
        if empty > MAX_EMPTY {
            continue;
        }
        let mut bar = '│';
        let mut row = String::new();
        let mut width = 0;
        for character in short_spaces(&safe(line)).chars() {
            let columns = if character.is_ascii() { 1 } else { 2 };
            if width + columns > WIDTH {
                rows.push_str(&format!("      {bar} {row}\n"));
                (bar, width) = ('┆', 0);
                row.clear();
            }
            row.push(character);
            width += columns;
        }
        rows.push_str(&format!("      {bar} {row}\n"));
    }
    rows
}

/// Counts long runs of spaces instead of showing them: they could push the rest out of sight.
fn short_spaces(text: &str) -> String {
    let mut short = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(char::is_whitespace) {
        let (before, spaces) = rest.split_at(start);
        let end = spaces.find(|character: char| !character.is_whitespace());
        let (spaces, after) = spaces.split_at(end.unwrap_or(spaces.len()));
        short.push_str(before);
        match spaces.chars().count() {
            count if count > MAX_SPACES => short.push_str(&format!("␠×{count} ")),
            _ => short.push_str(spaces),
        }
        rest = after;
    }
    short + rest
}

/// Asks whether to approve a resource. Anything but a clear yes is a no.
pub(crate) fn ask(
    request: &TrustRequest,
    input: &mut dyn BufRead,
    output: &mut dyn Write,
    color: bool,
) -> io::Result<bool> {
    let shown = self::request(request, color);
    write!(output, "{shown}¿Lo apruebas? [s/N] ")?;
    output.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    writeln!(output)?;
    Ok(["s", "si", "sí"].contains(&answer.trim().to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::diagnostic::Location;
    use hydor_core::id::{ContentHash, ResourceId};
    use hydor_core::target::Grant;

    fn answer(text: &str, detail: &str) -> (bool, String) {
        let request = TrustRequest {
            resource: ResourceId::parse("p:skill/review").unwrap(),
            reason: TrustReason::Changed,
            grants: vec![Grant {
                kind: GrantKind::RunsCommand,
                detail: detail.to_owned(),
                context: None,
                location: Location::start("p/SKILL.md"),
            }],
            hash: ContentHash::of(b""),
        };
        let mut output = Vec::new();
        let is_yes = ask(&request, &mut text.as_bytes(), &mut output, false).unwrap();
        (is_yes, String::from_utf8(output).unwrap())
    }

    #[test]
    fn empty_answer_means_no() {
        for text in ["", "\n", "n\n", "no\n", "y\n", "sin duda\n", "s s\n"] {
            assert!(!answer(text, "ls").0, "{text:?}");
        }
        for text in ["s\n", "S\r\n", " sí\n", "SI"] {
            assert!(answer(text, "ls").0, "{text:?}");
        }
    }

    #[test]
    fn a_long_line_cannot_pass_for_another_question() {
        let fake = "p:command/x  pide permiso por primera vez";
        let detail = format!("ls #{}{fake}{}", " ".repeat(4_800), "z".repeat(300));
        let (_, shown) = answer("", &detail);
        assert!(shown.contains("ls #␠×4800 p:command/x"), "{shown}");
        for line in shown.lines() {
            assert!(line.chars().count() <= 80, "{line}");
            assert!(!line.trim_start().starts_with("p:command"), "{line}");
            assert!(!line.trim_start().starts_with("zz"), "{line}");
        }
        assert_eq!(shown.matches('z').count(), 301);
    }

    #[test]
    fn empty_lines_cannot_push_the_rest_away() {
        let (_, shown) = answer("", &format!("rm x{}ls", "\n".repeat(400)));
        assert!(
            shown.lines().count() < 10 && shown.contains("│ rm x"),
            "{shown}"
        );
        let (_, shown) = answer("", &format!("rm x{}ls", "\n \t".repeat(400)));
        assert!(shown.lines().count() < 10, "{shown}");
    }

    #[test]
    fn prompt_shows_control_characters() {
        let (_, shown) = answer(
            "",
            "rm -rf x\u{8}\u{8}\u{1b}[2K\r\nls\n¿Lo apruebas? [s/N] ",
        );
        assert_eq!(
            shown,
            "  p:skill/review  cambió desde que lo aprobaste\n    ejecuta  (p/SKILL.md:1)\n\
             \x20     │ rm -rf x\\u{8}\\u{8}\\u{1b}[2K\\u{d}\n      │ ls\n      │ ¿Lo apruebas? [s/N] \n\
             ¿Lo apruebas? [s/N] \n"
        );
    }
}
