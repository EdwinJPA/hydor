//! Reads commits with the `git` of the system. It never checks anything out: neither filters nor
//! hooks of a repository run, and every machine sees the same bytes.

use std::cell::OnceCell;
use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Instant;

use hydor_core::diagnostic::{Diagnostic, Diagnostics, Findings, Location};
use hydor_core::git::{CommitId, GitRef, GitUrl};
use hydor_core::id::RelPath;
use hydor_core::pack::{self, Limits, MANIFEST_FILE, MAX_DEPTH, PackTree, RESOURCE_FOLDERS};
use tracing::debug;

/// Oldest version that can be used.
const OLDEST: (u32, u32) = (2, 31);
/// Start of a file that Git LFS leaves in place of the real one.
const LFS_POINTER: &[u8] = b"version https://git-lfs.github.com/spec/";
/// Most characters of the output of git in an error.
const MAX_OUTPUT: usize = 400;

/// What Hydor needs from git: finding commits and reading them.
pub trait Git {
    /// Commit that a reference names now, or nothing if the repository does not have it.
    ///
    /// # Errors
    ///
    /// Fails if the repository cannot be read. An abbreviated commit cannot be found this way.
    fn find(&self, url: &GitUrl, reference: &GitRef) -> Result<Option<CommitId>, GitError>;

    /// Whole commit of an abbreviated one, or nothing if there is none or there are several.
    ///
    /// # Errors
    ///
    /// Fails if the origin cannot be read.
    fn expand(&self, repo: &Path, url: &GitUrl, commit: &str)
    -> Result<Option<CommitId>, GitError>;

    /// Brings a commit to a local repository, which is created if it does not exist.
    ///
    /// # Errors
    ///
    /// Fails if the origin cannot be read or no longer has the commit.
    fn fetch(&self, repo: &Path, url: &GitUrl, commit: &CommitId) -> Result<(), GitError>;

    /// Reads the pack of a commit that is in a local repository.
    ///
    /// # Errors
    ///
    /// Fails if git fails, or if the pack has links, submodules, paths that are not portable or too
    /// much content.
    fn read_pack(
        &self,
        repo: &Path,
        commit: &CommitId,
        subdir: Option<&RelPath>,
        label: &str,
        limits: &Limits,
    ) -> Result<Result<PackTree, Diagnostics>, GitError>;
}

/// The `git` of the system.
#[derive(Debug)]
pub struct SystemGit {
    program: OsString,
    variables: Vec<(String, String)>,
    is_checked: OnceCell<()>,
}

/// Why git could not do something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitError {
    /// There is no `git`.
    NotFound,
    /// It is older than the first version that can be used.
    TooOld(String),
    /// It failed, with this output, which never has credentials.
    Failed(String),
    /// The repository can be read and does not have that commit.
    CommitMissing,
}

impl Default for SystemGit {
    fn default() -> Self {
        Self::new("git")
    }
}

/// Entry of the tree of a commit.
struct TreeEntry {
    mode: String,
    object: String,
    size: u64,
    path: String,
}

