//! Everything that a command needs to know about a project, read without changing it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

use hydor_core::diagnostic::{Checked, Diagnostic, Diagnostics, Findings, Location};
use hydor_core::document::SourceText;
use hydor_core::id::{Name, RelPath, ResourceId};
use hydor_core::ir::Ir;
use hydor_core::lock::{Lock, LockedPack};
use hydor_core::manifest::{self, Manifest, Source, TargetOptions, parse_manifest};
use hydor_core::pack::{self, Limits, PackInfo, PackTree, parse_pack};
use hydor_core::reconcile::{Current, Force, Mode, Plan, TargetPlan, reconcile};
use hydor_core::select::assemble;
use hydor_core::state::{Recovered, State, TargetState};
use hydor_core::target::{DesiredState, Target};
use hydor_fs::observe::{existing_folders, observe};
use hydor_fs::store::{LOCK_FILE, STATE_FILE, read};
use hydor_source::path::read_path_pack;
use hydor_target_claude::ClaudeTarget;
use tracing::info;

use crate::NEEDS_TRUST;

const MANIFEST_FILE: &str = "hydor.toml";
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
    /// What Hydor registered, after recovering from an interrupted run.
    pub(crate) state: State,
    /// Temporary files of an interrupted run.
    pub(crate) temps: Vec<RelPath>,
    /// Whether this copy of the project has been synchronized before.
    pub(crate) has_state: bool,
    pub(crate) lock: Lock,
    pub(crate) lock_changed: bool,
}

/// Pack of a project.
#[derive(Debug)]
pub(crate) struct Pack {
    pub(crate) source: String,
    pub(crate) info: PackInfo,
}

/// Text of the files read so far, for diagnostics.
#[derive(Default)]
pub(crate) struct Sources {
    texts: Vec<SourceText>,
    packs: Vec<PackTree>,
}

impl Sources {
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

    /// Errors of the destinations that stop the plan.
    pub(crate) fn blockers(&self) -> Vec<Diagnostic> {
        let blockers = self.plan.targets.iter().flat_map(|plan| &plan.blockers);
        blockers.map(|blocker| blocker.diagnostic()).collect()
    }
}

/// Reads the manifest of a project.
pub(crate) fn read_manifest(
    root: &Path,
    sources: &mut Sources,
) -> Result<Checked<Manifest>, Diagnostics> {
    let bytes = read(root, MANIFEST_FILE)?.ok_or_else(|| {
        Diagnostic::error(
            manifest::NOT_FOUND,
            format!("no hay `{MANIFEST_FILE}` en `{}`", root.display()),
            "créalo o indica la raíz del proyecto con `--project <ruta>`",
        )
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Diagnostic::error(
            manifest::INVALID_TOML,
            format!("`{MANIFEST_FILE}` no es UTF-8"),
            "guárdalo con codificación UTF-8",
        )
    })?;
    let source = SourceText {
        file: MANIFEST_FILE.to_owned(),
        text: text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned(),
    };
    let known = TARGETS.iter().map(|target| target.id());
    let manifest = parse_manifest(&source, &known.collect::<BTreeSet<_>>());
    sources.texts.push(source);
    manifest
}

/// Plan that removes everything that Hydor generated, or nothing if there is no state.
pub(crate) fn prepare_clean(
    root: &Path,
    force: &Force,
    sources: &mut Sources,
) -> Result<Option<(Plan, Recovered)>, Diagnostics> {
    let (recovered, has_state) = read_state(root, sources)?;
    if !has_state {
        return Ok(None);
    }
    let mut targets = Vec::new();
    for target in TARGETS {
        let nothing = DesiredState::new("", Vec::new(), BTreeMap::new())?;
        let plan = plan_target(root, *target, &nothing, &recovered, Mode::Clean, force)?;
        targets.push(plan);
    }
    Ok(Some((Plan { targets }, recovered)))
}

