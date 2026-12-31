//! `hydor sync`: applies the plan and registers what it generated.

use std::path::Path;

use hydor_core::diagnostic::{Checked, Diagnostic, Diagnostics, Findings};
use hydor_core::reconcile::{Destination, Force, PLAN_CHANGED, Plan};
use hydor_core::trust::TrustRequest;
use hydor_fs::apply::{Job, Stop, apply};
use hydor_fs::store::ProjectLock;

use super::project::{Project, Sources, prepare, read_manifest};
use super::{Exit, Outcome, Place};
use crate::{UNKNOWN_DESTINATION, UNKNOWN_RESOURCE};

/// What a `sync` did.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) project: Project,
    /// Whether everything was applied.
    pub(crate) applied: bool,
    /// Position of the operation that failed.
    pub(crate) failed_at: Option<usize>,
    /// Whether the user has already seen what needs an approval.
    pub(crate) was_asked: bool,
}

/// What the user says about a `sync` beforehand, and how to ask for the rest.
pub(crate) struct Options<'a> {
    /// Hash of the plan that the user reviewed.
    pub(crate) expected_plan: Option<&'a str>,
    /// What can be lost. Without a destination, everything that Hydor manages.
    pub(crate) force: &'a [Option<String>],
    /// Resources that the user approves.
    pub(crate) approve: &'a [String],
    /// Whether the user approves all of them.
    pub(crate) approve_all: bool,
    /// Asks whether to approve one, if there is somebody to ask.
    pub(crate) ask: Option<Ask<'a>>,
}

/// Question to the user about one resource.
pub(crate) type Ask<'a> = &'a mut dyn FnMut(&TrustRequest) -> bool;

