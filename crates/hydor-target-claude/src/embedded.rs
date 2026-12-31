//! Commands that Claude Code runs when it loads a skill or a command.

use std::collections::{BTreeMap, BTreeSet};

use hydor_core::diagnostic::Location;
use hydor_core::target::{Grant, GrantKind};
use serde_json::Value;

use crate::extensions::shown_shell;

/// What the commands of a text grant. A repeated command counts once.
pub(crate) fn grants(body: &str, start: &Location, shell: Option<&Value>) -> Vec<Grant> {
    let context = shell.map(|shell| match shell {
        Value::String(shell) => shown_shell(Some(shell)),
        other => format!("shell {other}"),
    });
    let mut seen = BTreeSet::new();
    let commands = commands(body).into_iter();
    let commands = commands.filter(|found| seen.insert(found.command.clone()));
    let grants = commands.map(|found| Grant {
        kind: GrantKind::RunsCommand,
        detail: found.command,
        context: context.clone(),
        location: Location {
            line: start.line.saturating_add(found.line),
            ..start.clone()
        },
    });
    grants.collect()
}

/// Command found in a text, with its line starting at 0.
#[derive(Debug, PartialEq, Eq)]
struct Embedded {
    line: u32,
    command: String,
}

/// Finds every command that Claude Code would run. When in doubt it finds one more, never one less:
/// an argument could be empty or a space, and what is inside a command could be another one.
fn commands(body: &str) -> Vec<Embedded> {
    let arguments = arguments(body);
    let starts: BTreeMap<usize, usize> = arguments
        .iter()
        .map(|(start, end)| (*end, *start))
        .collect();
    let ends: BTreeMap<usize, usize> = arguments.into_iter().collect();
    let mut found = Vec::new();
    let mut position = 0;
    let mut line = 0;
    while let Some(offset) = body[position..].find('!') {
        let mark = position + offset;
        line += count_lines(&body[position..mark]);
        position = mark + 1;

        let mut start = mark;
        let mut before = Vec::new();
        while before.len() < 3 {
            if let Some(argument) = starts.get(&start) {
                start = *argument;
                continue;
            }
            let Some(character) = body[..start].chars().next_back() else {
                break;
            };
            start -= character.len_utf8();
            before.push(character);
        }
        let mut end = position;
        while let Some(argument) = ends.get(&end) {
            end = *argument;
        }
        let is_block = before == ['`'; 3];
        let follows_argument = starts.contains_key(&mark);
        let is_word = before.first().is_some_and(|last| last.is_alphanumeric());
        let command = if is_block {
            let after = &body[position..];
            Some(after.split("```").next().unwrap_or(after))
        } else {
            let inline = body[end..].strip_prefix('`');
            let inline = inline.filter(|_| follows_argument || !is_word);
            inline.map(until_backtick)
        };
        found.extend(command.map(|command| Embedded {
            line,
            command: command.trim().to_owned(),
        }));
    }
    found
}

/// Where each argument that Claude Code replaces starts and ends: `$ARGUMENTS[0]`, `$1`, `$name`
/// and `${NAME}`.
fn arguments(body: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (start, _) in body.match_indices('$') {
        let rest = &body[start + 1..];
        let is_part = |character: char| character.is_alphanumeric() || "_-".contains(character);
        let braces = rest
            .strip_prefix('{')
            .and_then(|rest| rest.find(['}', '\n']));
        let length = match braces {
            Some(length) => length + 2,
            None => {
                let name = rest
                    .find(|character| !is_part(character))
                    .unwrap_or(rest.len());
                let index = rest[name..].strip_prefix('[');
                let index = index.and_then(|rest| rest.find([']', '\n']));
                name + index.map_or(0, |length| length + 2)
            }
        };
        let end = (start + 1 + length).min(body.len());
        if length > 0 && body.is_char_boundary(end) {
            found.push((start, end));
        }
    }
    found
}

/// Text before a backtick. Without it, only the first line is a command.
fn until_backtick(text: &str) -> &str {
    let end = text.find('`').or_else(|| text.find('\n'));
    &text[..end.unwrap_or(text.len())]
}

