//! `hydor sync`: applies the plan and registers what it generated.

use std::path::Path;

use hydor_core::diagnostic::{Checked, Diagnostic, Diagnostics, Findings};
use hydor_core::id::RelPath;
use hydor_core::reconcile::{Force, PLAN_CHANGED};
use hydor_fs::apply::{Job, Stop, apply};
use hydor_fs::store::ProjectLock;

use super::project::{Project, Sources, prepare, read_manifest};
use super::{Exit, Outcome};
use crate::UNKNOWN_DESTINATION;

/// What a `sync` did.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) project: Project,
    /// Whether everything was applied.
    pub(crate) applied: bool,
    /// Position of the operation that failed.
    pub(crate) failed_at: Option<usize>,
}

/// Synchronizes the project in a folder.
pub(crate) fn run(
    root: &Path,
    expected_plan: Option<&str>,
    force: &[Option<String>],
) -> Outcome<Report> {
    let mut sources = Sources::default();
    let mut outcome = match locked(root, expected_plan, force, &mut sources) {
        Ok(outcome) => outcome,
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(
    root: &Path,
    expected_plan: Option<&str>,
    force: &[Option<String>],
    sources: &mut Sources,
) -> Result<Outcome<Report>, Diagnostics> {
    let force = read_force(force)?;
    let manifest = read_manifest(root, sources)?;
    let lock = ProjectLock::acquire(root)?;
    let result = prepare(root, manifest, &force, sources).and_then(|project| {
        check_force(&force, &project.value)?;
        Ok(finish(root, expected_plan, project))
    });
    lock.release(root);
    result
}

fn finish(root: &Path, expected_plan: Option<&str>, checked: Checked<Project>) -> Outcome<Report> {
    let Checked {
        value: project,
        notes: mut diagnostics,
    } = checked;
    let mut report = Report {
        project,
        applied: false,
        failed_at: None,
    };
    let project = &report.project;
    let blockers = project.blockers();
    if !blockers.is_empty() {
        diagnostics.extend(blockers);
        return Outcome::finished(report, diagnostics, Exit::Blocked);
    }
    let hash = project.plan.hash().to_string();
    if expected_plan.is_some_and(|expected| expected != hash) {
        diagnostics.push(Diagnostic::error(
            PLAN_CHANGED,
            "el plan ya no es el que revisaste",
            "ejecuta `hydor plan` y revisa los cambios",
        ));
        return Outcome::finished(report, diagnostics, Exit::Blocked);
    }
    let job = Job {
        root,
        plan: &project.plan,
        state: &project.state,
        temps: &project.temps,
        lock: Some(&project.lock.to_toml()),
    };
    let exit = match apply(job) {
        Ok(()) | Err(Stop::Interrupted) => Exit::Success,
        Err(Stop::Failed { path, error }) => {
            let changes = project.plan.targets.iter().flat_map(|plan| &plan.changes);
            let mut operations = changes.flat_map(|change| &change.operations);
            report.failed_at =
                operations.position(|operation| Some(operation.path()) == path.as_ref());
            let exit = Exit::of_failure(error.code);
            diagnostics.push(*error);
            exit
        }
    };
    report.applied = exit == Exit::Success;
    Outcome::finished(report, diagnostics, exit)
}

fn unknown_destination(text: &str) -> Diagnostic {
    Diagnostic::error(
        UNKNOWN_DESTINATION,
        format!("`{text}` no es un destino de este proyecto"),
        "copia la ruta que muestra `hydor plan`",
    )
}

/// Reads the values of `--force`. Without one it covers everything that Hydor manages.
fn read_force(values: &[Option<String>]) -> Result<Force, Diagnostics> {
    let mut force = Force::default();
    let mut findings = Findings::default();
    for value in values {
        let Some(text) = value else {
            force.managed = true;
            continue;
        };
        let portable = if cfg!(windows) {
            text.replace('\\', "/")
        } else {
            text.clone()
        };
        let path = RelPath::parse(&portable).map_err(|_| unknown_destination(text));
        force.destinations.extend(findings.keep(path));
    }
    findings
        .into_result(Some(force))
        .map(|checked| checked.value)
}

/// A destination that the plan does not know is almost always a typo.
fn check_force(force: &Force, project: &Project) -> Result<(), Diagnostics> {
    let mut findings = Findings::default();
    for path in &force.destinations {
        let is_known = project.plan.targets.iter().any(|plan| {
            let records = project.state.targets.get(plan.target.as_str());
            plan.records.contains_key(path)
                || plan.blockers.iter().any(|blocker| blocker.path == *path)
                || records.is_some_and(|state| state.files.contains_key(path))
        });
        if !is_known {
            findings.push(unknown_destination(path.as_str()));
        }
    }
    findings.into_result(Some(())).map(|checked| checked.value)
}
