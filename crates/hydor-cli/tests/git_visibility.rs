//! What Hydor hides from git and what goes to new worktrees.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;
use std::path::Path;

use hydor_core::blocks::patterns;
use hydor_core::id::{RelPath, ResourceId};
use serde_json::{Value, json};
use support::{Run, SKILL, Sandbox, link_file, run_with, run_with_env};

const DONE: (i32, Vec<String>) = (0, Vec::new());
const EXCLUDE: &str = "project/.git/info/exclude";
const INCLUDE: &str = "project/.worktreeinclude";

fn one(code: i32, name: &str) -> (i32, Vec<String>) {
    (code, vec![name.to_owned()])
}

fn found(run: &Run) -> (i32, Vec<String>) {
    (run.code, run.codes())
}

fn codes(sandbox: &Sandbox, args: &[&str]) -> (i32, Vec<String>) {
    found(&sandbox.run(&[args, &["--json"]].concat()))
}

/// Commits everything in a repository that starts in this folder.
fn commit_all(sandbox: &Sandbox, folder: &str) {
    sandbox.git(folder, &["init", "--quiet", "--initial-branch=main"]);
    sandbox.commit(folder);
}

/// Repository with a project that uses a pack with a skill, a rule, a hook and a server.
fn project() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    sandbox.write("pack/skills/review/docs/a.md", "uno\n");
    sandbox.write("pack/rules/a.md", "Siempre\n");
    let hook = "event = \"stop\"\nrun.command = \"${pack_root}/a.sh\"\nrun.shell = \"bash\"\n";
    sandbox.write("pack/hooks/fin/hook.toml", hook);
    sandbox.write("pack/hooks/fin/a.sh", "ls\n");
    sandbox.write("pack/mcp/db.toml", "[stdio]\ncommand = \"srv\"\n");
    commit_all(&sandbox, "project");
    sandbox
}

fn status(sandbox: &Sandbox, folder: &str) -> Vec<String> {
    let status = sandbox.git(folder, &["status", "--porcelain", "--untracked-files=all"]);
    status.lines().map(|line| line.trim().to_owned()).collect()
}

/// Copies what Claude Code would copy to a new worktree: what git ignores and the file lists.
fn copy_included(sandbox: &Sandbox, from: &str, to: &str) {
    let list = |args: &[&str]| -> Vec<String> {
        let others = ["ls-files", "--others", "--ignored"];
        let listed = sandbox.git(from, &[&others, args].concat());
        listed.lines().map(str::to_owned).collect()
    };
    let included = list(&["--exclude-from=.worktreeinclude"]);
    for file in list(&["--exclude-standard"]) {
        if included.contains(&file) {
            let target = sandbox.path(to).join(&file);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(sandbox.path(from).join(&file), target).unwrap();
        }
    }
}

fn run(sandbox: &Sandbox, folder: &str, args: &[&str]) -> Run {
    run_with(&sandbox.path(folder), args, &sandbox.data())
}

