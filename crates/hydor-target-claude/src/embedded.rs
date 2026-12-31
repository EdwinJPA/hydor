//! Commands that Claude Code runs when it loads a skill or a command.

use std::collections::BTreeSet;

use hydor_core::diagnostic::Location;
use hydor_core::target::{Grant, GrantKind};

/// What the commands of a text grant. A repeated command counts once.
pub(crate) fn grants(body: &str, start: &Location) -> Vec<Grant> {
    let mut seen = BTreeSet::new();
    let commands = commands(body).into_iter();
    let commands = commands.filter(|found| seen.insert(found.command.clone()));
    let grants = commands.map(|found| Grant {
        kind: GrantKind::RunsCommand,
        detail: found.command,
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

/// Finds every command that Claude Code would run. When in doubt it finds one more, never one less.
fn commands(body: &str) -> Vec<Embedded> {
    let mut found = Vec::new();
    let mut position = 0;
    let mut line = 0;
    while let Some(offset) = body[position..].find('!') {
        let mark = position + offset;
        line += count_lines(&body[position..mark]);
        let before = &body[..mark];
        let after = &body[mark + 1..];
        let block = before
            .ends_with("```")
            .then(|| after.split("```").next().unwrap_or(after));
        let is_word = before
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric);
        let inline = after.strip_prefix('`').filter(|_| !is_word);
        let command = block.or_else(|| inline.map(until_backtick));
        position = mark + 1;
        if let Some(command) = command {
            found.push(Embedded {
                line,
                command: command.trim().to_owned(),
            });
            line += count_lines(command);
            position = body.len() - after.len() + after.find(command).unwrap_or(0) + command.len();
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
