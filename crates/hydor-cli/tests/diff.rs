//! Differences of content.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use support::{SKILL, Sandbox};

fn changed() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/review/logo.bin", [0, 1, 2]);
    sandbox.write("pack/skills/review/old.md", "adiós\n");
    assert_eq!(sandbox.run(&["sync"]).code, 0);
    sandbox.write(
        "pack/skills/review/SKILL.md",
        SKILL.replace("Pasos", "Otros"),
    );
    sandbox.write("pack/skills/review/logo.bin", [0, 1, 2, 3]);
    sandbox.write("pack/skills/review/new.md", "hola\n");
    fs::remove_file(sandbox.path("pack/skills/review/old.md")).unwrap();
    sandbox
}

#[test]
fn shows_changed_lines() {
    let sandbox = changed();
    let run = sandbox.run(&["plan", "--diff"]);
    assert_eq!(run.code, 0);
    insta::assert_snapshot!("diff_text", run.stdout);
}

#[test]
fn json_diff_has_before_and_after() {
    let run = changed().run(&["plan", "--diff", "--json"]);
    let json = run.json();
    let operations = json["data"]["targets"][0]["changes"][0]["operations"].clone();
    let find = |name: &str| {
        let operations = operations.as_array().unwrap().iter();
        let mut found = operations.filter(|found| found["path"].as_str().unwrap().ends_with(name));
        let found = found.next().unwrap().clone();
        (found["before"].clone(), found["after"].clone())
    };
    let header = "---\nname: \"review\"\ndescription: \"Revisa\"\n---\n";
    let (before, after) = find("SKILL.md");
    assert_eq!(before, format!("{header}Pasos\n"));
    assert_eq!(after, format!("{header}Otros\n"));
    assert_eq!(find("logo.bin"), (().into(), ().into()));
    assert_eq!(find("new.md"), (().into(), "hola\n".into()));
    assert_eq!(find("old.md"), ("adiós\n".into(), ().into()));
}

#[test]
fn without_diff_there_is_no_content() {
    let run = changed().run(&["plan", "--json"]);
    assert!(!run.stdout.contains("\"before\""));
}
