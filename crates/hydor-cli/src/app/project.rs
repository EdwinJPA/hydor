//! Everything that a command needs to know about a project, read without changing it.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Instant;

use hydor_core::blocks::{BlockPlan, Blocks};
use hydor_core::diagnostic::{Checked, Diagnostic, Diagnostics, Findings, Location};
use hydor_core::document::SourceText;
use hydor_core::git::{CommitId, GitUrl};
use hydor_core::id::{Name, RelPath, ResourceId};
use hydor_core::ir::Ir;
use hydor_core::lock::{Lock, LockedPack};
use hydor_core::manifest::{self, Layers, Manifest, Source, TargetOptions, load_manifest};
use hydor_core::pack::{self, Limits, PackInfo, PackTree, parse_pack};
use hydor_core::reconcile::{Current, Force, Mode, Plan, TargetPlan, reconcile};
use hydor_core::select::{Selection, assemble};
use hydor_core::state::{Recovered, State, TargetState};
use hydor_core::target::{DesiredState, Target, Visibility};
use hydor_core::trust::Approvals;
use hydor_fs::approvals::ApprovalStore;
use hydor_fs::blocks::read_blocks;
use hydor_fs::git_layout::{GitLayout, git_layout};
use hydor_fs::observe::{IO, existing_folders, observe, observe_json};
use hydor_fs::store::{LOCK_FILE, STATE_FILE, read};
use hydor_source::cache::Cache;
use hydor_source::git::SystemGit;
use hydor_source::path::read_path_pack;
use hydor_source::resolve::{self, GitSource};
use hydor_target_claude::ClaudeTarget;
use tracing::info;

use super::Place;
use crate::INVALID_DATA_FOLDER;

pub(crate) use hydor_fs::store::MANIFEST_FILE;

/// What a person changes only in this copy of the project.
const LOCAL_FILE: &str = "hydor.local.toml";
/// What a person changes in every project, in the folder with their configuration.
const USER_FILE: &str = "config.toml";
/// Most bytes of all the packs of a project, which are read into memory.
const MAX_PROJECT_BYTES: u64 = 200 * 1024 * 1024;
const TARGETS: &[&dyn Target] = &[&ClaudeTarget];

/// What a command would do, with what the user needs to understand it.
#[derive(Debug)]
pub(crate) struct Project {
    pub(crate) plan: Plan,
    /// Packs, sorted by name.
    pub(crate) packs: BTreeMap<Name, Pack>,
    /// Description of every resource.
    pub(crate) resources: BTreeMap<ResourceId, Option<String>>,
    /// Description of every resource that the profile leaves out.
    pub(crate) excluded: BTreeMap<ResourceId, Option<String>>,
    /// Profile in use, if there is one.
    pub(crate) profile: Option<String>,
    /// What Hydor registered, after recovering from an interrupted run.
    pub(crate) state: State,
    /// Temporary files of an interrupted run.
    pub(crate) temps: Vec<RelPath>,
    /// Whether this copy of the project has been synchronized before.
    pub(crate) has_state: bool,
    pub(crate) lock: Lock,
    pub(crate) lock_changed: bool,
    /// Where the approvals of the user are.
    pub(crate) approvals: ApprovalStore,
    /// Repository that holds the project, if there is one.
    pub(crate) git: Option<GitLayout>,
}

/// Everything needed to clean a project.
pub(crate) struct Cleaning {
    pub(crate) plan: Plan,
    pub(crate) recovered: Recovered,
    pub(crate) approvals: ApprovalStore,
    pub(crate) git: Option<GitLayout>,
}

/// Pack of a project.
#[derive(Debug)]
pub(crate) struct Pack {
    pub(crate) source: String,
    pub(crate) commit: Option<CommitId>,
    pub(crate) info: PackInfo,
}

/// Text of the files read so far, for diagnostics.
#[derive(Default)]
pub(crate) struct Sources {
    texts: Vec<SourceText>,
    packs: Vec<PackTree>,
}

impl Sources {
    /// Keeps a pack whose files the diagnostics could name.
    pub(crate) fn keep_pack(&mut self, pack: PackTree) {
        self.packs.push(pack);
    }