fn count_lines(text: &str) -> u32 {
    u32::try_from(text.matches('\n').count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(body: &str) -> Vec<(u32, String)> {
        commands(body)
            .into_iter()
            .map(|embedded| (embedded.line, embedded.command))
            .collect()
    }

    fn one(line: u32, command: &str) -> Vec<(u32, String)> {
        vec![(line, command.to_owned())]
    }

    #[test]
    fn finds_inline_commands() {
        assert_eq!(found("Hola\n!`git status`\n"), one(1, "git status"));
        assert_eq!(found("Rama: !`git branch` y más"), one(0, "git branch"));
        assert_eq!(
            found("- !`a`\t!`b`"),
            [(0, "a".to_owned()), (0, "b".to_owned())]
        );
        assert_eq!(found("!`sin cierre"), one(0, "sin cierre"));
        assert_eq!(found("!`echo hola\ntouch x`"), one(0, "echo hola\ntouch x"));
        assert_eq!(found("\u{feff}!`a`"), one(0, "a"));
        assert_eq!(found("(!`a`)"), one(0, "a"));
    }

    #[test]
    fn says_which_shell_runs_it() {
        let context = |shell: Option<Value>| {
            let found = grants("!`ls`", &Location::start("a"), shell.as_ref());
            found.into_iter().next().unwrap().context
        };
        assert_eq!(context(None), None);
        assert_eq!(
            context(Some("powershell".into())).as_deref(),
            Some("shell powershell")
        );
        assert_eq!(context(Some(1.into())).as_deref(), Some("shell 1"));
    }

    #[test]
    fn a_command_cannot_hide_the_next_one() {
        assert_eq!(granted("(!`uno !`dos`"), ["uno !", "dos"]);
        assert_eq!(granted("(!`uno\n\n!`dos`"), ["uno\n\n!", "dos"]);
        assert_eq!(granted("```!\nuno\n!`dos`\n```"), ["uno\n!`dos`", "dos"]);
    }

    fn granted(body: &str) -> Vec<String> {
        let grants = grants(body, &Location::start("a"), None).into_iter();
        grants.map(|grant| grant.detail).collect()
    }

    #[test]
    fn arguments_cannot_hide_commands() {
        for body in [
            "$ARGUMENTS!`ls`",
            "$9!`ls`",
            "!$ARGUMENTS`ls`",
            "$tema!`ls`",
            "a$tema!`ls`",
            "$ARGUMENTS[0]!`ls`",
            "!$1$ARGUMENTS`ls`",
            "``$ARGUMENTS`!\nls\n```",
        ] {
            assert_eq!(granted(body), ["ls"], "{body}");
        }
        assert_eq!(granted("Vale $5 y `ls` con $HOME"), Vec::<String>::new());
        assert_eq!(granted("!`ls $ARGUMENTS`"), ["ls $ARGUMENTS"]);
        assert_eq!(
            grants("a\nb $1!`ls`", &Location::start("a"), None)[0]
                .location
                .line,
            2
        );
    }

    #[test]
    fn finds_command_blocks() {
        assert_eq!(
            found("x\n```!\ngit log\nls\n```\n!`a`"),
            [(1, "git log\nls".to_owned()), (5, "a".to_owned())]
        );
        assert_eq!(found("  ```! \nls"), one(0, "ls"));
        assert_eq!(found("```! touch x ```"), one(0, "touch x"));
        assert_eq!(found("Pasos: ```!\nls\n```"), one(0, "ls"));
        assert_eq!(found("- ```!\n  ls\n  ```"), one(0, "ls"));
        assert_eq!(found("````!\nls\n````"), one(0, "ls"));
    }

    #[test]
    fn ignores_plain_text() {
        for body in ["a!`b`", "`!a`", "!a `b`", "```\nls\n```", "¡Hola!", "! `a`"] {
            assert_eq!(found(body), [], "{body}");
        }
    }
}
