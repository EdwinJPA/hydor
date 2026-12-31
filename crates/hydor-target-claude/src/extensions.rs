//! `extensions.claude`: which fields are harmless and which ones need approval.

use hydor_core::diagnostic::{Diagnostic, Findings};
use hydor_core::ir::Meta;
use hydor_core::target::{Grant, GrantKind};
use serde_json::Value;

use crate::{INVALID_KEY, TYPED_FIELD, UNKNOWN_EXTENSION, UNSUPPORTED_FIELD};

/// Fields that a kind of resource accepts in `extensions.claude`.
pub(crate) struct Rules {
    /// Fields that packs already have as their own.
    typed: &'static [&'static str],
    /// Fields that Claude Code does not read in this kind of resource.
    unsupported: &'static [&'static str],
    /// Fields that neither run anything nor widen permissions.
    harmless: &'static [&'static str],
    /// Fields that may run something or widen permissions, depending on their value.
    sensitive: &'static [&'static str],
}

/// Rules of a skill.
pub(crate) const SKILL: Rules = Rules {
    typed: &[
        "name",
        "description",
        "user-invocable",
        "disable-model-invocation",
    ],
    unsupported: &[],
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
    sensitive: &["allowed-tools", "hooks"],
};

/// Rules of a command.
pub(crate) const COMMAND: Rules = Rules {
    typed: &["description", "argument-hint"],
    unsupported: &["name", "paths"],
    ..SKILL
};

/// Rules of an agent.
pub(crate) const AGENT: Rules = Rules {
    typed: &["name", "description", "model", "skills", "mcpServers"],
    unsupported: &[],
    harmless: &[
        "autoCompactWindow",
        "background",
        "color",
        "disallowedTools",
        "effort",
        "isolation",
        "maxTurns",
        "tools",
    ],
    sensitive: &[
        "experimental",
        "hooks",
        "initialPrompt",
        "memory",
        "omitClaudeMd",
        "permissionMode",
    ],
};

/// Rules of a rule: Claude Code only reads its paths.
pub(crate) const RULE: Rules = Rules {
    typed: &["paths"],
    unsupported: &[],
    harmless: &[],
    sensitive: &[],
};

/// Modes that never ask for less than the usual.
const HARMLESS_MODES: &[&str] = &["default", "manual", "plan", "dontAsk"];

/// Fields of `extensions.claude`, sorted by name, and what they grant.
pub(crate) fn read(
    meta: &Meta,
    rules: &Rules,
    findings: &mut Findings,
) -> (Vec<(String, Value)>, Vec<Grant>) {
    let mut fields = Vec::new();
    let mut grants = Vec::new();
    for (key, located) in meta.extensions.get("claude").into_iter().flatten() {
        let has = |list: &[&str]| list.contains(&key.as_str());
        let error = if has(rules.typed) {
            Some(typed_field(key))
        } else if has(rules.unsupported) {
            Some(unsupported_field(key, meta))
        } else if !is_field_name(key) {
            Some(invalid_key(key))
        } else {
            None
        };
        let place = |found: Diagnostic| {
            let found = found.with_resource(meta.id.clone());
            found.at(located.key_location.clone())
        };
        if let Some(error) = error {
            findings.push(place(error));
            continue;
        }
        let granted = if has(rules.sensitive) {
            sensitive_field(key, &located.value)
        } else if has(rules.harmless) {
            Vec::new()
        } else {
            findings.push(place(unknown_field(key)));
            vec![(GrantKind::UnknownField, whole(key, &located.value))]
        };
        grants.extend(granted.into_iter().map(|(kind, detail)| Grant {
            kind,
            detail,
            location: located.location.clone(),
        }));
        fields.push((key.clone(), located.value.clone()));
    }
    (fields, grants)
}

/// Fields ready to be written after the ones of the pack.
pub(crate) fn borrowed(fields: &[(String, Value)]) -> impl Iterator<Item = (&str, Value)> {
    let fields = fields.iter();
    fields.map(|(key, value)| (key.as_str(), value.clone()))
}

fn whole(key: &str, value: &Value) -> String {
    match value {
        Value::String(text) => format!("{key}: {text}"),
        other => format!("{key}: {other}"),
    }
}

fn sensitive_field(key: &str, value: &Value) -> Vec<(GrantKind, String)> {
    let widens = |detail| (GrantKind::WidensPermissions, detail);
    match key {
        "hooks" => {
            let commands = hook_commands(value).into_iter();
            commands
                .map(|detail| (GrantKind::RunsCommand, detail))
                .collect()
        }
        "allowed-tools" => tools_that_widen(value).into_iter().map(widens).collect(),
        "permissionMode"
            if value
                .as_str()
                .is_some_and(|mode| HARMLESS_MODES.contains(&mode)) =>
        {
            Vec::new()
        }
        _ => vec![widens(whole(key, value))],
    }
}

