//! What a manifest says about git: addresses, references and commits. Nothing runs here.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::id::{InvalidText, is_invisible};

/// Address of a repository that git can only read through `https`, `ssh` or `file`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GitUrl(String);

/// Why an address is rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitUrlError {
    /// It is not one of the forms that Hydor accepts.
    Invalid,
    /// It carries a password, a token or parameters, which can be one.
    Credentials,
}

impl GitUrl {
    /// Reads an address.
    ///
    /// # Errors
    ///
    /// Fails if git could do something else with it than reading, or if it carries a secret.
    pub fn parse(text: &str) -> Result<Self, GitUrlError> {
        let is_hidden = |character: char| {
            character.is_whitespace() || character.is_control() || is_invisible(character)
        };
        if text.starts_with('-') || text.contains(is_hidden) {
            return Err(GitUrlError::Invalid);
        }
        match text.split_once("://") {
            Some((scheme, rest)) => check_url(&scheme.to_ascii_lowercase(), rest)?,
            None => check_short_url(text).ok_or(GitUrlError::Invalid)?,
        }
        Ok(Self(text.to_owned()))
    }

    /// The address as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn check_url(scheme: &str, rest: &str) -> Result<(), GitUrlError> {
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (user, host) = match authority.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    let is_valid = match scheme {
        "https" if user.is_some() => return Err(GitUrlError::Credentials),
        "ssh" if user.is_some_and(|user| user.contains(':')) => {
            return Err(GitUrlError::Credentials);
        }
        "https" | "ssh" if path.contains(['?', '#']) => return Err(GitUrlError::Credentials),
        "https" => is_host(host),
        "ssh" => is_host(host) && user.is_none_or(is_plain),
        "file" => ["", "localhost"].contains(&authority) && is_local(path),
        _ => false,
    };
    if is_valid {
        Ok(())
    } else {
        Err(GitUrlError::Invalid)
    }
}

/// Whether a text is a machine, with or without a port. Git decodes what is encoded, so nothing can
/// be.
fn is_host(text: &str) -> bool {
    let is_port = |port: &str| port.parse::<u16>().is_ok();
    if let Some(rest) = text.strip_prefix('[') {
        let is_part = |character: char| character.is_ascii_hexdigit() || ":.".contains(character);
        return rest.split_once(']').is_some_and(|(address, port)| {
            address.contains(':')
                && address.chars().all(is_part)
                && (port.is_empty() || port.strip_prefix(':').is_some_and(is_port))
        });
    }
    match text.split_once(':') {
        Some((name, port)) => is_plain(name) && is_port(port),
        None => is_plain(text),
    }
}

/// Whether a path is of this machine once git decodes it. Windows takes one that starts with two
/// separators for another machine.
fn is_local(path: &str) -> bool {
    let mut parts = path.split('%');
    let is_separator = |byte: u8| byte == b'/' || byte == b'\\';
    let first = parts.next().unwrap_or_default();
    let is_escaped_well = parts.all(|part| {
        let byte = part
            .get(..2)
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        byte.is_some_and(|byte| !is_separator(byte) && !b"%?*".contains(&byte) && byte >= b' ')
    });
    let is_first = |character: char| character == '/' || character == '\\';
    is_escaped_well
        && first.starts_with('/')
        && !first[1..].starts_with(is_first)
        && !path.contains(['?', '*', '#'])
}

/// Checks the short form of `ssh`: `user@host:path`.
fn check_short_url(text: &str) -> Option<()> {
    let (user, rest) = text.split_once('@')?;
    let (host, path) = rest.split_once(':')?;
    let is_path = !path.is_empty() && !path.starts_with(['-', ':']);
    (is_plain(user) && is_plain(host) && is_path).then_some(())
}

/// Whether a user or a host cannot be taken for an option or for anything else.
fn is_plain(text: &str) -> bool {
    let is_part = |character: char| character.is_ascii_alphanumeric() || "._-".contains(character);
    !text.is_empty() && !text.starts_with('-') && text.chars().all(is_part)
}

impl fmt::Display for GitUrl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Version of a repository that a project asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitRef {
    /// A tag.
    Tag(String),
    /// A commit, maybe abbreviated.
    Rev(String),
    /// The last commit of a branch.
    Branch(String),
}

impl GitRef {
    /// Reads the value of a key of the manifest, unless git could take it for something else.
    pub(crate) fn parse(key: &str, text: &str) -> Option<Self> {
        match key {
            "tag" if is_reference(text) => Some(Self::Tag(text.to_owned())),
            "branch" if is_reference(text) => Some(Self::Branch(text.to_owned())),
            "rev" => {
                let is_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
                let is_commit = (7..=64).contains(&text.len()) && text.bytes().all(is_digit);
                is_commit.then(|| Self::Rev(text.to_owned()))
            }
            _ => None,
        }
    }
}

/// Whether git accepts a name for a tag or a branch, and takes it for nothing else.
fn is_reference(name: &str) -> bool {
    let is_forbidden = |character: char| {
        character.is_whitespace() || character.is_control() || "~^:?*[\\".contains(character)
    };
    let is_part =
        |part: &str| !part.is_empty() && !part.starts_with('.') && !part.ends_with(".lock");
    name != "@"
        && !name.starts_with('-')
        && !name.ends_with('.')
        && !name.contains(is_forbidden)
        && !name.contains("..")
        && !name.contains("@{")
        && name.split('/').all(is_part)
}

