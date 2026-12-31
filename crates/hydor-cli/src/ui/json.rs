//! Results as JSON: the stable contract with other tools.

use std::io;

use hydor_core::diagnostic::{Diagnostic, Severity};
use hydor_core::reconcile::{Action, Blocker, Change, FileOp, TargetPlan};
use serde::Serialize;

use crate::app::Outcome;
use crate::app::plan::Report;

#[derive(Serialize)]
struct Envelope<'a, T> {
    schema_version: u32,
    hydor_version: &'static str,
    command: Option<&'a str>,
    ok: bool,
    data: Option<T>,
    diagnostics: Vec<DiagnosticView<'a>>,
}

#[derive(Serialize)]
struct DiagnosticView<'a> {
    severity: &'static str,
    code: &'static str,
    message: &'a str,
    help: Option<&'a str>,
    resource: Option<String>,
    location: Option<LocationView<'a>>,
}

#[derive(Serialize)]
struct LocationView<'a> {
    file: &'a str,
    line: u32,
    column: u32,
}

#[derive(Serialize)]
struct PlanView {
    plan_hash: String,
    summary: Summary,
    targets: Vec<TargetView>,
}

#[derive(Serialize, Default)]
struct Summary {
    create: usize,
    update: usize,
    delete: usize,
    adopt: usize,
    requires_trust: usize,
    blocked: usize,
}

#[derive(Serialize)]
struct TargetView {
    target: &'static str,
    mode: String,
    changes: Vec<ChangeView>,
    blockers: Vec<BlockerView>,
}

#[derive(Serialize)]
struct ChangeView {
    action: &'static str,
    resource: String,
    resource_kind: &'static str,
    resource_name: String,
    pack: String,
    description: Option<String>,
    trust: Option<()>,
    operations: Vec<OperationView>,
}

#[derive(Serialize)]
struct OperationView {
    op: &'static str,
    path: String,
}

#[derive(Serialize)]
struct BlockerView {
    code: &'static str,
    resource: String,
    path: String,
    pointer: Option<String>,
}

/// Result of `hydor plan`, or of a command line with a mistake.
pub(crate) fn plan(command: Option<&str>, outcome: &Outcome<Report>) -> io::Result<String> {
    let envelope = Envelope {
        schema_version: 1,
        hydor_version: env!("CARGO_PKG_VERSION"),
        command,
        ok: outcome.exit.is_ok(),
        data: outcome.data.as_ref().map(plan_view),
        diagnostics: outcome.diagnostics.iter().map(diagnostic_view).collect(),
    };
    let mut text = serde_json::to_string_pretty(&envelope)?;
    text.push('\n');
    Ok(text)
}

fn diagnostic_view(found: &Diagnostic) -> DiagnosticView<'_> {
    DiagnosticView {
        severity: match found.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        },
        code: found.code.as_str(),
        message: &found.message,
        help: found.help.as_deref(),
        resource: found.resource.as_ref().map(ToString::to_string),
        location: found.location.as_ref().map(|location| LocationView {
            file: &location.file,
            line: location.line,
            column: location.column,
        }),
    }
}

fn plan_view(report: &Report) -> PlanView {
    let mut summary = Summary::default();
    for plan in &report.plan.targets {
        summary.blocked += plan.blockers.len();
        for change in &plan.changes {
            match change.action {
                Action::Create => summary.create += 1,
                Action::Update => summary.update += 1,
                Action::Adopt => summary.adopt += 1,
            }
        }
    }
    let targets = report.plan.targets.iter();
    PlanView {
        plan_hash: report.plan.hash().to_string(),
        summary,
        targets: targets.map(|plan| target_view(plan, report)).collect(),
    }
}

fn target_view(plan: &TargetPlan, report: &Report) -> TargetView {
    let changes = plan.changes.iter();
    TargetView {
        target: plan.target.as_str(),
        mode: plan.mode.clone(),
        changes: changes.map(|change| change_view(change, report)).collect(),
        blockers: plan.blockers.iter().map(blocker_view).collect(),
    }
}

fn change_view(change: &Change, report: &Report) -> ChangeView {
    let operations = change.operations.iter();
    ChangeView {
        action: match change.action {
            Action::Create => "create",
            Action::Update => "update",
            Action::Adopt => "adopt",
        },
        resource: change.resource.to_string(),
        resource_kind: change.resource.kind.as_str(),
        resource_name: change.resource.name.to_string(),
        pack: change.resource.pack.to_string(),
        description: report.descriptions.get(&change.resource).cloned(),
        trust: None,
        operations: operations
            .map(|FileOp::Write { path, .. }| OperationView {
                op: "write",
                path: path.to_string(),
            })
            .collect(),
    }
}

fn blocker_view(blocker: &Blocker) -> BlockerView {
    BlockerView {
        code: blocker.diagnostic().code.as_str(),
        resource: blocker.resource.to_string(),
        path: blocker.path.to_string(),
        pointer: None,
    }
}
