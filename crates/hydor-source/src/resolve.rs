//! Finds the exact content of a git source.

use std::fs;
use std::io;
use std::path::Path;

use hydor_core::diagnostic::{Code, Diagnostic, Diagnostics, Location};
use hydor_core::git::{CommitId, GitRef, GitUrl};
use hydor_core::id::{Name, RelPath};
use hydor_core::lock::LockedPack;
use hydor_core::pack::{Limits, PackTree};
use tracing::{debug, info};

use crate::cache::Cache;
use crate::git::{Git, GitError};

/// There is no `git` in the system.
pub const GIT_NOT_FOUND: Code = Code::new("source.git_not_found");
/// The `git` of the system is too old.
pub const GIT_TOO_OLD: Code = Code::new("source.git_too_old");
/// A repository cannot be read.
pub const UNREACHABLE: Code = Code::new("source.unreachable");
/// A repository does not have the tag, the branch or the commit of the manifest.
pub const REF_NOT_FOUND: Code = Code::new("source.ref_not_found");
/// A repository no longer has the commit of the lock.
pub const COMMIT_MISSING: Code = Code::new("source.commit_missing");
/// The content of a commit is not the one of the lock.
pub const HASH_MISMATCH: Code = Code::new("source.hash_mismatch");
/// The cache cannot be used.
pub const CACHE_IO: Code = Code::new("source.cache_io");

/// A command names a pack that the manifest does not have.
pub const UNKNOWN_PACK: Code = Code::new("source.unknown_pack");

/// Every code of this module.
pub const CODES: &[Code] = &[
    GIT_NOT_FOUND,
    GIT_TOO_OLD,
    UNREACHABLE,
    REF_NOT_FOUND,
    COMMIT_MISSING,
    HASH_MISMATCH,
    CACHE_IO,
    UNKNOWN_PACK,
];

/// A git source of a manifest.
#[derive(Debug, Clone, Copy)]
pub struct GitSource<'a> {
    /// Name of its pack.
    pub name: &'a Name,
    /// Address.
    pub url: &'a GitUrl,
    /// Version.
    pub reference: &'a GitRef,
    /// Folder of the pack inside the repository.
    pub subdir: Option<&'a RelPath>,
    /// Text that identifies it in the lock.
    pub label: &'a str,
    /// Position in the manifest.
    pub location: &'a Location,
}

/// Most recent tags of a repository, or none if it cannot be read.
pub fn last_tags(url: &GitUrl, cache: &Cache, git: &dyn Git) -> Vec<String> {
    let Ok((repo, _guard)) = cache.repository(url) else {
        return Vec::new();
    };
    git.tags(&repo, url).unwrap_or_else(|error| {
        debug!("no se pueden leer los tags: {error:?}");
        Vec::new()
    })
}

