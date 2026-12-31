//! `hydor clean`: leaves the project as it was before Hydor.

use std::path::Path;

use hydor_core::diagnostic::{Diagnostic, Diagnostics};
use hydor_core::reconcile::{Force, Plan};
use hydor_core::trust::Approvals;
use hydor_fs::apply::{Job, Stop, apply};
use hydor_fs::store::{FOLDER, ProjectLock};

use super::project::{Cleaning, Sources, prepare_clean};
use super::{Exit, Outcome, Place};

/// Cleans the project in a folder. Neither the manifest nor the packs are needed.
pub(crate) fn run(place: &Place, force: bool) -> Outcome<Plan> {
    let mut sources = Sources::default();
    let mut outcome = locked(place, force, &mut sources).unwrap_or_else(Outcome::failed);
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(place: &Place, force: bool, sources: &mut Sources) -> Result<Outcome<Plan>, Diagnostics> {
    let nothing = Plan::default();
    if !place.root.join(FOLDER).exists() {
        return Ok(Outcome::finished(nothing, Vec::new(), Exit::Success));
    }
    let force = Force {
        managed: force,
        ..Force::default()
    };
    let lock = ProjectLock::acquire(&place.root)?;
    let result = prepare_clean(place, &force, sources).map(|prepared| match prepared {
        Some(cleaning) => finish(&place.root, cleaning),
        None => Outcome::finished(nothing, Vec::new(), Exit::Success),
    });
    lock.release(&place.root);
    result
}

/// If something fails, the plan of the result only has what was deleted.
fn finish(root: &Path, cleaning: Cleaning) -> Outcome<Plan> {
    let Cleaning {
        mut plan,
        recovered,
        approvals,
        git,
    } = cleaning;
    let mut diagnostics: Vec<Diagnostic> = plan.notes().cloned().collect();
    if plan.is_blocked() {
        diagnostics.extend(plan.explain_blockers());
        for change in plan.targets.iter_mut().flat_map(|plan| &mut plan.changes) {
            change.operations.clear();
        }
        plan.blocks.edits.clear();
        return Outcome::finished(plan, diagnostics, Exit::Blocked);
    }
    let is_empty = plan.targets.iter().all(|plan| plan.state.is_empty());
    let nobody = Approvals::default();
    let done = apply(Job {
        root,
        git: git.as_ref(),
        plan: &plan,
        state: &recovered.state,
        temps: &recovered.temps,
        lock: None,
        approvals: is_empty.then_some((&approvals, &nobody)),
    });
    match done {
        Ok(()) => Outcome::finished(plan, diagnostics, Exit::Success),
        Err(Stop::Interrupted) => Outcome::finished(plan, diagnostics, Exit::Failure),
        Err(Stop::Failed {
            completed,
            blocks,
            error,
            ..
        }) => {
            let exit = Exit::of_failure(error.code);
            diagnostics.push(*error);
            plan.blocks.edits.truncate(blocks);
            for change in plan.targets.iter_mut().flat_map(|plan| &mut plan.changes) {
                let operations = &mut change.operations;
                operations.retain(|operation| completed.contains(operation.path()));
            }
            Outcome::finished(plan, diagnostics, exit)
        }
    }
}
