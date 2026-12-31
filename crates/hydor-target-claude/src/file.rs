//! Resources that Claude Code reads from a single file.

use hydor_core::diagnostic::Location;
use hydor_core::id::RelPath;
use hydor_core::ir::Meta;
use hydor_core::target::{Artifact, Content, Visibility};
use serde_json::Value;

use crate::frontmatter;

/// Artifact of a resource at `<folder>/<name>.md`.
pub(crate) fn single(
    meta: &Meta,
    folder: &'static str,
    fields: &[(&str, Value)],
    body: &str,
) -> Artifact {
    Artifact {
        resource: meta.id.clone(),
        visibility: Visibility::Private,
        path: RelPath::fixed(folder).join(&meta.id.name.to_file("md")),
        source: Location::start(&meta.file),
        content: Content::File {
            bytes: frontmatter::markdown(fields, body),
            executable: false,
        },
    }
}