#[test]
fn status_is_clean_after_sync() {
    let sandbox = project();
    let before = fs::read(sandbox.path(EXCLUDE)).unwrap();
    let text = sandbox.run(&["sync", "--yes"]);
    assert_eq!((text.code, text.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("git_sync", text.stdout);
    assert_eq!(
        status(&sandbox, "project"),
        ["?? .mcp.json", "?? hydor.lock"]
    );
    insta::assert_snapshot!("exclude_block", {
        let after = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
        after[before.len()..].to_owned()
    });
    insta::assert_snapshot!("include_block", sandbox.text(".worktreeinclude"));
    assert_eq!(codes(&sandbox, &["plan", "--check"]), DONE);

    sandbox.write("project/.claude/skills/mine/SKILL.md", SKILL);
    assert!(status(&sandbox, "project").contains(&"?? .claude/skills/mine/SKILL.md".to_owned()));

    let run = sandbox.run(&["clean", "--json"]);
    assert_eq!(found(&run), DONE);
    let paths = [".worktreeinclude", ".git/info/exclude"];
    let blocks = paths.map(|path| json!({"action": "delete", "path": path, "lines": []}));
    assert_eq!(run.json()["data"]["blocks"], json!(blocks));
    assert_eq!(fs::read(sandbox.path(EXCLUDE)).unwrap(), before);
    assert!(!sandbox.path(INCLUDE).exists());
    assert!(!sandbox.path("project/.hydor").exists());
}

#[test]
fn both_files_go_back_to_what_they_were() {
    for (exclude, include) in [
        (Some("mío"), Some("*.env")),
        (Some("mío\r\n"), Some("")),
        (None, None),
        (Some(""), Some("a\n\n")),
    ] {
        let sandbox = project();
        fs::remove_file(sandbox.path(EXCLUDE)).unwrap();
        for (file, text) in [(EXCLUDE, exclude), (INCLUDE, include)] {
            if let Some(text) = text {
                sandbox.write(file, text);
            }
        }
        assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
        assert!(status(&sandbox, "project").len() <= 3);
        assert_eq!(codes(&sandbox, &["clean"]), DONE);
        for (file, text) in [(EXCLUDE, exclude), (INCLUDE, include)] {
            let after = fs::read_to_string(sandbox.path(file)).ok();
            assert_eq!(after.as_deref(), text, "{file}");
        }
    }
}

#[test]
fn a_new_worktree_works_as_it_is() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.commit("project");
    sandbox.git("project", &["worktree", "add", "--quiet", "../otro"]);
    copy_included(&sandbox, "project", "otro");
    assert_eq!(status(&sandbox, "otro"), Vec::<String>::new());

    let plan = run(&sandbox, "otro", &["plan", "--json"]);
    assert_eq!(found(&plan), DONE);
    let data = &plan.json()["data"];
    let changes = data["targets"][0]["changes"].as_array().unwrap().iter();
    assert!(
        changes.clone().all(|change| change["action"] == "approve"),
        "{data}"
    );
    assert_eq!(data["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(data["blocks"][0]["path"], ".git/info/exclude");

    assert_eq!(run(&sandbox, "otro", &["sync", "--yes"]).code, 0);
    assert_eq!(
        found(&run(&sandbox, "otro", &["plan", "--check", "--json"])),
        DONE
    );
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(status(&sandbox, "otro"), Vec::<String>::new());
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    assert!(exclude.contains("# >>> hydor .@otro\n") && !exclude.contains("# >>> hydor .\n"));
    assert_eq!(run(&sandbox, "otro", &["clean"]).code, 0);
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    assert!(!exclude.contains("hydor"), "{exclude}");
}

#[test]
fn subfolder_project_is_hidden() {
    let sandbox = Sandbox::with_skill();
    let manifest = fs::read_to_string(sandbox.path("project/hydor.toml")).unwrap();
    let manifest = manifest.replace("../pack", "../../../pack");
    sandbox.write("repo/apps/we[b]/hydor.toml", &manifest);
    sandbox.write("repo/apps/api/hydor.toml", &manifest);
    commit_all(&sandbox, "repo");
    let web = "repo/apps/we[b]";
    let sync = run(&sandbox, web, &["sync", "--json"]);
    assert_eq!(found(&sync), one(0, "fs.worktree_unsupported"));
    assert_eq!(
        found(&run(&sandbox, web, &["plan", "--check", "--json"])),
        DONE
    );
    assert_eq!(run(&sandbox, "repo/apps/api", &["sync"]).code, 0);
    let expected = ["?? apps/api/hydor.lock", "?? apps/we[b]/hydor.lock"];
    assert_eq!(status(&sandbox, "repo"), expected);
    assert!(!sandbox.path(web).join(".worktreeinclude").exists());
    assert_eq!(run(&sandbox, web, &["clean"]).code, 0);
    assert_eq!(status(&sandbox, "repo"), expected);
}

#[test]
fn a_submodule_uses_its_own_repository() {
    let sandbox = project();
    commit_all(&sandbox, "pack");
    fs::create_dir(sandbox.path("fuera")).unwrap();
    sandbox.git("fuera", &["init", "--quiet"]);
    let add = [
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "add",
        "--quiet",
    ];
    sandbox.git("fuera", &[&add[..], &["../project", "app"]].concat());
    let manifest = sandbox.text("hydor.toml").replace("../pack", "../../pack");
    sandbox.write("fuera/app/hydor.toml", manifest);
    assert_eq!(run(&sandbox, "fuera/app", &["sync", "--yes"]).code, 0);
    let expected = ["M hydor.toml", "?? .mcp.json", "?? hydor.lock"];
    assert_eq!(status(&sandbox, "fuera/app"), expected);
    let own = fs::read_to_string(sandbox.path("fuera/.git/modules/app/info/exclude")).unwrap();
    assert!(own.contains("# >>> hydor .\n"), "{own}");
}

#[test]
fn user_line_inside_block_survives() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let edited = sandbox
        .text(".worktreeinclude")
        .replace("/.hydor/", "mío.env\n/.hydor/");
    sandbox.write(INCLUDE, &edited);
    assert_eq!(codes(&sandbox, &["sync"]), one(0, "fs.block_restored"));
    let text = sandbox.text(".worktreeinclude");
    assert!(
        text.contains("# <<< hydor . ") && text.ends_with("\nmío.env\n"),
        "{text}"
    );
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(sandbox.text(".worktreeinclude"), "mío.env\n");
}

#[test]
fn broken_block_stops_sync() {
    for (file, name) in [
        (EXCLUDE, ".git/info/exclude"),
        (INCLUDE, ".worktreeinclude"),
    ] {
        let sandbox = project();
        sandbox.write(file, "a\n# >>> hydor .\n/b\n");
        let before = sandbox.contents();
        let run = sandbox.run(&["sync", "--yes", "--json"]);
        assert_eq!(found(&run), one(3, "fs.broken_block"));
        assert_eq!(run.json()["data"]["summary"]["blocked"], 1);
        assert_eq!(sandbox.contents(), before);
        let run = sandbox.run(&["plan"]);
        assert!(
            run.stderr.contains(name) && run.stdout.contains("bloqueado"),
            "{}",
            run.stdout
        );
    }
}

#[test]
fn links_are_not_followed() {
    let sandbox = project();
    sandbox.write("fuera.txt", "ajeno\n");
    link_file(&sandbox.path("fuera.txt"), &sandbox.path(INCLUDE));
    assert_eq!(
        codes(&sandbox, &["sync", "--yes"]),
        one(3, "fs.blocked_path")
    );
    fs::remove_file(sandbox.path(INCLUDE)).unwrap();
    fs::remove_file(sandbox.path(EXCLUDE)).unwrap();
    link_file(&sandbox.path("fuera.txt"), &sandbox.path(EXCLUDE));
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    assert_eq!(
        fs::read_to_string(sandbox.path("fuera.txt")).unwrap(),
        "ajeno\n"
    );
    assert!(!sandbox.path(INCLUDE).exists());
}

#[test]
fn works_without_git() {
    let sandbox = Sandbox::with_skill();
    let run = sandbox.run(&["sync", "--json"]);
    assert_eq!(
        (found(&run), &run.json()["data"]["blocks"]),
        (DONE, &json!([]))
    );
    assert!(!sandbox.path(INCLUDE).exists());

    let sandbox = project();
    let nothing = sandbox.path("vacia");
    fs::create_dir(&nothing).unwrap();
    let env = [("PATH", nothing.to_str().unwrap())];
    let args = ["sync", "--yes", "--json"];
    let run = run_with_env(&sandbox.path("project"), &args, &sandbox.data(), &env);
    assert_eq!(found(&run), DONE);
    assert_eq!(
        run.json()["data"]["blocks"].as_array().map(Vec::len),
        Some(2)
    );
}

#[test]
fn a_shared_list_is_not_hidden() {
    let sandbox = project();
    sandbox.write(INCLUDE, ".env\n");
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let expected = ["?? .mcp.json", "?? .worktreeinclude", "?? hydor.lock"];
    let mut found = status(&sandbox, "project");
    found.sort();
    assert_eq!(found, expected);
}

#[test]
fn only_state_is_hidden_when_something_is_kept() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    sandbox.write("project/.claude/rules/a.md", "mío\n");
    assert_eq!(codes(&sandbox, &["clean"]), one(0, "fs.kept_edited"));
    let expected = ["?? .claude/rules/a.md", "?? hydor.lock"];
    assert_eq!(status(&sandbox, "project"), expected);
    assert_eq!(codes(&sandbox, &["clean", "--force"]), DONE);
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    assert!(!exclude.contains("hydor"), "{exclude}");
}

#[test]
fn a_change_of_profile_changes_the_lines() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    let plan = sandbox.run(&["plan", "--diff"]);
    assert!(
        plan.stdout.contains("  - /.claude/skills/review/"),
        "{}",
        plan.stdout
    );
    let run = sandbox.run(&["sync", "--json"]);
    let blocks = run.json()["data"]["blocks"].clone();
    let actions = blocks
        .as_array()
        .unwrap()
        .iter()
        .map(|block| block["action"].clone());
    assert_eq!(actions.collect::<Vec<Value>>(), ["update", "update"]);
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    assert!(!exclude.contains("skills"), "{exclude}");
}

