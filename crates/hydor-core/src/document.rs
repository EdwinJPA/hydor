//! TOML and YAML documents as one tree that knows the position of every key and value.

use std::fmt;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_saphyr::Spanned;
use toml::de::{DeTable, DeValue};

use crate::diagnostic::{Code, Diagnostic, Findings, Location, saturating_u32};

/// Text file with the name that the user sees in diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceText {
    /// File as the user knows it, with `/` as separator.
    pub file: String,
    /// Content.
    pub text: String,
}

/// Value of a format that Hydor passes through without interpreting it.
#[derive(Debug, Clone, PartialEq)]
pub struct LocatedValue {
    /// The value.
    pub value: serde_json::Value,
    /// Position of its key.
    pub key_location: Location,
    /// Position of the value.
    pub location: Location,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    pub(crate) value: NodeValue,
    pub(crate) location: Location,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NodeValue {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    Text(String),
    List(Vec<Node>),
    Table(Vec<Entry>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub(crate) key: String,
    pub(crate) key_location: Location,
    pub(crate) node: Node,
}

pub(crate) struct Codes {
    pub(crate) syntax: Code,
    pub(crate) unknown: Code,
    pub(crate) missing: Code,
    pub(crate) invalid: Code,
    pub(crate) version: Code,
}

impl Node {
    pub(crate) fn from_toml(source: &SourceText, codes: &Codes) -> Result<Self, Diagnostic> {
        if source.text.len() > MAX_TOML_BYTES {
            return Err(Diagnostic::error(
                codes.invalid,
                format!("el archivo ocupa más de {} KiB", MAX_TOML_BYTES / 1024),
                "déjalo solo con las claves del formato",
            )
            .at(Location::start(&source.file)));
        }
        let lines = Lines::new(source);
        let locate = |offset| lines.locate(offset);
        let table = DeTable::parse(&source.text).map_err(|error| {
            let offset = error.span().map_or(0, |span| span.start);
            let message = match error.message() {
                "duplicate key" => "hay una clave repetida",
                _ => "el TOML no es válido",
            };
            syntax_error(codes, message, locate(offset))
        })?;
        Ok(Self {
            location: locate(0),
            value: NodeValue::Table(toml_entries(table.get_ref(), &locate)),
        })
    }

    pub(crate) fn from_yaml(
        source: &SourceText,
        first_line: u32,
        codes: &Codes,
    ) -> Result<Self, Diagnostic> {
        let options = serde_saphyr::options! {
            strict_booleans: true,
            allow_numeric_underscores: false,
            with_snippet: false,
            budget: serde_saphyr::budget! { max_events: 20_000, max_depth: 32 },
        };
        let locate = |at: &serde_saphyr::Location| Location {
            file: source.file.clone(),
            line: small(at.line()).max(1) + first_line - 1,
            column: small(at.column()).max(1),
        };
        serde_saphyr::from_str_with_options::<Spanned<YamlValue>>(&source.text, options)
            .map(|root| yaml_node(root, &locate))
            .map_err(|error| {
                let location = error
                    .location()
                    .map_or_else(|| Location::start(&source.file), |at| locate(&at));
                let message = match error.without_snippet() {
                    serde_saphyr::Error::DuplicateMappingKey { key: Some(key), .. } => {
                        format!("la clave `{key}` está repetida")
                    }
                    serde_saphyr::Error::Budget { .. } => "el YAML es demasiado complejo".into(),
                    _ => "el YAML no es válido".into(),
                };
                syntax_error(codes, message, location)
            })
    }

    pub(crate) fn to_json(&self) -> serde_json::Value {
        match &self.value {
            NodeValue::Null => serde_json::Value::Null,
            NodeValue::Bool(value) => (*value).into(),
            NodeValue::Integer(value) => (*value).into(),
            NodeValue::Float(value) => (*value).into(),
            NodeValue::Text(value) => value.as_str().into(),
            NodeValue::List(nodes) => nodes.iter().map(Self::to_json).collect(),
            NodeValue::Table(entries) => entries
                .iter()
                .map(|entry| (entry.key.clone(), entry.node.to_json()))
                .collect(),
        }
    }
}

impl Entry {
    pub(crate) fn text(&self, codes: &Codes) -> Result<&str, Diagnostic> {
        match &self.node.value {
            NodeValue::Text(text) => Ok(text),
            _ => Err(self.invalid(codes, "texto", "escríbelo entre comillas")),
        }
    }

    pub(crate) fn boolean(&self, codes: &Codes) -> Result<bool, Diagnostic> {
        match self.node.value {
            NodeValue::Bool(value) => Ok(value),
            _ => Err(self.invalid(codes, "un booleano", "usa `true` o `false`")),
        }
    }

    pub(crate) fn list(&self, codes: &Codes) -> Result<&[Node], Diagnostic> {
        match &self.node.value {
            NodeValue::List(nodes) => Ok(nodes),
            _ => Err(self.invalid(codes, "una lista", "escríbela entre corchetes")),
        }
    }

    pub(crate) fn table(&self, codes: &Codes) -> Result<&[Entry], Diagnostic> {
        match &self.node.value {
            NodeValue::Table(entries) => Ok(entries),
            _ => Err(self.invalid(codes, "una tabla", "revisa el ejemplo de la documentación")),
        }
    }

    pub(crate) fn located(&self) -> LocatedValue {
        LocatedValue {
            value: self.node.to_json(),
            key_location: self.key_location.clone(),
            location: self.node.location.clone(),
        }
    }

    fn invalid(&self, codes: &Codes, expected: &str, help: &str) -> Diagnostic {
        Diagnostic::error(
            codes.invalid,
            format!("`{}` tiene que ser {expected}", self.key),
            help,
        )
        .at(self.node.location.clone())
    }
}

/// Entries of a table after reporting the keys that its format does not define.
pub(crate) struct Fields<'a> {
    entries: &'a [Entry],
    location: Location,
    codes: &'a Codes,
}

impl<'a> Fields<'a> {
    pub(crate) fn new(
        entries: &'a [Entry],
        location: Location,
        known: &[&str],
        codes: &'a Codes,
        findings: &mut Findings,
    ) -> Self {
        for entry in entries {
            if !known.contains(&entry.key.as_str()) {
                let admitted: Vec<String> = known.iter().map(|key| format!("`{key}`")).collect();
                findings.push(
                    Diagnostic::error(
                        codes.unknown,
                        format!("clave desconocida `{}`", entry.key),
                        format!("aquí se admite: {}", admitted.join(", ")),
                    )
                    .at(entry.key_location.clone()),
                );
            }
        }
        Self {
            entries,
            location,
            codes,
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&'a Entry> {
        self.entries.iter().find(|entry| entry.key == key)
    }

    pub(crate) fn required(&self, key: &str, findings: &mut Findings) -> Option<&'a Entry> {
        let found = self.get(key);
        if found.is_none() {
            findings.push(self.missing(key));
        }
        found
    }

