//! Identifiers and paths that cannot be built with unsafe values.

use std::fmt;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The text is not a valid identifier, path or hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidText;

impl fmt::Display for InvalidText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid identifier, path or hash")
    }
}

impl std::error::Error for InvalidText {}

/// Writes a type as text and validates it when it is read.
macro_rules! serialized_as_text {
    ($type:ty) => {
        impl From<$type> for String {
            fn from(value: $type) -> Self {
                value.to_string()
            }
        }

        impl TryFrom<String> for $type {
            type Error = InvalidText;

            fn try_from(text: String) -> Result<Self, InvalidText> {
                Self::parse(&text).map_err(|_| InvalidText)
            }
        }
    };
}

serialized_as_text!(RelPath);
serialized_as_text!(ResourceId);
serialized_as_text!(ContentHash);

/// Kebab-case ASCII name of 1 to 64 characters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

/// The text is not a valid [`Name`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameError;

impl Name {
    /// Reads a name.
    ///
    /// # Errors
    ///
    /// Fails if the text is not kebab-case ASCII of 1 to 64 characters.
    pub fn parse(text: &str) -> Result<Self, NameError> {
        let is_kebab_case = text.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        });
        if is_kebab_case && text.len() <= 64 {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }

    /// The name as a path of one component.
    pub fn to_path(&self) -> RelPath {
        RelPath(self.0.clone())
    }

    /// Name of a file with an extension.
    pub fn to_file(&self, extension: &'static str) -> RelPath {
        RelPath(format!("{}.{extension}", self.0))
    }

    /// The name as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Identifier of a target, such as `claude`. Every target is compiled into the binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetId(&'static str);

impl TargetId {
    /// Declares a target.
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    /// The identifier as text.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl fmt::Display for TargetId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

/// Relative path with `/` that stays inside its folder on every operating system.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RelPath(String);

/// Why a text is not a valid [`RelPath`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelPathError {
    /// It has an empty component, which includes empty and absolute paths.
    EmptyComponent,
    /// It has a `.` or `..` component.
    Traversal,
    /// It has a character that some operating system forbids.
    ForbiddenCharacter(char),
    /// A component ends with a dot or a space, which Windows drops.
    TrailingDotOrSpace,
    /// A component is a device name on Windows, such as `NUL`.
    DeviceName,
}

impl RelPath {
    /// Reads a path.
    ///
    /// # Errors
    ///
    /// Fails if the path could leave its folder or is not valid on every operating system.
    pub fn parse(text: &str) -> Result<Self, RelPathError> {
        text.split('/').try_for_each(check_component)?;
        Ok(Self(text.to_owned()))
    }

    /// Path written in the code, which must be valid.
    pub fn fixed(text: &'static str) -> Self {
        debug_assert!(Self::parse(text).is_ok(), "{text}");
        Self(text.to_owned())
    }

    /// The path as text, with `/`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Appends another path.
    #[must_use]
    pub fn join(&self, other: &Self) -> Self {
        Self(format!("{}/{}", self.0, other.0))
    }

    /// Folders above it, from the root.
    pub fn parents(&self) -> impl Iterator<Item = Self> {
        self.0
            .match_indices('/')
            .map(|(end, _)| Self(self.0[..end].to_owned()))
    }

    /// Components, from the root.
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }

    /// Key that is equal for two paths that some file systems cannot tell apart.
    pub fn case_key(&self) -> String {
        fold_case(&self.0)
    }
}

fn check_component(component: &str) -> Result<(), RelPathError> {
    if component.is_empty() {
        return Err(RelPathError::EmptyComponent);
    }
    if component == "." || component == ".." {
        return Err(RelPathError::Traversal);
    }
    let is_forbidden = |character: char| {
        character.is_control()
            || is_invisible(character)
            || is_combining(character)
            || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\')
    };
    if let Some(character) = component.chars().find(|character| is_forbidden(*character)) {
        return Err(RelPathError::ForbiddenCharacter(character));
    }
    if component.ends_with(['.', ' ']) {
        return Err(RelPathError::TrailingDotOrSpace);
    }
    if is_device_name(component) {
        return Err(RelPathError::DeviceName);
    }
    Ok(())
}

/// Form of a text that is equal for the names that some file systems cannot tell apart.
pub fn fold_case(text: &str) -> String {
    text.to_uppercase().to_lowercase()
}