    /// Text of the files that some diagnostics point to.
    pub(crate) fn texts(&self, diagnostics: &[Diagnostic]) -> BTreeMap<String, String> {
        let mut texts = BTreeMap::new();
        for found in diagnostics {
            let Some(Location { file, .. }) = &found.location else {
                continue;
            };
            if texts.contains_key(file) {
                continue;
            }
            let own = self.texts.iter().find(|source| source.file == *file);
            let text = match own {
                Some(source) => Some(source.text.as_str()),
                None => self.packs.iter().find_map(|pack| pack.source(file)),
            };
            if let Some(text) = text {
                texts.insert(file.clone(), text.to_owned());
            }
        }
        texts
    }
}

impl Project {
    /// Whether applying the plan would change something that `plan --check` reports.
    pub(crate) fn has_changes(&self) -> bool {
        self.lock_changed || self.plan.has_changes(self.has_state)
    }
}

/// Reads the manifest of a project, with what the user changes of it.
pub(crate) fn read_manifest(
    place: &Place,
    sources: &mut Sources,
) -> Result<Checked<Manifest>, Diagnostics> {
    let root = &place.root;
    let project = read(root, MANIFEST_FILE)?.ok_or_else(|| {
        Diagnostic::error(
            manifest::NOT_FOUND,
            format!("no hay `{MANIFEST_FILE}` en `{}`", root.display()),
            "créalo con `hydor init` o indica la raíz del proyecto con `--project <ruta>`",
        )
    })?;
    let local = read(root, LOCAL_FILE)?;
    let layers = Layers {
        user: read_user_layer(place)?,
        project: as_text(MANIFEST_FILE, project)?,
        local: local.map(|bytes| as_text(LOCAL_FILE, bytes)).transpose()?,
    };
    let known = TARGETS.iter().map(|target| target.id());
    let manifest = load_manifest(&layers, &known.collect::<BTreeSet<_>>());
    let personal = [layers.user, layers.local].into_iter().flatten();
    for layer in personal {
        info!("se usa también `{}`", layer.file);
        sources.texts.push(layer);
    }
    sources.texts.push(layers.project);
    manifest
}

/// Reads what the user configures for every project. It can be a link: it is their own file.
fn read_user_layer(place: &Place) -> Result<Option<SourceText>, Diagnostic> {
    if place.config.is_none() {
        return Ok(None);
    }
    let file = own_folder(place.config.as_ref(), "HYDOR_CONFIG_DIR")?.join(USER_FILE);
    let shown = file.to_string_lossy().replace('\\', "/");
    match std::fs::read(&file) {
        Ok(bytes) => as_text(&shown, bytes).map(Some),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Diagnostic::error(
            IO,
            format!("no se puede leer `{shown}`: {error}"),
            "comprueba sus permisos",
        )),
    }
}

fn as_text(file: &str, bytes: Vec<u8>) -> Result<SourceText, Diagnostic> {
    let text = String::from_utf8(bytes).map_err(|_| {
        Diagnostic::error(
            manifest::INVALID_TOML,
            format!("`{file}` no es UTF-8"),
            "guárdalo con codificación UTF-8",
        )
    })?;
    Ok(SourceText {
        file: file.to_owned(),
        text: text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned(),
    })
}

/// Plan that removes everything that Hydor generated, or nothing if there is no state.
pub(crate) fn prepare_clean(
    place: &Place,
    force: &Force,
    sources: &mut Sources,
) -> Result<Option<Cleaning>, Diagnostics> {
    let root = &place.root;
    let git = git_layout(root);
    let (recovered, has_state) = read_state(root, git.as_ref(), sources)?;
    if !has_state {
        return Ok(None);
    }
    let mut targets = Vec::new();
    for target in TARGETS {
        let nothing = DesiredState::new("", Vec::new(), BTreeMap::new())?;
        let options = (Mode::Clean, force);
        let nobody = Approvals::default();
        let plan = plan_target(root, *target, &nothing, &recovered, options, &nobody)?;
        targets.push(plan);
    }
    let blocks = plan_blocks(root, git.as_ref(), &[], &targets, &recovered);
    Ok(Some(Cleaning {
        plan: Plan { targets, blocks },
        recovered,
        approvals: approval_store(place)?,
        git,
    }))
}

