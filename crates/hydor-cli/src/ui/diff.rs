//! Differences between what the disk holds and what a plan would write.

use hydor_core::reconcile::{FileOp, Plan};
use similar::{ChangeTag, TextDiff};

use super::style::{Color, paint, safe};
use crate::app::plan::Replaced;

const CONTEXT: usize = 3;

/// Text of a file, unless it is binary.
pub(crate) fn as_text(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    (!text.contains('\0')).then_some(text)
}

/// Differences of every file of a plan.
pub(crate) fn render(plan: &Plan, replaced: &Replaced, color: bool) -> String {
    let changes = plan.targets.iter().flat_map(|plan| &plan.changes);
    let operations = changes.flat_map(|change| &change.operations);
    let files = operations.map(|operation| {
        let destination = operation.destination();
        let entry = replaced.entry(operation);
        let files = &replaced.files;
        let old = match operation {
            FileOp::EditJson { .. } => entry.0.as_deref().unwrap_or_default().as_bytes(),
            FileOp::Write { path, .. } | FileOp::Delete { path, .. } => {
                files.get(path).map_or(&[][..], Vec::as_slice)
            }
        };
        let new = match operation {
            FileOp::EditJson { .. } => entry.1.as_deref().unwrap_or_default().as_bytes(),
            FileOp::Write { bytes, .. } => bytes.as_slice(),
            FileOp::Delete { .. } => &[],
        };
        let body = match (as_text(old), as_text(new)) {
            (Some(old), Some(new)) => lines(old, new, color),
            _ => format!("  binario: {} → {} bytes\n", old.len(), new.len()),
        };
        format!("\n{destination}\n{body}")
    });
    let blocks = plan.blocks.edits.iter().map(|edit| {
        let old = edit.before.as_deref().unwrap_or_default();
        let new = edit.after.text.as_deref().unwrap_or_default();
        let body = lines(old, new, color);
        format!("\n{}\n{body}", edit.block.file.as_str())
    });
    files.chain(blocks).collect()
}

fn lines(old: &str, new: &str, color: bool) -> String {
    let diff = TextDiff::from_lines(old, new);
    let mut text = String::new();
    for (index, group) in diff.grouped_ops(CONTEXT).iter().enumerate() {
        if index > 0 {
            text.push_str("  ⋯\n");
        }
        for change in group
            .iter()
            .flat_map(|operation| diff.iter_changes(operation))
        {
            let line = safe(change.value().trim_end_matches('\n'));
            text.push_str(&match change.tag() {
                ChangeTag::Equal => format!("    {line}").trim_end().to_owned(),
                ChangeTag::Delete => paint(&format!("  - {line}"), Color::Red, color),
                ChangeTag::Insert => paint(&format!("  + {line}"), Color::Green, color),
            });
            text.push('\n');
        }
    }
    text
}
