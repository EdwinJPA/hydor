//! `extensions.claude`: which fields are harmless and which ones need approval.

use hydor_core::diagnostic::{Diagnostic, Findings};
use hydor_core::document::LocatedValue;
use hydor_core::ir::Meta;
use hydor_core::target::{Grant, GrantKind};
use serde_json::Value;

use crate::{INVALID_KEY, TYPED_FIELD, UNKNOWN_EXTENSION};

/// Fields that a kind of resource accepts in `extensions.claude`.
pub(crate) struct Rules {
    /// Fields that packs already have as their own.
    pub(crate) typed: &'static [&'static str],
    /// Fields that neither run anything nor widen permissions.
    pub(crate) harmless: &'static [&'static str],
}

/// Rules of a skill.
pub(crate) const SKILL: Rules = Rules {
    typed: &[
        "name",
        "description",
        "user-invocable",
        "disable-model-invocation",
    ],
    harmless: &[
        "agent",
        "argument-hint",
        "arguments",
        "background",
        "compatibility",
        "context",
        "disallowed-tools",
        "effort",
        "license",
        "metadata",
        "model",
        "paths",
        "shell",
        "when_to_use",
    ],
};

/// Fields of `extensions.claude`, sorted by name, and what they grant.
pub(crate) fn read(
    meta: &Meta,
    rules: &Rules,
    findings: &mut Findings,
) -> (Vec<(String, Value)>, Vec<Grant>) {
    let mut fields = Vec::new();
    let mut grants = Vec::new();
    for (key, located) in meta.extensions.get("claude").into_iter().flatten() {
        if rules.typed.contains(&key.as_str()) {
            findings.push(typed_field(meta, key, located));
            continue;
        }
        if !is_field_name(key) {
            findings.push(invalid_key(meta, key, located));
            continue;
        }
        let mut grant = |kind, detail| {
            grants.push(Grant {
                kind,
                detail,
                location: located.location.clone(),
            });
        };
        match key.as_str() {
            "hooks" => grant(GrantKind::RunsCommand, format!("{key}: {}", located.value)),
            "allowed-tools" => {
                for tool in tools_that_widen(&located.value) {
                    grant(GrantKind::WidensPermissions, tool);
                }
            }
            harmless if rules.harmless.contains(&harmless) => {}
            _ => {
                findings.push(unknown_field(meta, key, located));
                grant(GrantKind::UnknownField, format!("{key}: {}", located.value));
            }
        }
        fields.push((key.clone(), located.value.clone()));
    }
    (fields, grants)
}

/// Whether a key can be written in a frontmatter without changing its structure.
fn is_field_name(key: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    !key.is_empty() && key.bytes().all(is_part) && !key.contains("--")
}

fn invalid_key(meta: &Meta, key: &str, located: &LocatedValue) -> Diagnostic {
    Diagnostic::error(
        INVALID_KEY,
        format!("`{key}` no puede ser un campo de Claude Code"),
        "usa solo letras, números, guiones y guiones bajos",
    )
    .with_resource(meta.id.clone())
    .at(located.key_location.clone())
}

fn typed_field(meta: &Meta, key: &str, located: &LocatedValue) -> Diagnostic {
    Diagnostic::error(
        TYPED_FIELD,
        format!("`{key}` no puede ir en `extensions.claude`"),
        "usa el campo propio del pack; está en la documentación del formato",
    )
    .with_resource(meta.id.clone())
    .at(located.key_location.clone())
}

fn unknown_field(meta: &Meta, key: &str, located: &LocatedValue) -> Diagnostic {
    Diagnostic::warning(
        UNKNOWN_EXTENSION,
        format!("Hydor no conoce el campo `{key}` de Claude Code"),
        "comprueba que está bien escrito; por si amplía permisos, habrá que aprobarlo",
    )
    .with_resource(meta.id.clone())
    .at(located.key_location.clone())
}

/// Tools that the agent could use without asking, except the ones that only read.
fn tools_that_widen(value: &Value) -> Vec<String> {
    let tools = match value {
        Value::String(text) => split_tools(text),
        Value::Array(items) => items
            .iter()
            .flat_map(|item| match item {
                Value::String(text) => split_tools(text),
                other => vec![other.to_string()],
            })
            .collect(),
        other => vec![other.to_string()],
    };
    tools.into_iter().filter(|tool| !only_reads(tool)).collect()
}

/// Whether it is exactly a tool that reads, with at most one group of parentheses at the end.
fn only_reads(tool: &str) -> bool {
    ["Read", "Grep", "Glob"].iter().any(|name| {
        tool.strip_prefix(name).is_some_and(|rest| {
            let inside = rest
                .strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'));
            rest.is_empty() || inside.is_some_and(|inside| !inside.contains(['(', ')']))
        })
    })
}

