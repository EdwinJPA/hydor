//! Changes entries of a JSON text and leaves everything else as the user wrote it. No disk here.

use std::collections::BTreeSet;

use hydor_core::id::ContentHash;
use hydor_core::json::{InvalidJson, JsonEdit, JsonFile, JsonPlace, JsonPointer, hash};
use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{
    CstArray, CstContainerNode, CstInputValue, CstLeafNode, CstNode, CstObject, CstObjectProp,
    CstRootNode,
};
use serde_json::Value;

/// Text after changing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Edited {
    /// New text, or nothing if the file has to be deleted.
    pub(crate) text: Option<String>,
    /// Objects and arrays that Hydor created and that are still there.
    pub(crate) containers: BTreeSet<JsonPointer>,
}

/// What matters of a text to change some of its places.
pub(crate) fn read<'a>(
    text: &str,
    places: impl IntoIterator<Item = JsonPlace<'a>>,
) -> Result<JsonFile, InvalidJson> {
    let document = Document::parse(text)?;
    let mut file = JsonFile::default();
    for place in places {
        match place {
            JsonPlace::Key(pointer) => {
                let value = document
                    .find(pointer)?
                    .and_then(|value| value.to_serde_value());
                file.keys
                    .extend(value.map(|value| (pointer.clone(), value)));
                let property = document.property(pointer)?;
                if property.is_some_and(|property| has_comment_inside(&property.into())) {
                    file.commented.insert((pointer.clone(), None));
                }
            }
            JsonPlace::Array(pointer) => {
                if let Some(array) = document.array(pointer)? {
                    let entries = array.elements().into_iter();
                    let entries = entries.map(|entry| entry.to_serde_value().unwrap_or_default());
                    file.arrays.insert(pointer.clone(), entries.collect());
                    let entries = array.elements().into_iter().enumerate();
                    let commented = entries.filter(|(_, entry)| has_comment_inside(entry));
                    let commented = commented.map(|(index, _)| (pointer.clone(), Some(index)));
                    file.commented.extend(commented);
                }
            }
        }
        for container in place.containers() {
            if document.find(&container)?.is_some() {
                file.containers.insert(container);
            }
        }
    }
    Ok(file)
}

/// Changes a text, or a file that does not exist. `ours` are the objects and arrays that Hydor
/// created before: they go away if they are left empty.
pub(crate) fn apply_edits(
    text: Option<&str>,
    edits: &[(&JsonPointer, &JsonEdit)],
    ours: &BTreeSet<JsonPointer>,
) -> Result<Edited, InvalidJson> {
    let old = text.unwrap_or("{}\n");
    let mut document = Document::parse(old)?;
    document.mark = unused_mark(old, edits);
    let mut containers = ours.clone();
    if text.is_none() {
        containers.insert(JsonPointer::default());
    }
    let mut changes = Vec::new();
    for (pointer, edit) in edits {
        let entry = |index: usize, old: &ContentHash| {
            let array = document.array(pointer)?;
            let entries = array.as_ref().map(CstArray::elements).unwrap_or_default();
            let entry = entries.into_iter().nth(index);
            let entry = entry.filter(|entry| {
                entry
                    .to_serde_value()
                    .is_some_and(|value| hash(&value) == *old)
            });
            entry.ok_or_else(|| document.invalid(None, "una entrada cambió de sitio"))
        };
        changes.push(match edit {
            JsonEdit::Insert(value) => {
                document.array(pointer)?;
                Change::Insert(pointer, value)
            }
            JsonEdit::Replace { index, old, value } => Change::Replace(entry(*index, old)?, value),
            JsonEdit::Remove { index, old } => Change::Remove(entry(*index, old)?),
            JsonEdit::Set { old, value } => {
                document.expect(pointer, *old)?;
                Change::Set(pointer, value)
            }
            JsonEdit::Unset { old } => {
                document.expect(pointer, Some(*old))?;
                Change::Unset(pointer)
            }
        });
    }
    for change in changes {
        match change {
            Change::Insert(pointer, value) => {
                document
                    .create(pointer, &mut containers)
                    .append(input(value));
            }
            Change::Replace(entry, value) => replace(entry, input(value)),
            Change::Remove(entry) => {
                if has_comment_behind(&entry) {
                    replace(entry, CstInputValue::String(document.mark.clone()));
                } else {
                    entry.remove();
                }
            }
            Change::Set(pointer, value) => document.set(pointer, input(value), &mut containers),
            Change::Unset(pointer) => {
                document.remove(pointer)?;
            }
        }
    }
    for pointer in containers.clone().iter().rev() {
        if document.remove_if_empty(pointer)? {
            containers.remove(pointer);
        }
    }
    let mark = std::mem::take(&mut document.mark);
    let text = document.into_text().map(|text| cut_marks(text, &mark));
    text.as_deref().map(Document::parse).transpose()?;
    Ok(Edited { text, containers })
}

