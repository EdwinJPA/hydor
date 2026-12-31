//! `hydor plan`: what would change, without writing anything.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use hydor_core::diagnostic::{Checked, Diagnostic, Diagnostics, Findings};
use hydor_core::document::SourceText;
use hydor_core::id::{Name, ResourceId};
use hydor_core::ir::Ir;
use hydor_core::manifest::{self, Manifest, Source, TargetOptions, parse_manifest};
use hydor_core::pack::{Limits, PackTree, parse_pack};
use hydor_core::reconcile::{Plan, TargetPlan, reconcile};
use hydor_core::select::assemble;
use hydor_core::target::{DesiredState, Target};
use hydor_fs::observe::observe;
use hydor_source::path::read_path_pack;
use hydor_target_claude::ClaudeTarget;

use super::{Exit, Outcome};
use crate::NEEDS_TRUST;

const MANIFEST_FILE: &str = "hydor.toml";
const TARGETS: &[&dyn Target] = &[&ClaudeTarget];

/// A plan with what the user needs to understand it.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) plan: Plan,
    pub(crate) descriptions: BTreeMap<ResourceId, String>,
}

/// Text of the files read so far, for diagnostics.
#[derive(Default)]
struct Sources {
    manifest: Option<SourceText>,
    packs: Vec<PackTree>,
}

impl Sources {
    fn texts(&self, diagnostics: &[Diagnostic]) -> BTreeMap<String, String> {
        let files = diagnostics.iter().filter_map(|found| {
            let file = &found.location.as_ref()?.file;
            let manifest = self.manifest.as_ref().filter(|source| source.file == *file);
            let text = match manifest {
                Some(source) => source.text.as_str(),
                None => self.packs.iter().find_map(|pack| pack.source(file))?,
            };
            Some((file.clone(), text.to_owned()))
        });
        files.collect()
    }
}

/// Plans the project in a folder.
pub(crate) fn run(project: &Path, check: bool) -> Outcome<Report> {
    let mut sources = Sources::default();
    let mut outcome = match plan(project, &mut sources) {
        Ok(checked) => finish(checked, check),
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn finish(checked: Checked<Report>, check: bool) -> Outcome<Report> {
    let Checked {
        value: report,
        notes: mut diagnostics,
    } = checked;
    let blockers = report.plan.targets.iter().flat_map(|plan| &plan.blockers);
    let blockers: Vec<Diagnostic> = blockers.map(|blocker| blocker.diagnostic()).collect();
    let exit = if !blockers.is_empty() {
        Exit::Blocked
    } else if check && report.plan.has_changes(false) {
        Exit::Changes
    } else {
        Exit::Success
    };
    diagnostics.extend(blockers);
    Outcome {
        data: Some(report),
        diagnostics,
        sources: BTreeMap::new(),
        exit,
    }
}

fn plan(project: &Path, sources: &mut Sources) -> Result<Checked<Report>, Diagnostics> {
    let mut findings = Findings::default();
    let manifest = sources.manifest.insert(read_manifest(project)?);
    let known = TARGETS.iter().map(|target| target.id());
    let manifest = parse_manifest(manifest, &known.collect::<BTreeSet<_>>())?;
    let manifest = keep(&mut findings, manifest);

    let ir = keep(&mut findings, read_packs(project, &manifest, sources)?);
    let mut targets = Vec::new();
    for id in &manifest.targets {
        for target in TARGETS.iter().filter(|target| target.id() == *id) {
            let desired = render(*target, &ir, &manifest)?;
            let desired = keep(&mut findings, desired);
            targets.push(plan_target(project, *target, &desired)?);
        }
    }
    let descriptions = ir.skills.into_iter().filter_map(|skill| {
        let description = skill.meta.description?;
        Some((skill.meta.id, description))
    });
    let descriptions = descriptions.collect();
    findings.into_result(Some(Report {
        plan: Plan { targets },
        descriptions,
    }))
}

fn keep<T>(findings: &mut Findings, checked: Checked<T>) -> T {
    checked
        .notes
        .into_iter()
        .for_each(|note| findings.push(note));
    checked.value
}

fn read_manifest(project: &Path) -> Result<SourceText, Diagnostic> {
    let bytes = fs::read(project.join(MANIFEST_FILE)).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => Diagnostic::error(
            manifest::NOT_FOUND,
            format!("no hay `{MANIFEST_FILE}` en `{}`", project.display()),
            "créalo o indica la raíz del proyecto con `--project <ruta>`",
        ),
        _ => Diagnostic::error(
            hydor_fs::observe::IO,
            format!("no se puede leer `{MANIFEST_FILE}`: {error}"),
            "comprueba sus permisos",
        ),
    })?;
    let text = String::from_utf8(bytes).map_err(|_| {
        Diagnostic::error(
            manifest::INVALID_TOML,
            format!("`{MANIFEST_FILE}` no es UTF-8"),
            "guárdalo con codificación UTF-8",
        )
    })?;
    Ok(SourceText {
        file: MANIFEST_FILE.to_owned(),
        text: text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned(),
    })
}

fn read_packs(
    project: &Path,
    manifest: &Manifest,
    sources: &mut Sources,
) -> Result<Checked<Ir>, Diagnostics> {
    let mut findings = Findings::default();
    let mut packs = Vec::new();
    for (name, source) in &manifest.sources {
        match read_source(project, name, source) {
            Ok(tree) => {
                packs.extend(findings.absorb(parse_pack(name, &tree)));
                sources.packs.push(tree);
            }
            Err(errors) => {
                findings.absorb::<()>(Err(errors));
            }
        }
    }
    findings.into_result(Some(assemble(packs)))
}

fn read_source(project: &Path, name: &Name, source: &Source) -> Result<PackTree, Diagnostics> {
    let Source::Path { path, location } = source;
    let folder = project.join(path);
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
    project: &Path,
    target: &dyn Target,
    desired: &DesiredState,
) -> Result<TargetPlan, Diagnostics> {
    let destinations = desired.artifacts().iter().map(|artifact| &artifact.path);
    let observed = observe(project, destinations)?;
    Ok(reconcile(target.id(), desired, &observed))
}
