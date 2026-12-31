//! Rules: `.claude/rules/<name>.md`.

use hydor_core::diagnostic::Findings;
use hydor_core::ir::{Glob, Rule};
use hydor_core::target::{Artifact, Grant};
use serde_json::Value;

use crate::{extensions, file};

/// File of a rule and what it grants.
pub(crate) fn render(rule: &Rule, findings: &mut Findings) -> (Artifact, Vec<Grant>) {
    let (extensions, grants) = extensions::read(&rule.meta, &extensions::RULE, findings);
    let mut fields: Vec<(&str, Value)> = Vec::new();
    if !rule.paths.is_empty() {
        let paths = rule.paths.iter().map(Glob::as_str);
        fields.push(("paths", paths.collect()));
    }
    fields.extend(extensions::borrowed(&extensions));
    let artifact = file::single(&rule.meta, ".claude/rules", &fields, &rule.body);
    (artifact, grants)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{only, pack};

    fn rendered(text: &str) -> (String, String) {
        let rule = pack(&[("rules/capas.md", text)]).rules.remove(0);
        only(render(&rule, &mut Findings::default()))
    }

    #[test]
    fn renders_rule_with_paths() {
        let text = "---\ndescription: Capas\npaths: [\"src/**\", \"*.{ts,tsx}\"]\n---\nTexto\n";
        let (path, text) = rendered(text);
        assert_eq!(path, ".claude/rules/capas.md");
        assert_eq!(
            text,
            "---\npaths: [\"src/**\",\"*.{ts,tsx}\"]\n---\nTexto\n"
        );
    }

    #[test]
    fn renders_rule_without_frontmatter() {
        assert_eq!(rendered("---\ndescription: x\n---\nTexto\n").1, "Texto\n");
    }
}
