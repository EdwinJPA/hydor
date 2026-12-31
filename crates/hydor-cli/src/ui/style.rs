//! Colors and safe text for the terminal.

use std::env;

/// Color of a piece of text.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Color {
    Red,
    Green,
    Yellow,
    Blue,
}

/// Whether the terminal understands colors and the user wants them.
pub(crate) fn is_supported() -> bool {
    let is_set = |name| env::var_os(name).is_some_and(|value| !value.is_empty());
    !is_set("NO_COLOR") && (cfg!(not(windows)) || is_set("WT_SESSION") || is_set("TERM"))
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
    let is_hidden = |character: char| {
        character.is_control()
            || matches!(character, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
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
    fn paints_only_when_enabled() {
        assert_eq!(paint("+", Color::Green, false), "+");
        assert_eq!(paint("+", Color::Green, true), "\u{1b}[32m+\u{1b}[0m");
    }
}
