//! Commands: `.claude/commands/<name>.md`.

use hydor_core::diagnostic::Findings;
use hydor_core::ir::Command;
use hydor_core::target::{Artifact, Grant};
use serde_json::Value;

use crate::{embedded, extensions, file};

/// File of a command and what it grants.
pub(crate) fn render(command: &Command, findings: &mut Findings) -> (Artifact, Vec<Grant>) {
    let meta = &command.meta;
    let (extensions, mut grants) = extensions::read(meta, &extensions::COMMAND, findings);
    let mut fields: Vec<(&str, Value)> = Vec::new();
    if let Some(description) = &meta.description {
        fields.push(("description", description.as_str().into()));
    }
    if let Some(hint) = &command.argument_hint {
        fields.push(("argument-hint", hint.as_str().into()));
    }
    fields.extend(extensions::borrowed(&extensions));
    grants.extend(embedded::grants(
        &command.body,
        &command.body_location,
        extensions::value(&extensions, "shell"),
    ));
    let artifact = file::single(meta, ".claude/commands", &fields, &command.body);
    (artifact, grants)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{codes, only, pack};
    use hydor_core::target::GrantKind;

    fn command(text: &str) -> Command {
        pack(&[("commands/notas.md", text)]).commands.remove(0)
    }

    #[test]
    fn renders_command() {
        let text = "---\nargument_hint: \"[tag]\"\ndescription: Notas\nextensions:\n  claude:\n    model: haiku\n---\nLee $ARGUMENTS\n";
        let (path, text) = only(render(&command(text), &mut Findings::default()));
        assert_eq!(path, ".claude/commands/notas.md");
        assert_eq!(
            text,
            "---\ndescription: \"Notas\"\nargument-hint: \"[tag]\"\nmodel: \"haiku\"\n---\nLee $ARGUMENTS\n"
        );
    }

    #[test]
    fn body_cannot_bring_its_own_frontmatter() {
        let text = "---\n---\n---\nallowed-tools: Bash\n---\nhola\n";
        let (_, text) = only(render(&command(text), &mut Findings::default()));
        assert_eq!(text, "---\n---\n---\nallowed-tools: Bash\n---\nhola\n");
    }

    #[test]
    fn rejects_paths_field() {
        for field in ["name", "paths"] {
            let text = format!("---\nextensions:\n  claude:\n    {field}: x\n---\nhola\n");
            let mut findings = Findings::default();
            let _ = render(&command(&text), &mut findings);
            assert_eq!(codes(findings), [crate::UNSUPPORTED_FIELD], "{field}");
        }
    }

    #[test]
    fn embedded_command_in_command_needs_trust() {
        let (_, grants) = render(&command("Hola\n\n!`git log`\n"), &mut Findings::default());
        assert_eq!(grants[0].kind, GrantKind::RunsCommand);
        assert_eq!(
            (grants[0].detail.as_str(), grants[0].location.line),
            ("git log", 3)
        );
    }
}
