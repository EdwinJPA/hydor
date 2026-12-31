//! Commands that use files of another resource. Those could change without asking again.

/// First path inside `.claude/` that a command uses and that is not of its resource. `own` is the
/// folder of the resource, if it has one.
pub(crate) fn path<'a>(command: &'a str, own: Option<&str>) -> Option<&'a str> {
    let lower = command.to_ascii_lowercase();
    let own: Vec<&str> = own.into_iter().flat_map(|own| own.split('/')).collect();
    let starts = MARKERS.iter().flat_map(|(marker, is_own)| {
        let found = lower.match_indices(marker);
        found.map(move |(start, _)| (start, start + marker.len(), *is_own))
    });
    let mut foreign: Vec<&str> = starts
        .filter(|(start, end, _)| is_whole_name(&lower, *start, *end))
        .filter_map(|(start, end, is_own)| {
            let rest = &lower[end..];
            let length = rest.find(is_end).unwrap_or(rest.len());
            let base: &[&str] = if is_own { &own } else { &[CONFIGURATION] };
            let is_foreign = !stays_in(base, &rest[..length], &own);
            is_foreign.then(|| &command[start..end + length])
        })
        .collect();
    foreign.sort_by_key(|path| path.as_ptr());
    foreign.first().copied()
}

const CONFIGURATION: &str = ".claude";

/// Start of a path inside `.claude/`, and whether it is already the folder of the resource.
const MARKERS: &[(&str, bool)] = &[(CONFIGURATION, false), ("claude_skill_dir", true)];

/// Whether a match is not a part of a longer name, such as `.claude.json`.
fn is_whole_name(text: &str, start: usize, end: usize) -> bool {
    let is_name = |character: char| character.is_alphanumeric() || "-_.".contains(character);
    let before = text[..start].chars().next_back();
    let after = text[end..].chars().next();
    !before.is_some_and(is_name) && !after.is_some_and(is_name)
}

fn is_end(character: char) -> bool {
    character.is_whitespace() || "\"'`;|&()<>,".contains(character)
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
            "bash ./.claude/skills/a/docs/../run.sh",
            "Bash(.claude/skills/a/run.sh:*)",
            "cd .claude/skills/a && ls",
            r"pwsh .claude\skills\a\run.ps1",
            "${CLAUDE_SKILL_DIR}/run.sh",
            "$CLAUDE_SKILL_DIR/docs/../run.sh",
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
            assert_eq!(path(command, OWN), Some(expected), "{command}");
        }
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
            assert_eq!(path(command, OWN), Some(expected), "{command}");
        }
    }

    #[test]
    fn resources_of_one_file_own_nothing_else() {
        assert!(path("sh .claude/skills/a/x", None).is_some());
        assert!(path("sh ${CLAUDE_SKILL_DIR}/../x", None).is_some());
        assert!(path("sh scripts/x", None).is_none());
    }
}