/// Accents that go apart from their letter. Some file systems join them and others do not.
fn is_combining(character: char) -> bool {
    matches!(character, '\u{300}'..='\u{36f}')
}

/// Characters that hide or reorder the ones around them.
pub fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{2800}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// Whether Windows reserves the name of a file or folder.
pub(crate) fn is_device_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()) {
        return true;
    }
    ["COM", "LPT"].iter().any(|device| {
        stem.strip_prefix(device).is_some_and(|unit| {
            matches!(
                unit,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

impl fmt::Display for RelPath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Kind of resource that Hydor manages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResourceKind {
    /// Instructions, sometimes only for some paths.
    Rule,
    /// Folder with instructions and support files.
    Skill,
    /// Agent with its own prompt.
    Agent,
    /// Prompt that the user invokes by name.
    Command,
    /// Command that runs when something happens.
    Hook,
    /// Server of the Model Context Protocol.
    McpServer,
}

impl ResourceKind {
    /// Every kind.
    pub const ALL: &[Self] = &[
        Self::Rule,
        Self::Skill,
        Self::Agent,
        Self::Command,
        Self::Hook,
        Self::McpServer,
    ];

    /// Reads a kind as it is written in identifiers.
    pub fn parse(text: &str) -> Option<Self> {
        let mut kinds = Self::ALL.iter().copied();
        kinds.find(|kind| kind.as_str() == text)
    }

    /// Kind as it is written in identifiers.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rule => "rule",
            Self::Skill => "skill",
            Self::Agent => "agent",
            Self::Command => "command",
            Self::Hook => "hook",
            Self::McpServer => "mcp",
        }
    }
}

/// Identifier of a resource: `<pack>:<kind>/<name>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ResourceId {
    /// Pack that provides it, as named in `[sources]`.
    pub pack: Name,
    /// Kind of resource.
    pub kind: ResourceKind,
    /// Name inside its kind.
    pub name: Name,
}

impl ResourceId {
    /// Reads an identifier.
    ///
    /// # Errors
    ///
    /// Fails if the text is not `<pack>:<kind>/<name>`.
    pub fn parse(text: &str) -> Result<Self, InvalidText> {
        let (pack, rest) = text.split_once(':').ok_or(InvalidText)?;
        let (kind, name) = rest.split_once('/').ok_or(InvalidText)?;
        Ok(Self {
            pack: Name::parse(pack).map_err(|_| InvalidText)?,
            kind: ResourceKind::parse(kind).ok_or(InvalidText)?,
            name: Name::parse(name).map_err(|_| InvalidText)?,
        })
    }
}

impl fmt::Display for ResourceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}/{}",
            self.pack,
            self.kind.as_str(),
            self.name
        )
    }
}

/// SHA-256 of some content.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ContentHash([u8; 32]);

impl ContentHash {
    /// Hash of a sequence of bytes.
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// Reads a hash.
    ///
    /// # Errors
    ///
    /// Fails if the text is not `sha256:` and 64 lowercase hexadecimal digits.
    pub fn parse(text: &str) -> Result<Self, InvalidText> {
        let digits = text.strip_prefix("sha256:").ok_or(InvalidText)?;
        let is_lowercase = |digit: u8| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
        if digits.len() != 64 || !digits.bytes().all(is_lowercase) {
            return Err(InvalidText);
        }
        let mut bytes = [0; 32];
        for (index, byte) in bytes.iter_mut().enumerate() {
            let pair = &digits[index * 2..index * 2 + 2];
            *byte = u8::from_str_radix(pair, 16).map_err(|_| InvalidText)?;
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("sha256:")?;
        self.0
            .iter()
            .try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl fmt::Debug for ContentHash {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, formatter)
    }
}

/// Hash of several fields. Each one carries its length, so that two different lists of fields
/// never produce the same bytes.
#[derive(Debug, Clone)]
pub struct FieldHasher(Sha256);

impl FieldHasher {
    /// Starts a hash whose bytes begin with `domain` and a zero byte.
    pub fn new(domain: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(domain.as_bytes());
        hasher.update([0]);
        Self(hasher)
    }

    /// Adds a field.
    pub fn field(&mut self, bytes: &[u8]) {
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }

    /// Adds a byte that says what comes next.
    pub fn byte(&mut self, byte: u8) {
        self.0.update([byte]);
    }

