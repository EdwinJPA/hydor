//! Versions that a lock fixes, and the cache.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

mod support;

use std::fs;

use hydor_core::id::ContentHash;
use hydor_core::lock::LockedPack;
use hydor_source::cache::Cache;
use hydor_source::git::SystemGit;
use support::{Repo, branch, commit_of, error, folder_is_empty, rev, tag, text};

/// Another machine, with nothing downloaded.
fn elsewhere(repo: &Repo) -> Cache {
    Cache::new(repo.folder.path().join("elsewhere"))
}

#[test]
fn moved_tag_keeps_locked_commit() {
    let repo = Repo::new();
    let (_, locked) = repo.resolve(tag("v1"), None).unwrap();
    repo.commit(&[("rules/a.md", "dos\n")]);
    repo.git(&["tag", "--force", "v1"]);
    for cache in [repo.cache(), elsewhere(&repo)] {
        let again = repo.resolve_with(tag("v1"), None, Some(&locked), &cache, &repo.program());
        let (pack, same) = again.unwrap();
        assert_eq!(same, locked);
        assert_eq!(text(&pack, "rules/a.md").as_deref(), Some("uno\n"));
    }
    let (_, moved) = repo.resolve(tag("v1"), None).unwrap();
    assert_ne!(commit_of(&moved), commit_of(&locked));
}

#[test]
fn branch_stays_locked() {
    let repo = Repo::new();
    let (_, locked) = repo.resolve(branch("main"), None).unwrap();
    repo.commit(&[("rules/a.md", "dos\n")]);
    let cache = elsewhere(&repo);
    let again = repo.resolve_with(branch("main"), None, Some(&locked), &cache, &repo.program());
    assert_eq!(again.unwrap().1, locked);
}

#[test]
fn an_old_commit_is_found_after_a_shallow_download() {
    let repo = Repo::new();
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.commit(&[("rules/a.md", "dos\n")]);
    repo.resolve(branch("main"), None).unwrap();
    let (_, locked) = repo.resolve(rev(&first[..8]), None).unwrap();
    assert_eq!(commit_of(&locked), first);
}

#[test]
fn reports_missing_commit() {
    let repo = Repo::new();
    let (_, locked) = repo.resolve(tag("v1"), None).unwrap();
    repo.git(&["checkout", "--quiet", "--orphan", "otra"]);
    repo.commit(&[("rules/a.md", "dos\n")]);
    repo.git(&["branch", "--delete", "--force", "main"]);
    repo.git(&["tag", "--force", "v1"]);
    repo.git(&["reflog", "expire", "--expire=now", "--all"]);
    repo.git(&["gc", "--quiet", "--prune=now"]);
    let cache = elsewhere(&repo);
    let found = repo.resolve_with(tag("v1"), None, Some(&locked), &cache, &repo.program());
    let found = error(found);
    assert_eq!(found.code.as_str(), "source.commit_missing");
    assert!(found.help.unwrap().contains("hydor update harness"));
    let cached = repo.resolve(tag("v1"), Some(&locked)).unwrap();
    assert_eq!(cached.1, locked);
}

#[test]
fn reports_what_fails() {
    let repo = Repo::new();
    let nothing = SystemGit::new("hydor-no-existe");
    let cache = repo.cache();
    let found = error(repo.resolve_with(tag("v1"), None, None, &cache, &nothing));
    assert_eq!(found.code.as_str(), "source.git_not_found");
    assert_eq!(found.location.unwrap().file, "hydor.toml");
    let gone = Repo::new();
    fs::rename(gone.root(), gone.folder.path().join("movido")).unwrap();
    let found = error(gone.resolve(tag("v1"), None));
    assert_eq!(found.code.as_str(), "source.unreachable");
}

#[test]
fn rejects_altered_lock_hash() {
    let repo = Repo::new();
    let (_, locked) = repo.resolve(tag("v1"), None).unwrap();
    let forged = LockedPack {
        hash: ContentHash::of(b"otro"),
        ..locked
    };
    let found = error(repo.resolve(tag("v1"), Some(&forged)));
    assert_eq!(found.code.as_str(), "source.hash_mismatch");
}

#[test]
fn a_lock_cannot_mix_two_versions() {
    let repo = Repo::new();
    let (_, first) = repo.resolve(tag("v1"), None).unwrap();
    let last = repo.commit(&[("rules/a.md", "dos\n")]);
    let (pack, second) = repo.resolve(branch("main"), None).unwrap();
    let mixed = LockedPack {
        hash: second.hash,
        ..first.clone()
    };
    let found = error(repo.resolve(tag("v1"), Some(&mixed)));
    assert_eq!(found.code.as_str(), "source.hash_mismatch");
    for cache in [repo.cache(), elsewhere(&repo)] {
        let program = repo.program();
        for start in [last.as_str(), &last[..9]] {
            let found = repo.resolve_with(rev(start), None, Some(&first), &cache, &program);
            let (found, locked) = found.unwrap();
            assert_eq!((found.hash(), locked), (pack.hash(), second.clone()));
        }
    }
}

