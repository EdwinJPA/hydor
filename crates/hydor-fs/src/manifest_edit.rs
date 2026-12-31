//! Changes the text of a `hydor.toml` and keeps the rest of it as the user wrote it.

use hydor_core::git::GitRef;
use hydor_core::id::Name;
use hydor_core::manifest::Source;
use toml_edit::{DocumentMut, InlineTable, Item, Table, TomlError};

/// The smallest valid manifest.
pub const INITIAL_MANIFEST: &str = "schema_version = 1\n\n[project]\ntargets = [\"claude\"]\n";

const BYTE_ORDER_MARK: char = '\u{feff}';

/// Adds a source at the end of `[sources]`, which is created if it does not exist.
///
/// # Errors
///
/// Fails if the text is not valid TOML.
pub fn add_source(text: &str, name: &Name, source: &Source) -> Result<String, TomlError> {
    let content = text.strip_prefix(BYTE_ORDER_MARK);
    let mut document: DocumentMut = content.unwrap_or(text).parse()?;
    let value = toml_edit::Value::from(fields(source));
    let sources = document
        .entry("sources")
        .or_insert_with(|| Item::Table(Table::new()));
    if let Some(sources) = sources.as_table_like_mut() {
        sources.insert(name.as_str(), Item::Value(value));
    }
    let mark = if content.is_some() { "\u{feff}" } else { "" };
    let edited = format!("{mark}{document}");
    if text.contains("\r\n") {
        return Ok(edited.replace("\r\n", "\n").replace('\n', "\r\n"));
    }
    Ok(edited)
}

fn fields(source: &Source) -> InlineTable {
    let mut fields = InlineTable::new();
    match source {
        Source::Path { path, .. } => {
            fields.insert("path", path.as_str().into());
        }
        Source::Git {
            url,
            reference,
            subdir,
            ..
        } => {
            fields.insert("git", url.as_str().into());
            let (key, value) = match reference {
                GitRef::Tag(name) => ("tag", name),
                GitRef::Rev(commit) => ("rev", commit),
                GitRef::Branch(name) => ("branch", name),
            };
            fields.insert(key, value.as_str().into());
            if let Some(subdir) = subdir {
                fields.insert("subdir", subdir.as_str().into());
            }
        }
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydor_core::diagnostic::Location;
    use hydor_core::git::GitUrl;
    use hydor_core::id::RelPath;

    fn local(path: &str) -> Source {
        Source::Path {
            path: path.to_owned(),
            location: Location::start("a"),
        }
    }

    fn add(text: &str) -> String {
        let name = Name::parse("nuevo").unwrap();
        add_source(text, &name, &local("../n")).unwrap()
    }

    const ADDED: &str = "nuevo = { path = \"../n\" }\n";

    #[test]
    fn adds_source_keeping_comments() {
        let before =
            "# arriba\nschema_version = 1 # uno\n\n[sources]\n# mío\na = {path=\"../a\"}   # a\n";
        let after = "\n# perfiles\n[profiles.x]\ninclude = [ \"a:*\" ]\n# fin";
        let edited = add(&format!("{before}{after}"));
        assert_eq!(edited, format!("{before}{ADDED}{after}"));
    }

    #[test]
    fn creates_sources_table() {
        let edited = add(INITIAL_MANIFEST);
        assert_eq!(edited, format!("{INITIAL_MANIFEST}\n[sources]\n{ADDED}"));
        let empty = format!("{INITIAL_MANIFEST}\n[sources]\n");
        assert_eq!(add(&empty), format!("{empty}{ADDED}"));
    }

    #[test]
    fn appends_to_every_form_of_table() {
        for text in [
            "sources = { a = { path = \"../a\" } }\n",
            "sources.a = { path = \"../a\" }\n",
            "[sources.a]\npath = \"../a\"\n",
            "sources.a.path = \"../a\"\n",
        ] {
            let edited: DocumentMut = add(text).parse().unwrap();
            let sources = edited["sources"].as_table_like().unwrap();
            for (name, path) in [("a", "../a"), ("nuevo", "../n")] {
                let found = sources.get(name).unwrap()["path"].as_str();
                assert_eq!(found, Some(path), "{text}{edited}");
            }
        }
    }

    #[test]
    fn keeps_line_breaks_and_the_mark() {
        let text = "\u{feff}schema_version = 1\r\n[sources]\r\n";
        let expected = format!("{text}{}", ADDED.replace('\n', "\r\n"));
        assert_eq!(add(text), expected);
    }

    #[test]
    fn writes_every_field_of_a_repository() {
        let source = Source::Git {
            url: GitUrl::parse("https://example.com/x.git").unwrap(),
            reference: GitRef::Tag("v1".to_owned()),
            subdir: Some(RelPath::parse("a/b").unwrap()),
            location: Location::start("a"),
        };
        let name = Name::parse("x").unwrap();
        let edited = add_source("[sources]\n", &name, &source).unwrap();
        let expected =
            "x = { git = \"https://example.com/x.git\", tag = \"v1\", subdir = \"a/b\" }\n";
        assert_eq!(edited, format!("[sources]\n{expected}"));
        assert!(add_source("a = [", &name, &source).is_err());
    }
}