/// Synchronizes the project in a folder.
pub(crate) fn run(place: &Place, options: Options<'_>) -> Outcome<Report> {
    let mut sources = Sources::default();
    let mut outcome = match locked(place, options, &mut sources) {
        Ok(outcome) => outcome,
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(
    place: &Place,
    options: Options<'_>,
    sources: &mut Sources,
) -> Result<Outcome<Report>, Diagnostics> {
    let force = read_force(options.force)?;
    let manifest = read_manifest(place, sources)?;
    let lock = ProjectLock::acquire(&place.root)?;
    let result = prepare(place, manifest, &force, sources).and_then(|project| {
        check_force(&force, &project.value)?;
        check_approved(options.approve, &project.value)?;
        Ok(finish(&place.root, options, project))
    });
    lock.release(&place.root);
    result
}

fn finish(root: &Path, options: Options<'_>, checked: Checked<Project>) -> Outcome<Report> {
    let Checked {
        value: project,
        notes: mut diagnostics,
    } = checked;
    let mut report = Report {
        project,
        applied: false,
        failed_at: None,
        was_asked: options.ask.is_some(),
    };
    let project = &report.project;
    let blockers = project.plan.explain_blockers();
    if !blockers.is_empty() {
        diagnostics.extend(blockers);
        return Outcome::finished(report, diagnostics, Exit::Blocked);
    }
    let hash = project.plan.hash().to_string();
    if options
        .expected_plan
        .is_some_and(|expected| expected != hash)
    {
        diagnostics.push(Diagnostic::error(
            PLAN_CHANGED,
            "el plan ya no es el que revisaste",
            "ejecuta `hydor plan` y revisa los cambios",
        ));
        return Outcome::finished(report, diagnostics, Exit::Blocked);
    }
    let refused = refused(&project.plan, options);
    if !refused.is_empty() {
        diagnostics.extend(refused);
        return Outcome::finished(report, diagnostics, Exit::Blocked);
    }
    let job = Job {
        root,
        git: project.git.as_ref(),
        plan: &project.plan,
        state: &project.state,
        temps: &project.temps,
        lock: Some(&project.lock.to_toml()),
        approvals: Some((&project.approvals, &project.plan.approvals())),
    };
    let exit = match apply(job) {
        Ok(()) => Exit::Success,
        Err(Stop::Interrupted) => Exit::Failure,
        Err(Stop::Failed { path, error, .. }) => {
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

/// Explains the approvals that are missing. If there is somebody to ask, the first no is enough:
/// they already know what they refused.
fn refused(plan: &Plan, mut options: Options<'_>) -> Vec<Diagnostic> {
    let mut refused = Vec::new();
    for request in plan.requests() {
        let id = request.resource.to_string();
        let is_approved = options.approve_all
            || options.approve.contains(&id)
            || options.ask.as_mut().is_some_and(|ask| ask(request));
        if !is_approved {
            refused.push(request.diagnostic());
            if options.ask.is_some() {
                break;
            }
        }
    }
    refused
}

/// Checks that every resource that the user approves exists.
fn check_approved(ids: &[String], project: &Project) -> Result<(), Diagnostics> {
    let mut findings = Findings::default();
    for text in ids {
        let is_known = project.resources.keys().any(|id| id.to_string() == *text);
        if !is_known {
            findings.push(Diagnostic::error(
                UNKNOWN_RESOURCE,
                format!("`{text}` no es un recurso de este proyecto"),
                "copia el identificador que muestra `hydor plan`, por ejemplo `harness:skill/review`",
            ));
        }
    }
    findings.into_result(Some(())).map(|checked| checked.value)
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
        let path = Destination::parse(&portable).map_err(|_| unknown_destination(text));
        force.destinations.extend(findings.keep(path));
    }
    findings
        .into_result(Some(force))
        .map(|checked| checked.value)
}

/// A destination that the plan does not know is almost always a typo.
fn check_force(force: &Force, project: &Project) -> Result<(), Diagnostics> {
    let mut findings = Findings::default();
    for destination in &force.destinations {
        let is_known = project.plan.targets.iter().any(|plan| {
            let records = project.state.targets.get(plan.target.as_str());
            plan.state.has(destination)
                || plan
                    .blockers
                    .iter()
                    .any(|blocker| blocker.destination == *destination)
                || records.is_some_and(|state| state.has(destination))
        });
        if !is_known {
            findings.push(unknown_destination(&destination.to_string()));
        }
    }
    findings.into_result(Some(())).map(|checked| checked.value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const MAIN: &str = ".claude/commands/log.md";

    /// Project whose only resource needs an approval, after answering what `ask` says.
    fn answered(ask: &mut dyn FnMut(&Path) -> bool) -> (tempfile::TempDir, Outcome<Report>) {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("project");
        let write = |path: &str, text: &str| {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(
            "project/hydor.toml",
            "schema_version = 1\n[project]\ntargets = [\"claude\"]\n[sources]\np = { path = \"../pack\" }\n",
        );
        write(
            "pack/hydor-pack.toml",
            "schema_version = 1\n[pack]\nname = \"p\"\n",
        );
        write("pack/commands/log.md", "!`git log`\n");
        write("pack/commands/other.md", "!`git log`\n");
        let place = Place {
            root: root.clone(),
            data: Some(folder.path().join("data")),
            cache: None,
            config: None,
            has_person: false,
            profile: None,
        };
        let options = Options {
            expected_plan: None,
            force: &[],
            approve: &[],
            approve_all: false,
            ask: Some(&mut |_| ask(&root)),
        };
        let outcome = run(&place, options);
        (folder, outcome)
    }

    #[test]
    fn one_no_stops_everything() {
        let mut questions = 0;
        let (folder, outcome) = answered(&mut |_| {
            questions += 1;
            false
        });
        assert_eq!((questions, outcome.exit), (1, Exit::Blocked));
        assert_eq!(outcome.diagnostics.len(), 1);
        assert!(!folder.path().join("project/.claude").exists());
        assert!(!folder.path().join("data").exists());
    }

    #[test]
    fn every_yes_applies() {
        let mut questions = 0;
        let (folder, outcome) = answered(&mut |_| {
            questions += 1;
            true
        });
        assert_eq!((questions, outcome.exit), (2, Exit::Success));
        assert!(folder.path().join("project").join(MAIN).exists());
    }

    #[test]
    fn a_change_while_asking_is_respected() {
        let (folder, outcome) = answered(&mut |root| {
            let file = root.join(MAIN);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "mío").unwrap();
            true
        });
        assert_eq!(outcome.exit, Exit::Blocked);
        assert_eq!(outcome.diagnostics[0].code, PLAN_CHANGED);
        assert_eq!(outcome.data.unwrap().failed_at, Some(0));
        let text = fs::read_to_string(folder.path().join("project").join(MAIN));
        assert_eq!(text.unwrap(), "mío");
        assert!(!folder.path().join("data").exists());
    }
}