    /// Ends the hash.
    pub fn finish(self) -> ContentHash {
        ContentHash(self.0.finalize().into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_kebab_case_names() {
        for name in ["a", "review", "a-b2-c", "7", &"x".repeat(64)] {
            assert_eq!(Name::parse(name).unwrap().as_str(), name);
        }
    }

    #[test]
    fn rejects_invalid_names() {
        for name in [
            "",
            "-x",
            "x-",
            "a--b",
            "A",
            "a_b",
            "a b",
            "a:b",
            "a/b",
            "*",
            "é",
            &"x".repeat(65),
        ] {
            assert_eq!(Name::parse(name), Err(NameError), "{name}");
        }
    }

    #[test]
    fn accepts_portable_paths() {
        for path in [
            "a",
            "docs/Guía 1.md",
            ".hidden/x",
            "nulo/console.md",
            "a.b.c",
        ] {
            assert_eq!(RelPath::parse(path).unwrap().as_str(), path);
        }
    }

    #[test]
    fn rejects_unsafe_paths() {
        use RelPathError::{
            DeviceName, EmptyComponent, ForbiddenCharacter, TrailingDotOrSpace, Traversal,
        };
        for (path, reason) in [
            ("", EmptyComponent),
            ("/etc/x", EmptyComponent),
            ("a//b", EmptyComponent),
            ("a/", EmptyComponent),
            ("..", Traversal),
            ("a/../b", Traversal),
            ("./a", Traversal),
            (r"a\b", ForbiddenCharacter('\\')),
            ("C:/x", ForbiddenCharacter(':')),
            ("a:stream", ForbiddenCharacter(':')),
            ("a\u{1b}b", ForbiddenCharacter('\u{1b}')),
            ("a?", ForbiddenCharacter('?')),
            ("a\u{202e}gpj.sh", ForbiddenCharacter('\u{202e}')),
            ("a\u{200b}", ForbiddenCharacter('\u{200b}')),
            ("e\u{301}", ForbiddenCharacter('\u{301}')),
            ("a\u{200d}", ForbiddenCharacter('\u{200d}')),
            ("a\u{206a}", ForbiddenCharacter('\u{206a}')),
            ("a\u{3164}", ForbiddenCharacter('\u{3164}')),
            ("a\u{e0101}", ForbiddenCharacter('\u{e0101}')),
            ("a.", TrailingDotOrSpace),
            ("a /b", TrailingDotOrSpace),
            ("NUL", DeviceName),
            ("x/nul.txt", DeviceName),
            ("com1.tar.gz", DeviceName),
            ("LPT9", DeviceName),
            ("CON .md", DeviceName),
        ] {
            assert_eq!(RelPath::parse(path), Err(reason), "{path}");
        }
    }

    #[test]
    fn case_key_joins_paths_that_only_differ_in_case() {
        let key = |path| RelPath::parse(path).unwrap().case_key();
        assert_eq!(key("Docs/GUÍA.md"), key("docs/guía.md"));
        assert_eq!(key("\u{17f}KILL.md"), key("SKILL.md"));
        assert_ne!(key("docs/a.md"), key("docs/b.md"));
    }

    #[test]
    fn field_boundaries_change_the_hash() {
        let hash = |fields: &[&str]| {
            let mut hasher = FieldHasher::new("test");
            fields
                .iter()
                .for_each(|field| hasher.field(field.as_bytes()));
            hasher.finish()
        };
        assert_ne!(hash(&["ab", "c"]), hash(&["a", "bc"]));
    }

    #[test]
    fn identifiers_and_hashes_read_what_they_write() {
        let id = ResourceId::parse("harness:skill/review").unwrap();
        assert_eq!(id.to_string(), "harness:skill/review");
        for text in [
            "",
            "a",
            "a:skill",
            "a:otro/b",
            "A:skill/b",
            "a:skill/b/c",
            "a:skill/",
        ] {
            assert!(ResourceId::parse(text).is_err(), "{text}");
        }
        let hash = ContentHash::of(b"x");
        let text = hash.to_string();
        assert_eq!(ContentHash::parse(&text), Ok(hash));
        for text in [
            &text[1..],
            &text[..70],
            &text.to_uppercase(),
            &text.replace("2d", "+d"),
        ] {
            assert!(ContentHash::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn hashes_show_algorithm_and_lowercase_hex() {
        assert_eq!(
            ContentHash::of(b"abc").to_string(),
            "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