impl SystemGit {
    /// Uses this program.
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            variables: Vec::new(),
            is_checked: OnceCell::new(),
        }
    }

    /// Adds an environment variable to every run.
    #[must_use]
    pub fn with_variable(mut self, name: &str, value: impl Into<String>) -> Self {
        self.variables.push((name.to_owned(), value.into()));
        self
    }

    fn init(&self, repo: &Path) -> Result<(), GitError> {
        if repo.join("HEAD").is_file() {
            return Ok(());
        }
        let path = repo.to_string_lossy();
        let args = ["init", "--quiet", "--bare", "--template=", "--", &path];
        self.run(&args, Vec::new()).map(drop)
    }

    fn has(&self, repo: &Path, commit: &CommitId) -> Result<bool, GitError> {
        let object = format!("{commit}^{{commit}}");
        match self.run_in(repo, &["cat-file", "-e", &object], Vec::new()) {
            Ok(_) => Ok(true),
            Err(GitError::Failed(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn fetch_all(&self, repo: &Path, url: &GitUrl) -> Result<(), GitError> {
        let mut args = Vec::new();
        if repo.join("shallow").is_file() {
            args.push("--unshallow");
        }
        args.extend(["--", url.as_str()]);
        args.extend([
            "+refs/heads/*:refs/hydor/heads/*",
            "+refs/tags/*:refs/hydor/tags/*",
        ]);
        self.fetch_with(repo, &args)
    }

    fn fetch_with(&self, repo: &Path, args: &[&str]) -> Result<(), GitError> {
        let common = ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
        let args = [&common, args].concat();
        self.run_in(repo, &args, Vec::new()).map(drop)
    }

    fn run_in(&self, repo: &Path, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>, GitError> {
        let repo = format!("--git-dir={}", repo.to_string_lossy());
        let quiet = ["-c", "gc.auto=0", "-c", "maintenance.auto=false"];
        let args = [&[repo.as_str()], &quiet[..], args].concat();
        self.run(&args, input)
    }

    fn run(&self, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>, GitError> {
        if self.is_checked.get().is_none() {
            self.check_version()?;
            let _ = self.is_checked.set(());
        }
        let start = Instant::now();
        let output = self.execute(args, input)?;
        let shown = redact(&args.join(" "));
        debug!("git {shown}: {} ms", start.elapsed().as_millis());
        if output.status.success() {
            return Ok(output.stdout);
        }
        let text = redact(&String::from_utf8_lossy(&output.stderr));
        let lines: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        Err(GitError::Failed(
            lines.join(" / ").chars().take(MAX_OUTPUT).collect(),
        ))
    }

    fn check_version(&self) -> Result<(), GitError> {
        let output = self.execute(&["version"], Vec::new())?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        let version = text.strip_prefix("git version ").unwrap_or_default();
        let mut numbers = version
            .split('.')
            .map(|number| number.parse::<u32>().unwrap_or(0));
        let found = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
        if found < OLDEST {
            return Err(GitError::TooOld(version.to_owned()));
        }
        Ok(())
    }

    fn execute(&self, args: &[&str], input: Vec<u8>) -> Result<Output, GitError> {
        let failed = |error: io::Error| match error.kind() {
            io::ErrorKind::NotFound => GitError::NotFound,
            _ => GitError::Failed(error.to_string()),
        };
        let mut command = Command::new(&self.program);
        command
            .args(args)
            .env("GIT_ALLOW_PROTOCOL", "https:ssh:file")
            .env("GIT_LFS_SKIP_SMUDGE", "1")
            .env("LC_ALL", "C")
            .envs(self.variables.iter().map(|(name, value)| (name, value)))
            .stdin(if input.is_empty() {
                Stdio::null()
            } else {
                Stdio::piped()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for variable in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_INDEX_FILE",
            "GIT_OBJECT_DIRECTORY",
        ] {
            command.env_remove(variable);
        }
        let mut child = command.spawn().map_err(failed)?;
        let writer = child.stdin.take().map(|mut stdin| {
            std::thread::spawn(move || {
                let _ = stdin.write_all(&input);
            })
        });
        let output = child.wait_with_output().map_err(failed);
        if let Some(writer) = writer {
            let _ = writer.join();
        }
        output
    }
}

impl Git for SystemGit {
    fn find(&self, url: &GitUrl, reference: &GitRef) -> Result<Option<CommitId>, GitError> {
        let name = match reference {
            GitRef::Rev(commit) => return Ok(CommitId::parse(commit).ok()),
            GitRef::Tag(name) => format!("refs/tags/{name}"),
            GitRef::Branch(name) => format!("refs/heads/{name}"),
        };
        let peeled = format!("{name}^{{}}");
        let args = ["ls-remote", "--quiet", "--", url.as_str(), &name, &peeled];
        let output = self.run(&args, Vec::new())?;
        let text = String::from_utf8_lossy(&output);
        let find = |wanted: &str| {
            let mut lines = text.lines().filter_map(|line| line.split_once('\t'));
            let found = lines.find(|(_, name)| *name == wanted);
            found.and_then(|(commit, _)| CommitId::parse(commit).ok())
        };
        Ok(find(&peeled).or_else(|| find(&name)))
    }

    fn expand(
        &self,
        repo: &Path,
        url: &GitUrl,
        commit: &str,
    ) -> Result<Option<CommitId>, GitError> {
        self.init(repo)?;
        self.fetch_all(repo, url)?;
        let commit = format!("{commit}^{{commit}}");
        let args = ["rev-parse", "--verify", "--quiet", &commit];
        match self.run_in(repo, &args, Vec::new()) {
            Ok(output) => {
                let text = String::from_utf8_lossy(&output);
                Ok(CommitId::parse(text.trim()).ok())
            }
            Err(GitError::Failed(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn fetch(&self, repo: &Path, url: &GitUrl, commit: &CommitId) -> Result<(), GitError> {
        self.init(repo)?;
        if self.has(repo, commit)? {
            return Ok(());
        }
        let only = ["--depth", "1", "--", url.as_str(), commit.as_str()];
        match self.fetch_with(repo, &only) {
            Err(GitError::Failed(_)) => self.fetch_all(repo, url)?,
            result => result?,
        }
        if self.has(repo, commit)? {
            Ok(())
        } else {
            Err(GitError::CommitMissing)
        }
    }

    fn read_pack(
        &self,
        repo: &Path,
        commit: &CommitId,
        subdir: Option<&RelPath>,
        label: &str,
        limits: &Limits,
    ) -> Result<Result<PackTree, Diagnostics>, GitError> {
        let prefix = subdir.map_or_else(String::new, |subdir| format!("{subdir}/"));
        let paths = std::iter::once(MANIFEST_FILE).chain(RESOURCE_FOLDERS.iter().copied());
        let paths: Vec<String> = paths.map(|path| format!("{prefix}{path}")).collect();
        let mut args = vec!["ls-tree", "-r", "-z", "-l", commit.as_str(), "--"];
        args.extend(paths.iter().map(String::as_str));
        let listed = self.run_in(repo, &args, Vec::new())?;

        let mut findings = Findings::default();
        let mut entries = Vec::new();
        for line in listed
            .split(|byte| *byte == 0)
            .filter(|line| !line.is_empty())
        {
            let entry = parse_entry(line, &prefix).and_then(|entry| check_entry(entry, label));
            entries.extend(findings.keep(entry));
        }
        if let Err(error) = check_limits(&entries, label, limits) {
            findings.push(error);
        }
        if let Err(errors) = findings.into_result(Some(())) {
            return Ok(Err(errors));
        }

        let objects = entries
            .iter()
            .map(|(_, entry)| format!("{}\n", entry.object));
        let objects: String = objects.collect();
        let content = self.run_in(repo, &["cat-file", "--batch"], objects.into_bytes())?;
        let mut rest = content.as_slice();
        let mut files = Vec::new();
        let mut findings = Findings::default();
        for (path, entry) in entries {
            let bytes = next_object(&mut rest, entry.size)
                .ok_or_else(|| GitError::Failed("git devolvió otro contenido".to_owned()))?;
            if bytes.starts_with(LFS_POINTER) {
                findings.push(
                    Diagnostic::error(
                        pack::LFS_POINTER,
                        "el archivo está guardado con Git LFS, que Hydor no descarga",
                        "guárdalo en el repositorio sin LFS",
                    )
                    .at(Location::start(format!("{label}/{path}"))),
                );
            }
            files.push((path, bytes));
        }
        let tree = findings
            .into_result(Some(()))
            .and_then(|_| PackTree::new(label, files));
        Ok(tree)
    }
}

/// Reads `<mode> <type> <object> <size>\t<path>`.
fn parse_entry(line: &[u8], prefix: &str) -> Result<TreeEntry, Diagnostic> {
    let line = String::from_utf8_lossy(line);
    let (fields, path) = line.split_once('\t').unwrap_or((&line, ""));
    let mut fields = fields.split_whitespace();
    let mode = fields.next().unwrap_or_default().to_owned();
    let object = fields.nth(1).unwrap_or_default().to_owned();
    let size = fields.next().and_then(|size| size.parse().ok());
    Ok(TreeEntry {
        mode,
        object,
        size: size.unwrap_or(0),
        path: path.strip_prefix(prefix).unwrap_or(path).to_owned(),
    })
}

/// Checks that an entry is a file that every system can have.
fn check_entry(entry: TreeEntry, label: &str) -> Result<(RelPath, TreeEntry), Diagnostic> {
    let at = Location::start(format!("{label}/{}", entry.path));
    match entry.mode.as_str() {
        "120000" => {
            return Err(Diagnostic::error(
                pack::SYMLINK,
                "el pack contiene un enlace simbólico",
                "sustitúyelo por una copia del archivo o de la carpeta",
            )
            .at(at));
        }
        "160000" => {
            return Err(Diagnostic::error(
                pack::SUBMODULE,
                "el pack contiene un submódulo de git",
                "copia sus archivos en el pack, o decláralo como otra fuente",
            )
            .at(at));
        }
        _ => {}
    }
    let path = RelPath::parse(&entry.path);
    let path = path.map_err(|error| pack::path_error(label, &entry.path, error))?;
    Ok((path, entry))
}

fn check_limits(
    entries: &[(RelPath, TreeEntry)],
    label: &str,
    limits: &Limits,
) -> Result<(), Diagnostic> {
    let exceeded = |what: String, file: String| {
        Diagnostic::error(
            pack::LIMIT_EXCEEDED,
            what,
            "saca del pack lo que no sea un recurso o divídelo en varios",
        )
        .at(Location::start(file))
    };
    let whole = |what| exceeded(what, label.to_owned());
    let mebibytes = |bytes: u64| bytes / (1024 * 1024);
    if entries.len() > limits.files {
        return Err(whole(format!(
            "el pack tiene más de {} archivos",
            limits.files
        )));
    }
    let mut total = 0;
    for (path, entry) in entries {
        let file = format!("{label}/{path}");
        if entry.size > limits.file_bytes {
            let limit = mebibytes(limits.file_bytes);
            return Err(exceeded(
                format!("el archivo tiene más de {limit} MiB"),
                file,
            ));
        }
        if path.components().count() > MAX_DEPTH + 1 {
            let what = format!("el pack tiene más de {MAX_DEPTH} niveles de carpetas");
            return Err(exceeded(what, file));
        }
        total += entry.size;
    }
    if total > limits.pack_bytes {
        let limit = mebibytes(limits.pack_bytes);
        return Err(whole(format!("el pack tiene más de {limit} MiB")));
    }
    Ok(())
}

/// Takes the next `<object> blob <size>\n<content>\n` of an output.
fn next_object(rest: &mut &[u8], size: u64) -> Option<Vec<u8>> {
    let end = rest.iter().position(|byte| *byte == b'\n')?;
    let header = std::str::from_utf8(&rest[..end]).ok()?;
    let mut fields = header.split(' ').skip(1);
    let is_expected = fields.next() == Some("blob") && fields.next()?.parse() == Ok(size);
    let size = usize::try_from(size).ok().filter(|_| is_expected)?;
    let content = rest.get(end + 1..)?.get(..size)?.to_vec();
    *rest = rest.get(end + 1 + size + 1..)?;
    Some(content)
}

/// Hides the user and the password of every address in a text.
fn redact(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("://") {
        let (before, after) = rest.split_at(start + 3);
        shown.push_str(before);
        let end = after.find(|c: char| c.is_whitespace() || "/'\"?#".contains(c));
        let authority = &after[..end.unwrap_or(after.len())];
        rest = match authority.rfind('@') {
            Some(user) => {
                shown.push_str("***@");
                &after[user + 1..]
            }
            None => after,
        };
    }
    shown + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_credentials_from_git_output() {
        for (text, expected) in [
            (
                "fatal: could not read from 'https://ana:clave@example.com/x.git'",
                "fatal: could not read from 'https://***@example.com/x.git'",
            ),
            (
                "ssh://token@a/b https://c/d@e",
                "ssh://***@a/b https://c/d@e",
            ),
            ("https://a:b@c@d/x", "https://***@d/x"),
            ("sin direcciones", "sin direcciones"),
        ] {
            assert_eq!(redact(text), expected);
        }
    }

    #[test]
    fn missing_git_is_known() {
        let git = SystemGit::new("hydor-no-existe");
        let url = GitUrl::parse("https://example.com/x").unwrap();
        let found = git.find(&url, &GitRef::Tag("v1".to_owned()));
        assert_eq!(found, Err(GitError::NotFound));
    }

    #[test]
    fn reads_objects_one_after_another() {
        let mut rest = &b"abc blob 3\nuno\ndef blob 0\n\n"[..];
        assert_eq!(next_object(&mut rest, 3).as_deref(), Some(&b"uno"[..]));
        assert_eq!(next_object(&mut rest, 0).as_deref(), Some(&b""[..]));
        assert_eq!(next_object(&mut rest, 0), None);
        for wrong in ["abc missing\n", "abc blob 4\nuno\n", "abc tree 3\nuno\n"] {
            assert_eq!(next_object(&mut wrong.as_bytes(), 3), None, "{wrong}");
        }
    }
}
