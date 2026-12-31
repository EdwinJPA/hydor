//! `hydor clean`: leaves the project as it was before Hydor.

use std::path::Path;

use hydor_core::diagnostic::{Diagnostic, Diagnostics};
use hydor_core::reconcile::{Blocker, Force, Plan};
use hydor_core::state::Recovered;
use hydor_core::trust::Approvals;
use hydor_fs::apply::{Job, Stop, apply};
use hydor_fs::approvals::ApprovalStore;
use hydor_fs::store::{ProjectLock, STATE_FILE};

use super::project::{Sources, prepare_clean};
use super::{Exit, Outcome, Place};

/// Cleans the project in a folder. Neither the manifest nor the packs are needed.
pub(crate) fn run(place: &Place, force: bool) -> Outcome<Plan> {
    let mut sources = Sources::default();
    let mut outcome = locked(place, force, &mut sources).unwrap_or_else(Outcome::failed);
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(place: &Place, force: bool, sources: &mut Sources) -> Result<Outcome<Plan>, Diagnostics> {
    let nothing = Plan {
        targets: Vec::new(),
    };
    if !place.root.join(STATE_FILE).exists() {
        return Ok(Outcome::finished(nothing, Vec::new(), Exit::Success));
    }
    let force = Force {
        managed: force,
        ..Force::default()
    };
    let lock = ProjectLock::acquire(&place.root)?;
    let result = prepare_clean(place, &force, sources).map(|prepared| match prepared {
        Some((plan, recovered, store)) => finish(&place.root, plan, &recovered, &store),
        None => Outcome::finished(nothing, Vec::new(), Exit::Success),
    });
    lock.release(&place.root);
    result
}

/// If something fails, the plan of the result only has what was deleted.
fn finish(
    root: &Path,
    mut plan: Plan,
    recovered: &Recovered,
    store: &ApprovalStore,
) -> Outcome<Plan> {
    let notes = plan.targets.iter().flat_map(|plan| &plan.notes);
    let mut diagnostics: Vec<Diagnostic> = notes.cloned().collect();
    if plan.is_blocked() {
        let blockers = plan.targets.iter().flat_map(|plan| &plan.blockers);
        diagnostics.extend(blockers.map(Blocker::diagnostic));
        for change in plan.targets.iter_mut().flat_map(|plan| &mut plan.changes) {
            change.operations.clear();
        }
        return Outcome::finished(plan, diagnostics, Exit::Blocked);
    }
    let is_empty = plan.targets.iter().all(|plan| plan.records.is_empty());
    let nobody = Approvals::default();
    let done = apply(Job {
        root,
        plan: &plan,
        state: &recovered.state,
        temps: &recovered.temps,
        lock: None,
        approvals: is_empty.then_some((store, &nobody)),
    });
    match done {
        Ok(()) => Outcome::finished(plan, diagnostics, Exit::Success),
        Err(Stop::Interrupted) => Outcome::finished(plan, diagnostics, Exit::Failure),
        Err(Stop::Failed {
            completed, error, ..
        }) => {
            let exit = Exit::of_failure(error.code);
            diagnostics.push(*error);
            for change in plan.targets.iter_mut().flat_map(|plan| &mut plan.changes) {
                let operations = &mut change.operations;
                operations.retain(|operation| completed.contains(operation.path()));
            }
            Outcome::finished(plan, diagnostics, exit)
        }
    }
}
