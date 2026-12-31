//! Commands that use files of another resource. Those could change without asking again.

/// A path inside `.claude/` that a command uses and that is not of its resource. `own` is the
/// folder of the resource, if it has one. A `..` after it could lead anywhere, so it counts too.
/// Quotes and escapes hide nothing. Other tricks do, such as changing folder first: whoever approves
/// the command sees them.
pub(crate) fn path(command: &str, own: Option<&str>) -> Option<String> {
    let own: Vec<&str> = own.into_iter().flat_map(|own| own.split('/')).collect();
    let unquoted = command.replace(['"', '\''], "");
    let joined = unquoted.replace("\\\r\n", "").replace("\\\n", "");
    let unescaped = joined.replace(['\\', '`', '$', '^'], "");
    let texts = [command, &unquoted, &unescaped];
    let found = texts.iter().find_map(|text| find(text, &own));
    found.map(str::to_owned)
}

fn find<'a>(text: &'a str, own: &[&str]) -> Option<&'a str> {
    let lower = text.to_ascii_lowercase();
    let starts = MARKERS.iter().flat_map(|(marker, is_own)| {
        let found = lower.match_indices(marker);
        found.map(move |(start, _)| (start, start + marker.len(), *is_own))
    });
    let mut starts: Vec<(usize, usize, bool)> = starts.collect();
    starts.sort_unstable();
    let ups = ups(&lower);
    let mut already_read = 0;
    for (start, end, is_own) in starts {
        if start < already_read || !is_whole_name(&lower, start, end) {
            continue;
        }
        let rest = &lower[end..];
        let length = rest.find(is_end).unwrap_or(rest.len());
        let base: &[&str] = if is_own { own } else { &[CONFIGURATION] };
        already_read = end + length;
        if !stays_in(base, &rest[..length], own) {
            return Some(&text[start..already_read]);
        }
        let next = ups.partition_point(|up| *up <= end);
        if let Some(up) = ups.get(next) {
            return Some(&text[start..*up]);
        }
    }
    None
}

const CONFIGURATION: &str = ".claude";

/// Start of a path inside `.claude/`, and whether it is already the folder of the resource.
const MARKERS: &[(&str, bool)] = &[(CONFIGURATION, false), ("claude_skill_dir", true)];

/// Whether a match is not a part of a longer name, such as `.claude.json`.
fn is_whole_name(text: &str, start: usize, end: usize) -> bool {
    let is_name = |character: char| character.is_alphanumeric() || "-_.".contains(character);
    let before = text[..start].chars().next_back();
    let after = text[end..].trim_start_matches('.').chars().next();
    !before.is_some_and(is_name) && !after.is_some_and(is_name)
}

fn is_end(character: char) -> bool {
    character.is_whitespace() || "\"'`;|&()<>,:=".contains(character)
}

/// Where each `..` of a text that is a part of a path ends.
fn ups(text: &str) -> Vec<usize> {
    let is_separator = |character: char| character == '/' || character == '\\';
    let found = text.match_indices("..").filter(|(start, dots)| {
        let after = text[start + dots.len()..].chars().next();
        text[..*start].ends_with(is_separator)
            && after.is_none_or(|after| is_separator(after) || is_end(after))
    });
    found.map(|(start, dots)| start + dots.len()).collect()
}