/// Reads everything else and compares it.
pub(crate) fn prepare(
    place: &Place,
    manifest: Checked<Manifest>,
    force: &Force,
    sources: &mut Sources,
) -> Result<Checked<Project>, Diagnostics> {
    let root = &place.root;
    let mut findings = Findings::default();
    let mut manifest = keep(&mut findings, manifest);
    if let Some(profile) = &place.profile {
        manifest.use_profile(profile)?;
    }
    let old_lock = read_lock(root, sources)?;
    let git = git_layout(root);
    let (recovered, has_state) = read_state(root, git.as_ref(), sources)?;
    let store = approval_store(place)?;
    let approved = store.read()?;

    let start = Instant::now();
    let read = keep(
        &mut findings,
        read_packs(
            place,
            &manifest,
            old_lock.as_ref(),
            MAX_PROJECT_BYTES,
            sources,
        )?,
    );
    log(start, "packs");

    let start = Instant::now();
    let mut targets = Vec::new();
    let mut states = Vec::new();
    for id in &manifest.targets {
        for target in TARGETS.iter().filter(|target| target.id() == *id) {
            let desired = keep(
                &mut findings,
                render(*target, &read.selection.ir, &manifest)?,
            );
            let options = (Mode::Sync, force);
            let plan = plan_target(root, *target, &desired, &recovered, options, &approved)?;
            targets.push(plan);
            states.push(desired);
        }
    }
    let blocks = plan_blocks(root, git.as_ref(), &states, &targets, &recovered);
    let plan = Plan { targets, blocks };
    plan.notes().for_each(|note| findings.push(note.clone()));
    log(start, "plan");
    let missing = plan.requests().count();
    let needed = plan.approvals().len();
    info!(
        "aprobaciones: {} vigentes, {missing} pendientes",
        needed.saturating_sub(missing)
    );

    let resources = read.selection.ir.metas();
    let resources = resources.map(|meta| (meta.id.clone(), meta.description.clone()));
    findings.into_result(Some(Project {
        plan,
        packs: read.packs,
        resources: resources.collect(),
        excluded: read.selection.excluded,
        profile: manifest.active,
        state: recovered.state,
        temps: recovered.temps,
        has_state,
        lock_changed: old_lock.as_ref() != Some(&read.lock),
        lock: read.lock,
        approvals: store,
        git,
    }))
}

fn log(start: Instant, stage: &str) {
    info!("{stage}: {} ms", start.elapsed().as_millis());
}

fn keep<T>(findings: &mut Findings, checked: Checked<T>) -> T {
    checked
        .notes
        .into_iter()
        .for_each(|note| findings.push(note));
    checked.value
}

