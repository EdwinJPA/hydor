//! `hydor status`: packs and situation of each resource.

use std::path::Path;

use hydor_core::id::ResourceId;
use hydor_core::reconcile::{BlockerReason, Force, TargetPlan};

use super::project::{Project, Sources, prepare, read_manifest};
use super::{Exit, Outcome};

/// Situation of a resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Situation {
    Applied,
    Pending,
    Drift,
    Conflict,
}

/// Reads the situation of the project in a folder.
pub(crate) fn run(root: &Path) -> Outcome<Project> {
    let mut sources = Sources::default();
    let project = read_manifest(root, &mut sources)
        .and_then(|manifest| prepare(root, manifest, &Force::default(), &mut sources));
    let mut outcome = match project {
        Ok(checked) => Outcome::finished(checked.value, checked.notes, Exit::Success),
        Err(diagnostics) => Outcome::failed(diagnostics),
    };
    outcome.sources = sources.texts(&outcome.diagnostics);
    outcome
}

/// Situation of one resource in every target.
pub(crate) fn situation(project: &Project, resource: &ResourceId) -> Situation {
    let plans = &project.plan.targets;
    let blockers = plans.iter().flat_map(|plan: &TargetPlan| &plan.blockers);
    let mut blockers = blockers
        .filter(|blocker| blocker.resource == *resource)
        .peekable();
    if blockers.peek().is_some() {
        return if blockers.all(|blocker| blocker.reason == BlockerReason::Drift) {
            Situation::Drift
        } else {
            Situation::Conflict
        };
    }
    let mut changes = plans.iter().flat_map(|plan| &plan.changes);
    if changes.any(|change| change.resource == *resource) {
        Situation::Pending
    } else {
        Situation::Applied
    }
}
