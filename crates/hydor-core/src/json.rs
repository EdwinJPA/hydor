//! Values and positions inside JSON files that the user also edits.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::id::{ContentHash, InvalidText};

/// Position of a value inside a JSON document. The empty one is the whole document.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct JsonPointer(Vec<String>);

impl JsonPointer {
    /// Pointer made of these keys.
    pub fn new(keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self(keys.into_iter().map(Into::into).collect())
    }

    /// Reads a pointer such as `/hooks/Stop`.
    ///
    /// # Errors
    ///
    /// Fails if it does not start with `/` or has an escape that does not exist.
    pub fn parse(text: &str) -> Result<Self, InvalidText> {
        if text.is_empty() {
            return Ok(Self::default());
        }
        let keys = text.strip_prefix('/').ok_or(InvalidText)?.split('/');
        let keys = keys.map(|key| {
            let mut read = String::with_capacity(key.len());
            let mut characters = key.chars();
            while let Some(character) = characters.next() {
                read.push(match character {
                    '~' => match characters.next() {
                        Some('0') => '~',
                        Some('1') => '/',
                        _ => return Err(InvalidText),
                    },
                    other => other,
                });
            }
            Ok(read)
        });
        keys.collect::<Result<_, _>>().map(Self)
    }

    /// Keys from the root.
    pub fn keys(&self) -> &[String] {
        &self.0
    }

    /// Every value that contains it, from the root.
    pub fn parents(&self) -> impl Iterator<Item = Self> {
        (0..self.0.len()).map(|length| Self(self.0[..length].to_vec()))
    }

    /// The pointer and every value that contains it, from the root.
    pub fn with_parents(&self) -> impl Iterator<Item = Self> {
        (0..=self.0.len()).map(|length| Self(self.0[..length].to_vec()))
    }
}

impl fmt::Display for JsonPointer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for key in &self.0 {
            let key = key.replace('~', "~0").replace('/', "~1");
            write!(formatter, "/{key}")?;
        }
        Ok(())
    }
}

impl From<JsonPointer> for String {
    fn from(pointer: JsonPointer) -> Self {
        pointer.to_string()
    }
}

impl TryFrom<String> for JsonPointer {
    type Error = InvalidText;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

/// Hash of a value, whatever its format: with sorted keys and without spaces.
pub fn hash(value: &Value) -> ContentHash {
    ContentHash::of(value.to_string().as_bytes())
}

/// Place of a JSON file where Hydor puts something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JsonPlace<'a> {
    /// A key of an object, which is whole of Hydor.
    Key(&'a JsonPointer),
    /// An array with entries of anybody.
    Array(&'a JsonPointer),
}

impl<'a> JsonPlace<'a> {
    /// Position of the key or the array.
    pub fn pointer(self) -> &'a JsonPointer {
        match self {
            Self::Key(pointer) | Self::Array(pointer) => pointer,
        }
    }

    /// Objects and arrays that must exist to put something there, from the root.
    pub fn containers(self) -> Vec<JsonPointer> {
        match self {
            Self::Key(pointer) => pointer.parents().collect(),
            Self::Array(pointer) => pointer.with_parents().collect(),
        }
    }
}

/// The text is not JSON, or it has something else where an object or an array is expected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidJson {
    /// Line, starting at 1.
    pub line: u32,
    /// Column, starting at 1.
    pub column: u32,
    /// What is wrong.
    pub message: String,
}

/// What matters of a JSON file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsonFile {
    /// Entries of the arrays that exist.
    pub arrays: BTreeMap<JsonPointer, Vec<Value>>,
    /// Values of the keys that exist.
    pub keys: BTreeMap<JsonPointer, Value>,
    /// Those arrays, and the objects above them and above the keys, that exist.
    pub containers: BTreeSet<JsonPointer>,
    /// Keys, or entries of an array with their position, where somebody wrote a comment.
    pub commented: BTreeSet<(JsonPointer, Option<usize>)>,
}

impl JsonFile {
    /// Entries of an array. One that does not exist has none.
    pub fn entries(&self, array: &JsonPointer) -> &[Value] {
        self.arrays.get(array).map_or(&[], Vec::as_slice)
    }
}

/// Change of one entry of an array or of one key. Every position is the one before changing anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonEdit {
    /// Add it at the end.
    Insert(Value),
    /// Put another one in its place.
    Replace {
        /// Position.
        index: usize,
        /// Hash of the entry that is there.
        old: ContentHash,
        /// New entry.
        value: Value,
    },
    /// Remove it.
    Remove {
        /// Position.
        index: usize,
        /// Hash of the entry that is there.
        old: ContentHash,
    },
    /// Give a value to a key.
    Set {
        /// Hash of the value that it has, or nothing.
        old: Option<ContentHash>,
        /// New value.
        value: Value,
    },
    /// Remove a key.
    Unset {
        /// Hash of the value that it has.
        old: ContentHash,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pointers_read_what_they_write() {
        for (text, keys) in [
            ("", &[][..]),
            ("/hooks/Stop", &["hooks", "Stop"]),
            ("/a~1b/c~0d/", &["a/b", "c~d", ""]),
            ("/~01", &["~1"]),
        ] {
            let pointer = JsonPointer::parse(text).unwrap();
            assert_eq!(pointer, JsonPointer::new(keys.iter().copied()));
            assert_eq!(pointer.to_string(), text);
        }
        for text in ["hooks", "/a~", "/a~2b"] {
            assert!(JsonPointer::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn knows_what_contains_a_pointer() {
        let pointer = JsonPointer::new(["hooks", "Stop"]);
        let parents = pointer.with_parents();
        let parents: Vec<String> = parents.map(|pointer| pointer.to_string()).collect();
        assert_eq!(parents, ["", "/hooks", "/hooks/Stop"]);
    }

    #[test]
    fn format_does_not_change_the_hash() {
        let read = |text| hash(&serde_json::from_str(text).unwrap());
        assert_eq!(
            read(r#"{"b": [1, 2], "a": "\u00e9"}"#),
            read(r#"{"a":"é","b":[1,2]}"#)
        );
        assert_ne!(hash(&json!([1, 2])), hash(&json!([2, 1])));
        assert_ne!(hash(&json!("1")), hash(&json!(1)));
    }
}
