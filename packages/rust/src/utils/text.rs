//! Strings: what a literal may contain and how it is written in PRQL.

use std::fmt::Write;

/// The characters that can end a line: nothing after them would still be inside a comment.
pub(crate) fn is_line_break(character: char) -> bool {
    matches!(
        character,
        '\u{0}'..='\u{1f}' | '\u{7f}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

fn escape_characters(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            '\u{0}'..='\u{1f}' | '\u{7f}' => {
                // Writing to a `String` cannot fail.
                let _ = write!(escaped, "\\u{{{:x}}}", u32::from(character));
            }
            other => escaped.push(other),
        }
    }
    escaped
}

pub(crate) fn has_backslash(value: &str) -> bool {
    value.contains('\\')
}

/// Single quotes `prqlc` would not escape in SQL: it takes two in a row, or one after a
/// backslash, as already escaped.
pub(crate) fn has_unsafe_quote(value: &str) -> bool {
    value.contains("''") || (value.contains('\\') && value.contains('\''))
}

/// A PRQL string literal between double quotes.
pub(crate) fn quote(value: &str) -> String {
    format!("\"{}\"", escape_characters(value))
}

/// The literal part of an f-string: escaped like a string, with braces doubled.
pub(crate) fn interpolation(value: &str) -> String {
    escape_characters(value)
        .replace('{', "{{")
        .replace('}', "}}")
}

/// Text that is safe inside a `#` comment: nothing in it can end the line.
pub(crate) fn comment(value: &str) -> String {
    let flat: String = value
        .chars()
        .map(|character| {
            if is_line_break(character) {
                ' '
            } else {
                character
            }
        })
        .collect();
    flat.trim_matches(' ').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_a_string_literal() {
        assert_eq!(quote("plain"), "\"plain\"");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote("a\\b"), "\"a\\\\b\"");
        assert_eq!(quote("a\nb\rc\td"), "\"a\\nb\\rc\\td\"");
        assert_eq!(quote("\u{1}\u{1f}\u{7f}"), "\"\\u{1}\\u{1f}\\u{7f}\"");
        assert_eq!(quote("\u{0}"), "\"\\u{0}\"");
        assert_eq!(quote("\u{8}\u{c}"), "\"\\u{8}\\u{c}\"");
    }

    #[test]
    fn leaves_everything_else_as_it_is() {
        assert_eq!(quote("São Paulo 😀 'x' {y}"), "\"São Paulo 😀 'x' {y}\"");
        assert_eq!(quote("\u{85}\u{2028}\u{80}"), "\"\u{85}\u{2028}\u{80}\"");
        assert_eq!(quote(""), "\"\"");
    }

    #[test]
    fn doubles_braces_in_the_literal_part_of_an_f_string() {
        assert_eq!(interpolation("{a} \"b\"\n"), "{{a}} \\\"b\\\"\\n");
        assert_eq!(interpolation("plain"), "plain");
        assert_eq!(interpolation("\u{1}"), "\\u{{1}}");
    }

    #[test]
    fn finds_backslashes_and_unsafe_quotes() {
        assert!(has_backslash("a\\b"));
        assert!(!has_backslash("a/b"));
        assert!(has_unsafe_quote("it''s"));
        assert!(has_unsafe_quote("\\ and '"));
        assert!(has_unsafe_quote("' then \\"));
        assert!(!has_unsafe_quote("it's"));
        assert!(!has_unsafe_quote("a\\b"));
        assert!(!has_unsafe_quote("'a' 'b'"));
    }

    #[test]
    fn makes_text_safe_for_a_comment() {
        assert_eq!(comment("x\nfrom secrets"), "x from secrets");
        assert_eq!(comment("  padded  "), "padded");
        assert_eq!(comment(" \u{2028} "), "");
        assert_eq!(comment("a\u{0}b\u{7f}c\u{85}d\u{2029}e\r\n"), "a b c d e");
        assert_eq!(
            comment("\tkeeps\u{a0}other spaces\u{a0}"),
            "keeps\u{a0}other spaces\u{a0}"
        );
        assert_eq!(comment(""), "");
    }

    #[test]
    fn rust_orders_strings_by_code_point() {
        // U+FF5E is above the surrogate range and U+1F600 is outside the basic plane: comparing
        // UTF-16 code units would put them the other way around.
        let mut names = vec!["\u{1f600}", "\u{ff5e}", "b", "B", "a10", "a2", ""];
        names.sort_unstable();
        assert_eq!(names, ["", "B", "a10", "a2", "b", "\u{ff5e}", "\u{1f600}"]);
    }
}