/// Whether there is a comment anywhere inside.
fn has_comment_inside(node: &CstNode) -> bool {
    let mut nodes = node.children();
    while let Some(node) = nodes.pop() {
        if node.is_comment() {
            return true;
        }
        nodes.extend(node.children());
    }
    false
}

/// Whether a comment follows on the same line, also after the comma.
fn has_comment_behind(node: &CstNode) -> bool {
    let is_between = |node: &CstNode| node.is_whitespace() || node.token_char() == Some(',');
    let mut next = node.next_siblings().skip_while(is_between);
    next.next().is_some_and(|next| next.is_comment())
}

/// Name for what goes away from the text afterwards, because the editor would also remove the comment
/// that the user wrote behind it. It is neither in the file nor in what is written to it.
fn unused_mark(text: &str, edits: &[(&JsonPointer, &JsonEdit)]) -> String {
    let written = edits.iter().map(|(pointer, edit)| match edit {
        JsonEdit::Insert(value) | JsonEdit::Replace { value, .. } | JsonEdit::Set { value, .. } => {
            format!("{pointer} {value}")
        }
        JsonEdit::Remove { .. } | JsonEdit::Unset { .. } => pointer.to_string(),
    });
    let all: Vec<String> = written.chain([text.to_owned()]).collect();
    let mut marks = (0..).map(|number| format!("hydor-{number}"));
    let is_unused = |mark: &String| !all.iter().any(|text| text.contains(mark));
    marks.find(is_unused).unwrap_or_default()
}

/// Removes what has the mark, with its comma and the space before it.
fn cut_marks(mut text: String, mark: &str) -> String {
    let mark = format!("\"{mark}\"");
    while let Some(start) = text.find(&mark) {
        let after_name = start + mark.len();
        let value = text[after_name..].trim_start().strip_prefix(':');
        let end = match value {
            Some(value) => text.len() - value.trim_start()["null".len()..].len(),
            None => after_name,
        };
        let before = text[..start].trim_end();
        let (from, to) = if before.ends_with(',') {
            (before.len() - 1, end)
        } else {
            let after = text[end..].trim_start();
            let has_comma = after.starts_with(',');
            let to = text.len() - after.len() + usize::from(has_comma);
            (start, if has_comma { to } else { end })
        };
        text.replace_range(from..to, "");
    }
    text
}