impl fmt::Display for GitRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tag(name) => write!(formatter, "tag={name}"),
            Self::Rev(commit) => write!(formatter, "rev={commit}"),
            Self::Branch(name) => write!(formatter, "branch={name}"),
        }
    }
}

/// Complete identifier of a commit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CommitId(String);

impl CommitId {
    /// Reads an identifier of 40 or 64 hexadecimal digits.
    ///
    /// # Errors
    ///
    /// Fails if it is abbreviated or is not hexadecimal.
    pub fn parse(text: &str) -> Result<Self, InvalidText> {
        let is_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        let is_whole = text.len() == 40 || text.len() == 64;
        if is_whole && text.bytes().all(is_digit) {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidText)
        }
    }

    /// The identifier as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Its first digits, for people.
    pub fn short(&self) -> &str {
        &self.0[..7]
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl From<CommitId> for String {
    fn from(commit: CommitId) -> Self {
        commit.0
    }
}

impl TryFrom<String> for CommitId {
    type Error = InvalidText;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::parse(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_encrypted_and_local_addresses() {
        for url in [
            "https://github.com/tu-org/hydor-harness",
            "HTTPS://example.com:8443/a/b.git",
            "ssh://git@example.com:22/a.git",
            "ssh://example.com/a",
            "git@github.com:tu-org/context.git",
            "file:///home/ana/pack",
            "file:///C:/Repos/pack",
            "file://localhost/home/ana/pack",
            "file:///home/ana/mis%20packs/%C3%B1",
            "ssh://git@[2001:db8::1]:22/a.git",
            "https://[::1]/a.git",
        ] {
            assert_eq!(GitUrl::parse(url).map(|url| url.0).as_deref(), Ok(url));
        }
    }

    #[test]
    fn rejects_dangerous_urls() {
        for url in [
            "",
            "ext::sh -c id",
            "ext::sh",
            "-u",
            "--upload-pack=touch x",
            "http://example.com/a",
            "git://example.com/a",
            "ftp://example.com/a",
            "https://",
            "https:///a",
            "https://a b/c",
            "https://a/b\nc",
            "https://a/\u{202e}b",
            "ssh://-oProxyCommand=x/a",
            "ssh://git@-oProxyCommand=x/a",
            "-oProxyCommand=x@host:a",
            "git@-oProxyCommand=x:a",
            "git@host:-a",
            "git@host:",
            "git@host::a",
            "host:a",
            "../pack",
            "C:/pack",
            "file://servidor/pack",
            "file:////servidor/pack",
            "file:///\\servidor/pack",
            "file://",
            "file:///%2fservidor/pack",
            "file:///%5Cservidor/pack",
            "file:///??/UNC/servidor/pack",
            "file:///%3f%3f/UNC/servidor/pack",
            "file:///a%0ab",
            "file:///a%2",
            "file:///a%ñ",
            "file:///a%zz",
            "ssh://github.com%40otra.example/org/pack",
            "ssh://git@a`id`/x",
            "ssh://git@$(id)/x",
            "https://a%2f/x",
            "https://a:puerto/x",
            "https://a:99999/x",
            "https://[id]/x",
            "https://[::1/x",
            "https://[::1]x/x",
        ] {
            assert_eq!(GitUrl::parse(url), Err(GitUrlError::Invalid), "{url}");
        }
    }

    #[test]
    fn rejects_secrets_in_the_address() {
        for url in [
            "https://ana:secreto@example.com/x.git",
            "https://token@example.com/x.git",
            "ssh://git:secreto@example.com/x.git",
            "https://a%40b:c@example.com/x",
            "https://example.com/x?private_token=abc",
            "https://example.com?token=abc",
            "https://example.com/x#abc",
            "ssh://git@example.com/x?token=abc",
        ] {
            assert_eq!(GitUrl::parse(url), Err(GitUrlError::Credentials), "{url}");
        }
    }

    #[test]
    fn rejects_references_that_git_would_not_understand() {
        for name in ["v1.4.0", "feature/a-b", "ñ", "a@b"] {
            assert!(GitRef::parse("tag", name).is_some(), "{name}");
            assert!(GitRef::parse("branch", name).is_some(), "{name}");
        }
        for name in [
            "", "-x", "a b", "a..b", "a~1", "a^{}", "a:b", "a?", "a*", "a[", "a\\b", "a@{1}", "@",
            "/a", "a/", "a//b", "a.lock", ".a", "a/.b", "a.", "a\nb",
        ] {
            assert_eq!(GitRef::parse("tag", name), None, "{name}");
            assert_eq!(GitRef::parse("branch", name), None, "{name}");
        }
        for commit in ["3f2a9c1", &"a".repeat(40), &"b".repeat(64)] {
            assert!(GitRef::parse("rev", commit).is_some(), "{commit}");
        }
        for commit in ["", "3f2", "HEAD", "3F2A9C1", "3f2a9c1~1", &"a".repeat(65)] {
            assert_eq!(GitRef::parse("rev", commit), None, "{commit}");
        }
    }

    #[test]
    fn commits_are_complete() {
        let whole = "9b1c4e0d2f7a8b3c5d6e7f8091a2b3c4d5e6f708";
        assert_eq!(CommitId::parse(whole).unwrap().short(), "9b1c4e0");
        for text in ["9b1c4e0", "", &whole.to_uppercase(), &format!("{whole}0")] {
            assert!(CommitId::parse(text).is_err(), "{text}");
        }
    }
}