    pub(crate) fn missing(&self, key: &str) -> Diagnostic {
        Diagnostic::error(
            self.codes.missing,
            format!("falta `{key}`"),
            format!("añade `{key}`"),
        )
        .at(self.location.clone())
    }
}

/// Checks `schema_version` before anything else: a newer format may have other keys.
pub(crate) fn check_schema_version(
    root: &Node,
    what: &str,
    codes: &Codes,
) -> Result<(), Diagnostic> {
    let NodeValue::Table(entries) = &root.value else {
        return Ok(());
    };
    let Some(entry) = entries.iter().find(|entry| entry.key == "schema_version") else {
        return Err(Diagnostic::error(
            codes.missing,
            "falta `schema_version`",
            "añade `schema_version = 1` al principio del archivo",
        )
        .at(root.location.clone()));
    };
    match entry.node.value {
        NodeValue::Integer(1) => Ok(()),
        NodeValue::Integer(version) if version > 1 => Err(Diagnostic::error(
            codes.version,
            format!("{what} usa la versión {version} del formato y este Hydor admite hasta la 1"),
            "actualiza Hydor",
        )
        .at(entry.node.location.clone())),
        _ => Err(Diagnostic::error(
            codes.invalid,
            "`schema_version` tiene que ser 1",
            "escribe `schema_version = 1`",
        )
        .at(entry.node.location.clone())),
    }
}

/// Most bytes of a TOML file. Finding positions is slow in a huge one.
const MAX_TOML_BYTES: usize = 256 * 1024;

/// Start of every line of a file, to find positions without reading it again each time.
struct Lines<'a> {
    source: &'a SourceText,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(source: &'a SourceText) -> Self {
        let breaks = source.text.match_indices('\n').map(|(index, _)| index + 1);
        Self {
            source,
            starts: std::iter::once(0).chain(breaks).collect(),
        }
    }

    fn locate(&self, offset: usize) -> Location {
        let line = self.starts.partition_point(|start| *start <= offset);
        let start = self.starts.get(line - 1).copied().unwrap_or(0);
        let before = self.source.text.get(start..offset).unwrap_or_default();
        Location {
            file: self.source.file.clone(),
            line: saturating_u32(line),
            column: saturating_u32(before.chars().count() + 1),
        }
    }
}