/// Reads everything else and compares it.
pub(crate) fn prepare(
    root: &Path,
    manifest: Checked<Manifest>,
    force: &Force,
    sources: &mut Sources,
) -> Result<Checked<Project>, Diagnostics> {
    let mut findings = Findings::default();
    let manifest = keep(&mut findings, manifest);
    let old_lock = read_lock(root, sources)?;
    let (recovered, has_state) = read_state(root, sources)?;

    let start = Instant::now();
    let read = keep(&mut findings, read_packs(root, &manifest, sources)?);
    log(start, "packs");

    let start = Instant::now();
    let mut targets = Vec::new();
    for id in &manifest.targets {
        for target in TARGETS.iter().filter(|target| target.id() == *id) {
            let desired = keep(&mut findings, render(*target, &read.ir, &manifest)?);
            let plan = plan_target(root, *target, &desired, &recovered, Mode::Sync, force)?;
            plan.notes
                .iter()
                .for_each(|note| findings.push(note.clone()));
            targets.push(plan);
        }
    }
    log(start, "plan");

    let resources = read.ir.metas();
    let resources = resources.map(|meta| (meta.id.clone(), meta.description.clone()));
    findings.into_result(Some(Project {
        plan: Plan { targets },
        packs: read.packs,
        resources: resources.collect(),
        state: recovered.state,
        temps: recovered.temps,
        has_state,
        lock_changed: old_lock.as_ref() != Some(&read.lock),
        lock: read.lock,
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

fn read_text(root: &Path, file: &str) -> Result<Option<SourceText>, Diagnostic> {
    let bytes = read(root, file)?;
    Ok(bytes.map(|bytes| SourceText {
        file: file.to_owned(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }))
}

fn read_lock(root: &Path, sources: &mut Sources) -> Result<Option<Lock>, Diagnostics> {
    let Some(source) = read_text(root, LOCK_FILE)? else {
        return Ok(None);
    };
    let lock = Lock::parse(&source);
    sources.texts.push(source);
    lock.map(Some)
}

fn read_state(root: &Path, sources: &mut Sources) -> Result<(Recovered, bool), Diagnostics> {
    let Some(source) = read_text(root, STATE_FILE)? else {
        let state = State::default();
        let temps = Vec::new();
        return Ok((Recovered { state, temps }, false));
    };
    let state = State::parse(&source, TARGETS);
    sources.texts.push(source);
    let state = state?;
    let observed = observe(root, state.pending_paths())?;
    let folders = state.pending.iter().flat_map(|journal| &journal.dirs);
    let folders = existing_folders(root, folders)?;
    if state.pending.is_some() {
        info!("se recupera un sync que no terminó");
    }
    Ok((state.recover(&observed, &folders), true))
}

struct ReadPacks {
    ir: Ir,
    packs: BTreeMap<Name, Pack>,
    lock: Lock,
}

fn read_packs(
    root: &Path,
    manifest: &Manifest,
    sources: &mut Sources,
) -> Result<Checked<ReadPacks>, Diagnostics> {
    let mut findings = Findings::default();
    let mut parsed = Vec::new();
    let mut packs = BTreeMap::new();
    let mut lock = Lock::default();
    for (name, source) in &manifest.sources {
        let Source::Path { path, location } = source;
        let label = format!("path+{path}");
        match read_source(root, name, source) {
            Ok(tree) => {
                let size: u64 = sources.packs.iter().map(PackTree::size).sum();
                if size + tree.size() > MAX_PROJECT_BYTES {
                    findings.push(
                        Diagnostic::error(
                            pack::LIMIT_EXCEEDED,
                            "los packs del proyecto ocupan más de 200 MiB en total",
                            "quita fuentes o saca de los packs lo que no sea un recurso",
                        )
                        .at(location.clone()),
                    );
                    break;
                }
                if let Some(pack) = findings.absorb(parse_pack(name, &tree)) {
                    let info = pack.info.clone();
                    let entry = Pack {
                        source: label.clone(),
                        info,
                    };
                    packs.insert(name.clone(), entry);
                    parsed.push(pack);
                }
                let locked = LockedPack {
                    source: label,
                    hash: tree.hash(),
                };
                lock.packs.insert(name.clone(), locked);
                sources.packs.push(tree);
            }
            Err(errors) => {
                findings.absorb::<()>(Err(errors));
            }
        }
    }
    let ir = findings.absorb(assemble(parsed));
    findings.into_result(ir.map(|ir| ReadPacks { ir, packs, lock }))
}

fn read_source(root: &Path, name: &Name, source: &Source) -> Result<PackTree, Diagnostics> {
    let Source::Path { path, location } = source;
    let folder = root.join(path);
    if !folder.is_dir() {
        let error = Diagnostic::error(
            manifest::PATH_NOT_FOUND,
            format!("la carpeta `{path}` del pack `{name}` no existe"),
            "corrige la ruta; es relativa a `hydor.toml`",
        );
        return Err(error.at(location.clone()).into());
    }
    read_path_pack(&folder, path, &Limits::DEFAULT)
}

fn render(
    target: &dyn Target,
    ir: &Ir,
    manifest: &Manifest,
) -> Result<Checked<DesiredState>, Diagnostics> {
    let defaults = TargetOptions::new();
    let options = manifest.options.get(&target.id()).unwrap_or(&defaults);
    let mut findings = Findings::default();
    let desired = findings.absorb(target.render(ir, options));
    for (resource, grants) in desired.iter().flat_map(DesiredState::grants) {
        for grant in grants {
            findings.push(
                Diagnostic::error(
                    NEEDS_TRUST,
                    format!("`{resource}` necesita permiso para: {}", grant.detail),
                    "esta versión todavía no puede pedir permisos; quítalo del pack",
                )
                .with_resource(resource.clone())
                .at(grant.location.clone()),
            );
        }
    }
    findings.into_result(desired)
}

fn plan_target(
    root: &Path,
    target: &dyn Target,
    desired: &DesiredState,
    recovered: &Recovered,
    mode: Mode,
    force: &Force,
) -> Result<TargetPlan, Diagnostics> {
    let nothing = TargetState::default();
    let known = recovered.state.targets.get(target.id().as_str());
    let known = &known.unwrap_or(&nothing).files;
    let wanted = desired.artifacts().iter().map(|artifact| &artifact.path);
    let observed = observe(root, wanted.chain(known.keys()))?;
    let current = Current {
        records: known,
        folders: &recovered.state.created.dirs,
        temps: &recovered.temps,
        observed: &observed,
        mode,
        force,
    };
    Ok(reconcile(target.id(), desired, current))
}