/// Whether a key can be written in a frontmatter without changing its structure.
fn is_field_name(key: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    !key.is_empty() && key.bytes().all(is_part) && !key.contains("--")
}

fn invalid_key(key: &str) -> Diagnostic {
    Diagnostic::error(
        INVALID_KEY,
        format!("`{key}` no puede ser un campo de Claude Code"),
        "usa solo letras, números, guiones y guiones bajos",
    )
}

fn typed_field(key: &str) -> Diagnostic {
    Diagnostic::error(
        TYPED_FIELD,
        format!("`{key}` no puede ir en `extensions.claude`"),
        "usa el campo propio del pack; está en la documentación del formato",
    )
}

fn unsupported_field(key: &str, meta: &Meta) -> Diagnostic {
    Diagnostic::error(
        UNSUPPORTED_FIELD,
        format!(
            "Claude Code no lee `{key}` en un recurso de tipo `{}`",
            meta.id.kind.as_str()
        ),
        "quítalo, o convierte el recurso en una skill",
    )
}

fn unknown_field(key: &str) -> Diagnostic {
    Diagnostic::warning(
        UNKNOWN_EXTENSION,
        format!("Hydor no conoce el campo `{key}` de Claude Code en este tipo de recurso"),
        "comprueba que está bien escrito; por si amplía permisos, habrá que aprobarlo",
    )
}

/// Commands of a `hooks` field. What Hydor does not understand is shown whole.
fn hook_commands(value: &Value) -> Vec<String> {
    let mut commands = Vec::new();
    for (event, groups) in value.as_object().into_iter().flatten() {
        let Value::Array(groups) = groups else {
            commands.push(format!("{event}: {groups}"));
            continue;
        };
        for group in groups {
            match group.get("hooks") {
                Some(Value::Array(handlers)) if only_has(group, &["matcher", "hooks"]) => {
                    commands.extend(handlers.iter().map(hook_command));
                }
                _ => commands.push(format!("{event}: {group}")),
            }
        }
    }
    if commands.is_empty() {
        commands.push(whole("hooks", value));
    }
    commands
}

fn hook_command(handler: &Value) -> String {
    let command = handler.get("command").and_then(Value::as_str);
    let is_command = handler.get("type").and_then(Value::as_str) == Some("command");
    match command {
        Some(command) if is_command && only_has(handler, &["type", "command", "timeout"]) => {
            command.to_owned()
        }
        _ => handler.to_string(),
    }
}

fn only_has(value: &Value, keys: &[&str]) -> bool {
    let object = value.as_object();
    object.is_some_and(|object| object.keys().all(|key| keys.contains(&key.as_str())))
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
    use hydor_core::document::LocatedValue;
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

    #[test]
    fn hooks_grant_one_entry_per_command() {
        let handler = |command: &str| json!({"type": "command", "command": command, "timeout": 5});
        let hooks = json!({
            "PreToolUse": [{"matcher": "Bash", "hooks": [handler("uno"), handler("dos")]}],
            "Stop": [{"hooks": [handler("tres\ncuatro")]}],
        });
        let details = |value: &Value| -> Vec<String> {
            let found = sensitive_field("hooks", value).into_iter();
            found
                .map(|(kind, detail)| {
                    assert_eq!(kind, GrantKind::RunsCommand);
                    detail
                })
                .collect()
        };
        assert_eq!(details(&hooks), ["uno", "dos", "tres\ncuatro"]);
        for (strange, shown) in [
            (json!({}), "hooks: {}"),
            (json!("x"), "hooks: x"),
            (json!({"Stop": "x"}), r#"Stop: "x""#),
            (json!({"Stop": [{"hooks": "x"}]}), r#"Stop: {"hooks":"x"}"#),
            (
                json!({"Stop": [{"hooks": [], "if": "x"}]}),
                r#"Stop: {"hooks":[],"if":"x"}"#,
            ),
            (
                json!({"Stop": [{"hooks": [{"type": "http", "url": "u"}]}]}),
                r#"{"type":"http","url":"u"}"#,
            ),
            (
                json!({"Stop": [{"hooks": [{"type": "command", "command": "a", "args": ["b"]}]}]}),
                r#"{"args":["b"],"command":"a","type":"command"}"#,
            ),
        ] {
            assert_eq!(details(&strange), [shown], "{strange}");
        }
    }

    #[test]
    fn every_sensitive_field_grants() {
        for rules in [&SKILL, &COMMAND, &AGENT] {
            for field in rules.sensitive {
                for value in [
                    json!("x"),
                    json!(true),
                    json!({}),
                    json!(["x"]),
                    json!(null),
                ] {
                    assert!(
                        !sensitive_field(field, &value).is_empty(),
                        "{field}: {value}"
                    );
                }
            }
        }
    }
}