enum Change<'a> {
    Insert(&'a JsonPointer, &'a Value),
    Replace(CstNode, &'a Value),
    Remove(CstNode),
    Set(&'a JsonPointer, &'a Value),
    Unset(&'a JsonPointer),
}

/// JSON with comments, but without the rest of what JSON5 allows.
const SYNTAX: ParseOptions = ParseOptions {
    allow_comments: true,
    allow_trailing_commas: true,
    allow_loose_object_property_names: false,
    allow_missing_commas: false,
    allow_single_quoted_strings: false,
    allow_hexadecimal_numbers: false,
    allow_unary_plus_numbers: false,
    allow_bare_decimal_point_numbers: false,
    allow_non_finite_numbers: false,
    allow_extended_string_escapes: false,
};

const BYTE_ORDER_MARK: char = '\u{feff}';

struct Document {
    root: CstRootNode,
    object: CstObject,
    has_mark: bool,
    /// Name of what is cut from the text at the end.
    mark: String,
    is_deleted: std::cell::Cell<bool>,
}

impl Document {
    fn parse(text: &str) -> Result<Self, InvalidJson> {
        let content = text.strip_prefix(BYTE_ORDER_MARK);
        let root =
            CstRootNode::parse(content.unwrap_or(text), &SYNTAX).map_err(|error| InvalidJson {
                line: small(error.line_display()),
                column: small(error.column_display()),
                message: "el JSON no es válido".to_owned(),
            })?;
        let Some(object) = root.object_value() else {
            return Err(InvalidJson {
                line: 1,
                column: 1,
                message: "se esperaba un objeto".to_owned(),
            });
        };
        Ok(Self {
            object,
            root,
            has_mark: content.is_some(),
            mark: String::new(),
            is_deleted: std::cell::Cell::new(false),
        })
    }

    /// Value at a pointer whose parents are objects, if it exists.
    fn find(&self, pointer: &JsonPointer) -> Result<Option<CstNode>, InvalidJson> {
        let mut object = self.object.clone();
        let mut found: CstNode = self.object.clone().into();
        for (depth, key) in pointer.keys().iter().enumerate() {
            if depth > 0 {
                object = match found.as_object() {
                    Some(object) => object,
                    None => return Err(self.invalid(Some(&found), "se esperaba un objeto")),
                };
            }
            let properties = object.properties().into_iter();
            let mut same = properties.filter(|one| one.decoded_name().as_deref() == Some(key));
            let Some(value) = same.next().and_then(|property| property.value()) else {
                return Ok(None);
            };
            if let Some(repeated) = same.next() {
                let message = format!("la clave `{key}` está repetida");
                return Err(self.invalid(Some(&repeated.into()), &message));
            }
            found = value;
        }
        Ok(Some(found))
    }

    fn array(&self, pointer: &JsonPointer) -> Result<Option<CstArray>, InvalidJson> {
        let Some(found) = self.find(pointer)? else {
            return Ok(None);
        };
        match found.as_array() {
            Some(array) => Ok(Some(array)),
            None => Err(self.invalid(Some(&found), "se esperaba un arreglo")),
        }
    }

    /// Array at a pointer that was already checked. What is missing is created and noted.
    fn create(&self, pointer: &JsonPointer, created: &mut BTreeSet<JsonPointer>) -> CstArray {
        if matches!(self.find(pointer), Ok(None)) {
            created.insert(pointer.clone());
        }
        let (object, key) = self.parent(pointer, created);
        object.array_value_or_set(key)
    }

    /// Object that holds a pointer that was already checked, and its last key.
    fn parent<'a>(
        &self,
        pointer: &'a JsonPointer,
        created: &mut BTreeSet<JsonPointer>,
    ) -> (CstObject, &'a str) {
        for part in pointer.parents() {
            if matches!(self.find(&part), Ok(None)) {
                created.insert(part);
            }
        }
        let (last, parents) = match pointer.keys() {
            [parents @ .., last] => (last.as_str(), parents),
            [] => ("", &[][..]),
        };
        let mut object = self.object.clone();
        for key in parents {
            object = object.object_value_or_set(key);
        }
        (object, last)
    }

    /// Gives a value to a key that was already checked.
    fn set(
        &self,
        pointer: &JsonPointer,
        value: CstInputValue,
        created: &mut BTreeSet<JsonPointer>,
    ) {
        let (object, key) = self.parent(pointer, created);
        match self.property(pointer) {
            Ok(Some(property)) => property.set_value(value),
            _ => drop(object.append(key, value)),
        }
    }

    fn property(&self, pointer: &JsonPointer) -> Result<Option<CstObjectProp>, InvalidJson> {
        let found = self.find(pointer)?;
        let parent = found.and_then(|found| found.parent());
        Ok(parent.and_then(|parent| parent.as_object_prop()))
    }

    /// Checks that a key has the value that the plan saw.
    fn expect(&self, pointer: &JsonPointer, old: Option<ContentHash>) -> Result<(), InvalidJson> {
        let found = self.find(pointer)?.and_then(|found| found.to_serde_value());
        if found.as_ref().map(hash) == old {
            Ok(())
        } else {
            Err(self.invalid(None, "una clave cambió"))
        }
    }

    /// Removes an object or array that holds nothing, not even a comment.
    fn remove_if_empty(&self, pointer: &JsonPointer) -> Result<bool, InvalidJson> {
        let Some(found) = self.find(pointer)? else {
            return Ok(true);
        };
        let has_content = |nodes: Vec<CstNode>| {
            nodes
                .iter()
                .any(|node| node.is_comment() || !(node.is_trivia() || node.is_token()))
        };
        if has_content(found.children()) {
            return Ok(false);
        }
        if pointer.keys().is_empty() {
            let around = self.root.children().into_iter();
            let has_comments = around.clone().any(|node| node.is_comment());
            self.is_deleted.set(!has_comments);
            return Ok(!has_comments);
        }
        self.remove(pointer)?;
        Ok(true)
    }

    /// Removes a key, but not the comment behind it.
    fn remove(&self, pointer: &JsonPointer) -> Result<(), InvalidJson> {
        if let Some(property) = self.property(pointer)? {
            if has_comment_behind(&property.clone().into()) {
                drop(property.replace_with(&self.mark, CstInputValue::Null));
            } else {
                property.remove();
            }
        }
        Ok(())
    }

    fn into_text(self) -> Option<String> {
        let mark = if self.has_mark { "\u{feff}" } else { "" };
        (!self.is_deleted.get()).then(|| format!("{mark}{}", self.root))
    }

    /// Error at a node, or at the beginning.
    fn invalid(&self, node: Option<&CstNode>, message: &str) -> InvalidJson {
        let mut before = Vec::new();
        let mut current = node.cloned();
        while let Some(node) = current {
            before.extend(node.previous_siblings().map(|sibling| sibling.to_string()));
            current = node.parent().map(CstNode::from);
        }
        let before: String = before.into_iter().rev().collect();
        let line_start = before.rfind('\n').map_or(0, |index| index + 1);
        InvalidJson {
            line: small(before.matches('\n').count() + 1),
            column: small(before[line_start..].chars().count() + 1),
            message: message.to_owned(),
        }
    }
}

