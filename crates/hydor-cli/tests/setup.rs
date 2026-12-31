//! Starting a project: `hydor init`, `hydor add` and what each person changes.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use serde_json::json;
use support::{PACK, Sandbox, link_file, link_folder, run_with, run_with_env};

const DONE: (i32, Vec<String>) = (0, Vec::new());
const MINIMAL: &str = "schema_version = 1\n\n[project]\ntargets = [\"claude\"]\n";

fn one(code: i32, name: &str) -> (i32, Vec<String>) {
    (code, vec![name.to_owned()])
}

fn codes(sandbox: &Sandbox, args: &[&str]) -> (i32, Vec<String>) {
    let run = sandbox.run(&[args, &["--json"]].concat());
    (run.code, run.codes())
}

/// Folder without a manifest next to a pack.
fn empty() -> Sandbox {
    let sandbox = Sandbox::with_skill();
    fs::remove_file(sandbox.path("project/hydor.toml")).unwrap();
    sandbox
}

/// Project with a manifest without sources next to a pack.
fn started() -> Sandbox {
    let sandbox = empty();
    assert_eq!(codes(&sandbox, &["init"]), DONE);
    sandbox
}

#[test]
fn init_creates_valid_manifest() {
    let sandbox = empty();
    let run = sandbox.run(&["init"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("init", run.stdout);
    assert_eq!(sandbox.text("hydor.toml"), MINIMAL);
    assert_eq!(codes(&sandbox, &["plan"]), DONE);
}

#[test]
fn init_never_overwrites() {
    let sandbox = Sandbox::new();
    let before = sandbox.tree();
    assert_eq!(
        codes(&sandbox, &["init"]),
        one(1, "manifest.already_exists")
    );
    assert_eq!(sandbox.tree(), before);
    fs::remove_file(sandbox.path("project/hydor.toml")).unwrap();
    link_file(&sandbox.path("fuera"), &sandbox.path("project/hydor.toml"));
    assert_eq!(
        codes(&sandbox, &["init"]),
        one(1, "manifest.already_exists")
    );
    assert!(!sandbox.path("fuera").exists());
    let missing = ["init", "--project", "no-existe"];
    assert_eq!(codes(&sandbox, &missing), one(1, "fs.io"));
}

#[test]
fn init_add_sync_in_empty_folder() {
    let sandbox = empty();
    for args in [&["init"][..], &["add", "../pack"], &["sync"]] {
        assert_eq!(codes(&sandbox, args), DONE, "{args:?}");
    }
    assert!(
        sandbox
            .path("project/.claude/skills/review/SKILL.md")
            .exists()
    );
    assert_eq!(codes(&sandbox, &["plan", "--check"]), DONE);
}

#[test]
fn adds_local_pack() {
    let sandbox = started();
    let text = format!("# del equipo\n{MINIMAL}");
    sandbox.write("project/hydor.toml", &text);
    let run = sandbox.run(&["add", "../pack"]);
    assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    insta::assert_snapshot!("add", run.stdout);
    let expected = format!("{text}\n[sources]\npack = {{ path = \"../pack\" }}\n");
    assert_eq!(sandbox.text("hydor.toml"), expected);
    assert!(!sandbox.path("project/hydor.lock").exists());
    assert!(!sandbox.path("project/.hydor").exists());

    let run = sandbox.run(&["add", "../pack", "--name", "otro", "--json"]);
    let data = json!({
        "name": "otro",
        "source": "path+../pack",
        "commit": null,
        "resources": ["otro:skill/review"],
    });
    assert_eq!(run.json()["data"], data);
}

#[test]
fn a_folder_is_relative_to_the_manifest() {
    let sandbox = started();
    let absolute = sandbox.path("pack").to_str().unwrap().to_owned();
    fs::create_dir(sandbox.path("project/dentro")).unwrap();
    let inside = sandbox.path("project/dentro");
    for (folder, source, name) in [
        (&sandbox.path("project"), absolute.as_str(), "a"),
        (&inside, "../../pack", "b"),
        (&sandbox.path("pack"), ".", "c"),
    ] {
        let project = sandbox.path("project");
        let project = project.to_str().unwrap();
        let args = ["add", source, "--name", name, "--project", project];
        let run = run_with(folder, &args, &sandbox.data());
        assert_eq!(run.code, 0, "{}", run.stderr);
        let line = format!("{name} = {{ path = \"../pack\" }}\n");
        assert!(sandbox.text("hydor.toml").contains(&line), "{source}");
    }
}

#[test]
fn a_folder_is_found_when_the_project_is_behind_a_link() {
    let sandbox = Sandbox::new();
    sandbox.write("real/deep/project/hydor.toml", MINIMAL);
    sandbox.write("real/deep/pack/hydor-pack.toml", PACK);
    link_folder(&sandbox.path("real/deep"), &sandbox.path("link"));
    let project = sandbox.path("link/project");
    let project = project.to_str().unwrap();
    let args = ["add", ".", "--name", "pack", "--project", project];
    let run = run_with(&sandbox.path("real/deep/pack"), &args, &sandbox.data());
    assert_eq!(run.code, 0, "{}", run.stderr);
    let manifest = fs::read_to_string(sandbox.path("real/deep/project/hydor.toml")).unwrap();
    assert!(manifest.ends_with("pack = { path = \"../pack\" }\n"));
}

#[test]
fn adds_git_pack() {
    let sandbox = started();
    let url = sandbox.repository("pack");
    let commit = sandbox.git("pack", &["rev-parse", "HEAD"]);
    let run = sandbox.run(&["add", &url, "--tag", "v1", "--name", "harness", "--json"]);
    assert_eq!(run.code, 0, "{}", run.stdout);
    assert_eq!(run.json()["data"]["commit"], commit.as_str());
    let line = format!("harness = {{ git = \"{url}\", tag = \"v1\" }}\n");
    assert!(sandbox.text("hydor.toml").ends_with(&line));
    assert_eq!(codes(&sandbox, &["sync"]), DONE);

    sandbox.write("mono/packs/a/hydor-pack.toml", PACK);
    let url = sandbox.repository("mono");
    let args = ["add", &url, "--branch", "main", "--subdir", "packs/a"];
    assert_eq!(codes(&sandbox, &args), DONE);
    let line = format!("mono = {{ git = \"{url}\", branch = \"main\", subdir = \"packs/a\" }}\n");
    assert!(sandbox.text("hydor.toml").ends_with(&line));
}

#[test]
fn requires_git_reference() {
    let sandbox = started();
    let url = sandbox.repository("pack");
    for tag in ["v1.2.0", "v1.10.0", "v0.9.0"] {
        sandbox.git("pack", &["tag", tag]);
    }
    let run = sandbox.run(&["add", &url, "--json"]);
    assert_eq!((run.code, run.codes()), one(1, "cli.missing_reference"));
    let help = run.json()["diagnostics"][0]["help"].clone();
    let expected = "elige una versión, por ejemplo `--tag v1.10.0`, `--tag v1.2.0`, `--tag v1`";
    assert_eq!(help, expected);
    let gone = "file:///no/existe/x";
    assert_eq!(
        codes(&sandbox, &["add", gone]),
        one(1, "cli.missing_reference")
    );
    let both = ["add", &url, "--tag", "v1", "--branch", "main"];
    assert_eq!(codes(&sandbox, &both), one(1, "cli.usage"));
    assert_eq!(sandbox.text("hydor.toml"), MINIMAL);
}

#[test]
fn invalid_pack_changes_nothing() {
    let sandbox = started();
    sandbox.write("vacia/nota.txt", "");
    sandbox.write("rota/hydor-pack.toml", PACK);
    sandbox.write("rota/skills/a/SKILL.md", "---\nx: [\n---\n");
    sandbox.write("suelta/hydor-pack.toml", PACK);
    let agent = "---\ndescription: x\nskills: [nada]\n---\nHola\n";
    sandbox.write("suelta/agents/a.md", agent);
    let url = sandbox.repository("pack");
    for (args, code) in [
        (&["add", "../suelta"][..], "validate.unresolved_ref"),
        (&["add", "../vacia"], "pack.missing_manifest"),
        (&["add", "../nada"], "manifest.path_not_found"),
        (&["add", "../rota"], "pack.invalid_frontmatter"),
        (&["add", "../pack", "--tag", "v1"], "cli.usage"),
        (&["add", "../pack", "--name", "Mío"], "cli.invalid_name"),
        (&["add", "//servidor/pack"], "manifest.invalid_value"),
        (&["add", &url, "--tag", "nada"], "source.ref_not_found"),
        (&["add", &url, "--tag", "a b"], "cli.usage"),
        (
            &["add", &url, "--tag", "v1", "--subdir", "../x"],
            "cli.usage",
        ),
        (
            &["add", "http://example.com/x", "--tag", "v1"],
            "manifest.invalid_url",
        ),
        (&["add"], "cli.usage"),
    ] {
        assert_eq!(codes(&sandbox, args), one(1, code), "{args:?}");
    }
    assert_eq!(sandbox.text("hydor.toml"), MINIMAL);
    let run = sandbox.run(&["add", "../rota"]);
    assert!(
        run.stderr.contains("../rota/skills/a/SKILL.md:2"),
        "{}",
        run.stderr
    );
    let run = sandbox.run(&["add", "../nada"]);
    let help = "es relativa a la carpeta donde ejecutas la orden";
    assert!(run.stderr.contains(help), "{}", run.stderr);
    assert!(!run.stderr.contains("hydor.toml"), "{}", run.stderr);
}

#[test]
fn rejects_duplicate_name() {
    let sandbox = started();
    assert_eq!(codes(&sandbox, &["add", "../pack"]), DONE);
    let before = sandbox.text("hydor.toml");
    assert_eq!(
        codes(&sandbox, &["add", "../pack"]),
        one(1, "manifest.duplicate_source")
    );
    assert_eq!(sandbox.text("hydor.toml"), before);
}

#[test]
fn add_rejects_credentials_without_showing_them() {
    let sandbox = started();
    for url in [
        "https://ana:secreto@example.com/x.git",
        "https://example.com/x.git?token=secreto",
    ] {
        let run = sandbox.run(&["add", url, "--tag", "v1", "-vv", "--json"]);
        assert_eq!(
            (run.code, run.codes()),
            one(1, "manifest.url_with_credentials")
        );
        assert!(!format!("{}{}", run.stdout, run.stderr).contains("secreto"));
    }
}

const PROFILES: &str = "[profiles.nada]\nexclude = [\"p:*\"]\n[profiles.todo]\n";

/// Project with two profiles and one of them in each layer.
fn layered(user: Option<&str>, project: Option<&str>, local: Option<&str>) -> Sandbox {
    let sandbox = Sandbox::with_skill();
    let line = |profile: &str| format!("profile = \"{profile}\"\n");
    let own = |profile: &str| format!("schema_version = 1\n[project]\n{}", line(profile));
    let text = sandbox.text("hydor.toml");
    let profile = project.map(line).unwrap_or_default();
    let text = text.replace("[sources]", &format!("{profile}[sources]"));
    sandbox.write("project/hydor.toml", format!("{text}{PROFILES}"));
    if let Some(profile) = user {
        sandbox.write("data/config/config.toml", own(profile));
    }
    if let Some(profile) = local {
        sandbox.write("project/hydor.local.toml", own(profile));
    }
    sandbox
}

#[test]
fn profile_option_wins_over_layers() {
    let used = |sandbox: &Sandbox, args: &[&str]| {
        let run = sandbox.run(&[&["status", "--json"], args].concat());
        run.json()["data"]["profile"].as_str().map(str::to_owned)
    };
    let (none, all) = (Some("nada"), Some("todo"));
    for (user, project, local, expected) in [
        (None, None, None, None),
        (none, None, None, none),
        (none, all, None, all),
        (none, none, all, all),
    ] {
        let sandbox = layered(user, project, local);
        assert_eq!(used(&sandbox, &[]).as_deref(), expected);
    }
    let sandbox = layered(none, none, none);
    assert_eq!(used(&sandbox, &["--profile", "todo"]).as_deref(), all);
}

#[test]
fn personal_files_are_explained_with_their_own_text() {
    let sandbox = layered(None, None, None);
    let text = "schema_version = 1\n[sources]\nx = { path = \"../x\" }\n";
    sandbox.write("project/hydor.local.toml", text);
    let run = sandbox.run(&["plan"]);
    assert_eq!(run.code, 1);
    insta::assert_snapshot!("not_allowed_in_layer", run.stderr);
    fs::remove_file(sandbox.path("project/hydor.local.toml")).unwrap();
    sandbox.write("data/config/config.toml", text);
    let run = sandbox.run(&["plan", "--json"]);
    assert_eq!(run.codes(), ["manifest.not_allowed_in_layer"]);
    let file = run.json()["diagnostics"][0]["location"]["file"].clone();
    assert!(file.as_str().unwrap().ends_with("data/config/config.toml"));
}

#[test]
fn personal_options_change_the_output() {
    let sandbox = Sandbox::with_skill();
    let hook = "event = \"stop\"\nrun.command = \"ls\"\n";
    sandbox.write("pack/hooks/fin.toml", hook);
    let options =
        |place: &str| format!("schema_version = 1\n[targets.claude]\nhooks_file = \"{place}\"\n");
    sandbox.write("data/config/config.toml", options("project"));
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    assert!(sandbox.path("project/.claude/settings.json").exists());
    sandbox.write("project/hydor.local.toml", options("local"));
    assert_eq!(codes(&sandbox, &["sync", "--yes"]), DONE);
    assert!(!sandbox.path("project/.claude/settings.json").exists());
    assert!(sandbox.path("project/.claude/settings.local.json").exists());
}

#[test]
fn a_manifest_edited_while_downloading_is_kept() {
    let sandbox = started();
    sandbox.repository("pack");
    let text = |path: &str| sandbox.path(path).to_str().unwrap().replace('\\', "/");
    let (manifest, pack) = (text("project/hydor.toml"), text("pack"));
    let ssh = format!("f() {{ echo '# mío' >> '{manifest}'; git-upload-pack '{pack}'; }}; f");
    let env = [("GIT_SSH_COMMAND", ssh.as_str())];
    let url = "ssh://git@ejemplo.invalid/pack.git";
    let args = ["add", url, "--tag", "v1", "--json"];
    let run = run_with_env(&sandbox.path("project"), &args, &sandbox.data(), &env);
    assert_eq!((run.code, run.codes()), one(1, "plan.changed"));
    let left = sandbox.text("hydor.toml");
    assert!(
        left.starts_with(MINIMAL) && left.contains("# mío"),
        "{left}"
    );
    assert!(!left.contains("[sources]"), "{left}");
}
