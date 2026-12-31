//! Colors and safe text for the terminal.

use std::env;

use hydor_core::id::is_invisible;

/// Color of a piece of text.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Color {
    Red,
    Green,
    Yellow,
    Blue,
}

/// Whether the output goes to a terminal that understands colors and the user wants them.
pub(crate) fn is_enabled(is_terminal: bool, no_color: bool, is_set: impl Fn(&str) -> bool) -> bool {
    let understands = cfg!(not(windows)) || is_set("WT_SESSION") || is_set("TERM");
    is_terminal && !no_color && !is_set("NO_COLOR") && understands
}

/// Whether an environment variable has a value.
pub(crate) fn is_set(name: &str) -> bool {
    env::var_os(name).is_some_and(|value| !value.is_empty())
}

/// Paints a text that does not come from a pack.
pub(crate) fn paint(text: &str, color: Color, enabled: bool) -> String {
    let code = match color {
        Color::Red => 31,
        Color::Green => 32,
        Color::Yellow => 33,
        Color::Blue => 34,
    };
    if enabled {
        format!("\u{1b}[{code}m{text}\u{1b}[0m")
    } else {
        text.to_owned()
    }
}

/// Shows control characters instead of sending them to the terminal.
pub(crate) fn safe(text: &str) -> String {
    let is_hidden = |character: char| character.is_control() || is_invisible(character);
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if is_hidden(character) {
            shown.extend(character.escape_unicode());
        } else {
            shown.push(character);
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_hidden_characters() {
        assert_eq!(safe("a\u{1b}[2J\u{202e}é\n"), r"a\u{1b}[2J\u{202e}é\u{a}");
    }

    #[test]
    fn colors_need_a_terminal_and_permission() {
        let with = |variables: &'static [&str]| move |name: &str| variables.contains(&name);
        assert!(is_enabled(true, false, with(&["TERM"])));
        assert!(!is_enabled(false, false, with(&["TERM"])), "not a terminal");
        assert!(!is_enabled(true, true, with(&["TERM"])), "--no-color");
        assert!(!is_enabled(true, false, with(&["TERM", "NO_COLOR"])));
        assert_eq!(is_enabled(true, false, with(&[])), cfg!(not(windows)));
    }

    #[test]
    fn paints_only_when_enabled() {
        assert_eq!(paint("+", Color::Green, false), "+");
        assert_eq!(paint("+", Color::Green, true), "\u{1b}[32m+\u{1b}[0m");
    }
}