fn syntax_error(codes: &Codes, message: impl Into<String>, location: Location) -> Diagnostic {
    Diagnostic::error(codes.syntax, message, "corrige la sintaxis en esa posición").at(location)
}

fn toml_entries(table: &DeTable<'_>, locate: &dyn Fn(usize) -> Location) -> Vec<Entry> {
    table
        .iter()
        .map(|(key, value)| Entry {
            key: key.get_ref().to_string(),
            key_location: locate(key.span().start),
            node: Node {
                value: toml_value(value.get_ref(), locate),
                location: locate(value.span().start),
            },
        })
        .collect()
}

fn toml_value(value: &DeValue<'_>, locate: &dyn Fn(usize) -> Location) -> NodeValue {
    match value {
        DeValue::String(text) => NodeValue::Text(text.to_string()),
        DeValue::Integer(number) => i64::from_str_radix(number.as_str(), number.radix())
            .map_or_else(|_| NodeValue::Text(number.to_string()), NodeValue::Integer),
        DeValue::Float(number) => number
            .as_str()
            .parse()
            .map_or_else(|_| NodeValue::Text(number.to_string()), NodeValue::Float),
        DeValue::Boolean(value) => NodeValue::Bool(*value),
        DeValue::Datetime(moment) => NodeValue::Text(moment.to_string()),
        DeValue::Array(values) => NodeValue::List(
            values
                .iter()
                .map(|value| Node {
                    value: toml_value(value.get_ref(), locate),
                    location: locate(value.span().start),
                })
                .collect(),
        ),
        DeValue::Table(table) => NodeValue::Table(toml_entries(table, locate)),
    }
}

enum YamlValue {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    Text(String),
    List(Vec<Spanned<YamlValue>>),
    Table(Vec<(Spanned<String>, Spanned<YamlValue>)>),
}

fn yaml_node(
    spanned: Spanned<YamlValue>,
    locate: &dyn Fn(&serde_saphyr::Location) -> Location,
) -> Node {
    let location = locate(&spanned.referenced);
    let value = match spanned.value {
        YamlValue::Null => NodeValue::Null,
        YamlValue::Bool(value) => NodeValue::Bool(value),
        YamlValue::Integer(value) => NodeValue::Integer(value),
        YamlValue::Float(value) => NodeValue::Float(value),
        YamlValue::Text(value) => NodeValue::Text(value),
        YamlValue::List(values) => NodeValue::List(
            values
                .into_iter()
                .map(|value| yaml_node(value, locate))
                .collect(),
        ),
        YamlValue::Table(entries) => NodeValue::Table(
            entries
                .into_iter()
                .map(|(key, value)| Entry {
                    key_location: locate(&key.referenced),
                    key: key.value,
                    node: yaml_node(value, locate),
                })
                .collect(),
        ),
    };
    Node { value, location }
}

impl<'de> Deserialize<'de> for YamlValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(YamlVisitor)
    }
}

struct YamlVisitor;

