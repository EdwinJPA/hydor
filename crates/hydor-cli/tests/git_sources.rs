//! Packs that come from a repository, fixed by the lock.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use serde_json::{Value, json};
use support::{SKILL, Sandbox, run_with_env};

const DONE: (i32, Vec<String>) = (0, Vec::new());

fn codes(sandbox: &Sandbox, args: &[&str]) -> (i32, Vec<String>) {
    let run = sandbox.run(&[args, &["--json"]].concat());
    (run.code, run.codes())
}

fn one(code: i32, name: &str) -> (i32, Vec<String>) {
    (code, vec![name.to_owned()])
}

/// Manifest with a source `p` in this version, and more sources.
fn manifest(url: &str, version: &str, more: &str) -> String {
    format!(
        "schema_version = 1\n[project]\ntargets = [\"claude\"]\n[sources]\n\
         p = {{ git = \"{url}\", {version} }}\n{more}"
    )
}

/// Project that uses the pack from its repository, which has the tag `v1`.
fn project(version: &str) -> (Sandbox, String) {
    let sandbox = Sandbox::with_skill();
    let url = sandbox.repository("pack");
    sandbox.write("project/hydor.toml", manifest(&url, version, ""));
    (sandbox, url)
}

fn skill(sandbox: &Sandbox) -> String {
    sandbox.text(".claude/skills/review/SKILL.md")
}

/// Changes the pack and moves its tag.
fn publish(sandbox: &Sandbox, text: &str) -> String {
    let text = SKILL.replace("Pasos", text);
    sandbox.write("pack/skills/review/SKILL.md", text);
    let commit = sandbox.commit("pack");
    sandbox.git("pack", &["tag", "--force", "v1"]);
    commit
}

#[test]
fn sync_fixes_the_version() {
    let (sandbox, url) = project("tag = \"v1\"");
    let first = sandbox.git("pack", &["rev-parse", "HEAD"]);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    let lock = sandbox.text("hydor.lock");
    assert!(lock.contains(&format!(
        "source = \"git+{url}?tag=v1\"\ncommit = \"{first}\"\n"
    )));
    publish(&sandbox, "Otros");
    fs::remove_dir_all(sandbox.path("project/.claude")).unwrap();
    fs::remove_dir_all(sandbox.data().join("cache")).unwrap();
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert!(skill(&sandbox).contains("Pasos"));
    assert_eq!(sandbox.text("hydor.lock"), lock);
}

#[test]
fn changed_tag_resolves_only_that_source() {
    let (sandbox, url) = project("tag = \"v1\"");
    sandbox.write("other/hydor-pack.toml", support::PACK);
    let other = sandbox.repository("other");
    let more = format!("q = {{ git = \"{other}\", branch = \"main\" }}\n");
    sandbox.write("project/hydor.toml", manifest(&url, "tag = \"v1\"", &more));
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    let before = sandbox.text("hydor.lock");
    publish(&sandbox, "Otros");
    sandbox.git("pack", &["tag", "v2"]);
    sandbox.write("other/rules/a.md", "Siempre\n");
    sandbox.commit("other");
    sandbox.write("project/hydor.toml", manifest(&url, "tag = \"v2\"", &more));
    assert_eq!(codes(&sandbox, &["plan", "--check"]), (2, Vec::new()));
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert!(skill(&sandbox).contains("Otros"));
    let after = sandbox.text("hydor.lock");
    let entry = |lock: &str| lock.split("[[pack]]").nth(2).unwrap().to_owned();
    assert_eq!(entry(&before), entry(&after));
    assert_ne!(before, after);
}

