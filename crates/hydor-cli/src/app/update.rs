//! `hydor update`: looks for the current version of the packs and changes only `hydor.lock`.

use hydor_core::diagnostic::{Diagnostic, Diagnostics, Findings};
use hydor_core::git::CommitId;
use hydor_core::id::Name;
use hydor_core::lock::Lock;
use hydor_core::manifest::Manifest;
use hydor_fs::store::{ProjectLock, write_lock};
use hydor_source::resolve::UNKNOWN_PACK;

use super::project::{Sources, read_lock, read_manifest, read_source, system_git};
use super::{Exit, Outcome, Place};

/// What an `update` did.
#[derive(Debug)]
pub(crate) struct Report {
    /// Packs that were looked for.
    pub(crate) packs: Vec<Updated>,
    /// Whether `hydor.lock` changed.
    pub(crate) lock_changed: bool,
}

/// Version of a pack before and after.
#[derive(Debug)]
pub(crate) struct Updated {
    pub(crate) name: Name,
    pub(crate) source: String,
    pub(crate) before: Option<CommitId>,
    pub(crate) after: Option<CommitId>,
    pub(crate) has_changes: bool,
}

/// Updates one pack of the project, or all of them.
pub(crate) fn run(place: &Place, pack: Option<&str>) -> Outcome<Report> {
    let mut sources = Sources::default();
    let mut outcome = match locked(place, pack, &mut sources) {
        Ok(report) => Outcome::finished(report, Vec::new(), Exit::Success),
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(place: &Place, pack: Option<&str>, sources: &mut Sources) -> Result<Report, Diagnostics> {
    let manifest = read_manifest(place, sources)?.value;
    if let Some(pack) = pack
        && !manifest.sources.keys().any(|name| name.as_str() == pack)
    {
        return Err(unknown_pack(pack, &manifest).into());
    }
    let guard = ProjectLock::acquire(&place.root)?;
    let result = update(place, &manifest, pack, sources);
    guard.release(&place.root);
    result
}

fn update(
    place: &Place,
    manifest: &Manifest,
    pack: Option<&str>,
    sources: &mut Sources,
) -> Result<Report, Diagnostics> {
    let old = read_lock(&place.root, sources)?;
    let mut lock = match pack {
        Some(_) => old.clone().unwrap_or_default(),
        None => Lock::default(),
    };
    let mut findings = Findings::default();
    let mut packs = Vec::new();
    let git = system_git(place);
    for (name, source) in &manifest.sources {
        if pack.is_some_and(|pack| pack != name.as_str()) {
            continue;
        }
        let Some((_, new)) = findings.keep_all(read_source(place, &git, name, source, None)) else {
            continue;
        };
        let before = old.as_ref().and_then(|old| old.packs.get(name));
        packs.push(Updated {
            name: name.clone(),
            source: new.source.clone(),
            before: before.and_then(|before| before.commit.clone()),
            after: new.commit.clone(),
            has_changes: before != Some(&new),
        });
        lock.packs.insert(name.clone(), new);
    }
    findings.into_result(Some(()))?;
    let lock_changed = old.as_ref() != Some(&lock);
    if lock_changed {
        write_lock(&place.root, &lock.to_toml())?;
    }
    Ok(Report {
        packs,
        lock_changed,
    })
}

fn unknown_pack(pack: &str, manifest: &Manifest) -> Diagnostic {
    let names = manifest.sources.keys();
    let names: Vec<String> = names.map(|name| format!("`{name}`")).collect();
    Diagnostic::error(
        UNKNOWN_PACK,
        format!("el pack `{pack}` no está en `[sources]`"),
        format!("los que hay: {}", names.join(", ")),
    )
}
