//! Commands that Claude Code runs when it loads a skill or a command.

/// Command found in a text, with its line starting at 0.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Embedded {
    pub(crate) line: u32,
    pub(crate) command: String,
}

/// Finds every command that Claude Code would run.
pub(crate) fn commands(body: &str) -> Vec<Embedded> {
    let mut found = Vec::new();
    let mut lines = (0..).zip(body.lines());
    while let Some((line, text)) = lines.next() {
        let is_block = text
            .trim_start()
            .strip_prefix("```!")
            .is_some_and(|rest| !rest.contains('`'));
        if is_block {
            let block: Vec<&str> = lines
                .by_ref()
                .map(|(_, text)| text)
                .take_while(|text| !text.trim_start().starts_with("```"))
                .collect();
            found.push(Embedded {
                line,
                command: block.join("\n"),
            });
            continue;
        }
        for (start, mark) in text.match_indices("!`") {
            let starts_word = text[..start]
                .chars()
                .next_back()
                .is_none_or(char::is_whitespace);
            if starts_word {
                let rest = &text[start + mark.len()..];
                let command = rest.split('`').next().unwrap_or(rest).to_owned();
                found.push(Embedded { line, command });
            }
        }
    }
    found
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
    }

    #[test]
    fn finds_command_blocks() {
        assert_eq!(
            found("x\n```!\ngit log\nls\n```\n!`a`"),
            [(1, "git log\nls".to_owned()), (5, "a".to_owned())]
        );
        assert_eq!(found("  ```! \nls"), one(0, "ls"));
    }

    #[test]
    fn ignores_plain_text() {
        for body in ["a!`b`", "`!a`", "!a `b`", "```\nls\n```", "¡Hola!", "! `a`"] {
            assert_eq!(found(body), [], "{body}");
        }
    }
}