/// Reads a file of the project as text, if it exists.
pub(crate) fn read_text(root: &Path, file: &str) -> Result<Option<SourceText>, Diagnostic> {
    let bytes = read(root, file)?;
    Ok(bytes.map(|bytes| SourceText {
        file: file.to_owned(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }))
}

/// Reads `hydor.lock`, if it exists.
pub(crate) fn read_lock(root: &Path, sources: &mut Sources) -> Result<Option<Lock>, Diagnostics> {
    let Some(source) = read_text(root, LOCK_FILE)? else {
        return Ok(None);
    };
    let lock = Lock::parse(&source);
    sources.texts.push(source);
    lock.map(Some)
}

fn read_state(
    root: &Path,
    git: Option<&GitLayout>,
    sources: &mut Sources,
) -> Result<(Recovered, bool), Diagnostics> {
    let Some(source) = read_text(root, STATE_FILE)? else {
        let state = State::default();
        let temps = Vec::new();
        return Ok((Recovered { state, temps }, false));
    };
    let state = State::parse(&source, TARGETS);
    sources.texts.push(source);
    let state = state?;
    let mut observed = observe(root, state.pending_paths())?;
    observe_json(root, &mut observed, state.pending_places())?;
    let folders = state.pending.iter().flat_map(|journal| &journal.dirs);
    let folders = existing_folders(root, folders)?;
    if state.pending.is_some() {
        let texts = read_blocks(root, git).into_iter();
        observed.blocks = texts
            .filter_map(|(file, text)| Some((file, text.ok()??)))
            .collect();
        info!("se recupera un sync que no terminó");
    }
    Ok((state.recover(&observed, &folders), true))
}

struct ReadPacks {
    selection: Selection,
    packs: BTreeMap<Name, Pack>,
    lock: Lock,
}

fn read_packs(
    place: &Place,
    manifest: &Manifest,
    old_lock: Option<&Lock>,
    max_bytes: u64,
    sources: &mut Sources,
) -> Result<Checked<ReadPacks>, Diagnostics> {
    let mut findings = Findings::default();
    let mut parsed = Vec::new();
    let mut packs = BTreeMap::new();
    let mut lock = Lock::default();
    for (name, source) in &manifest.sources {
        let locked = old_lock.and_then(|lock| lock.packs.get(name));
        let locked = locked.filter(|locked| locked.source == source.label());
        match read_source(place, name, source, locked) {
            Ok((tree, locked)) => {
                let size: u64 = sources.packs.iter().map(PackTree::size).sum();
                if size + tree.size() > max_bytes {
                    findings.push(
                        Diagnostic::error(
                            pack::LIMIT_EXCEEDED,
                            "los packs del proyecto ocupan más de 200 MiB en total",
                            "quita fuentes o saca de los packs lo que no sea un recurso",
                        )
                        .at(source.location().clone()),
                    );
                    break;
                }
                if let Some(pack) = findings.absorb(parse_pack(name, &tree)) {
                    let info = pack.info.clone();
                    let entry = Pack {
                        source: locked.source.clone(),
                        commit: locked.commit.clone(),
                        info,
                    };
                    packs.insert(name.clone(), entry);
                    parsed.push(pack);
                }
                lock.packs.insert(name.clone(), locked);
                sources.packs.push(tree);
            }
            Err(errors) => {
                findings.absorb::<()>(Err(errors));
            }
        }
    }
    let selection = findings.absorb(assemble(parsed, manifest.profile()));
    findings.into_result(selection.map(|selection| ReadPacks {
        selection,
        packs,
        lock,
    }))
}

/// Reads the pack of a source: a repository, in the version of the lock if there is one.
pub(crate) fn read_source(
    place: &Place,
    name: &Name,
    source: &Source,
    locked: Option<&LockedPack>,
) -> Result<(PackTree, LockedPack), Diagnostics> {
    let label = source.label();
    let path = match source {
        Source::Path { path, .. } => path,
        Source::Git {
            url,
            reference,
            subdir,
            location,
        } => {
            let source = GitSource {
                name,
                url,
                reference,
                subdir: subdir.as_ref(),
                label: &label,
                location,
            };
            let cache = Cache::new(own_folder(place.cache.as_ref(), "HYDOR_CACHE_DIR")?);
            return source.resolve(locked, &cache, &git(place));
        }
    };
    let folder = place.root.join(path);
    if !folder.is_dir() {
        let error = Diagnostic::error(
            manifest::PATH_NOT_FOUND,
            format!("la carpeta `{path}` del pack `{name}` no existe"),
            "corrige la ruta; es relativa a `hydor.toml`",
        );
        return Err(error.at(source.location().clone()).into());
    }
    let tree = read_path_pack(&folder, path, &Limits::DEFAULT)?;
    let locked = LockedPack {
        source: label,
        commit: None,
        hash: tree.hash(),
    };
    Ok((tree, locked))
}

/// Commit that a source names now, if it is a repository.
pub(crate) fn latest_commit(
    place: &Place,
    name: &Name,
    source: &Source,
) -> Result<Option<CommitId>, Diagnostic> {
    match source {
        Source::Path { .. } => Ok(None),
        Source::Git {
            url,
            reference,
            subdir,
            location,
        } => {
            let source = GitSource {
                name,
                url,
                reference,
                subdir: subdir.as_ref(),
                label: "",
                location,
            };
            let cache = Cache::new(own_folder(place.cache.as_ref(), "HYDOR_CACHE_DIR")?);
            source.latest(&cache, &git(place)).map(Some)
        }
    }
}

/// Tags to propose to somebody who does not know which version to use.
pub(crate) fn last_tags(place: &Place, url: &GitUrl) -> Vec<String> {
    let folder = own_folder(place.cache.as_ref(), "HYDOR_CACHE_DIR");
    folder.map_or_else(
        |_| Vec::new(),
        |folder| resolve::last_tags(url, &Cache::new(folder), &git(place)),
    )
}

/// `git` of the system. It only asks for passwords if there is somebody to answer.
fn git(place: &Place) -> SystemGit {
    let git = SystemGit::default();
    if place.has_person {
        git
    } else {
        git.with_variable("GIT_TERMINAL_PROMPT", "0")
    }
}

/// Folder of the user for Hydor, which can be chosen with a variable.
fn own_folder<'a>(folder: Option<&'a PathBuf>, variable: &str) -> Result<&'a Path, Diagnostic> {
    let folder = folder.filter(|folder| folder.is_absolute());
    folder.map(PathBuf::as_path).ok_or_else(|| {
        Diagnostic::error(
            INVALID_DATA_FOLDER,
            "no se sabe en qué carpeta tuya guardar los datos de Hydor",
            format!("pon en `{variable}` la ruta completa de una carpeta tuya"),
        )
    })
}

