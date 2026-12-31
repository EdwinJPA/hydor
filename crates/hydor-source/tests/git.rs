//! Reading packs from commits.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::time::{Duration, Instant};

use hydor_core::git::{CommitId, GitUrl};
use hydor_core::pack::{
    INVALID_PATH, LFS_POINTER, LIMIT_EXCEEDED, Limits, MISSING_MANIFEST, SUBMODULE, SYMLINK,
};
use hydor_source::git::{Git, GitError};
use hydor_source::path::read_path_pack;
use support::{PACK, Repo, branch, commit_of, error, rev, tag, text};

#[test]
fn reads_the_same_bytes_as_a_folder() {
    let repo = Repo::new();
    repo.commit(&[
        ("skills/x/SKILL.md", "---\ndescription: ñ\n---\nhola\n"),
        ("skills/x/docs/con espacio.md", "a\r\nb"),
        ("otra/cosa.txt", "no es del pack"),
        ("README.md", "tampoco"),
    ]);
    let (pack, locked) = repo.resolve(branch("main"), None).unwrap();
    let folder = read_path_pack(&repo.root(), "p", &Limits::DEFAULT).unwrap();
    assert_eq!((pack.hash(), locked.hash), (folder.hash(), folder.hash()));
    assert_eq!(pack.files().count(), 4);
    assert_eq!(text(&pack, "README.md"), None);
}

#[test]
fn finds_tags_branches_and_commits() {
    let repo = Repo::new();
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["tag", "--annotate", "v2", "--message", "x"]);
    repo.git(&["branch", "feature/a"]);
    let last = repo.commit(&[("rules/a.md", "dos\n")]);
    for (reference, commit) in [
        (tag("v1"), &first),
        (tag("v2"), &first),
        (branch("feature/a"), &first),
        (branch("main"), &last),
        (rev(&first), &first),
        (rev(&first[..9]), &first),
        (rev(&last[..7]), &last),
    ] {
        let (_, locked) = repo.resolve(reference.clone(), None).unwrap();
        assert_eq!(commit_of(&locked), commit, "{reference}");
    }
    for reference in [tag("main"), branch("v1"), rev("0123456"), tag("v")] {
        let found = error(repo.resolve(reference.clone(), None));
        assert_eq!(found.code.as_str(), "source.ref_not_found", "{reference}");
    }
}

#[test]
fn reads_a_pack_inside_a_folder() {
    let repo = Repo::new();
    repo.commit(&[
        ("uno/dos/hydor-pack.toml", PACK),
        ("uno/dos/rules/b.md", "sub\n"),
    ]);
    let subdir = |path| {
        repo.resolve_with(
            branch("main"),
            Some(path),
            None,
            &repo.cache(),
            &repo.program(),
        )
    };
    let (pack, _) = subdir("uno/dos").unwrap();
    assert_eq!(text(&pack, "rules/b.md").as_deref(), Some("sub\n"));
    assert_eq!(pack.files().count(), 2);
    let (empty, _) = subdir("nada").unwrap();
    let name = hydor_core::id::Name::parse("p").unwrap();
    let found = error(hydor_core::pack::parse_pack(&name, &empty));
    assert_eq!(found.code, MISSING_MANIFEST);
}

#[test]
fn attributes_and_autocrlf_do_not_change_hash() {
    let repo = Repo::new();
    let commit = repo.commit(&[
        (".gitattributes", "*.md text eol=crlf\n*.sh filter=roto\n"),
        ("skills/x/SKILL.md", "uno\ndos\n"),
        ("skills/x/a.sh", "ls\n"),
    ]);
    let plain = repo.resolve(rev(&commit), None).unwrap().1.hash;
    let marker = repo.folder.path().join("marca");
    let marker = marker.to_str().unwrap().replace('\\', "/");
    repo.configure(&format!(
        "[core]\n\tautocrlf = true\n[filter \"roto\"]\n\tsmudge = \"touch '{marker}'\"\n\trequired = true\n"
    ));
    let other = hydor_source::cache::Cache::new(repo.folder.path().join("otra"));
    let found = repo.resolve_with(rev(&commit), None, None, &other, &repo.program());
    assert_eq!(found.unwrap().1.hash, plain);
    assert!(!std::path::Path::new(&marker).exists());
}

#[test]
fn rejects_symlink_entry() {
    let repo = Repo::new();
    let object = repo.git(&["rev-parse", "HEAD:rules/a.md"]);
    let commit = repo.commit_entry("120000", &object, "skills/x/enlace");
    let found = error(repo.resolve(rev(&commit), None));
    assert_eq!(found.code, SYMLINK);
    let file = found.location.unwrap().file;
    assert_eq!(file, format!("harness@{}/skills/x/enlace", &commit[..7]));
}

#[test]
fn rejects_submodule_entry() {
    let repo = Repo::new();
    let head = repo.git(&["rev-parse", "HEAD"]);
    let commit = repo.commit_entry("160000", &head, "skills/x");
    assert_eq!(error(repo.resolve(rev(&commit), None)).code, SUBMODULE);
}