#[test]
fn update_changes_only_named_entry() {
    let (sandbox, url) = project("branch = \"main\"");
    sandbox.write("other/hydor-pack.toml", support::PACK);
    let other = sandbox.repository("other");
    let more =
        format!("q = {{ git = \"{other}\", branch = \"main\" }}\nr = {{ path = \"../local\" }}\n");
    sandbox.write("local/hydor-pack.toml", support::PACK);
    sandbox.write(
        "project/hydor.toml",
        manifest(&url, "branch = \"main\"", &more),
    );
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    let old = sandbox.git("pack", &["rev-parse", "HEAD"]);
    let new = publish(&sandbox, "Otros");
    sandbox.write("other/rules/a.md", "Siempre\n");
    sandbox.commit("other");
    let before = sandbox.contents();

    let run = sandbox.run(&["update", "p", "--json"]);
    assert_eq!((run.code, run.codes()), DONE);
    let expected = json!({"lock_changed": true, "packs": [{
        "name": "p", "source": format!("git+{url}?branch=main"),
        "commit_before": old, "commit_after": new, "has_changes": true
    }]});
    assert_eq!(run.json()["data"], expected);
    let mut after = sandbox.contents();
    let lock = String::from_utf8(before["hydor.lock"].clone().unwrap()).unwrap();
    let text = String::from_utf8(
        after
            .insert("hydor.lock".into(), before["hydor.lock"].clone())
            .unwrap()
            .unwrap(),
    );
    assert_eq!(after, before);
    assert_eq!(
        text.unwrap().split("[[pack]]").skip(2).collect::<Vec<_>>(),
        lock.split("[[pack]]").skip(2).collect::<Vec<_>>()
    );

    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    assert!(skill(&sandbox).contains("Otros"));
    let run = sandbox.run(&["update"]);
    assert_eq!(run.code, 0);
    let lines: Vec<&str> = run.stdout.lines().collect();
    assert_eq!(lines[0], "  p  sin cambios");
    assert!(
        lines[1].starts_with("  q  ") && lines[1].contains(" → "),
        "{}",
        run.stdout
    );
    assert_eq!(lines[2], "  r  sin cambios");
    assert!(sandbox.run(&["update"]).stdout.contains("ya estaba al día"));
}

#[test]
fn rejects_unknown_pack() {
    let (sandbox, _) = project("tag = \"v1\"");
    assert_eq!(
        codes(&sandbox, &["update", "nada"]),
        one(1, "source.unknown_pack")
    );
    assert!(!sandbox.path("project/hydor.lock").exists());
}

#[test]
fn status_shows_versions() {
    let (sandbox, _) = project("tag = \"v1\"");
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    let old = sandbox.git("pack", &["rev-parse", "HEAD"]);
    let pack = |args: &[&str]| sandbox.run(args).json()["data"]["packs"][0].clone();
    let found = pack(&["status", "--json", "--check-updates"]);
    assert_eq!(
        (&found["commit"], &found["update_available"]),
        (&json!(old), &Value::Null)
    );
    let new = publish(&sandbox, "Otros");
    assert_eq!(pack(&["status", "--json"])["update_available"], Value::Null);
    let found = pack(&["status", "--json", "--check-updates"]);
    assert_eq!(
        (&found["commit"], &found["update_available"]),
        (&json!(old), &json!(new))
    );
    let text = sandbox.run(&["status", "--check-updates"]).stdout;
    assert!(
        text.contains(&format!("{}  hay otra versión: {}", &old[..7], &new[..7])),
        "{text}"
    );
}

#[test]
fn cached_plan_runs_no_git() {
    let (sandbox, _) = project("tag = \"v1\"");
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    fs::rename(sandbox.path("pack"), sandbox.path("movido")).unwrap();
    let empty = sandbox.path("vacia");
    fs::create_dir(&empty).unwrap();
    let env = [("PATH", empty.to_str().unwrap())];
    let project = sandbox.path("project");
    let run = |args: &[&str]| {
        let run = run_with_env(&project, args, &sandbox.data(), &env);
        (run.code, run.codes())
    };
    for command in ["plan", "sync", "status", "clean"] {
        assert_eq!(run(&[command, "--json"]), DONE, "{command}");
    }
    fs::remove_dir_all(sandbox.data().join("cache")).unwrap();
    assert_eq!(run(&["plan", "--json"]), one(1, "source.git_not_found"));
    let gone = codes(&sandbox, &["status", "--check-updates"]);
    assert_eq!(gone, one(1, "source.unreachable"));
}

#[test]
fn nobody_is_asked_for_a_password_without_a_terminal() {
    let sandbox = Sandbox::with_skill();
    let url = "ssh://git@ejemplo.invalid/x.git";
    sandbox.write("project/hydor.toml", manifest(url, "tag = \"v1\"", ""));
    let ssh = "echo PREGUNTA=$GIT_TERMINAL_PROMPT >&2; false";
    let env = [("GIT_SSH_COMMAND", ssh)];
    let project = sandbox.path("project");
    let run = run_with_env(&project, &["plan", "--json"], &sandbox.data(), &env);
    assert_eq!(run.codes(), ["source.unreachable"]);
    assert!(run.stdout.contains("PREGUNTA=0"), "{}", run.stdout);
}

