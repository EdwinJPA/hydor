//! What needs an approval, and the question that asks for it.

use std::io::{self, BufRead, Write};

use hydor_core::target::GrantKind;
use hydor_core::trust::{TrustReason, TrustRequest};

use super::style::{Color, paint, safe};

/// A resource and everything that it asks for, whole. Each line of a command goes after a bar, so
/// that no text can pass for one of Hydor.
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
        for line in grant.detail.split('\n') {
            text.push_str(&format!("      │ {}\n", safe(line)));
        }
    }
    text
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