#[test]
fn patterns_match_git() {
    let sandbox = project();
    let folder = "a#b/!c [x]* ñ?";
    let names = [
        "uno.md",
        "#dos.md",
        "!tres.md",
        "cu[a]tro.md",
        "cin*co.md",
        "se\\is.md",
        "si ete.md",
    ];
    let resource = ResourceId::parse("p:rule/a").unwrap();
    for name in names {
        let path = format!(".claude/rules/{name}");
        let Ok(path) = RelPath::parse(&path) else {
            continue;
        };
        let lines = patterns([(&resource, &path)], folder);
        let lines: Vec<String> = lines.into_iter().collect();
        sandbox.write(EXCLUDE, lines.join("\n") + "\n");
        let ignored = |path: &str| {
            let done = std::process::Command::new("git")
                .args(["check-ignore", "--quiet", "--no-index", "--", path])
                .current_dir(sandbox.path("project"))
                .status();
            done.unwrap().success()
        };
        assert!(ignored(&format!("{folder}/{path}")), "{lines:?}");
        for other in ["a#b/!c x ñ", "a#b", folder] {
            assert!(!ignored(&format!("{other}/otra.md")), "{lines:?}");
        }
    }
}

#[test]
fn many_worktrees_share_the_file() {
    let sandbox = project();
    let names = ["a", "b", "c", "d"];
    for name in names {
        let folder = format!("../{name}");
        sandbox.git("project", &["worktree", "add", "--quiet", &folder]);
    }
    std::thread::scope(|scope| {
        for name in names {
            let sandbox = &sandbox;
            scope.spawn(move || {
                let done = run(sandbox, name, &["sync", "--yes"]);
                assert_eq!(done.code, 0, "{}", done.stderr);
            });
        }
    });
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    for name in names {
        assert!(
            exclude.contains(&format!("# <<< hydor .@{name} ")),
            "{exclude}"
        );
    }
    let info = Path::new(EXCLUDE).parent().unwrap();
    let left = fs::read_dir(sandbox.path(info.to_str().unwrap())).unwrap();
    assert_eq!(left.count(), 1);
}

