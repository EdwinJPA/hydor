//! `hydor.lock`: which exact content of each pack a project uses.

use std::collections::BTreeMap;

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Findings};
use crate::document::{Codes, Entry, Fields, Node, NodeValue, SourceText, check_schema_version};
use crate::git::CommitId;
use crate::id::{ContentHash, Name};

/// The lock cannot be read.
pub const INVALID: Code = Code::new("lock.invalid");
/// The lock is newer than this version of Hydor.
pub const UNSUPPORTED_VERSION: Code = Code::new("lock.unsupported_version");

/// Every code of this module.
pub const CODES: &[Code] = &[INVALID, UNSUPPORTED_VERSION];

const FORMAT: Codes = Codes {
    syntax: INVALID,
    unknown: INVALID,
    missing: INVALID,
    invalid: INVALID,
    version: UNSUPPORTED_VERSION,
};

/// Content of each pack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lock {
    /// Packs by the name of their source.
    pub packs: BTreeMap<Name, LockedPack>,
}

/// Exact content of a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedPack {
    /// Where it comes from, such as `path+../schemas`.
    pub source: String,
    /// Exact version, if it comes from a repository.
    pub commit: Option<CommitId>,
    /// Hash of its normalized content.
    pub hash: ContentHash,
}

impl Lock {
    /// Reads a lock.
    ///
    /// # Errors
    ///
    /// Returns every problem found, with its position.
    pub fn parse(source: &SourceText) -> Result<Self, Diagnostics> {
        let root = Node::from_toml(source, &FORMAT)?;
        check_schema_version(&root, "el lock", &FORMAT)?;
        let mut findings = Findings::default();
        let NodeValue::Table(entries) = &root.value else {
            return Ok(Self::default());
        };
        let known = ["schema_version", "pack"];
        let fields = Fields::new(
            entries,
            root.location.clone(),
            &known,
            &FORMAT,
            &mut findings,
        );
        let nodes = fields
            .get("pack")
            .map_or(Ok(&[][..]), |entry| entry.list(&FORMAT));
        let mut packs = BTreeMap::new();
        for node in nodes? {
            match read_pack(node, &mut findings) {
                Ok((name, _)) if packs.contains_key(&name) => {
                    findings.push(invalid(node, &format!("el pack `{name}` está repetido")))
                }
                Ok((name, pack)) => {
                    packs.insert(name, pack);
                }
                Err(error) => findings.push(error),
            }
        }
        let lock = findings.into_result(Some(Self { packs }))?;
        Ok(lock.value)
    }

    /// Text of the file, always the same for the same content.
    pub fn to_toml(&self) -> String {
        let mut text = "schema_version = 1\n".to_owned();
        for (name, pack) in &self.packs {
            let source = toml::Value::from(pack.source.as_str());
            text.push_str(&format!(
                "\n[[pack]]\nname   = \"{name}\"\nsource = {source}\n"
            ));
            if let Some(commit) = &pack.commit {
                text.push_str(&format!("commit = \"{commit}\"\n"));
            }
            text.push_str(&format!("hash   = \"{}\"\n", pack.hash));
        }
        text
    }
}

fn invalid(node: &Node, message: &str) -> Diagnostic {
    Diagnostic::error(
        INVALID,
        message,
        "bórralo y ejecuta `hydor sync` para crearlo de nuevo",
    )
    .at(node.location.clone())
}

fn read_pack(node: &Node, findings: &mut Findings) -> Result<(Name, LockedPack), Diagnostic> {
    let NodeValue::Table(entries) = &node.value else {
        return Err(invalid(node, "cada pack tiene que ser una tabla"));
    };
    let known = ["name", "source", "commit", "hash"];
    let fields = Fields::new(entries, node.location.clone(), &known, &FORMAT, findings);
    let get = |key: &str| {
        let entry: &Entry = fields.get(key).ok_or_else(|| fields.missing(key))?;
        Ok::<_, Diagnostic>((entry.text(&FORMAT)?, &entry.node))
    };
    let (name, name_node) = get("name")?;
    let (source, _) = get("source")?;
    let (hash, hash_node) = get("hash")?;
    let name = Name::parse(name).map_err(|_| invalid(name_node, "el nombre no es válido"))?;
    let hash = ContentHash::parse(hash).map_err(|_| invalid(hash_node, "el hash no es válido"))?;
    let commit = match fields.get("commit") {
        Some(entry) => {
            let commit = CommitId::parse(entry.text(&FORMAT)?);
            Some(commit.map_err(|_| invalid(&entry.node, "el commit no es válido"))?)
        }
        None => None,
    };
    let source = source.to_owned();
    let pack = LockedPack {
        source,
        commit,
        hash,
    };
    Ok((name, pack))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Lock, Diagnostics> {
        Lock::parse(&SourceText {
            file: "hydor.lock".into(),
            text: text.into(),
        })
    }

    fn lock(source: &str) -> Lock {
        let pack = |source: &str| LockedPack {
            source: source.to_owned(),
            commit: None,
            hash: ContentHash::of(b"x"),
        };
        Lock {
            packs: BTreeMap::from([
                (Name::parse("schemas").unwrap(), pack(source)),
                (Name::parse("harness").unwrap(), pack("path+../h")),
            ]),
        }
    }

    #[test]
    fn writes_packs_sorted_by_name() {
        let hash = ContentHash::of(b"x");
        assert_eq!(
            lock("path+../schemas").to_toml(),
            format!(
                "schema_version = 1\n\n[[pack]]\nname   = \"harness\"\nsource = \"path+../h\"\n\
                 hash   = \"{hash}\"\n\n[[pack]]\nname   = \"schemas\"\n\
                 source = \"path+../schemas\"\nhash   = \"{hash}\"\n"
            )
        );
        assert_eq!(Lock::default().to_toml(), "schema_version = 1\n");
    }

    #[test]
    fn reads_what_it_writes() {
        for source in ["path+../a", "path+C:\\a \"b\"\t'ñ'\u{7f}\u{1}"] {
            let lock = lock(source);
            assert_eq!(parse(&lock.to_toml()).unwrap(), lock, "{source}");
        }
    }

    #[test]
    fn rejects_invalid_locks() {
        let valid = lock("path+x").to_toml();
        for (text, code, line) in [
            ("a = ".to_owned(), INVALID, 1),
            (valid.replace("= 1", "= 2"), UNSUPPORTED_VERSION, 1),
            (valid.replace("sha256:", "md5:"), INVALID, 6),
            (valid.replace("hash ", "hsah "), INVALID, 3),
            (valid.replace("\"harness\"", "\"schemas\""), INVALID, 8),
            (valid.replace("\"harness\"", "\"A B\""), INVALID, 4),
            ("schema_version = 1\npack = 3\n".to_owned(), INVALID, 2),
        ] {
            let error = parse(&text).unwrap_err().into_vec().remove(0);
            let at = error.location.unwrap().line;
            assert_eq!((error.code, at), (code, line), "{text}");
        }
    }
}
