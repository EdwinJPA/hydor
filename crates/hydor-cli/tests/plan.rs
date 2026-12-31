//! `hydor plan` from the command line.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;
use std::path::Path;

use support::{MANIFEST, Sandbox, repository, run_in};

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn plans_first_skill() {
    let sandbox = Sandbox::new();
    let fixtures = repository().join("tests/fixtures");
    for folder in ["packs/first-skill", "projects/first-skill"] {
        copy(&fixtures.join(folder), &sandbox.path(folder));
    }
    let project = sandbox.path("projects/first-skill");
    let text = run_in(&project, &["plan"]);
    assert_eq!((text.code, text.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("first_skill_text", text.stdout);
    let json = run_in(&project, &["plan", "--json"]);
    assert_eq!((json.code, json.stderr.as_str()), (0, ""));
    let version = format!("\"{}\"", env!("CARGO_PKG_VERSION"));
    insta::assert_snapshot!(
        "first_skill_json",
        json.stdout.replace(&version, "\"[version]\"")
    );
}

#[test]
fn uses_manifest_from_project_option() {
    let sandbox = Sandbox::with_skill();
    let run = run_in(&sandbox.path("pack"), &["plan", "--project", "../project"]);
    assert_eq!(run.code, 0);
    assert!(run.stdout.contains(".claude/skills/review/SKILL.md"));
}

#[test]
fn reports_missing_manifest() {
    let sandbox = Sandbox::new();
    let run = run_in(&sandbox.path("pack"), &["plan", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (1, vec!["manifest.not_found".to_owned()])
    );
}

#[test]
fn reports_missing_source_with_location() {
    let sandbox = Sandbox::new();
    sandbox.write("project/hydor.toml", MANIFEST.replace("../pack", "../nada"));
    let run = sandbox.run(&["plan", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (1, vec!["manifest.path_not_found".to_owned()])
    );
    let location = &run.json()["diagnostics"][0]["location"];
    assert_eq!(location["line"], 5);
    assert_eq!(location["column"], 14);
}

#[test]
fn reports_conflict_with_exit_code_three() {
    let sandbox = Sandbox::with_skill();
    sandbox.write("project/.claude/skills/review/SKILL.md", "mío\n");
    let run = sandbox.run(&["plan"]);
    assert_eq!(run.code, 3);
    assert!(
        run.stdout.contains("! .claude/skills/review/SKILL.md"),
        "{}",
        run.stdout
    );
    let run = sandbox.run(&["plan", "--check", "--json"]);
    assert_eq!((run.code, run.codes()), (3, vec!["fs.conflict".to_owned()]));
    assert_eq!(run.json()["ok"], false);
    assert_eq!(run.json()["data"]["summary"]["blocked"], 1);
}

#[test]
fn reports_adopted_files_without_counting_them() {
    let sandbox = Sandbox::with_skill();
    let written = "---\nname: \"review\"\ndescription: \"Revisa\"\n---\nPasos\n";
    sandbox.write("project/.claude/skills/review/SKILL.md", written);
    let run = sandbox.run(&["plan", "--json"]);
    assert_eq!(
        (run.code, run.json()["data"]["summary"]["adopt"].as_u64()),
        (0, Some(1))
    );
    let run = sandbox.run(&["plan"]);
    assert!(
        run.stdout.contains("= .claude/skills/review/SKILL.md"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("Sin cambios"), "{}", run.stdout);
}

#[test]
fn plan_leaves_project_untouched() {
    let sandbox = Sandbox::with_skill();
    sandbox.write("project/.claude/skills/other/SKILL.md", "mío\n");
    let before = sandbox.tree();
    assert_eq!(sandbox.run(&["plan"]).code, 0);
    sandbox.write("pack/skills/review/SKILL.md", "sin descripción\n");
    assert_eq!(sandbox.run(&["plan"]).code, 1);
    assert_eq!(sandbox.tree(), before);
}

#[test]
fn shows_what_needs_an_approval() {
    let sandbox = Sandbox::new();
    let text = "---\ndescription: x\nextensions:\n  claude:\n    hooks: {}\n    nuevo: \"a\\e\"\n---\n!`git status`\n";
    sandbox.write("pack/skills/review/SKILL.md", text);
    let run = sandbox.run(&["plan"]);
    assert_eq!(run.code, 0);
    insta::assert_snapshot!("needs_approval", run.stdout);
}

#[test]
fn shows_source_of_an_error() {
    let sandbox = Sandbox::new();
    let text = "---\nname: revisar\ndescription: x\n---\n";
    sandbox.write("pack/skills/review/SKILL.md", text);
    let run = sandbox.run(&["plan"]);
    assert_eq!((run.code, run.stdout.as_str()), (1, ""));
    insta::assert_snapshot!("error_text", run.stderr);
}

#[test]
fn redirected_output_has_no_escapes() {
    let run = Sandbox::with_skill().run(&["plan"]);
    assert!(!run.stdout.contains('\u{1b}'));
}

#[test]
fn escapes_control_characters_from_packs() {
    let sandbox = Sandbox::new();
    let text = "---\ndescription: x\n\"\\e[2Jmal\": 1\n---\n";
    sandbox.write("pack/skills/review/SKILL.md", text);
    let run = sandbox.run(&["plan"]);
    assert!(!run.stderr.contains('\u{1b}'));
    assert!(run.stderr.contains("\\u{1b}[2Jmal"), "{}", run.stderr);
}

#[test]
fn many_errors_are_summarized() {
    let sandbox = Sandbox::new();
    let keys: String = (0..500).map(|key| format!("k{key}: 1\n")).collect();
    sandbox.write(
        "pack/skills/review/SKILL.md",
        format!("---\ndescription: x\n{keys}---\n"),
    );
    let run = sandbox.run(&["plan"]);
    assert!(run.stderr.contains("…y 450 más"), "{}", run.stderr);
    assert_eq!(sandbox.run(&["plan", "--json"]).codes().len(), 500);
}

#[test]
fn linked_manifest_is_not_shown() {
    let sandbox = Sandbox::new();
    let project = sandbox.path("project/hydor.toml");
    std::fs::remove_file(&project).unwrap();
    sandbox.write("secret.env", "API_KEY=abc123\n");
    support::link_file(&sandbox.path("secret.env"), &project);
    let run = sandbox.run(&["plan", "--json"]);
    assert_eq!(
        (run.code, run.codes()),
        (1, vec!["fs.blocked_path".to_owned()])
    );
    assert!(!sandbox.run(&["plan"]).stderr.contains("abc123"));
}
