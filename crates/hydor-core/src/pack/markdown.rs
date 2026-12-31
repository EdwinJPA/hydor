//! Markdown files with a frontmatter.

use super::{
    INVALID_FRONTMATTER, INVALID_VALUE, MISSING_FIELD, UNKNOWN_FIELD, UNSUPPORTED_VERSION,
};
use crate::diagnostic::{Diagnostic, Location, saturating_u32};
use crate::document::{Codes, Entry, Node, NodeValue, SourceText};

pub(super) const CODES: Codes = Codes {
    syntax: INVALID_FRONTMATTER,
    unknown: UNKNOWN_FIELD,
    missing: MISSING_FIELD,
    invalid: INVALID_VALUE,
    version: UNSUPPORTED_VERSION,
};

/// File already split. Without frontmatter it has no entries.
pub(super) struct Markdown {
    pub(super) entries: Vec<Entry>,
    pub(super) body: String,
    pub(super) body_location: Location,
}

pub(super) fn split(source: &SourceText) -> Result<Markdown, Diagnostic> {
    let start = Location::start(&source.file);
    let Some(rest) = source.text.strip_prefix("---\n") else {
        return Ok(Markdown {
            entries: Vec::new(),
            body: source.text.clone(),
            body_location: start,
        });
    };
    let mut yaml_end = 0;
    let closing = rest.split_inclusive('\n').find(|line| {
        let is_closing = line.trim_end() == "---";
        if !is_closing {
            yaml_end += line.len();
        }
        is_closing
    });
    let Some(closing) = closing else {
        return Err(Diagnostic::error(
            INVALID_FRONTMATTER,
            "el frontmatter no se cierra",
            "añade una línea `---` después del último campo",
        )
        .at(start));
    };
    let yaml = SourceText {
        file: source.file.clone(),
        text: rest[..yaml_end].to_owned(),
    };
    let frontmatter = Node::from_yaml(&yaml, 2, &CODES)?;
    let entries = match frontmatter.value {
        NodeValue::Table(entries) => entries,
        NodeValue::Null => Vec::new(),
        _ => {
            return Err(Diagnostic::error(
                INVALID_FRONTMATTER,
                "el frontmatter tiene que ser una lista de campos",
                "escribe cada campo como `clave: valor`",
            )
            .at(frontmatter.location));
        }
    };
    Ok(Markdown {
        entries,
        body: rest[yaml_end + closing.len()..].to_owned(),
        body_location: Location {
            line: saturating_u32(yaml.text.matches('\n').count() + 3),
            ..start
        },
    })
}
