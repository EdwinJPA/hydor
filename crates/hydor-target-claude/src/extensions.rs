//! `extensions.claude`: which fields are harmless and which ones need approval.

use hydor_core::diagnostic::{Diagnostic, Findings};
use hydor_core::ir::Meta;
use hydor_core::target::{Grant, GrantKind};
use serde_json::Value;

use crate::{INVALID_ARGUMENT, INVALID_KEY, TYPED_FIELD, UNKNOWN_EXTENSION, UNSUPPORTED_FIELD};
use hydor_core::validate::LITERAL_SECRET;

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
    sensitive: &["agent", "allowed-tools", "hooks"],
};

/// Rules of a command.
pub(crate) const COMMAND: Rules = Rules {
    typed: &["description", "argument-hint"],
    unsupported: &["name", "paths"],
    harmless: &[
        "arguments",
        "background",
        "compatibility",
        "context",
        "disable-model-invocation",
        "disallowed-tools",
        "effort",
        "license",
        "metadata",
        "model",
        "shell",
        "user-invocable",
        "when_to_use",
    ],
    sensitive: SKILL.sensitive,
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
        "maxTurns",
        "tools",
    ],
    sensitive: &[
        "experimental",
        "hooks",
        "initialPrompt",
        "isolation",
        "memory",
        "omitClaudeMd",
        "permissionMode",
    ],
};

/// Rules of a hook. All of them run something, so these fields only say how.
pub(crate) const HOOK: Rules = Rules {
    typed: &[
        "type", "command", "args", "timeout", "shell", "matcher", "hooks",
    ],
    unsupported: &["once"],
    harmless: &[
        "async",
        "asyncRewake",
        "event",
        "if",
        "onFailure",
        "statusMessage",
    ],
    sensitive: &[],
};

/// Rules of a server.
pub(crate) const MCP: Rules = Rules {
    typed: &["type", "command", "args", "env", "url", "headers"],
    unsupported: &[],
    harmless: &["alwaysLoad", "timeout"],
    sensitive: &["headersHelper", "oauth"],
};

/// Rules of a rule: Claude Code only reads its paths.
pub(crate) const RULE: Rules = Rules {
    typed: &["paths"],
    unsupported: &[],
    harmless: &[],
    sensitive: &[],
};

/// Values of sensitive fields that neither run anything nor widen permissions.
const HARMLESS_VALUES: &[(&str, &[&str])] = &[
    ("agent", &["Explore", "Plan"]),
    ("isolation", &["worktree"]),
    ("permissionMode", &["default", "manual", "plan", "dontAsk"]),
];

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
        let error = error.or_else(|| match key.as_str() {
            "arguments" => invalid_argument(&located.value),
            "oauth" if located.value.get("clientSecret").is_some() => Some(client_secret()),
            _ => None,
        });
        if let Some(error) = error {
            findings.push(place(error));
            continue;
        }
        let grant = |kind, detail, context| Grant {
            kind,
            detail,
            context,
            location: located.location.clone(),
        };
        if key == "hooks" && has(rules.sensitive) {
            let commands = hook_commands(&located.value).into_iter();
            grants.extend(
                commands.map(|(command, context)| grant(GrantKind::RunsCommand, command, context)),
            );
        } else if has(rules.sensitive) {
            let details = sensitive_field(key, &located.value).into_iter();
            let kind = if key == "headersHelper" {
                GrantKind::RunsCommand
            } else {
                GrantKind::WidensPermissions
            };
            grants.extend(details.map(|detail| grant(kind, detail, None)));
        } else if !has(rules.harmless) {
            findings.push(place(unknown_field(key)));
            let detail = whole(key, &located.value);
            grants.push(grant(GrantKind::UnknownField, detail, None));
        }
        fields.push((key.clone(), located.value.clone()));
    }
    (fields, grants)
}