/// Whether a path that starts at `base` ends inside the folder `own`.
fn stays_in(base: &[&str], rest: &str, own: &[&str]) -> bool {
    let mut parts = base.to_vec();
    for part in rest.split(['/', '\\']) {
        match part {
            "" | "." | "}" => {}
            ".." => {
                if parts.pop().is_none() {
                    return false;
                }
            }
            part => parts.push(part),
        }
    }
    parts.starts_with(own) && (!own.is_empty() || base.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: Option<&str> = Some(".claude/skills/a");

    #[test]
    fn accepts_own_files() {
        for command in [
            "ls",
            "bash .claude/skills/a/run.sh --all",
            "Bash(.claude/skills/a/run.sh:*)",
            "cd .claude/skills/a && ls",
            r"pwsh .claude\skills\a\run.ps1",
            "${CLAUDE_SKILL_DIR}/run.sh",
            "$CLAUDE_SKILL_DIR/docs/a..b ../x",
            "cat ~/.claude.json mi.claude/x",
        ] {
            assert_eq!(path(command, OWN), None, "{command}");
        }
    }

    #[test]
    fn rejects_script_of_other_skill() {
        for (command, expected) in [
            ("bash .claude/skills/b/run.sh", ".claude/skills/b/run.sh"),
            ("bash \"$X/.claude/skills/ab/r\"", ".claude/skills/ab/r"),
            ("a; .CLAUDE/hooks/x.sh; b", ".CLAUDE/hooks/x.sh"),
            (r"type .claude\skills\b\x", r".claude\skills\b\x"),
            ("sh .claude//./skills/b/x", ".claude//./skills/b/x"),
            ("sh .claude/skills/*/x", ".claude/skills/*/x"),
            ("cd .claude && sh skills/b/x", ".claude"),
            ("ls .claude/skills/a/x .claude/rules/y", ".claude/rules/y"),
            ("ls .claude/skills", ".claude/skills"),
        ] {
            assert_eq!(path(command, OWN).as_deref(), Some(expected), "{command}");
        }
    }

    #[test]
    fn finds_the_second_path_of_a_word() {
        let command = "PATH=.claude/skills/a/x:.claude/skills/b/x";
        assert_eq!(path(command, OWN).as_deref(), Some(".claude/skills/b/x"));
    }

    #[test]
    fn rejects_parent_components() {
        for (command, expected) in [
            (
                ".claude/skills/a/../b/run.sh",
                ".claude/skills/a/../b/run.sh",
            ),
            (
                ".claude/../.claude/skills/b/x",
                ".claude/../.claude/skills/b/x",
            ),
            ("${CLAUDE_SKILL_DIR}/../b/x", "CLAUDE_SKILL_DIR}/../b/x"),
        ] {
            assert_eq!(path(command, OWN).as_deref(), Some(expected), "{command}");
        }
    }

    #[test]
    fn nothing_goes_up_after_an_own_path() {
        for (command, expected) in [
            (
                "sh .claude/skills/a/docs/../run.sh",
                ".claude/skills/a/docs/../run.sh",
            ),
            (
                "sh \".claude/skills/a/d d/../../b/x\"",
                ".claude/skills/a/d d/..",
            ),
            (
                "sh .claude/skills/a/x,x/../../b/x",
                ".claude/skills/a/x,x/..",
            ),
            ("sh .claude/skills/a/x=x/..", ".claude/skills/a/x=x/.."),
            (
                r"sh .claude\skills\a\x:x\..\..\b",
                r".claude\skills\a\x:x\..",
            ),
        ] {
            let found = path(command, OWN);
            assert!(
                found.is_some_and(|found| expected.starts_with(&found)),
                "{command}"
            );
        }
    }

    #[test]
    fn quotes_and_escapes_hide_nothing() {
        for command in [
            "bash \"${CLAUDE_SKILL_DIR}\"/../b/run.sh",
            "bash .claude/skills/a/\"../b/run.sh\"",
            "bash .cl\"\"aude/skills/b/run.sh",
            "bash .cla\\ude/skills/b/run.sh",
            "bash .cla\\\nude/skills/b/run.sh",
            "bash .cl$'a'ude/skills/b/run.sh",
            "& ./.c`laude/skills/b/run.ps1",
            "& ./.claude./skills/b/run.ps1",
            "& .claude/skills./b/run.ps1",
            "type .c^laude/skills/b/run",
        ] {
            assert!(path(command, OWN).is_some(), "{command}");
        }
        assert_eq!(path("bash \"${CLAUDE_SKILL_DIR}\"/run.sh", OWN), None);
    }

    #[test]
    fn resources_of_one_file_own_nothing_else() {
        assert!(path("sh .claude/skills/a/x", None).is_some());
        assert!(path("sh ${CLAUDE_SKILL_DIR}/../x", None).is_some());
        assert!(path("sh scripts/x", None).is_none());
    }
}