#[test]
fn the_folder_of_the_user_configures_nothing() {
    let sandbox = Sandbox::with_skill();
    let local = sandbox.repository("pack");
    let marker = sandbox
        .path("ejecutado")
        .to_str()
        .unwrap()
        .replace('\\', "/");
    let config = format!(
        "[core]\n\trepositoryformatversion = 0\n\tbare = true\n\tsshCommand = \"touch '{marker}'; false\"\n\
         [remote \"{local}\"]\n\tuploadpack = \"touch '{marker}'; git-upload-pack\"\n"
    );
    for (path, text) in [
        ("HEAD", "ref: refs/heads/main\n"),
        ("config", &config),
        ("objects/.keep", ""),
        ("refs/.keep", ""),
    ] {
        sandbox.write(&format!("project/{path}"), text);
    }
    let remote = "ssh://git@ejemplo.invalid/x.git";
    for (url, code) in [(local.as_str(), 0), (remote, 1)] {
        for version in ["tag = \"v1\"", "rev = \"0123456\""] {
            sandbox.write("project/hydor.toml", manifest(url, version, ""));
            for args in [&["plan"][..], &["update"], &["status", "--check-updates"]] {
                let run = sandbox.run(args);
                if version.starts_with("tag") {
                    assert_eq!(run.code, code, "{args:?}: {}", run.stderr);
                }
            }
        }
    }
    assert!(!sandbox.path("ejecutado").exists());
}

#[test]
fn git_only_receives_manifest_urls() {
    let (sandbox, url) = project("tag = \"v1\"");
    let run = sandbox.run(&["sync", "-vv"]);
    let commands = run
        .stderr
        .lines()
        .filter(|line| line.contains("git ") && line.contains("ms"));
    let commands: Vec<&str> = commands.collect();
    assert!(
        commands.iter().any(|line| line.contains("ls-remote")),
        "{}",
        run.stderr
    );
    for command in commands {
        let urls = command.split(' ').filter(|word| word.contains("://"));
        assert!(urls.into_iter().all(|word| word == url), "{command}");
    }
    assert!(
        run.stderr.contains("p: leído de git, commit"),
        "{}",
        run.stderr
    );
    assert!(
        sandbox
            .run(&["plan", "-v"])
            .stderr
            .contains("p: de la caché")
    );
}

#[test]
fn an_altered_lock_is_rejected() {
    let (sandbox, _) = project("tag = \"v1\"");
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    let lock = sandbox.text("hydor.lock");
    let (start, _) = lock.split_once("hash   = \"sha256:").unwrap();
    let forged = format!("{start}hash   = \"sha256:{}\"\n", "0".repeat(64));
    sandbox.write("project/hydor.lock", &forged);
    assert_eq!(codes(&sandbox, &["sync"]), one(1, "source.hash_mismatch"));
    assert_eq!(sandbox.text("hydor.lock"), forged);
}

#[test]
fn update_waits_for_nobody() {
    let (sandbox, _) = project("tag = \"v1\"");
    let lock = hydor_fs::store::ProjectLock::acquire(&sandbox.path("project")).unwrap();
    assert_eq!(codes(&sandbox, &["update"]), one(1, "fs.locked"));
    lock.release(&sandbox.path("project"));
    assert_eq!(codes(&sandbox, &["update"]), DONE);
    assert!(sandbox.path("project/hydor.lock").exists());
    assert!(!sandbox.path("project/.hydor").exists());
}

#[test]
fn a_commit_has_no_updates() {
    let (sandbox, _) = project("rev = \"0000000\"");
    let commit = sandbox.git("pack", &["rev-parse", "HEAD"]);
    let text = sandbox.text("hydor.toml").replace("0000000", &commit[..9]);
    sandbox.write("project/hydor.toml", text);
    assert_eq!(codes(&sandbox, &["sync"]), DONE);
    publish(&sandbox, "Otros");
    let run = sandbox.run(&["status", "--check-updates", "--json"]);
    assert_eq!((run.code, run.codes()), DONE);
    assert_eq!(
        run.json()["data"]["packs"][0]["update_available"],
        Value::Null
    );
}

#[test]
fn update_forgets_sources_that_are_gone() {
    let (sandbox, url) = project("tag = \"v1\"");
    let more = "q = { path = \"../pack\" }\n";
    sandbox.write("project/hydor.toml", manifest(&url, "tag = \"v1\"", more));
    assert_eq!(codes(&sandbox, &["update"]), DONE);
    assert!(sandbox.text("hydor.lock").contains("path+../pack"));
    sandbox.write("project/hydor.toml", manifest(&url, "tag = \"v1\"", ""));
    assert_eq!(codes(&sandbox, &["update"]), DONE);
    assert!(!sandbox.text("hydor.lock").contains("path+../pack"));
    let unknown = ["update", "--profile", "nada"];
    assert_eq!(
        codes(&sandbox, &unknown),
        one(1, "manifest.unknown_profile")
    );
}
