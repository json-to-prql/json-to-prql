//! Identifiers: which names can be written safely, and how.

use super::text;
use crate::generated::internals::{FORBIDDEN_NAMES, KEYWORDS, RESERVED_NAMES};

/// Matches `^[A-Za-z_][A-Za-z0-9_]*$`.
fn is_simple(segment: &str) -> bool {
    let mut characters = segment.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// A segment the emitter can write safely (possibly between backticks).
pub(crate) fn is_valid(segment: &str) -> bool {
    !segment.is_empty()
        && !segment
            .chars()
            .any(|character| matches!(character, '`' | '\\') || text::is_line_break(character))
        && !FORBIDDEN_NAMES.contains(&segment)
}

/// A segment that can also be written inside an f-string.
pub(crate) fn is_interpolable(segment: &str) -> bool {
    !segment.contains(['"', '{', '}'])
}

/// A name the PRQL standard library owns: unusable for a bare table or a `let`.
pub(crate) fn is_reserved(name: &str) -> bool {
    RESERVED_NAMES.contains(&name)
}

/// One segment, bare when it can be and between backticks otherwise.
pub(crate) fn quote(segment: &str) -> String {
    if is_simple(segment) && !KEYWORDS.contains(&segment) {
        segment.to_owned()
    } else {
        format!("`{segment}`")
    }
}

/// Segments joined by dots, each one quoted when it needs to be.
pub(crate) fn path<S: AsRef<str>>(segments: &[S]) -> String {
    segments
        .iter()
        .map(|segment| quote(segment.as_ref()))
        .collect::<Vec<_>>()
        .join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_segments_that_can_be_written() {
        for segment in [
            "id",
            "first name",
            "select",
            "case",
            "ação",
            "a.b",
            "1",
            "😀",
            "a-b",
        ] {
            assert!(is_valid(segment), "{segment:?}");
        }
    }

    #[test]
    fn rejects_segments_that_cannot_be_escaped() {
        for segment in [
            "",
            "a`b",
            "a\\b",
            "a\nb",
            "a\u{2028}b",
            "a\u{2029}b",
            "a\u{85}b",
            "a\u{0}b",
            "a\u{7f}b",
            "this",
            "that",
            "*",
        ] {
            assert!(!is_valid(segment), "{segment:?}");
        }
    }

    #[test]
    fn knows_what_fits_in_an_f_string() {
        assert!(is_interpolable("first name"));
        for segment in ["a\"b", "a{b", "a}b"] {
            assert!(!is_interpolable(segment), "{segment:?}");
        }
    }

    #[test]
    fn knows_the_names_of_the_standard_library() {
        for name in ["select", "text", "count", "from", "time"] {
            assert!(is_reserved(name), "{name}");
        }
        for name in ["employees", "Select", "case", ""] {
            assert!(!is_reserved(name), "{name}");
        }
    }

    #[test]
    fn writes_a_segment_bare_when_it_can() {
        assert_eq!(quote("salary"), "salary");
        assert_eq!(quote("_private"), "_private");
        assert_eq!(quote("a1_b2"), "a1_b2");
        assert_eq!(quote("select"), "select");
    }

    #[test]
    fn writes_other_segments_between_backticks() {
        assert_eq!(quote("first name"), "`first name`");
        assert_eq!(quote("1st"), "`1st`");
        assert_eq!(quote("ação"), "`ação`");
        assert_eq!(quote("a-b"), "`a-b`");
        for keyword in KEYWORDS {
            assert_eq!(quote(keyword), format!("`{keyword}`"));
        }
    }

    #[test]
    fn joins_segments_with_dots() {
        assert_eq!(path(&["this", "salary"]), "this.salary");
        assert_eq!(path(&["dw", "v1.events", "case"]), "dw.`v1.events`.`case`");
        assert_eq!(path(&[String::from("e")]), "e");
    }
}