/// Splits by commas and spaces outside parentheses.
fn split_tools(text: &str) -> Vec<String> {
    let mut tools = vec![String::new()];
    let mut depth = 0_usize;
    for character in text.chars() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && (character == ',' || character.is_whitespace()) {
            tools.push(String::new());
        } else if let Some(tool) = tools.last_mut() {
            tool.push(character);
        }
    }
    tools.retain(|tool| !tool.is_empty());
    tools
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::diagnostic::{Location, Severity};
    use hydor_core::id::{Name, ResourceId, ResourceKind};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn run(fields: &[(&str, Value)]) -> (Vec<String>, Vec<(GrantKind, String)>, Vec<Diagnostic>) {
        let at = |line| Location {
            file: "s".into(),
            line,
            column: 1,
        };
        let located = |value: &Value| LocatedValue {
            value: value.clone(),
            key_location: at(1),
            location: at(2),
        };
        let fields = fields
            .iter()
            .map(|(key, value)| ((*key).to_owned(), located(value)))
            .collect();
        let meta = Meta {
            id: ResourceId {
                pack: Name::parse("p").unwrap(),
                kind: ResourceKind::Skill,
                name: Name::parse("a").unwrap(),
            },
            description: None,
            file: "s".into(),
            extensions: BTreeMap::from([("claude".to_owned(), fields)]),
        };
        let mut findings = Findings::default();
        let (written, grants) = read(&meta, &SKILL, &mut findings);
        let found = match findings.into_result(Some(())) {
            Ok(checked) => checked.notes,
            Err(errors) => errors.into_vec(),
        };
        (
            written.into_iter().map(|(key, _)| key).collect(),
            grants
                .into_iter()
                .map(|grant| (grant.kind, grant.detail))
                .collect(),
            found,
        )
    }

    #[test]
    fn harmless_fields_grant_nothing() {
        let (written, grants, found) = run(&[("model", json!("opus")), ("effort", json!("low"))]);
        assert_eq!(written, ["effort", "model"]);
        assert_eq!((grants, found), (vec![], vec![]));
    }

    #[test]
    fn hooks_need_trust() {
        let (written, grants, found) = run(&[("hooks", json!({"Stop": []}))]);
        assert_eq!((written.len(), found.len()), (1, 0));
        assert_eq!(
            grants,
            [(GrantKind::RunsCommand, "hooks: {\"Stop\":[]}".to_owned())]
        );
    }

    #[test]
    fn read_only_tools_are_harmless() {
        for tools in [
            json!("Read, Grep"),
            json!("Read Grep Glob"),
            json!(["Read", "Glob(src/**)"]),
            json!(""),
        ] {
            assert_eq!(run(&[("allowed-tools", tools.clone())]).1, [], "{tools}");
        }
    }

    #[test]
    fn other_tools_need_trust() {
        for tools in [
            json!("Read, Bash(git push *), Write"),
            json!(["Bash(git push *)", "Read", "Write"]),
        ] {
            assert_eq!(
                run(&[("allowed-tools", tools)]).1,
                [
                    (GrantKind::WidensPermissions, "Bash(git push *)".to_owned()),
                    (GrantKind::WidensPermissions, "Write".to_owned())
                ]
            );
        }
        for unreadable in [
            json!(3),
            json!(["Read", 3]),
            json!("Read, Bash(a, b"),
            json!(["Read(a) Bash(rm *)"]),
            json!("Read((a) Bash(rm *)"),
            json!("Read(a)Bash(rm *)"),
            json!("Read)Write"),
        ] {
            assert_ne!(run(&[("allowed-tools", unreadable)]).1, []);
        }
    }

    #[test]
    fn unknown_field_needs_trust() {
        let (written, grants, found) = run(&[("future", json!(true))]);
        assert_eq!(written, ["future"]);
        assert_eq!(
            grants,
            [(GrantKind::UnknownField, "future: true".to_owned())]
        );
        assert_eq!(found[0].code, crate::UNKNOWN_EXTENSION);
        assert_eq!(found[0].severity, Severity::Warning);
        assert_eq!(found[0].location.as_ref().unwrap().line, 1);
    }

    #[test]
    fn rejects_keys_that_could_inject_fields() {
        for key in ["a\nhooks", "a: 1", "a---b", "", "é", "a b"] {
            let (written, _, found) = run(&[(key, json!(1))]);
            assert!(written.is_empty(), "{key}");
            assert_eq!(found[0].code, crate::INVALID_KEY, "{key}");
        }
    }

    #[test]
    fn rejects_typed_field_in_extensions() {
        for field in SKILL.typed {
            let (_, _, found) = run(&[(field, json!("x"))]);
            assert_eq!(found[0].code, crate::TYPED_FIELD, "{field}");
            assert_eq!(found[0].severity, Severity::Error);
        }
    }
}