#[test]
fn a_list_without_repository_is_left_alone() {
    let sandbox = Sandbox::with_skill();
    let text = "# >>> hydor .\n/.claude/rules/a.md\n# <<< hydor .\n";
    sandbox.write(INCLUDE, text);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert_eq!(sandbox.text(".worktreeinclude"), text);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert_eq!(sandbox.text(".worktreeinclude"), text);
}

#[test]
fn a_clone_without_state_is_up_to_date() {
    let sandbox = Sandbox::with_skill();
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    commit_all(&sandbox, "project");
    assert_eq!(codes(&sandbox, &["plan", "--check"]), DONE);
}

#[test]
fn a_blocked_clean_changes_nothing() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let broken = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap() + "# >>> hydor .\n";
    sandbox.write(EXCLUDE, broken);
    let before = sandbox.contents();
    let run = sandbox.run(&["clean", "--json"]);
    assert_eq!(found(&run), one(3, "fs.broken_block"));
    let data = json!({"removed": [], "kept": [], "blocks": []});
    assert_eq!(run.json()["data"], data);
    assert_eq!(sandbox.contents(), before);
}

#[test]
fn lines_of_hydor_never_pass_for_lines_of_the_user() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    for file in [EXCLUDE, INCLUDE] {
        let text = fs::read_to_string(sandbox.path(file)).unwrap();
        sandbox.write(file, text.replace("/.hydor/", "mia.env\n/.hydor/"));
    }
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    let (code, warnings) = codes(&sandbox, &["clean"]);
    assert_eq!((code, warnings.len()), (0, 2));
    assert_eq!(sandbox.text(".worktreeinclude"), "mia.env\n");
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    assert!(exclude.ends_with("\nmia.env\n"), "{exclude}");
    assert!(!exclude.contains("claude"), "{exclude}");
}