/// Value of a field.
pub(crate) fn value<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a Value> {
    let mut fields = fields.iter();
    fields.find(|(name, _)| name == key).map(|(_, value)| value)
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

/// What a sensitive field widens.
fn sensitive_field(key: &str, value: &Value) -> Vec<String> {
    let harmless = HARMLESS_VALUES.iter().find(|(field, _)| *field == key);
    let harmless = harmless.map_or(&[][..], |(_, values)| values);
    if value
        .as_str()
        .is_some_and(|value| harmless.contains(&value))
    {
        return Vec::new();
    }
    match key {
        "allowed-tools" => tools_that_widen(value),
        _ => vec![whole(key, value)],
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

/// Checks the names that Claude Code replaces in the text of a skill or a command. One with other
/// characters could keep Hydor from seeing a command next to it.
fn invalid_argument(value: &Value) -> Option<Diagnostic> {
    let is_part = |character: char| character.is_alphanumeric() || "_-".contains(character);
    let is_name = |name: &str| !name.is_empty() && name.chars().all(is_part);
    let is_valid = match value {
        Value::String(names) => names.split_whitespace().all(is_name),
        Value::Array(names) => names.iter().all(|name| name.as_str().is_some_and(is_name)),
        _ => false,
    };
    (!is_valid).then(|| {
        Diagnostic::error(
            INVALID_ARGUMENT,
            "`arguments` tiene un nombre que no es válido",
            "usa solo letras, números, guiones y guiones bajos",
        )
    })
}

fn client_secret() -> Diagnostic {
    Diagnostic::error(
        LITERAL_SECRET,
        "el secreto de `oauth` no puede ir en un pack: acabaría en `.mcp.json`",
        "que cada persona lo guarde con `claude mcp add --client-secret`; si llegó a un repositorio, cámbialo",
    )
    .hiding_source()
}

fn unknown_field(key: &str) -> Diagnostic {
    Diagnostic::warning(
        UNKNOWN_EXTENSION,
        format!("Hydor no conoce el campo `{key}` de Claude Code en este tipo de recurso"),
        "comprueba que está bien escrito; por si amplía permisos, habrá que aprobarlo",
    )
}

/// Commands of a `hooks` field and when each one runs. What Hydor does not understand is shown whole.
fn hook_commands(value: &Value) -> Vec<(String, Option<String>)> {
    let mut commands = Vec::new();
    for (event, groups) in value.as_object().into_iter().flatten() {
        let Value::Array(groups) = groups else {
            commands.push((format!("{event}: {groups}"), None));
            continue;
        };
        for group in groups {
            match group.get("hooks") {
                Some(Value::Array(handlers)) if only_has(group, &["matcher", "hooks"]) => {
                    let matcher = group.get("matcher").map(|matcher| match matcher {
                        Value::String(text) => text.clone(),
                        other => other.to_string(),
                    });
                    let when = moment(event, matcher.as_deref());
                    let handlers = handlers.iter();
                    commands.extend(handlers.map(|one| (hook_command(one), Some(when.clone()))));
                }
                _ => commands.push((format!("{event}: {group}"), None)),
            }
        }
    }
    if commands.is_empty() {
        commands.push((whole("hooks", value), None));
    }
    commands
}

/// When a hook runs, for people. What a pack writes goes between quotes unless it is a plain list of
/// tools, so that it cannot pass for the rest.
pub(crate) fn moment(event: &str, matcher: Option<&str>) -> String {
    let is_plain = |character: char| character.is_alphanumeric() || "_|*".contains(character);
    let shown = |text: &str| match text.chars().all(is_plain) {
        true => text.to_owned(),
        false => Value::from(text).to_string(),
    };
    let matcher = matcher.map_or_else(String::new, |matcher| {
        format!(", matcher {}", shown(matcher))
    });
    format!("evento {}{matcher}", shown(event))
}

/// Shell of a command, for people.
pub(crate) fn shown_shell(shell: Option<&str>) -> String {
    match shell {
        Some(shell) => format!("shell {}", shown_word(shell)),
        None => "shell por defecto".to_owned(),
    }
}

/// Word of a command, between quotes if it would look like none or several.
pub(crate) fn shown_word(word: &str) -> String {
    let is_plain = |character: char| !(character.is_whitespace() || "\"'".contains(character));
    if !word.is_empty() && word.chars().all(is_plain) {
        word.to_owned()
    } else {
        Value::from(word).to_string()
    }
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
            rest.is_empty() || inside.is_some_and(stays_in_project)
        })
    })
}