fn replace(entry: CstNode, value: CstInputValue) {
    match entry {
        CstNode::Container(CstContainerNode::Object(object)) => drop(object.replace_with(value)),
        CstNode::Container(CstContainerNode::Array(array)) => drop(array.replace_with(value)),
        CstNode::Leaf(CstLeafNode::StringLit(text)) => drop(text.replace_with(value)),
        CstNode::Leaf(CstLeafNode::NumberLit(number)) => drop(number.replace_with(value)),
        CstNode::Leaf(CstLeafNode::BooleanLit(boolean)) => drop(boolean.replace_with(value)),
        CstNode::Leaf(CstLeafNode::NullKeyword(null)) => drop(null.replace_with(value)),
        _ => {}
    }
}

fn input(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(value) => CstInputValue::Bool(*value),
        Value::Number(number) => CstInputValue::Number(number.to_string()),
        Value::String(text) => CstInputValue::String(text.clone()),
        Value::Array(values) => CstInputValue::Array(values.iter().map(input).collect()),
        Value::Object(object) => {
            let properties = object.iter();
            let properties = properties.map(|(key, value)| (key.clone(), input(value)));
            CstInputValue::Object(properties.collect())
        }
    }
}

fn small(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn stop() -> JsonPointer {
        JsonPointer::new(["hooks", "Stop"])
    }

    fn entry(command: &str) -> Value {
        json!({"hooks": [{"type": "command", "command": command}]})
    }

    fn none() -> BTreeSet<JsonPointer> {
        BTreeSet::new()
    }

    /// Adds an entry, changes it for another and removes it.
    fn round_trip(original: Option<&str>) -> (String, Option<String>) {
        let array = stop();
        let first = JsonEdit::Insert(entry("uno"));
        let added = apply_edits(original, &[(&array, &first)], &none()).unwrap();
        let text = added.text.unwrap();
        let index = read(&text, [JsonPlace::Array(&array)])
            .unwrap()
            .entries(&array)
            .len()
            - 1;
        let second = JsonEdit::Replace {
            index,
            old: hash(&entry("uno")),
            value: entry("dos"),
        };
        let changed = apply_edits(Some(&text), &[(&array, &second)], &added.containers).unwrap();
        let changed_text = changed.text.unwrap();
        assert_eq!(
            read(&changed_text, [JsonPlace::Array(&array)])
                .unwrap()
                .entries(&array)[index],
            entry("dos")
        );
        assert_eq!(changed_text, text.replace("uno", "dos"));
        let last = JsonEdit::Remove {
            index,
            old: hash(&entry("dos")),
        };
        let edits = [(&array, &last)];
        let removed = apply_edits(Some(&changed_text), &edits, &changed.containers).unwrap();
        assert_eq!(removed.containers, none());
        (text, removed.text)
    }

    const FORMATS: &[&str] = &[
        "{\n  \"permissions\": {\n    \"allow\": [\"Bash(ls)\"]\n  }\n}\n",
        "{\n    \"hooks\": {\n        \"Stop\": [\n            {\n                \"hooks\": []\n            }\n        ]\n    },\n    \"z\": 1.50\n}\n",
        "{\n\t\"hooks\": {\n\t\t\"PreToolUse\": [\n\t\t\t{\"matcher\": \"Bash\", \"hooks\": []}\n\t\t]\n\t}\n}\n",
        "{\r\n  \"a\": 1,\r\n  \"hooks\": {\r\n    \"Stop\": [\r\n      {\"hooks\": []}\r\n    ]\r\n  }\r\n}\r\n",
        "// arriba\n{\n  // dentro\n  \"a\": 1, // al lado\n  \"hooks\": {\n    /* antes */\n    \"Stop\": [\n      // primera\n      {\"hooks\": []} // última\n    ]\n  }\n}\n// abajo\n",
        "{\n  \"a\": 1\n}",
        "{\n  \"hooks\": {\n    \"Stop\": []\n  }\n}\n",
        "{}",
        "{}\n",
        "\u{feff}{\n  \"a\": 1\n}\n",
    ];

    #[test]
    fn round_trip_preserves_bytes() {
        for original in FORMATS {
            let (text, after) = round_trip(Some(original));
            assert_eq!(after.as_deref(), Some(*original), "{text}");
        }
    }

    #[test]
    fn follows_the_format_of_the_file() {
        let (text, _) = round_trip(Some(FORMATS[1]));
        let expected = "            {\n                \"hooks\": []\n            },\n            {\n                \"hooks\": [\n                    {\n                        \"command\": \"uno\",\n                        \"type\": \"command\"\n                    }\n                ]\n            }\n        ]\n";
        assert!(text.contains(expected), "{text}");
        let (text, _) = round_trip(Some(FORMATS[2]));
        assert!(
            text.contains("\n\t\t\"Stop\": [\n\t\t\t{\n\t\t\t\t\"hooks\": ["),
            "{text}"
        );
        let (text, _) = round_trip(Some(FORMATS[3]));
        assert_eq!(
            text.matches('\n').count(),
            text.matches("\r\n").count(),
            "{text}"
        );
        assert!(!round_trip(Some(FORMATS[5])).0.ends_with('\n'));
    }

    #[test]
    fn a_new_file_goes_away() {
        let (text, after) = round_trip(None);
        let expected = "{\n  \"hooks\": {\n    \"Stop\": [\n      {\n        \"hooks\": [\n          {\n            \"command\": \"uno\",\n            \"type\": \"command\"\n          }\n        ]\n      }\n    ]\n  }\n}\n";
        assert_eq!(text, expected);
        assert_eq!(after, None);
    }

    #[test]
    fn inline_containers_keep_data() {
        let original = "{\"a\": 1, \"hooks\": {\"Stop\": [{\"hooks\": []}]}}";
        let (_, after) = round_trip(Some(original));
        let read = |text: &str| -> Value { serde_json::from_str(text).unwrap() };
        assert_eq!(read(&after.unwrap()), read(original));
    }

    /// Adds a key, changes its value and removes it.
    fn key_round_trip(original: Option<&str>) -> (String, Option<String>) {
        let key = JsonPointer::new(["mcpServers", "db"]);
        let value = |text: &str| json!({"command": text});
        let add = JsonEdit::Set {
            old: None,
            value: value("uno"),
        };
        let added = apply_edits(original, &[(&key, &add)], &none()).unwrap();
        let text = added.text.unwrap();
        let change = JsonEdit::Set {
            old: Some(hash(&value("uno"))),
            value: value("dos"),
        };
        let edits = [(&key, &change)];
        let changed = apply_edits(Some(&text), &edits, &added.containers).unwrap();
        let changed_text = changed.text.unwrap();
        assert_eq!(changed_text, text.replace("uno", "dos"));
        let found = read(&changed_text, [JsonPlace::Key(&key)]).unwrap();
        assert_eq!(
            (&found.keys[&key], found.containers.len()),
            (&value("dos"), 2)
        );
        let remove = JsonEdit::Unset {
            old: hash(&value("dos")),
        };
        let edits = [(&key, &remove)];
        let removed = apply_edits(Some(&changed_text), &edits, &changed.containers).unwrap();
        assert_eq!(removed.containers, none());
        (text, removed.text)
    }

    #[test]
    fn keys_round_trip_preserves_bytes() {
        let servers = "{\n\t\"mcpServers\": {\n\t\t// del equipo\n\t\t\"github\": {\"type\": \"http\"}\n\t}\n}\n";
        for original in FORMATS
            .iter()
            .chain(&[servers, "{\r\n  \"mcpServers\": {}\r\n}"])
        {
            let (text, after) = key_round_trip(Some(original));
            assert_eq!(after.as_deref(), Some(*original), "{text}");
        }
        let (text, _) = key_round_trip(Some(servers));
        assert!(
            text.contains("{\"type\": \"http\"},\n\t\t\"db\": {\n\t\t\t\"command\""),
            "{text}"
        );
        assert_eq!(key_round_trip(None).1, None);
    }

    #[test]
    fn comments_behind_the_last_one_survive() {
        for original in [
            "{\"mcpServers\": {\"github\": {} /* del equipo */ }}",
            "{\n  \"mcpServers\": {\n    \"github\": {} // del equipo\n  }\n}\n",
            "{\n  \"mcpServers\": { \"github\": {} /* del equipo */ }\n}\n",
            "{\n  \"mcpServers\": { /* del equipo */ }\n}\n",
            "{\n  \"mcpServers\": {\n    \"github\": {} /* del equipo */ }\n}\n",
        ] {
            let (_, after) = key_round_trip(Some(original));
            let after = after.unwrap();
            assert_eq!(after.matches("del equipo").count(), 1, "{after}");
            assert!(
                !after.contains("hydor") && !after.contains("dos"),
                "{after}"
            );
            assert!(
                read(
                    &after,
                    [JsonPlace::Key(&JsonPointer::new(["mcpServers", "github"]))]
                )
                .is_ok(),
                "{after}"
            );
        }
        for original in [
            "{\"hooks\": {\"Stop\": [{} /* mío */ ]}}",
            "{\"hooks\": {\"Stop\": [ /* mío */ ]}}",
            "{\n  \"hooks\": {\n    \"Stop\": [ {} /* mío */ ]\n  }\n}\n",
        ] {
            let after = round_trip(Some(original)).1.unwrap();
            assert_eq!(after.matches("mío").count(), 1, "{after}");
            assert!(
                !after.contains("hydor") && !after.contains("dos"),
                "{after}"
            );
            assert!(read(&after, [JsonPlace::Array(&stop())]).is_ok(), "{after}");
        }
    }

    #[test]
    fn comments_after_what_hydor_created_survive() {
        let key = JsonPointer::new(["mcpServers", "db"]);
        let set = JsonEdit::Set {
            old: None,
            value: json!({"a": [1]}),
        };
        let unset = JsonEdit::Unset {
            old: hash(&json!({"a": [1]})),
        };
        let added = apply_edits(None, &[(&key, &set)], &none()).unwrap();
        let text = added.text.unwrap();
        for (place, comment) in [
            ("\n  }\n}", "\n  } // mío\n}"),
            ("\n    }\n", "\n    } // mío\n"),
            ("{\n  \"mcp", "// mío\n{\n  \"mcp"),
            ("}\n", "}\n// mío\n"),
        ] {
            let start = text.rfind(place).unwrap();
            let edited = format!(
                "{}{comment}{}",
                &text[..start],
                &text[start + place.len()..]
            );
            let after = apply_edits(Some(&edited), &[(&key, &unset)], &added.containers);
            let after = after.unwrap().text.unwrap();
            assert_eq!(after.matches("// mío").count(), 1, "{edited}{after}");
            assert!(!after.contains("db") && !after.contains("hydor"), "{after}");
            assert!(read(&after, [JsonPlace::Key(&key)]).is_ok(), "{after}");
        }
    }

    #[test]
    fn comments_after_the_comma_survive() {
        let key = JsonPointer::new(["k", "b"]);
        let unset = JsonEdit::Unset {
            old: hash(&json!(1)),
        };
        for (before, expected) in [
            (
                "{\"k\": {\n  \"a\": 0,\n  \"b\": 1, // mío\n  \"c\": 2\n}}",
                json!({"a": 0, "c": 2}),
            ),
            (
                "{\"k\": {\n  \"b\": 1, // mío\n  \"c\": 2\n}}",
                json!({"c": 2}),
            ),
            ("{\"k\": {\n  \"b\": 1, // mío\n}}", json!({})),
            ("{\"k\": {\"b\": 1, /* mío */ \"c\": 2}}", json!({"c": 2})),
        ] {
            let after = apply_edits(Some(before), &[(&key, &unset)], &none());
            let after = after.unwrap().text.unwrap();
            assert_eq!(after.matches("mío").count(), 1, "{after}");
            let place = JsonPointer::new(["k"]);
            let found = read(&after, [JsonPlace::Key(&place)]).unwrap();
            assert_eq!(found.keys[&place], expected, "{after}");
        }
        let array = JsonPointer::new(["x"]);
        let remove = JsonEdit::Remove {
            index: 1,
            old: hash(&json!(1)),
        };
        let before = "{\"x\": [\n  0,\n  1, // mío\n  2\n]}";
        let after = apply_edits(Some(before), &[(&array, &remove)], &none());
        let after = after.unwrap().text.unwrap();
        assert_eq!(after.matches("// mío").count(), 1, "{after}");
        let found = read(&after, [JsonPlace::Array(&array)]).unwrap();
        assert_eq!(found.entries(&array), [json!(0), json!(2)]);
    }

    #[test]
    fn no_value_is_taken_for_a_mark() {
        let (key, gone) = (JsonPointer::new(["k", "a"]), JsonPointer::new(["k", "b"]));
        for text in ["\u{1}hydor", "hydor-0", "hydor-1", "ñ"] {
            let value = json!({text: [text, "abñdef"], "x": text});
            let set = JsonEdit::Set {
                old: None,
                value: value.clone(),
            };
            let unset = JsonEdit::Unset {
                old: hash(&json!(text)),
            };
            let before = json!({"k": {"b": text}, "otra": text}).to_string();
            let before = before.replace("},", " // mío\n},");
            let edits = [(&key, &set), (&gone, &unset)];
            let after = apply_edits(Some(&before), &edits, &none());
            let after = after.unwrap().text.unwrap();
            let other = JsonPointer::new(["otra"]);
            let places = [&key, &gone, &other].map(JsonPlace::Key);
            let found = read(&after, places).unwrap().keys;
            let expected = BTreeMap::from([(key.clone(), value), (other, json!(text))]);
            assert_eq!(found, expected, "{after}");
            assert!(after.contains("mío"), "{after}");
        }
    }

    #[test]
    fn comments_inside_are_seen() {
        let (key, array) = (JsonPointer::new(["k", "a"]), JsonPointer::new(["x"]));
        let places = [JsonPlace::Key(&key), JsonPlace::Array(&array)];
        let commented = |text: &str| read(text, places).unwrap().commented;
        let plain = "// a\n{\n  /* b */ \"k\": { // c\n \"a\": {\"b\": 1} // d\n},\n\"x\": [ /* e */ 1 /* f */, 2]}";
        assert_eq!(commented(plain), BTreeSet::new());
        for value in ["/* a */ {\"b\": 1}", "{\"b\": [[/* a */]]}", "{ // a\n}"] {
            let found = commented(&format!("{{\"k\": {{\"a\": {value}}}}}"));
            assert_eq!(found, BTreeSet::from([(key.clone(), None)]), "{value}");
        }
        let found = commented("{\"x\": [1, {\"b\": 1 /* a */}, [2]]}");
        assert_eq!(found, BTreeSet::from([(array.clone(), Some(1))]));
    }

    #[test]
    fn a_key_that_changed_is_left_alone() {
        let key = JsonPointer::new(["a", "b"]);
        let text = "{\"a\": {\"b\": 1}}";
        let edits = [
            JsonEdit::Set {
                old: None,
                value: json!(2),
            },
            JsonEdit::Set {
                old: Some(hash(&json!(3))),
                value: json!(2),
            },
            JsonEdit::Unset {
                old: hash(&json!(3)),
            },
        ];
        for edit in &edits {
            assert!(
                apply_edits(Some(text), &[(&key, edit)], &none()).is_err(),
                "{edit:?}"
            );
        }
        let deep = JsonPointer::new(["a", "b", "c"]);
        assert!(read(text, [JsonPlace::Key(&deep)]).is_err());
    }

    #[test]
    fn keeps_what_the_user_adds_to_a_container_of_hydor() {
        let array = stop();
        let added = apply_edits(None, &[(&array, &JsonEdit::Insert(entry("uno")))], &none());
        let added = added.unwrap();
        let text = added.text.unwrap();
        let remove = JsonEdit::Remove {
            index: 0,
            old: hash(&entry("uno")),
        };
        for (from, to, left) in [
            ("\"Stop\": [\n", "\"Stop\": [\n      // mío\n", "// mío"),
            (
                "{\n  \"hooks\"",
                "{\n  \"model\": \"opus\",\n  \"hooks\"",
                "opus",
            ),
        ] {
            let edited = text.replacen(from, to, 1);
            assert_ne!(edited, text);
            let after = apply_edits(Some(&edited), &[(&array, &remove)], &added.containers);
            let after = after.unwrap().text.unwrap();
            assert!(after.contains(left) && !after.contains("uno"), "{after}");
        }
    }

    #[test]
    fn several_edits_use_the_original_positions() {
        let array = stop();
        let entries: Vec<Value> = ["a", "b", "c", "d"].map(entry).to_vec();
        let text = json!({"hooks": {"Stop": entries}}).to_string();
        let old = |name| hash(&entry(name));
        let edits = [
            JsonEdit::Remove {
                index: 0,
                old: old("a"),
            },
            JsonEdit::Insert(entry("e")),
            JsonEdit::Replace {
                index: 1,
                old: old("b"),
                value: entry("B"),
            },
            JsonEdit::Remove {
                index: 2,
                old: old("c"),
            },
        ];
        let edits: Vec<_> = edits.iter().map(|edit| (&array, edit)).collect();
        let after = apply_edits(Some(&text), &edits, &none())
            .unwrap()
            .text
            .unwrap();
        let expected = ["B", "d", "e"].map(entry).to_vec();
        assert_eq!(
            read(&after, [JsonPlace::Array(&array)])
                .unwrap()
                .entries(&array),
            expected
        );
    }

    #[test]
    fn rejects_what_it_does_not_understand() {
        for (text, line, column) in [
            ("{\n<<<<<<< HEAD\n}", 2, 1),
            ("", 1, 1),
            ("// nada\n", 1, 1),
            ("[]", 1, 1),
            ("{\n  \"a\": 1,\n  \"hooks\": []\n}", 3, 12),
            ("{\"hooks\": {\"Stop\": {}}}", 1, 20),
            ("{\"hooks\": {\"Stop\": null}}", 1, 20),
            ("{\"hooks\": {},\n \"hooks\": {}}", 2, 2),
            ("{hooks: {}}", 1, 2),
        ] {
            let error = read(text, [JsonPlace::Array(&stop())]).unwrap_err();
            assert_eq!(
                (error.line, error.column),
                (line, column),
                "{text}: {error:?}"
            );
            let insert = JsonEdit::Insert(entry("uno"));
            assert!(apply_edits(Some(text), &[(&stop(), &insert)], &none()).is_err());
        }
    }

    #[test]
    fn an_entry_that_is_not_the_expected_one_is_left_alone() {
        let text = json!({"hooks": {"Stop": [entry("mío")]}}).to_string();
        for index in [0, 7] {
            let remove = JsonEdit::Remove {
                index,
                old: hash(&entry("uno")),
            };
            assert!(apply_edits(Some(&text), &[(&stop(), &remove)], &none()).is_err());
        }
    }
}
