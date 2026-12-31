//! Temporary projects and the `hydor` binary.
#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "each test file uses a part, and test helpers may panic"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use tempfile::TempDir;

pub const PACK: &str = "schema_version = 1\n[pack]\nname = \"p\"\n";
pub const MANIFEST: &str = "schema_version = 1\n[project]\ntargets = [\"claude\"]\n[sources]\np = { path = \"../pack\" }\n";
pub const SKILL: &str = "---\ndescription: Revisa\n---\nPasos\n";

/// Keeps the configuration of git of the user out of the tests.
const NO_GIT_CONFIG: [(&str, &str); 2] = [
    ("GIT_CONFIG_GLOBAL", "hydor-tests-no-config"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
];

/// What a run of the binary produced.
pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Run {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.stdout).unwrap()
    }

    pub fn codes(&self) -> Vec<String> {
        let found = self.json()["diagnostics"].clone();
        let found = found.as_array().unwrap().iter();
        found
            .map(|found| found["code"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// Folder with a project and the pack that it uses.
pub struct Sandbox {
    folder: TempDir,
}

impl Sandbox {
    pub fn new() -> Self {
        let sandbox = Self {
            folder: tempfile::tempdir().unwrap(),
        };
        sandbox.write("project/hydor.toml", MANIFEST);
        sandbox.write("pack/hydor-pack.toml", PACK);
        sandbox
    }

    pub fn with_skill() -> Self {
        let sandbox = Self::new();
        sandbox.write("pack/skills/review/SKILL.md", SKILL);
        sandbox
    }

    pub fn path(&self, path: &str) -> PathBuf {
        self.folder.path().join(path)
    }

    pub fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Turns a folder into a repository with one commit, tagged `v1`, and returns its address.
    pub fn repository(&self, folder: &str) -> String {
        self.git(folder, &["init", "--quiet", "--initial-branch=main"]);
        self.commit(folder);
        self.git(folder, &["tag", "v1"]);
        let path = self.path(folder).to_str().unwrap().replace('\\', "/");
        format!("file:///{}", path.trim_start_matches('/'))
    }

    /// Commits everything in a repository and returns the commit.
    pub fn commit(&self, folder: &str) -> String {
        self.git(folder, &["add", "--all"]);
        self.git(folder, &["commit", "--quiet", "--message", "x"]);
        self.git(folder, &["rev-parse", "HEAD"])
    }

    pub fn git(&self, folder: &str, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(self.path(folder))
            .envs(NO_GIT_CONFIG)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "git {args:?}: {error}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    /// Text of a file of the project.
    pub fn text(&self, path: &str) -> String {
        fs::read_to_string(self.path("project").join(path)).unwrap()
    }

    /// Files of a folder outside the project, which may not exist, with their content.
    pub fn contents_of(&self, folder: &str) -> Vec<(String, Vec<u8>)> {
        let entries = fs::read_dir(self.path(folder)).into_iter().flatten();
        let files = entries.map(|entry| {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_owned();
            (name, fs::read(path).unwrap())
        });
        files.collect()
    }

    pub fn run(&self, args: &[&str]) -> Run {
        run_with(&self.path("project"), args, &self.data())
    }

    /// Folder of the user where Hydor keeps the approvals.
    pub fn data(&self) -> PathBuf {
        self.path("data")
    }

    /// Every file and folder of the project with its content.
    pub fn contents(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        let root = self.path("project");
        let tree = self.tree().into_iter().map(|(path, (bytes, _))| {
            let path = path.strip_prefix(&root).unwrap().to_str().unwrap();
            (path.replace('\\', "/"), bytes)
        });
        tree.collect()
    }

    /// Every file and folder of the project, with its content and modification time.
    pub fn tree(&self) -> BTreeMap<PathBuf, (Option<Vec<u8>>, SystemTime)> {
        let mut tree = BTreeMap::new();
        let mut pending = vec![self.path("project")];
        while let Some(path) = pending.pop() {
            let metadata = fs::symlink_metadata(&path).unwrap();
            let bytes = metadata.is_file().then(|| fs::read(&path).unwrap());
            if metadata.is_dir() {
                let entries = fs::read_dir(&path).unwrap();
                pending.extend(entries.map(|entry| entry.unwrap().path()));
            }
            tree.insert(path, (bytes, metadata.modified().unwrap()));
        }
        tree
    }
}

/// Runs the binary with a folder of data that does not exist, so that it never uses the real one.
pub fn run_in(folder: &Path, args: &[&str]) -> Run {
    run_with(
        folder,
        args,
        &std::env::temp_dir().join("hydor-tests-no-data"),
    )
}

pub fn run_with(folder: &Path, args: &[&str], data: &Path) -> Run {
    run_with_env(folder, args, data, &[])
}

pub fn run_with_env(folder: &Path, args: &[&str], data: &Path, env: &[(&str, &str)]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_hydor"))
        .args(args)
        .current_dir(folder)
        .env("HYDOR_DATA_DIR", data)
        .env("HYDOR_CACHE_DIR", data.join("cache"))
        .env("HYDOR_CONFIG_DIR", data.join("config"))
        .envs(NO_GIT_CONFIG)
        .envs(env.iter().copied())
        .env_remove("NO_COLOR")
        .output()
        .unwrap();
    Run {
        code: output.status.code().unwrap(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

pub fn repository() -> PathBuf {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    crates.parent().unwrap().to_owned()
}

#[cfg(unix)]
pub fn link_file(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

#[cfg(windows)]
pub fn link_file(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_file(target, link).unwrap();
}

#[cfg(unix)]
pub fn link_folder(target: &Path, link: &Path) {
    link_file(target, link);
}

#[cfg(windows)]
pub fn link_folder(target: &Path, link: &Path) {
    std::os::windows::fs::symlink_dir(target, link).unwrap();
}