#[test]
fn cached_pack_needs_no_git() {
    let repo = Repo::new();
    let (pack, locked) = repo.resolve(tag("v1"), None).unwrap();
    let nothing = SystemGit::new("hydor-no-existe");
    let cache = repo.cache();
    let again = repo
        .resolve_with(tag("v1"), None, Some(&locked), &cache, &nothing)
        .unwrap();
    assert_eq!((again.0.hash(), again.1), (pack.hash(), locked));
}

#[test]
fn rebuilds_altered_tree() {
    let repo = Repo::new();
    let (_, locked) = repo.resolve(tag("v1"), None).unwrap();
    let trees = repo.folder.path().join("cache/trees");
    let tree = fs::read_dir(&trees)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    for change in [
        &|| fs::write(tree.join("rules/a.md"), "otro\n").unwrap(),
        &|| fs::write(tree.join("rules/b.md"), "de más\n").unwrap(),
        &|| fs::remove_file(tree.join("rules/a.md")).unwrap(),
    ] as [&dyn Fn(); 3]
    {
        change();
        let (pack, same) = repo.resolve(tag("v1"), Some(&locked)).unwrap();
        assert_eq!((pack.hash(), &same), (locked.hash, &locked));
        assert_eq!(
            fs::read_to_string(tree.join("rules/a.md")).unwrap(),
            "uno\n"
        );
        assert!(!tree.join("rules/b.md").exists());
    }
    assert_eq!(fs::read_dir(trees).unwrap().count(), 1);
}

#[test]
fn several_runs_share_the_cache() {
    let repo = Repo::new();
    repo.git(&["branch", "otra"]);
    std::thread::scope(|scope| {
        for number in 0..6 {
            let repo = &repo;
            let reference = if number % 2 == 0 {
                tag("v1")
            } else {
                branch("otra")
            };
            scope.spawn(move || repo.resolve(reference, None).unwrap());
        }
    });
    let trees = repo.folder.path().join("cache/trees");
    assert_eq!(fs::read_dir(trees).unwrap().count(), 1);
}

#[test]
fn a_cache_that_cannot_be_written_is_an_error() {
    let repo = Repo::new();
    let file = repo.folder.path().join("archivo");
    fs::write(&file, "").unwrap();
    let cache = Cache::new(&file);
    let found = error(repo.resolve_with(tag("v1"), None, None, &cache, &repo.program()));
    assert_eq!(found.code.as_str(), "source.cache_io");
}

#[test]
fn nothing_of_the_repository_runs() {
    let repo = Repo::new();
    let templates = repo.folder.path().join("plantilla/hooks");
    fs::create_dir_all(&templates).unwrap();
    fs::write(
        templates.join("reference-transaction"),
        "#!/bin/sh\nexit 1\n",
    )
    .unwrap();
    let path = repo.folder.path().join("plantilla");
    let path = path.to_str().unwrap().replace('\\', "/");
    repo.configure(&format!("[init]\n\ttemplateDir = {path}\n"));
    repo.resolve(tag("v1"), None).unwrap();
    let git = repo.folder.path().join("cache/git");
    let mut entries = fs::read_dir(git)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    let bare = entries.find(|path| path.is_dir()).unwrap();
    assert!(!bare.join("hooks").exists() || folder_is_empty(&bare.join("hooks")));
}

#[test]
fn a_damaged_repository_is_downloaded_again() {
    let repo = Repo::new();
    let (_, locked) = repo.resolve(tag("v1"), None).unwrap();
    let git = repo.folder.path().join("cache/git");
    let bare = || {
        let mut entries = fs::read_dir(&git)
            .unwrap()
            .map(|entry| entry.unwrap().path());
        entries.find(|path| path.is_dir()).unwrap()
    };
    let damages: [&dyn Fn(); 5] = [
        &|| fs::write(bare().join("shallow.lock"), "").unwrap(),
        &|| fs::remove_dir_all(bare().join("objects")).unwrap(),
        &|| fs::remove_dir_all(bare().join("refs")).unwrap(),
        &|| fs::write(bare().join("HEAD"), "roto").unwrap(),
        &|| {
            let tree = repo.git(&["rev-parse", "v1^{tree}"]);
            let (folder, name) = tree.split_at(2);
            let object = bare().join("objects").join(folder).join(name);
            fs::remove_file(object).unwrap();
        },
    ];
    for damage in damages {
        damage();
        fs::remove_dir_all(repo.folder.path().join("cache/trees")).unwrap();
        let (_, same) = repo.resolve(tag("v1"), Some(&locked)).unwrap();
        assert_eq!(same, locked);
    }
}

#[test]
fn a_commit_that_never_existed_is_a_mistake_of_the_manifest() {
    let repo = Repo::new();
    let found = error(repo.resolve(rev(&"a".repeat(40)), None));
    assert_eq!(found.code.as_str(), "source.ref_not_found");
}
