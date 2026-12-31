//! Frontmatter that every YAML reader understands in the same way.

use hydor_core::id::is_invisible;
use serde_json::Value;

/// Writes a Markdown file. Each field takes one line, with its value as JSON. A body that starts
/// like a frontmatter goes after an empty one, so that Claude Code does not read it as fields.
pub(crate) fn markdown(fields: &[(&str, Value)], body: &str) -> Vec<u8> {
    let mut text = String::new();
    let is_ignored = |character: char| character.is_whitespace() || is_invisible(character);
    let opens_one = body.trim_start_matches(is_ignored).starts_with("---");
    if !fields.is_empty() || opens_one {
        text.push_str("---\n");
        for (key, value) in fields {
            text.push_str(key);
            text.push_str(": ");
            push_escaped(&mut text, &value.to_string());
            text.push('\n');
        }
        text.push_str("---\n");
    }
    text.push_str(body);
    text.into_bytes()
}

/// Escapes what JSON allows as is and YAML does not, and every second dash in a row, so that no
/// value looks like the end of the frontmatter. All of it only appears inside strings.
fn push_escaped(text: &mut String, json: &str) {
    let mut after_dash = false;
    for character in json.chars() {
        let is_special = matches!(
            character,
            '\u{7f}'..='\u{9f}' | '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
        );
        if is_special || (after_dash && character == '-') {
            text.push_str(&format!("\\u{:04x}", u32::from(character)));
            after_dash = false;
        } else {
            text.push(character);
            after_dash = character == '-';
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn writes_one_line_per_field() {
        let fields = [("name", json!("a")), ("hooks", json!({"b": [1, true]}))];
        assert_eq!(
            String::from_utf8(markdown(&fields, "cuerpo\n")).unwrap(),
            "---\nname: \"a\"\nhooks: {\"b\":[1,true]}\n---\ncuerpo\n"
        );
    }

    #[test]
    fn a_body_never_opens_a_frontmatter() {
        for start in ["", "\n", " \n\t", "\u{feff}", "\u{200b}\u{feff}\n"] {
            let body = format!("{start}---\na: b\n---\n");
            let written = String::from_utf8(markdown(&[], &body)).unwrap();
            assert_eq!(written, format!("---\n---\n{body}"), "{start:?}");
        }
        assert_eq!(markdown(&[], "- a\n---\n"), b"- a\n---\n");
    }

    #[test]
    fn a_value_never_closes_the_frontmatter() {
        for text in ["a --- b", "----", "-- -", "\n---\n"] {
            let written = String::from_utf8(markdown(&[("d", json!(text))], "")).unwrap();
            assert_eq!(written.matches("---").count(), 2, "{written}");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn frontmatter_round_trips_any_text(text in any::<String>(), key in "[a-z][a-z-]{0,8}") {
            let written = markdown(&[(&key, json!({ "x": [text] }))], "");
            let written = String::from_utf8(written).unwrap();
            let yaml = written.strip_prefix("---\n").unwrap().strip_suffix("---\n").unwrap();
            prop_assert_eq!(yaml.lines().count(), 1);
            let read: std::collections::BTreeMap<String, Value> =
                serde_saphyr::from_str(yaml).unwrap();
            prop_assert_eq!(&read[&key], &json!({ "x": [text] }));
        }
    }

    #[test]
    fn special_characters_round_trip() {
        for text in [
            "a: b # c",
            "\"'\\",
            "l1\nl2\r\n\t",
            "\u{7f}\u{85}\u{a0}\u{2028}\u{feff}",
            "🦀",
            "- x",
            "---",
            "null",
        ] {
            let written = String::from_utf8(markdown(&[("d", json!(text))], "")).unwrap();
            let yaml = &written[4..written.len() - 4];
            let read: std::collections::BTreeMap<String, String> =
                serde_saphyr::from_str(yaml).unwrap();
            assert_eq!(read["d"], text);
            let is_special = |found: char| found.is_control() || "\u{2028}\u{feff}".contains(found);
            assert!(!yaml.trim_end().contains(is_special), "{text:?}");
        }
    }
}