fn render(
    target: &dyn Target,
    ir: &Ir,
    manifest: &Manifest,
) -> Result<Checked<DesiredState>, Diagnostics> {
    let defaults = TargetOptions::new();
    let options = manifest.options.get(&target.id()).unwrap_or(&defaults);
    target.render(ir, options)
}

/// Finds the approvals of the user for a project.
fn approval_store(place: &Place) -> Result<ApprovalStore, Diagnostic> {
    let folder = own_folder(place.data.as_ref(), "HYDOR_DATA_DIR")?;
    ApprovalStore::new(folder, &place.root)
}

/// Plans what is hidden from git and what goes to new worktrees. `desired` is empty when cleaning.
fn plan_blocks(
    root: &Path,
    git: Option<&GitLayout>,
    desired: &[DesiredState],
    targets: &[TargetPlan],
    recovered: &Recovered,
) -> BlockPlan {
    let artifacts = desired.iter().flat_map(DesiredState::artifacts);
    let private = artifacts.filter(|artifact| artifact.visibility == Visibility::Private);
    let private = private.map(|artifact| (&artifact.resource, &artifact.path));
    let known = recovered.state.targets.values();
    let known = known.flat_map(|state| &state.files);
    let blocks = Blocks {
        repository: git.map(|git| &git.repository),
        private: &private.collect(),
        known: &known
            .map(|(path, record)| (&record.resource, path))
            .collect(),
        registered: &recovered.state.blocks,
        has_state: targets.iter().any(|plan| !plan.state.is_empty()),
    };
    blocks.plan(&read_blocks(root, git))
}

fn plan_target(
    root: &Path,
    target: &dyn Target,
    desired: &DesiredState,
    recovered: &Recovered,
    options: (Mode, &Force),
    approvals: &Approvals,
) -> Result<TargetPlan, Diagnostics> {
    let (mode, force) = options;
    let nothing = TargetState::default();
    let known = recovered.state.targets.get(target.id().as_str());
    let known = known.unwrap_or(&nothing);
    let wanted = desired.artifacts().iter();
    let paths = wanted.clone().map(|artifact| &artifact.path);
    let paths = paths.chain(known.files.keys());
    let paths = paths.chain(known.places().map(|(file, _)| file));
    let mut observed = observe(root, paths)?;
    let places = wanted.filter_map(|artifact| Some((&artifact.path, artifact.place()?)));
    observe_json(root, &mut observed, places.chain(known.places()))?;
    let current = Current {
        known,
        folders: &recovered.state.created.dirs,
        temps: &recovered.temps,
        observed: &observed,
        mode,
        force,
        approvals,
    };
    Ok(reconcile(target.id(), desired, current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::manifest::parse_manifest;
    use std::fs;

    #[test]
    fn all_packs_together_have_a_limit() {
        let folder = tempfile::tempdir().unwrap();
        let mut size = 0;
        for name in ["a", "b"] {
            let text = format!("schema_version = 1\n[pack]\nname = \"{name}\"\n");
            size += text.len() as u64;
            fs::create_dir(folder.path().join(name)).unwrap();
            fs::write(folder.path().join(name).join("hydor-pack.toml"), text).unwrap();
        }
        let source = SourceText {
            file: MANIFEST_FILE.to_owned(),
            text: "schema_version = 1\n[project]\ntargets = [\"claude\"]\n[sources]\na = { path = \"a\" }\nb = { path = \"b\" }\n".to_owned(),
        };
        let known = BTreeSet::from([ClaudeTarget.id()]);
        let manifest = parse_manifest(&source, &known).unwrap().value;
        let place = Place {
            root: folder.path().to_owned(),
            data: None,
            cache: None,
            config: None,
            has_person: false,
            profile: None,
        };
        let read = |max| read_packs(&place, &manifest, None, max, &mut Sources::default());
        assert!(read(size).is_ok());
        let Err(errors) = read(size - 1) else {
            unreachable!("it is over the limit")
        };
        assert_eq!(errors.as_slice()[0].code, pack::LIMIT_EXCEEDED);
    }
}
