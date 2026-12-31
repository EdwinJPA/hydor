//! `hydor clean`: leaves the project as it was before Hydor.

use std::path::Path;

use hydor_core::diagnostic::{Diagnostic, Diagnostics};
use hydor_core::reconcile::{Force, Plan};
use hydor_core::state::Recovered;
use hydor_fs::apply::{Job, Stop, apply};
use hydor_fs::store::{ProjectLock, STATE_FILE};

use super::project::{Sources, prepare_clean};
use super::{Exit, Outcome};

/// Cleans the project in a folder. Neither the manifest nor the packs are needed.
pub(crate) fn run(root: &Path, force: bool) -> Outcome<Plan> {
    let mut sources = Sources::default();
    let mut outcome = locked(root, force, &mut sources).unwrap_or_else(Outcome::failed);
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

fn locked(root: &Path, force: bool, sources: &mut Sources) -> Result<Outcome<Plan>, Diagnostics> {
    let nothing = Plan {
        targets: Vec::new(),
    };
    if !root.join(STATE_FILE).exists() {
        return Ok(Outcome::finished(nothing, Vec::new(), Exit::Success));
    }
    let force = Force {
        managed: force,
        ..Force::default()
    };
    let lock = ProjectLock::acquire(root)?;
    let result = prepare_clean(root, &force, sources).map(|prepared| match prepared {
        Some((plan, recovered)) => finish(root, plan, &recovered),
        None => Outcome::finished(nothing, Vec::new(), Exit::Success),
    });
    lock.release(root);
    result
}

fn finish(root: &Path, plan: Plan, recovered: &Recovered) -> Outcome<Plan> {
    let notes = plan.targets.iter().flat_map(|plan| &plan.notes);
    let mut diagnostics: Vec<Diagnostic> = notes.cloned().collect();
    let done = apply(Job {
        root,
        plan: &plan,
        state: &recovered.state,
        temps: &recovered.temps,
        lock: None,
    });
    match done {
        Ok(()) | Err(Stop::Interrupted) => Outcome::finished(plan, diagnostics, Exit::Success),
        Err(Stop::Failed { error, .. }) => {
            let exit = Exit::of_failure(error.code);
            diagnostics.push(*error);
            Outcome {
                data: None,
                ..Outcome::finished(plan, diagnostics, exit)
            }
        }
    }
}