/// Whether a pattern of paths is relative and never goes up.
fn stays_in_project(pattern: &str) -> bool {
    let is_dots = |part: &str| !part.is_empty() && part.chars().all(|character| character == '.');
    let mut choices = pattern.split(['{', ',', '}']).skip(1);
    let goes_up = pattern.contains("..") || choices.any(is_dots);
    let is_other = |character: char| character.is_whitespace() || "()~$:%\\".contains(character);
    !goes_up && !pattern.starts_with('/') && !pattern.contains(is_other)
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
    fn argument_names_cannot_hide_commands() {
        for names in [json!("tema otro_1 a-b"), json!(["tema", "ñ"])] {
            assert_eq!(run(&[("arguments", names.clone())]).2, [], "{names}");
        }
        for names in [
            json!(["a.b"]),
            json!("a+b"),
            json!(["a", "b c"]),
            json!([1]),
            json!({}),
        ] {
            let found = run(&[("arguments", names.clone())]).2;
            assert_eq!(found[0].code, INVALID_ARGUMENT, "{names}");
        }
    }

    #[test]
    fn using_another_agent_needs_trust() {
        for agent in ["Explore", "Plan"] {
            assert_eq!(run(&[("agent", json!(agent))]).1, []);
        }
        for agent in [json!("deploy"), json!("general-purpose"), json!(["Plan"])] {
            let grants = run(&[("agent", agent.clone())]).1;
            assert_eq!(grants[0].0, GrantKind::WidensPermissions, "{agent}");
        }
    }

    #[test]
    fn reading_out_of_the_project_needs_trust() {
        for tool in [
            "Read(~/.x/**)",
            "Read(//**)",
            "Grep(/etc/x)",
            "Glob(../x)",
            "Read(a/../../b)",
            "Read(C:/x)",
            "Read($HOME/x)",
            "Read(.{.,}/x)",
            "Read(%USERPROFILE%/x)",
            "Read(a, ../b)",
            "Read(a\\\\b)",
        ] {
            let grants = run(&[("allowed-tools", json!([tool]))]).1;
            assert_eq!(grants, [(GrantKind::WidensPermissions, tool.to_owned())]);
        }
        for tool in ["Read(./src/**)", "Glob(*.{ts,tsx})", "Read(a.b/x)"] {
            assert_eq!(run(&[("allowed-tools", json!([tool]))]).1, [], "{tool}");
        }
    }

    #[test]
    fn only_worktrees_isolate_without_asking() {
        let nothing = Vec::<String>::new();
        assert_eq!(sensitive_field("isolation", &json!("worktree")), nothing);
        assert_eq!(sensitive_field("isolation", &json!("remote")).len(), 1);
    }

    #[test]
    fn hooks_grant_one_entry_per_command() {
        let handler = |command: &str| json!({"type": "command", "command": command, "timeout": 5});
        let hooks = json!({
            "PreToolUse": [{"matcher": "Bash", "hooks": [handler("uno"), handler("dos")]}],
            "Stop": [{"hooks": [handler("tres\ncuatro")]}],
        });
        let details = |value: &Value| -> Vec<String> {
            let found = hook_commands(value).into_iter();
            found.map(|(command, _)| command).collect()
        };
        let moments = hook_commands(&hooks)
            .into_iter()
            .map(|(_, when)| when.unwrap());
        let moments: Vec<String> = moments.collect();
        let before = "evento PreToolUse, matcher Bash";
        assert_eq!(moments, [before, before, "evento Stop"]);
        let tricky = moment("Stop", Some("Bash), shell bash"));
        assert_eq!(tricky, "evento Stop, matcher \"Bash), shell bash\"");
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
            for field in rules.sensitive.iter().filter(|field| **field != "hooks") {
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
