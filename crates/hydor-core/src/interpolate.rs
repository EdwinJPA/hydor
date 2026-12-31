//! Placeholders in the fields that run something: `${pack_root}`, `${project_dir}` and `${env:VAR}`.

use crate::ir::ShellKind;

/// Text with placeholders.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Template(pub Vec<TemplatePart>);

/// Piece of a text with placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplatePart {
    /// Text as it is.
    Literal(String),
    /// Folder where the files of the resource are installed.
    PackRoot,
    /// Root of the project.
    ProjectDir,
    /// Environment variable.
    Env(String),
}

impl Template {
    /// Splits a text. `$${` stands for `${`.
    ///
    /// # Errors
    ///
    /// Returns the first placeholder that does not exist.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut parts = Vec::new();
        let mut literal = String::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            let (before, found) = rest.split_at(start);
            if let Some(before) = before.strip_suffix('$') {
                literal.push_str(before);
                literal.push_str("${");
                rest = &found[2..];
                continue;
            }
            literal.push_str(before);
            let end = found.find('}').map_or(found.len(), |end| end + 1);
            let part = placeholder(&found[..end]).ok_or_else(|| found[..end].to_owned())?;
            if !literal.is_empty() {
                parts.push(TemplatePart::Literal(std::mem::take(&mut literal)));
            }
            parts.push(part);
            rest = &found[end..];
        }
        literal.push_str(rest);
        if !literal.is_empty() {
            parts.push(TemplatePart::Literal(literal));
        }
        Ok(Self(parts))
    }
}

/// Start of a text that is still part of the same path when no quotes surround it. `PowerShell`
/// uses `\` in paths; the other shells, to escape what follows.
pub fn unquoted_path(text: &str, shell: Option<ShellKind>) -> &str {
    let is_end = |character: char| {
        let is_special = "\"'`;|&()<>$*?[]{}".contains(character);
        let is_escape = character == '\\' && shell != Some(ShellKind::PowerShell);
        character.is_whitespace() || is_special || is_escape
    };
    &text[..text.find(is_end).unwrap_or(text.len())]
}

fn placeholder(text: &str) -> Option<TemplatePart> {
    match text.strip_prefix("${")?.strip_suffix('}')? {
        "pack_root" => Some(TemplatePart::PackRoot),
        "project_dir" => Some(TemplatePart::ProjectDir),
        name => {
            let name = name.strip_prefix("env:")?;
            let is_part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
            let starts_well = name
                .bytes()
                .next()
                .is_some_and(|byte| !byte.is_ascii_digit());
            let is_name = starts_well && name.bytes().all(is_part);
            is_name.then(|| TemplatePart::Env(name.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TemplatePart::{Env, Literal, PackRoot, ProjectDir};

    fn literal(text: &str) -> TemplatePart {
        Literal(text.to_owned())
    }

    fn parts(text: &str) -> Vec<TemplatePart> {
        Template::parse(text).unwrap().0
    }

    #[test]
    fn splits_placeholders() {
        assert_eq!(parts("cargo fmt"), [literal("cargo fmt")]);
        assert_eq!(parts(""), []);
        assert_eq!(parts("${pack_root}"), [PackRoot]);
        assert_eq!(
            parts("a ${project_dir}/${env:_A1}ñ"),
            [
                literal("a "),
                ProjectDir,
                literal("/"),
                Env("_A1".to_owned()),
                literal("ñ")
            ]
        );
        assert_eq!(parts("$HOME $(x) {a} $"), [literal("$HOME $(x) {a} $")]);
    }

    #[test]
    fn escapes_dollar_brace() {
        assert_eq!(parts("echo $${HOME}"), [literal("echo ${HOME}")]);
        assert_eq!(
            parts("$${env:A}${env:A}"),
            [literal("${env:A}"), Env("A".to_owned())]
        );
        assert_eq!(parts("$$$${x}"), [literal("$$${x}")]);
    }

    #[test]
    fn rejects_unknown_placeholder() {
        for (text, name) in [
            ("a ${home}", "${home}"),
            ("${}", "${}"),
            ("${env:}", "${env:}"),
            ("${env:1A}", "${env:1A}"),
            ("${env:A;ls}", "${env:A;ls}"),
            ("${env:A-b}", "${env:A-b}"),
            ("${pack_root", "${pack_root"),
            ("${PACK_ROOT}", "${PACK_ROOT}"),
        ] {
            assert_eq!(Template::parse(text), Err(name.to_owned()), "{text}");
        }
    }
}