#[test]
fn links_outside_the_pack_do_not_matter() {
    let repo = Repo::new();
    let head = repo.git(&["rev-parse", "HEAD"]);
    repo.commit_entry("160000", &head, "vendor/x");
    let object = repo.git(&["rev-parse", "HEAD:rules/a.md"]);
    let commit = repo.commit_entry("120000", &object, "enlace");
    assert!(repo.resolve(rev(&commit), None).is_ok());
}

#[test]
fn rejects_lfs_pointer() {
    let repo = Repo::new();
    let pointer = "version https://git-lfs.github.com/spec/v1\noid sha256:0\nsize 1\n";
    repo.commit(&[("skills/x/a.bin", pointer)]);
    assert_eq!(error(repo.resolve(branch("main"), None)).code, LFS_POINTER);
}

#[test]
fn rejects_paths_that_some_system_cannot_have() {
    let repo = Repo::new();
    repo.import(&[("skills/x/a?b".to_owned(), "x".to_owned())]);
    assert_eq!(error(repo.resolve(branch("main"), None)).code, INVALID_PATH);
}

#[test]
fn checks_sizes_before_reading() {
    let repo = Repo::new();
    let huge = "x".repeat(11 * 1024 * 1024);
    let commit = repo.commit(&[("skills/x/a.bin", &huge)]);
    let found = error(repo.resolve(rev(&commit), None));
    assert_eq!(found.code, LIMIT_EXCEEDED);
    assert!(found.location.unwrap().file.ends_with("skills/x/a.bin"));
}

#[test]
fn the_whole_pack_has_limits() {
    let repo = Repo::new();
    let deep = |levels: usize| format!("skills/{}a.md", "x/".repeat(levels - 1));
    repo.import(&[(deep(32), "x".to_owned())]);
    let commit = CommitId::parse(&repo.git(&["rev-parse", "main"])).unwrap();
    let read = |commit: &CommitId, files, pack_bytes| {
        let limits = Limits {
            files,
            pack_bytes,
            ..Limits::DEFAULT
        };
        let folder = repo.root().join(".git");
        let pack = repo
            .program()
            .read_pack(&folder, commit, None, "p", &limits);
        pack.unwrap().map_err(|errors| {
            let found = &errors.as_slice()[0];
            (found.code, found.message.clone())
        })
    };
    let size = read(&commit, 3, u64::MAX).unwrap().size();
    assert!(read(&commit, 3, size).is_ok());
    let (code, message) = read(&commit, 2, size).unwrap_err();
    assert_eq!(
        (code, message.contains("2 archivos")),
        (LIMIT_EXCEEDED, true)
    );
    let (code, message) = read(&commit, 3, size - 1).unwrap_err();
    assert_eq!((code, message.contains("0 MiB")), (LIMIT_EXCEEDED, true));
    repo.import(&[(deep(33), "x".to_owned())]);
    let commit = CommitId::parse(&repo.git(&["rev-parse", "main"])).unwrap();
    let (code, message) = read(&commit, 9, u64::MAX).unwrap_err();
    assert_eq!(
        (code, message.contains("32 niveles")),
        (LIMIT_EXCEEDED, true)
    );
}

#[test]
fn an_old_commit_is_found_after_downloading_only_the_last_one() {
    let repo = Repo::new();
    repo.git(&["tag", "--delete", "v1"]);
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.commit(&[("rules/a.md", "dos\n")]);
    repo.resolve(branch("main"), None).unwrap();
    let (_, locked) = repo.resolve(rev(&first[..9]), None).unwrap();
    assert_eq!(commit_of(&locked), first);
}

#[test]
fn the_configuration_cannot_choose_an_unencrypted_transport() {
    let repo = Repo::new();
    repo.configure("[url \"http://127.0.0.1:9/\"]\n\tinsteadOf = file:///\n");
    let found = error(repo.resolve(tag("v1"), None));
    let text = format!("{found:?}");
    assert!(text.contains("transport 'http' not allowed"), "{text}");
}

#[test]
fn stops_reading_a_tree_that_never_ends() {
    let repo = Repo::new();
    repo.commit_bomb();
    let found = error(repo.resolve(branch("bomba"), None));
    assert_eq!(found.code, LIMIT_EXCEEDED);
}

#[test]
fn a_git_that_does_not_finish_is_stopped() {
    let repo = Repo::new();
    let git = repo
        .program()
        .with_variable("GIT_SSH_COMMAND", "sleep 5; false")
        .with_max_time(Duration::from_millis(500));
    let url = GitUrl::parse("ssh://git@ejemplo.invalid/x").unwrap();
    let folder = repo.folder.path().join("repo");
    let start = Instant::now();
    let found = git.find(&folder, &url, &tag("v1"));
    assert!(matches!(found, Err(GitError::Failed(text)) if text.contains("no terminó")));
    assert!(start.elapsed() < Duration::from_secs(4));
}

#[test]
fn reads_many_files_at_once() {
    let repo = Repo::new();
    let files: Vec<(String, String)> = (0..2_000)
        .map(|number| {
            (
                format!("skills/x/{number}.md"),
                format!("{number}\n").repeat(20),
            )
        })
        .collect();
    repo.import(&files);
    let (pack, _) = repo.resolve(branch("main"), None).unwrap();
    assert_eq!(pack.files().count(), 2_002);
}
