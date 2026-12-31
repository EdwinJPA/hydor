//! Results as text.

use hydor_core::reconcile::{FileOp, TargetPlan};

use super::style::{Color, paint};
use crate::app::plan::Report;

/// A plan, grouped by target and file.
pub(crate) fn plan(report: &Report, color: bool) -> String {
    let mut text = String::new();
    let mut changes = 0;
    let mut blocked = 0;
    for target in &report.plan.targets {
        let lines = lines(target);
        let width = lines.iter().map(|line| line.path.chars().count()).max();
        let width = width.unwrap_or_default();
        text.push_str(&format!("{} ({})\n", target.target, target.mode));
        for line in &lines {
            let sign = paint(line.sign, line.color, color);
            text.push_str(&format!(
                "  {sign} {:width$}  {}\n",
                line.path, line.resource
            ));
        }
        changes += lines.iter().filter(|line| line.sign == "+").count();
        blocked += target.blockers.len();
    }
    text.push('\n');
    text.push_str(&match changes {
        0 => "Sin cambios".to_owned(),
        1 => "1 cambio".to_owned(),
        _ => format!("{changes} cambios"),
    });
    text.push_str(match blocked {
        0 => "\n",
        1 => "; 1 destino bloqueado impide aplicar el plan\n",
        _ => "; hay destinos bloqueados que impiden aplicar el plan\n",
    });
    text
}

struct Line {
    path: String,
    sign: &'static str,
    color: Color,
    resource: String,
}

fn lines(target: &TargetPlan) -> Vec<Line> {
    let line = |path: String, sign, color, resource: String| Line {
        path,
        sign,
        color,
        resource,
    };
    let changes = target.changes.iter().flat_map(|change| {
        let resource = change.resource.to_string();
        let written = change.operations.iter().map({
            let resource = resource.clone();
            move |FileOp::Write { path, .. }| {
                line(path.to_string(), "+", Color::Green, resource.clone())
            }
        });
        let adopted = change.adopted.iter().map(move |path| {
            let note = format!("{resource}  (ya estaba)");
            line(path.to_string(), "=", Color::Blue, note)
        });
        written.chain(adopted)
    });
    let blockers = target.blockers.iter().map(|blocker| {
        line(
            blocker.path.to_string(),
            "!",
            Color::Red,
            blocker.resource.to_string(),
        )
    });
    let mut lines: Vec<Line> = changes.chain(blockers).collect();
    lines.sort_by(|a, b| a.path.cmp(&b.path));
    lines
}