impl GitSource<'_> {
    /// Finds the pack: the one of the lock if there is one, or else the one that the reference
    /// names now.
    ///
    /// # Errors
    ///
    /// Fails if the repository cannot be read, no longer has that version or has other content.
    pub fn resolve(
        &self,
        locked: Option<&LockedPack>,
        cache: &Cache,
        git: &dyn Git,
    ) -> Result<(PackTree, LockedPack), Diagnostics> {
        let locked = locked.and_then(|locked| Some((locked.commit.as_ref()?, &locked.hash)));
        let locked = locked.filter(|(commit, _)| match self.reference {
            GitRef::Rev(start) => commit.as_str().starts_with(start),
            GitRef::Tag(_) | GitRef::Branch(_) => true,
        });
        if let Some((commit, hash)) = locked
            && let Some(pack) = cache.pack(&self.version(commit), hash, &self.shown(commit))
        {
            info!("{}: de la caché", self.name);
            return Ok((pack, self.locked(commit, *hash)));
        }
        let (repo, _guard) = cache
            .repository(self.url)
            .map_err(|error| self.cache_error(&error))?;
        let commit = match locked {
            Some((commit, _)) => commit.clone(),
            None => {
                let found = match self.reference {
                    GitRef::Rev(commit) if CommitId::parse(commit).is_err() => {
                        git.expand(&repo, self.url, commit)
                    }
                    _ => git.find(&repo, self.url, self.reference),
                };
                found
                    .map_err(|error| self.error(error))?
                    .ok_or_else(|| self.ref_not_found())?
            }
        };
        let read = self.read(&repo, &commit, git);
        let pack = read.map_err(|error| match error {
            GitError::CommitMissing if locked.is_none() => self.ref_not_found(),
            error => self.error(error),
        })??;
        let hash = pack.hash();
        if locked.is_some_and(|(_, expected)| *expected != hash) {
            return Err(self.hash_mismatch(&commit).into());
        }
        if let Err(error) = cache.keep(&self.version(&commit), &pack) {
            debug!("no se puede guardar {} en la caché: {error}", self.name);
        }
        info!("{}: leído de git, commit {}", self.name, commit.short());
        Ok((pack, self.locked(&commit, hash)))
    }

    /// Downloads a commit and reads its pack. If the repository of the cache cannot be read, it is
    /// downloaded again: everything in it can be.
    fn read(
        &self,
        repo: &Path,
        commit: &CommitId,
        git: &dyn Git,
    ) -> Result<Result<PackTree, Diagnostics>, GitError> {
        let label = self.shown(commit);
        let read = || {
            git.fetch(repo, self.url, commit)?;
            Ok(git.read_pack(repo, commit, self.subdir, &label, &Limits::DEFAULT))
        };
        match read()? {
            Err(GitError::Failed(error)) => {
                debug!("se descarga otra vez {}: {error}", self.name);
                fs::remove_dir_all(repo).map_err(|error| GitError::Failed(error.to_string()))?;
                read()?
            }
            pack => pack,
        }
    }

    /// Commit that the tag or the branch names now. A `rev` never names another one.
    ///
    /// # Errors
    ///
    /// Fails if the repository cannot be read or does not have it.
    pub fn latest(&self, cache: &Cache, git: &dyn Git) -> Result<Option<CommitId>, Diagnostic> {
        if let GitRef::Rev(_) = self.reference {
            return Ok(None);
        }
        let (repo, _guard) = cache
            .repository(self.url)
            .map_err(|error| self.cache_error(&error))?;
        let found = git
            .find(&repo, self.url, self.reference)
            .map_err(|error| self.error(error))?;
        found.map(Some).ok_or_else(|| self.ref_not_found())
    }

    /// Text that identifies a pack in the cache.
    fn version(&self, commit: &CommitId) -> String {
        let subdir = self.subdir.map_or("", RelPath::as_str);
        format!("{}\n{commit}\n{subdir}", self.url)
    }

    /// Name of the pack in diagnostics.
    fn shown(&self, commit: &CommitId) -> String {
        format!("{}@{}", self.name, commit.short())
    }

    fn locked(&self, commit: &CommitId, hash: hydor_core::id::ContentHash) -> LockedPack {
        LockedPack {
            source: self.label.to_owned(),
            commit: Some(commit.clone()),
            hash,
        }
    }

    fn diagnostic(&self, code: Code, message: String, help: &str) -> Diagnostic {
        Diagnostic::error(code, message, help).at(self.location.clone())
    }

    fn error(&self, error: GitError) -> Diagnostic {
        let name = self.name;
        match error {
            GitError::NotFound => self.diagnostic(
                GIT_NOT_FOUND,
                format!("hace falta git para leer el pack `{name}`, y no está instalado"),
                "instala git 2.31 o posterior y comprueba que está en `PATH`",
            ),
            GitError::TooOld(version) => self.diagnostic(
                GIT_TOO_OLD,
                format!("git {version} es demasiado antiguo para leer el pack `{name}`"),
                "instala git 2.31 o posterior",
            ),
            GitError::Failed(output) => self.diagnostic(
                UNREACHABLE,
                format!("no se puede leer el repositorio del pack `{name}`: {output}"),
                "comprueba la dirección, la conexión y que tus credenciales de git funcionan",
            ),
            GitError::TooMuch => self.diagnostic(
                UNREACHABLE,
                format!("el repositorio del pack `{name}` responde con más datos de los que Hydor admite"),
                "comprueba que la dirección es la de un pack",
            ),
            GitError::CommitMissing => self.diagnostic(
                COMMIT_MISSING,
                format!("el repositorio del pack `{name}` ya no tiene el commit de `hydor.lock`"),
                &format!("ejecuta `hydor update {name}` para usar la versión que tiene ahora"),
            ),
        }
    }

    fn ref_not_found(&self) -> Diagnostic {
        self.diagnostic(
            REF_NOT_FOUND,
            format!(
                "el repositorio del pack `{}` no tiene `{}`",
                self.name, self.reference
            ),
            "corrige el nombre en `hydor.toml`",
        )
    }

    fn hash_mismatch(&self, commit: &CommitId) -> Diagnostic {
        let name = self.name;
        self.diagnostic(
            HASH_MISMATCH,
            format!(
                "el contenido del pack `{name}` en el commit {} no es el de `hydor.lock`",
                commit.short()
            ),
            &format!(
                "alguien cambió `hydor.lock`: revisa ese cambio, o ejecuta `hydor update {name}`"
            ),
        )
    }

    fn cache_error(&self, error: &io::Error) -> Diagnostic {
        self.diagnostic(
            CACHE_IO,
            format!("no se puede usar la caché de Hydor: {error}"),
            "comprueba sus permisos, o elige otra carpeta con `HYDOR_CACHE_DIR`",
        )
    }
}
