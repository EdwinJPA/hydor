//! Repositories made for a test, read without network.
#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses a part, and test helpers may panic"
)]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use hydor_core::diagnostic::{Diagnostic, Diagnostics, Location};
use hydor_core::git::{GitRef, GitUrl};
use hydor_core::id::{Name, RelPath};
use hydor_core::lock::LockedPack;
use hydor_core::pack::PackTree;
use hydor_source::cache::Cache;
use hydor_source::git::{Git, SystemGit};
use hydor_source::resolve::GitSource;
use tempfile::TempDir;

pub const PACK: &str = "schema_version = 1\n[pack]\nname = \"p\"\n";

/// Folder with a repository, a cache and an empty configuration of git.
pub struct Repo {
    pub folder: TempDir,
}

impl Repo {
    /// Repository with a pack in its first commit, tagged `v1`.
    pub fn new() -> Self {
        let repo = Self {
            folder: tempfile::tempdir().unwrap(),
        };
        fs::create_dir(repo.root()).unwrap();
        fs::write(repo.config(), "").unwrap();
        repo.git(&["init", "--quiet", "--initial-branch=main"]);
        repo.commit(&[("hydor-pack.toml", PACK), ("rules/a.md", "uno\n")]);
        repo.git(&["tag", "v1"]);
        repo
    }

    pub fn root(&self) -> std::path::PathBuf {
        self.folder.path().join("origin")
    }

    fn config(&self) -> std::path::PathBuf {
        self.folder.path().join("gitconfig")
    }

    pub fn url(&self) -> String {
        let path = self.root().to_str().unwrap().replace('\\', "/");
        format!("file:///{}", path.trim_start_matches('/'))
    }

    pub fn cache(&self) -> Cache {
        Cache::new(self.folder.path().join("cache"))
    }

    /// `git` of the system without the configuration of the user.
    pub fn program(&self) -> SystemGit {
        SystemGit::default()
            .with_variable("GIT_CONFIG_GLOBAL", self.config().to_str().unwrap())
            .with_variable("GIT_CONFIG_NOSYSTEM", "1")
            .with_variable("GIT_TERMINAL_PROMPT", "0")
    }

    pub fn configure(&self, text: &str) {
        fs::write(self.config(), text).unwrap();
    }

    /// Runs git in the repository and returns what it prints.
    pub fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(self.root())
            .env("GIT_CONFIG_GLOBAL", self.config())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {error}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// Commits a tree with the same folders again and again: a trillion files in a few bytes.
    pub fn commit_bomb(&self) -> String {
        let blob = self.git(&["rev-parse", "HEAD:rules/a.md"]);
        let manifest = self.git(&["rev-parse", "HEAD:hydor-pack.toml"]);
        let mut tree = self.tree(
            &(0..10)
                .map(|name| format!("100644 blob {blob}\t{name}\n"))
                .collect::<String>(),
        );
        for _ in 0..11 {
            let level = (0..10).map(|name| format!("040000 tree {tree}\t{name}\n"));
            tree = self.tree(&level.collect::<String>());
        }
        let root = format!("100644 blob {manifest}\thydor-pack.toml\n040000 tree {tree}\tskills\n");
        let root = self.tree(&root);
        let commit = self.git(&["commit-tree", &root, "-m", "x"]);
        self.git(&["update-ref", "refs/heads/bomba", &commit]);
        commit
    }

    fn tree(&self, entries: &str) -> String {
        let mut child = Command::new("git")
            .arg("mktree")
            .current_dir(self.root())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(entries.as_bytes()).unwrap();
        drop(input);
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// Writes files and commits everything. Returns the commit.
    pub fn commit(&self, files: &[(&str, &str)]) -> String {
        for (path, text) in files {
            let path = self.root().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", "x"]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Commits files on top of `main` without writing them to the disk, whatever their names.
    pub fn import(&self, files: &[(String, String)]) {
        let mut stream = "commit refs/heads/main\ncommitter t <t@example.com> 0 +0000\ndata 1\nx\nfrom refs/heads/main^0\n".to_owned();
        for (path, text) in files {
            stream.push_str(&format!(
                "M 100644 inline \"{path}\"\ndata {}\n{text}\n",
                text.len()
            ));
        }
        let mut child = Command::new("git")
            .args(["-c", "core.protectNTFS=false", "fast-import", "--quiet"])
            .current_dir(self.root())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(stream.as_bytes()).unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
    }

    /// Commits an entry that no file system has to hold.
    pub fn commit_entry(&self, mode: &str, object: &str, path: &str) -> String {
        let entry = format!("{mode},{object},{path}");
        self.git(&["update-index", "--add", "--cacheinfo", &entry]);
        self.git(&["commit", "--quiet", "--message", "x"]);
        self.git(&["rev-parse", "HEAD"])
    }

    pub fn resolve(
        &self,
        reference: GitRef,
        locked: Option<&LockedPack>,
    ) -> Result<(PackTree, LockedPack), Diagnostics> {
        self.resolve_with(reference, None, locked, &self.cache(), &self.program())
    }

    pub fn resolve_with(
        &self,
        reference: GitRef,
        subdir: Option<&str>,
        locked: Option<&LockedPack>,
        cache: &Cache,
        git: &dyn Git,
    ) -> Result<(PackTree, LockedPack), Diagnostics> {
        let url = GitUrl::parse(&self.url()).unwrap();
        let subdir = subdir.map(|subdir| RelPath::parse(subdir).unwrap());
        let source = GitSource {
            name: &Name::parse("harness").unwrap(),
            url: &url,
            reference: &reference,
            subdir: subdir.as_ref(),
            label: "git+x",
            location: &Location::start("hydor.toml"),
        };
        source.resolve(locked, cache, git)
    }
}

pub fn tag(name: &str) -> GitRef {
    GitRef::Tag(name.to_owned())
}

pub fn branch(name: &str) -> GitRef {
    GitRef::Branch(name.to_owned())
}

pub fn rev(commit: &str) -> GitRef {
    GitRef::Rev(commit.to_owned())
}

pub fn text(pack: &PackTree, path: &str) -> Option<String> {
    let mut files = pack.files();
    let found = files.find(|(file, _)| file.as_str() == path);
    found.map(|(_, bytes)| String::from_utf8(bytes.to_vec()).unwrap())
}

pub fn commit_of(pack: &LockedPack) -> &str {
    pack.commit.as_ref().unwrap().as_str()
}

/// The only error of a result.
pub fn error<T>(result: Result<T, Diagnostics>) -> Diagnostic {
    let Err(errors) = result else {
        unreachable!("it should have failed")
    };
    let mut errors = errors.into_vec();
    assert_eq!(errors.len(), 1, "{errors:?}");
    errors.remove(0)
}

pub fn folder_is_empty(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}
