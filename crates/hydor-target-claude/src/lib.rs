//! Claude Code target.

mod embedded;
mod extensions;
mod frontmatter;
mod skill;

use std::collections::BTreeMap;

use hydor_core::diagnostic::{Checked, Code, Diagnostic, Diagnostics, Findings};
use hydor_core::id::{Name, RelPath, TargetId};
use hydor_core::ir::Ir;
use hydor_core::manifest::TargetOptions;
use hydor_core::pack::is_reserved;
use hydor_core::target::{DesiredState, Target};

/// `[targets.claude]` has an option that does not exist.
pub const UNKNOWN_OPTION: Code = Code::new("target.claude.unknown_option");
/// An option of `[targets.claude]` has a value that does not exist.
pub const INVALID_OPTION: Code = Code::new("target.claude.invalid_option");
/// `extensions.claude` repeats a field that packs already have.
pub const TYPED_FIELD: Code = Code::new("target.claude.typed_field_in_extensions");
/// A key of `extensions.claude` cannot be the name of a field.
pub const INVALID_KEY: Code = Code::new("target.claude.invalid_key");
/// Hydor does not know a field of `extensions.claude`.
pub const UNKNOWN_EXTENSION: Code = Code::new("target.claude.unknown_extension_field");

/// Every code of this crate.
pub const CODES: &[Code] = &[
    UNKNOWN_OPTION,
    INVALID_OPTION,
    TYPED_FIELD,
    INVALID_KEY,
    UNKNOWN_EXTENSION,
];

/// Generates the configuration of Claude Code in `.claude/`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaudeTarget;

impl Target for ClaudeTarget {
    fn id(&self) -> TargetId {
        TargetId::new("claude")
    }

    fn may_own(&self, path: &RelPath) -> bool {
        let components: Vec<&str> = path.components().collect();
        match components.as_slice() {
            [".claude", "skills", name, _, ..] => {
                let inside = path.as_str().strip_prefix(".claude/");
                Name::parse(name).is_ok() && inside.is_some_and(|inside| !is_reserved(inside))
            }
            _ => false,
        }
    }

    fn render(
        &self,
        ir: &Ir,
        options: &TargetOptions,
    ) -> Result<Checked<DesiredState>, Diagnostics> {
        let mut findings = Findings::default();
        check_options(options, &mut findings);
        let mut artifacts = Vec::new();
        let mut grants = BTreeMap::new();
        for skill in &ir.skills {
            let (files, granted) = skill::render(skill, &mut findings);
            artifacts.extend(files);
            if !granted.is_empty() {
                grants.insert(skill.meta.id.clone(), granted);
            }
        }
        let state = DesiredState::new("loose", artifacts, grants);
        let state = findings.absorb(state.map(|value| Checked {
            value,
            notes: Vec::new(),
        }));
        findings.into_result(state)
    }
}

const OPTIONS: &[(&str, &[&str])] = &[
    ("mode", &["loose"]),
    ("scope", &["project"]),
    ("hooks_file", &["local", "project"]),
];

fn check_options(options: &TargetOptions, findings: &mut Findings) {
    let quoted = |words: Vec<&str>| {
        let words: Vec<String> = words.iter().map(|word| format!("`{word}`")).collect();
        words.join(", ")
    };
    for (key, located) in options {
        let Some((_, admitted)) = OPTIONS.iter().find(|(name, _)| name == key) else {
            let names = OPTIONS.iter().map(|(name, _)| *name).collect();
            findings.push(
                Diagnostic::error(
                    UNKNOWN_OPTION,
                    format!("la opción `{key}` no existe"),
                    format!("opciones de `claude`: {}", quoted(names)),
                )
                .at(located.key_location.clone()),
            );
            continue;
        };
        if !admitted.iter().any(|value| located.value == *value) {
            findings.push(
                Diagnostic::error(
                    INVALID_OPTION,
                    format!("`{key}` no admite {}", located.value),
                    format!("valores admitidos: {}", quoted(admitted.to_vec())),
                )
                .at(located.location.clone()),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::diagnostic::Location;
    use hydor_core::document::LocatedValue;
    use serde_json::{Value, json};

    fn options(key: &str, value: Value) -> TargetOptions {
        let at = |column| Location {
            file: "hydor.toml".into(),
            line: 7,
            column,
        };
        let located = LocatedValue {
            value,
            key_location: at(1),
            location: at(8),
        };
        TargetOptions::from([(key.to_owned(), located)])
    }

    fn error(key: &str, value: Value) -> (Code, u32) {
        let errors = ClaudeTarget
            .render(&Ir::default(), &options(key, value))
            .unwrap_err()
            .into_vec();
        let location = errors[0].location.clone().unwrap();
        (errors[0].code, location.column)
    }

    #[test]
    fn rejects_unknown_option_with_location() {
        assert_eq!(error("modo", json!("loose")), (UNKNOWN_OPTION, 1));
        assert_eq!(error("mode", json!("plugin")), (INVALID_OPTION, 8));
        assert_eq!(error("hooks_file", json!(1)), (INVALID_OPTION, 8));
    }

    #[test]
    fn accepts_documented_options() {
        for (key, value) in [
            ("mode", "loose"),
            ("scope", "project"),
            ("hooks_file", "local"),
            ("hooks_file", "project"),
        ] {
            let state = ClaudeTarget.render(&Ir::default(), &options(key, json!(value)));
            assert_eq!(state.unwrap().value.mode(), "loose");
        }
    }
}