impl<'de> Visitor<'de> for YamlVisitor {
    type Value = YamlValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a YAML value")
    }

    fn visit_unit<E>(self) -> Result<YamlValue, E> {
        Ok(YamlValue::Null)
    }

    fn visit_none<E>(self) -> Result<YamlValue, E> {
        Ok(YamlValue::Null)
    }

    fn visit_bool<E>(self, value: bool) -> Result<YamlValue, E> {
        Ok(YamlValue::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<YamlValue, E> {
        Ok(YamlValue::Integer(value))
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<YamlValue, E> {
        i64::try_from(value)
            .map(YamlValue::Integer)
            .map_err(E::custom)
    }

    fn visit_f64<E>(self, value: f64) -> Result<YamlValue, E> {
        Ok(YamlValue::Float(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<YamlValue, E> {
        Ok(YamlValue::Text(value.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<YamlValue, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = access.next_element()? {
            values.push(value);
        }
        Ok(YamlValue::List(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<YamlValue, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = access.next_entry()? {
            entries.push(entry);
        }
        Ok(YamlValue::Table(entries))
    }
}

fn small(value: u64) -> u32 {
    usize::try_from(value).map_or(u32::MAX, saturating_u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const CODES: Codes = Codes {
        syntax: Code::new("test.syntax"),
        unknown: Code::new("test.unknown"),
        missing: Code::new("test.missing"),
        invalid: Code::new("test.invalid"),
        version: Code::new("test.version"),
    };

    fn source(text: &str) -> SourceText {
        SourceText {
            file: "f".into(),
            text: text.into(),
        }
    }

    fn position(location: &Location) -> (u32, u32) {
        (location.line, location.column)
    }

    #[test]
    fn toml_and_yaml_produce_the_same_values() {
        let from_toml = Node::from_toml(
            &source("a = 1\nb = [true, \"x\"]\n[c]\nd = 1.5\ne = 2026-01-02\nf = 0x10\n"),
            &CODES,
        );
        let from_yaml = Node::from_yaml(
            &source("a: 1\nb: [true, x]\nc:\n  d: 1.5\n  e: 2026-01-02\n  f: 0x10\n"),
            1,
            &CODES,
        );
        let expected = json!({
            "a": 1, "b": [true, "x"], "c": { "d": 1.5, "e": "2026-01-02", "f": 16 }
        });
        assert_eq!(from_toml.unwrap().to_json(), expected);
        assert_eq!(from_yaml.unwrap().to_json(), expected);
    }

    #[test]
    fn yaml_reads_old_booleans_as_text() {
        let node = Node::from_yaml(&source("a: yes\nb: off\nc: 1_000\n"), 1, &CODES).unwrap();
        assert_eq!(
            node.to_json(),
            json!({ "a": "yes", "b": "off", "c": "1_000" })
        );
    }

    #[test]
    fn keys_and_values_know_their_position() {
        for node in [
            Node::from_toml(&source("[t]\n  \"ñ\" = 'é'\n"), &CODES).unwrap(),
            Node::from_yaml(&source("t:\n  \"ñ\":  'é'\n"), 1, &CODES).unwrap(),
        ] {
            let NodeValue::Table(entries) = &node.value else {
                panic!("not a table")
            };
            let inner = &entries[0].table(&CODES).unwrap()[0];
            assert_eq!(position(&inner.key_location), (2, 3));
            assert_eq!(position(&inner.node.location), (2, 9));
        }
    }

    #[test]
    fn yaml_positions_count_from_the_first_line() {
        let error = Node::from_yaml(&source("name: [a\n"), 2, &CODES).unwrap_err();
        assert_eq!(error.code, CODES.syntax);
        assert_eq!(position(&error.location.unwrap()), (2, 7));
    }

    #[test]
    fn rejects_duplicate_keys() {
        assert!(Node::from_yaml(&source("a: 1\na: 2\n"), 1, &CODES).is_err());
        assert!(Node::from_toml(&source("a = 1\na = 2\n"), &CODES).is_err());
    }

    #[test]
    fn explains_errors_in_spanish() {
        let message = |result: Result<Node, Diagnostic>| result.unwrap_err().message;
        let yaml = |text: &str| message(Node::from_yaml(&source(text), 2, &CODES));
        assert_eq!(yaml("a: 1\na: 2\n"), "la clave `a` está repetida");
        assert_eq!(yaml("a: [b\n"), "el YAML no es válido");
        assert_eq!(
            yaml(&("[".repeat(60) + &"]".repeat(60))),
            "el YAML es demasiado complejo"
        );
        let toml = |text: &str| message(Node::from_toml(&source(text), &CODES));
        assert_eq!(toml("a = 1\na = 2\n"), "hay una clave repetida");
        assert_eq!(toml("a = \n"), "el TOML no es válido");
    }

    #[test]
    fn large_documents_are_rejected_before_reading_them() {
        let text = "a = 1\n".repeat(50_000);
        let error = Node::from_toml(&source(&text), &CODES).unwrap_err();
        assert_eq!(error.message, "el archivo ocupa más de 256 KiB");
    }

    #[test]
    fn rejects_alias_bomb() {
        let mut text = String::from("a0: &a0 [x, x, x, x, x, x, x, x]\n");
        for level in 1..10 {
            let previous = vec![format!("*a{}", level - 1); 8].join(", ");
            text.push_str(&format!("a{level}: &a{level} [{previous}]\n"));
        }
        let error = Node::from_yaml(&source(&text), 1, &CODES).unwrap_err();
        assert_eq!(error.code, CODES.syntax);
    }
}