#[test]
fn a_block_without_state_is_still_of_hydor() {
    let sandbox = project();
    let before = fs::read(sandbox.path(EXCLUDE)).unwrap();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    fs::remove_dir_all(sandbox.path("project/.hydor")).unwrap();
    fs::remove_dir_all(sandbox.path("project/.claude")).unwrap();
    fs::remove_dir_all(sandbox.path("pack/skills")).unwrap();
    let (code, _) = codes(&sandbox, &["sync", "--yes"]);
    assert_eq!(code, 0);
    assert_eq!(codes(&sandbox, &["clean", "--force"]).0, 0);
    let after = fs::read(sandbox.path(EXCLUDE)).unwrap();
    assert_eq!(
        String::from_utf8(after).unwrap(),
        String::from_utf8(before).unwrap()
    );
}

#[test]
fn a_moved_project_is_warned_about_its_old_block() {
    let sandbox = Sandbox::with_skill();
    let manifest = sandbox
        .text("hydor.toml")
        .replace("../pack", "../../../pack");
    sandbox.write("repo/apps/web/hydor.toml", manifest);
    commit_all(&sandbox, "repo");
    assert_eq!(run(&sandbox, "repo/apps/web", &["sync"]).code, 0);
    fs::rename(
        sandbox.path("repo/apps/web"),
        sandbox.path("repo/apps/site"),
    )
    .unwrap();
    let sync = run(&sandbox, "repo/apps/site", &["sync", "--json"]);
    assert_eq!(sync.codes(), ["fs.block_left", "fs.worktree_unsupported"]);
    let plan = run(&sandbox, "repo/apps/site", &["plan", "--check", "--json"]);
    assert_eq!(found(&plan), DONE);
}

#[test]
fn a_clean_that_died_at_the_end_can_be_repeated() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let data = sandbox.contents_of("data/approvals");
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert!(sandbox.contents_of("data/approvals").is_empty());
    for (path, bytes) in data {
        sandbox.write(&format!("data/approvals/{path}"), bytes);
    }
    sandbox.write("project/.hydor/sync.lock", "");
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    assert!(!sandbox.path("project/.hydor").exists());
    assert!(sandbox.contents_of("data/approvals").is_empty());
}

#[test]
fn a_clean_that_fails_says_which_block_it_removed() {
    let sandbox = project();
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    let temp = "project/.git/info/hydor.tmp";
    fs::create_dir(sandbox.path(temp)).unwrap();
    let run = sandbox.run(&["clean", "--json"]);
    assert_eq!(found(&run), one(1, "fs.io"));
    let blocks = run.json()["data"]["blocks"].clone();
    assert_eq!(blocks.as_array().map(Vec::len), Some(1));
    assert_eq!(blocks[0]["path"], ".worktreeinclude");
    assert!(!sandbox.path(INCLUDE).exists());
    fs::remove_dir(sandbox.path(temp)).unwrap();
    assert_eq!(codes(&sandbox, &["clean"]), DONE);
    let exclude = fs::read_to_string(sandbox.path(EXCLUDE)).unwrap();
    assert!(!exclude.contains("hydor"), "{exclude}");
}
