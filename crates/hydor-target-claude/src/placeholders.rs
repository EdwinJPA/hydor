//! Placeholders as Claude Code and each shell write them.

use hydor_core::interpolate::{Template, TemplatePart, unquoted_path};
use hydor_core::ir::ShellKind;

/// What each path placeholder stands for.
pub(crate) struct Roots {
    pub(crate) pack: String,
    pub(crate) project: String,
}

/// Text of a program or an argument. No shell reads it, so nothing has to be quoted.
pub(crate) fn in_exec(template: &Template, roots: &Roots) -> String {
    let parts = template.0.iter().map(|part| match part {
        TemplatePart::Literal(text) => text.as_str(),
        TemplatePart::PackRoot => &roots.pack,
        TemplatePart::ProjectDir => &roots.project,
        TemplatePart::Env(name) => name,
    });
    parts.collect()
}

/// Line for a shell, with every path between double quotes. Nothing if a placeholder is between
/// single quotes, where no shell expands it.
pub(crate) fn in_shell(
    template: &Template,
    roots: &Roots,
    shell: Option<ShellKind>,
) -> Option<String> {
    let mut line = String::new();
    let mut quotes = Quotes::None;
    let mut parts = template.0.iter().peekable();
    let mut already_written = 0;
    while let Some(part) = parts.next() {
        let root = match part {
            TemplatePart::Literal(text) => {
                let text = &text[already_written..];
                already_written = 0;
                quotes = quotes.after(text, shell);
                line.push_str(text);
                continue;
            }
            TemplatePart::Env(name) => {
                line.push_str(&match (quotes, shell) {
                    (Quotes::Single, _) => return None,
                    (_, Some(ShellKind::PowerShell)) => format!("${{env:{name}}}"),
                    (Quotes::Double, _) => format!("${{{name}}}"),
                    (Quotes::None, _) => format!("\"${name}\""),
                });
                continue;
            }
            TemplatePart::PackRoot => &roots.pack,
            TemplatePart::ProjectDir => &roots.project,
        };
        match quotes {
            Quotes::Single => return None,
            Quotes::Double => line.push_str(root),
            Quotes::None => {
                let rest = match parts.peek() {
                    Some(TemplatePart::Literal(text)) => unquoted_path(text, shell),
                    _ => "",
                };
                already_written = rest.len();
                line.push_str(&format!("\"{root}{rest}\""));
            }
        }
    }
    Some(line)
}

/// Quotes that are open at some point of a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quotes {
    None,
    Single,
    Double,
}

impl Quotes {
    /// Quotes that are open after some more text.
    fn after(mut self, text: &str, shell: Option<ShellKind>) -> Self {
        let escape = match shell {
            Some(ShellKind::PowerShell) => '`',
            Some(ShellKind::Bash) | None => '\\',
        };
        let mut characters = text.chars();
        while let Some(character) = characters.next() {
            self = match (self, character) {
                (Self::None | Self::Double, one) if one == escape => {
                    characters.next();
                    self
                }
                (Self::None, '\'') => Self::Single,
                (Self::None, '"') => Self::Double,
                (Self::Single, '\'') | (Self::Double, '"') => Self::None,
                _ => self,
            };
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TemplatePart::{Env, Literal, PackRoot, ProjectDir};

    fn roots() -> Roots {
        Roots {
            pack: "${R}/p/h".to_owned(),
            project: "${R}".to_owned(),
        }
    }

    /// Reads `{p}` as the pack, `{d}` as the project and `{V}` as the variable `V`.
    fn template(text: &str) -> Template {
        let mut parts = Vec::new();
        for (index, piece) in text.split('{').enumerate() {
            let (name, rest) = match (index, piece.split_once('}')) {
                (0, _) | (_, None) => (None, piece),
                (_, Some((name, rest))) => (Some(name), rest),
            };
            parts.extend(name.map(|name| match name {
                "p" => PackRoot,
                "d" => ProjectDir,
                name => Env(name.to_owned()),
            }));
            if !rest.is_empty() {
                parts.push(Literal(rest.to_owned()));
            }
        }
        Template(parts)
    }

    fn bash(text: &str) -> Option<String> {
        in_shell(&template(text), &roots(), Some(ShellKind::Bash))
    }

    fn powershell(text: &str) -> Option<String> {
        in_shell(&template(text), &roots(), Some(ShellKind::PowerShell))
    }

    #[test]
    fn exec_needs_no_quotes() {
        let text = |text| in_exec(&template(text), &roots());
        assert_eq!(text("{p}/a b.sh"), "${R}/p/h/a b.sh");
        assert_eq!(text("--dir={d}"), "--dir=${R}");
    }

    #[test]
    fn quotes_paths_for_bash() {
        for (text, expected) in [
            ("sh {p}/a.sh -x", "sh \"${R}/p/h/a.sh\" -x"),
            ("{d}", "\"${R}\""),
            ("ls {d}/src/*.rs", "ls \"${R}/src/\"*.rs"),
            ("ls {p}/a\\ b", "ls \"${R}/p/h/a\"\\ b"),
            ("a={d}/x;b", "a=\"${R}/x\";b"),
            ("ls {d}/$X", "ls \"${R}/\"$X"),
            ("sh \"{p}/a b.sh\" -x", "sh \"${R}/p/h/a b.sh\" -x"),
            ("echo 'it' {d}", "echo 'it' \"${R}\""),
            ("echo \\' {d}", "echo \\' \"${R}\""),
            ("echo \"\\\" {d}\"", "echo \"\\\" ${R}\""),
            ("echo \"it's {d}\"", "echo \"it's ${R}\""),
        ] {
            assert_eq!(bash(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn writes_variables_for_each_shell() {
        assert_eq!(bash("echo {V}/x").as_deref(), Some("echo \"$V\"/x"));
        assert_eq!(bash("echo \"{V}x\"").as_deref(), Some("echo \"${V}x\""));
        assert_eq!(powershell("echo {V}").as_deref(), Some("echo ${env:V}"));
        assert_eq!(
            powershell("echo \"{V}x\"").as_deref(),
            Some("echo \"${env:V}x\"")
        );
    }

    #[test]
    fn quotes_paths_for_powershell() {
        for (text, expected) in [
            ("& {p}\\a.ps1 -x", "& \"${R}/p/h\\a.ps1\" -x"),
            ("echo `' {d}", "echo `' \"${R}\""),
            ("echo \"`\" {d}\"", "echo \"`\" ${R}\""),
        ] {
            assert_eq!(powershell(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn single_quotes_never_expand() {
        for text in ["ls '{d}/a'", "echo '{V}'", "echo 'a' 'b {d}'"] {
            assert_eq!(bash(text), None, "{text}");
            assert_eq!(powershell(text), None, "{text}");
        }
    }
}
