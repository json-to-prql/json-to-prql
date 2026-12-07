//! The JSON value the parsers read, built from JSON text or from a `serde_json::Value`.
//!
//! JSON text is read here, by the grammar of RFC 8259 and with the choices every json-to-prql
//! library makes: a repeated key keeps its last value, a number is an IEEE 754 double, and an
//! escaped lone surrogate (`"\ud800"`) is accepted as text and reported where the string is used.
//! Arrays and objects nested deeper than the limit are not built: their syntax is checked and a
//! [`Node::Deep`] stands in their place, so text nested arbitrarily deep cannot exhaust the stack.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// A JSON string. A Rust string cannot hold a lone surrogate, so each one is replaced by U+FFFD
/// and remembered in `lone_surrogate`.
#[derive(Debug, PartialEq)]
pub(crate) struct Text {
    pub(crate) value: String,
    pub(crate) lone_surrogate: bool,
}

/// A JSON object. The order of its keys never reaches the output.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Object {
    members: BTreeMap<String, Node>,
    /// The keys that were written with a lone surrogate.
    broken_keys: BTreeSet<String>,
}

impl Object {
    pub(crate) fn get(&self, key: &str) -> Option<&Node> {
        self.members.get(key)
    }

    pub(crate) fn has(&self, key: &str) -> bool {
        self.members.contains_key(key)
    }

    /// The keys, sorted by Unicode code point.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.members.keys().map(String::as_str)
    }

    pub(crate) fn len(&self) -> usize {
        self.members.len()
    }

    pub(crate) fn is_broken_key(&self, key: &str) -> bool {
        self.broken_keys.contains(key)
    }

    fn insert(&mut self, key: Text, value: Node) {
        if key.lone_surrogate {
            self.broken_keys.insert(key.value.clone());
        } else {
            self.broken_keys.remove(&key.value);
        }
        self.members.insert(key.value, value);
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Node {
    Null,
    Bool(bool),
    /// Not finite when the number cannot be held by a double.
    Number(f64),
    String(Text),
    Array(Vec<Node>),
    Object(Object),
    /// An array or object nested deeper than the limit; its content was not kept.
    Deep,
}

impl Node {
    pub(crate) fn as_object(&self) -> Option<&Object> {
        match self {
            Node::Object(object) => Some(object),
            _ => None,
        }
    }

    pub(crate) fn as_array(&self) -> Option<&[Node]> {
        match self {
            Node::Array(items) => Some(items),
            _ => None,
        }
    }

    pub(crate) fn as_text(&self) -> Option<&Text> {
        match self {
            Node::String(text) => Some(text),
            _ => None,
        }
    }

    /// The string, for comparisons with the fixed words of the format.
    pub(crate) fn as_str(&self) -> Option<&str> {
        self.as_text().map(|text| text.value.as_str())
    }

    pub(crate) fn as_number(&self) -> Option<f64> {
        match self {
            Node::Number(number) => Some(*number),
            _ => None,
        }
    }

    /// The kind of value, for messages.
    pub(crate) fn describe(&self) -> &'static str {
        match self {
            Node::Null => "null",
            Node::Bool(_) => "a boolean",
            Node::Number(_) => "a number",
            Node::String(_) => "a string",
            Node::Array(_) => "an array",
            Node::Object(_) => "an object",
            Node::Deep => "a value nested too deeply",
        }
    }

    /// The value inside a message: a string between quotes, anything else described.
    pub(crate) fn show(&self) -> String {
        match self {
            Node::String(text) => format!("{:?}", text.value),
            other => other.describe().to_owned(),
        }
    }
}

fn number(value: &serde_json::Number) -> f64 {
    // An integer outside ±(2^53 - 1) becomes a double of at least 2^53 in magnitude, which is
    // what marks it as not representable. The order of the attempts also covers the
    // `arbitrary_precision` feature of `serde_json`, where a number is kept as its text.
    if let Some(integer) = value.as_i64() {
        integer as f64
    } else if let Some(integer) = value.as_u64() {
        integer as f64
    } else {
        value.as_f64().unwrap_or(f64::NAN)
    }
}

/// Copies a decoded value. `remaining` is how many more levels of arrays and objects are kept.
pub(crate) fn from_value(value: &Value, remaining: i64) -> Node {
    match value {
        Value::Null => Node::Null,
        Value::Bool(flag) => Node::Bool(*flag),
        Value::Number(value) => Node::Number(number(value)),
        Value::String(value) => Node::String(Text {
            value: value.clone(),
            lone_surrogate: false,
        }),
        Value::Array(_) | Value::Object(_) if remaining < 0 => Node::Deep,
        Value::Array(items) => Node::Array(
            items
                .iter()
                .map(|item| from_value(item, remaining - 1))
                .collect(),
        ),
        Value::Object(members) => Node::Object(Object {
            members: members
                .iter()
                .map(|(key, child)| (key.clone(), from_value(child, remaining - 1)))
                .collect(),
            broken_keys: BTreeSet::new(),
        }),
    }
}

/// The text is not JSON.
#[derive(Debug, PartialEq)]
pub(crate) struct NotJson;

/// An array or object whose items are still being read.
enum Open {
    Array(Vec<Node>),
    Object(Object, Text),
    /// Deeper than the limit: only the syntax is checked. `true` for an object.
    Skipped(bool),
}

impl Open {
    fn is_object(&self) -> bool {
        matches!(self, Open::Object(..) | Open::Skipped(true))
    }

    fn push(&mut self, value: Node) {
        match self {
            Open::Array(items) => items.push(value),
            Open::Object(object, key) => {
                let key = std::mem::replace(
                    key,
                    Text {
                        value: String::new(),
                        lone_surrogate: false,
                    },
                );
                object.insert(key, value);
            }
            Open::Skipped(_) => {}
        }
    }

    fn set_key(&mut self, key: Text) {
        if let Open::Object(_, pending) = self {
            *pending = key;
        }
    }

    fn close(self) -> Node {
        match self {
            Open::Array(items) => Node::Array(items),
            Open::Object(object, _) => Node::Object(object),
            Open::Skipped(_) => Node::Deep,
        }
    }
}

struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    index: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.index).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.index += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), NotJson> {
        if self.peek() == Some(byte) {
            self.index += 1;
            Ok(())
        } else {
            Err(NotJson)
        }
    }

    fn word(&mut self, word: &str, value: Node) -> Result<Node, NotJson> {
        if self.bytes[self.index..].starts_with(word.as_bytes()) {
            self.index += word.len();
            Ok(value)
        } else {
            Err(NotJson)
        }
    }

    fn digits(&mut self) -> Result<(), NotJson> {
        let start = self.index;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.index += 1;
        }
        if self.index == start {
            Err(NotJson)
        } else {
            Ok(())
        }
    }

    fn number(&mut self) -> Result<Node, NotJson> {
        let start = self.index;
        if self.peek() == Some(b'-') {
            self.index += 1;
        }
        if self.peek() == Some(b'0') {
            self.index += 1;
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.index += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.index += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.index += 1;
            }
            self.digits()?;
        }
        // The nearest double, as ECMAScript reads it: a number too large becomes infinite and
        // an integer too long loses its last digits, which the parsers then reject.
        self.text[start..self.index]
            .parse()
            .map(Node::Number)
            .map_err(|_| NotJson)
    }

    /// The four hexadecimal digits of a `\u` escape.
    fn code_unit(&mut self) -> Result<u32, NotJson> {
        let digits = self.bytes.get(self.index..self.index + 4).ok_or(NotJson)?;
        let mut unit = 0;
        for digit in digits {
            unit = unit * 16 + char::from(*digit).to_digit(16).ok_or(NotJson)?;
        }
        self.index += 4;
        Ok(unit)
    }

    fn string(&mut self) -> Result<Text, NotJson> {
        self.expect(b'"')?;
        let mut value = String::new();
        let mut lone_surrogate = false;
        loop {
            let start = self.index;
            while !matches!(self.peek(), None | Some(b'"' | b'\\' | 0..=0x1f)) {
                self.index += 1;
            }
            // The stops are ASCII, so the slice ends on a character boundary.
            value.push_str(&self.text[start..self.index]);
            match self.peek() {
                Some(b'"') => {
                    self.index += 1;
                    return Ok(Text {
                        value,
                        lone_surrogate,
                    });
                }
                Some(b'\\') => self.index += 1,
                _ => return Err(NotJson),
            }
            let escape = self.peek().ok_or(NotJson)?;
            self.index += 1;
            match escape {
                b'"' => value.push('"'),
                b'\\' => value.push('\\'),
                b'/' => value.push('/'),
                b'b' => value.push('\u{8}'),
                b'f' => value.push('\u{c}'),
                b'n' => value.push('\n'),
                b'r' => value.push('\r'),
                b't' => value.push('\t'),
                b'u' => {
                    let unit = self.code_unit()?;
                    let character = match unit {
                        0xd800..=0xdbff => self.low_surrogate(unit)?,
                        _ => char::from_u32(unit),
                    };
                    lone_surrogate |= character.is_none();
                    value.push(character.unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                _ => return Err(NotJson),
            }
        }
    }

    /// The character of a high surrogate and the `\u` escape of a low one right after it, or
    /// `None` when the high surrogate stands alone.
    fn low_surrogate(&mut self, high: u32) -> Result<Option<char>, NotJson> {
        if !self.bytes[self.index..].starts_with(b"\\u") {
            return Ok(None);
        }
        let after_high = self.index;
        self.index += 2;
        let low = self.code_unit()?;
        if !(0xdc00..=0xdfff).contains(&low) {
            // Not its pair: the escape is read again as a character of its own.
            self.index = after_high;
            return Ok(None);
        }
        Ok(char::from_u32(
            0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00),
        ))
    }

    /// The key of an object member and the colon after it.
    fn key(&mut self) -> Result<Text, NotJson> {
        self.skip_whitespace();
        let key = self.string()?;
        self.skip_whitespace();
        self.expect(b':')?;
        Ok(key)
    }

    fn document(&mut self, max_depth: i64) -> Result<Node, NotJson> {
        let mut open: Vec<Open> = Vec::new();
        loop {
            // One value starts here; it goes into the innermost open container.
            self.skip_whitespace();
            let mut value = match self.peek().ok_or(NotJson)? {
                opening @ (b'{' | b'[') => {
                    let object = opening == b'{';
                    self.index += 1;
                    self.skip_whitespace();
                    let depth = i64::try_from(open.len()).unwrap_or(i64::MAX);
                    let mut container = if depth > max_depth {
                        Open::Skipped(object)
                    } else if object {
                        Open::Object(
                            Object::default(),
                            Text {
                                value: String::new(),
                                lone_surrogate: false,
                            },
                        )
                    } else {
                        Open::Array(Vec::new())
                    };
                    if self.peek() == Some(if object { b'}' } else { b']' }) {
                        self.index += 1;
                        container.close()
                    } else {
                        if object {
                            let key = self.key()?;
                            container.set_key(key);
                        }
                        open.push(container);
                        continue;
                    }
                }
                b'"' => Node::String(self.string()?),
                b't' => self.word("true", Node::Bool(true))?,
                b'f' => self.word("false", Node::Bool(false))?,
                b'n' => self.word("null", Node::Null)?,
                _ => self.number()?,
            };
            // After a value: close the containers that end here, or move to the next item.
            loop {
                self.skip_whitespace();
                let Some(parent) = open.last_mut() else {
                    return if self.index == self.bytes.len() {
                        Ok(value)
                    } else {
                        Err(NotJson)
                    };
                };
                parent.push(value);
                let object = parent.is_object();
                match self.peek() {
                    Some(b',') => {
                        self.index += 1;
                        if object {
                            let key = self.key()?;
                            parent.set_key(key);
                        }
                        break;
                    }
                    Some(b'}') if object => {}
                    Some(b']') if !object => {}
                    _ => return Err(NotJson),
                }
                self.index += 1;
                value = open.pop().map_or(Node::Null, Open::close);
            }
        }
    }
}

/// Reads JSON text. Arrays and objects nested deeper than `max_depth` (the document itself is
/// depth 0) become [`Node::Deep`].
pub(crate) fn from_text(text: &str, max_depth: i64) -> Result<Node, NotJson> {
    Reader {
        text,
        bytes: text.as_bytes(),
        index: 0,
    }
    .document(max_depth)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEEP: i64 = 1_000_000;

    const VALID: &[&str] = &[
        "null",
        " true ",
        "false",
        "0",
        "-0",
        "-0.0",
        "1.5e3",
        "1E-2",
        "1e+2",
        "123456789",
        "\"\"",
        r#""a\"b\\c\/d\n\r\t\b\f\u00e9\u00E9\ud83d\ude00""#,
        "\"São Paulo 😀 \u{7f}\"",
        "[]",
        "{}",
        "[ ]",
        "{ }",
        "[1, [2, [3, {}]], {}]",
        r#"{"a": {"b": [1, 2, {"c": null}]}, "d": "e"}"#,
        "\t{\"a\"\n:\r1 , \"b\" : [ true , false ] }\n",
        r#"{"a": 1, "a": 2, "b": {"x": 1, "x": [2]}}"#,
        r#"{"": 0, "a b": "]", "}": "{"}"#,
    ];

    const INVALID: &[&str] = &[
        "",
        " ",
        "{",
        "[",
        "]",
        "}",
        "[1,]",
        "[,1]",
        "[1 2]",
        "[1}",
        "{\"a\": 1]",
        "{\"a\": 1,}",
        "{\"a\"}",
        "{\"a\" 1}",
        "{a: 1}",
        "{1: 1}",
        "{'a': 1}",
        "{\"a\": }",
        "{,}",
        "01",
        "-01",
        "1.",
        ".5",
        "+1",
        "-",
        "1e",
        "1e+",
        "0x10",
        "NaN",
        "Infinity",
        "-Infinity",
        "[NaN]",
        "{\"a\": Infinity}",
        "nul",
        "True",
        "truex",
        "1 2",
        "{} []",
        "\"abc",
        "\"a\\x\"",
        "\"a\nb\"",
        "\"a\tb\"",
        "\"\\u12\"",
        "\"\\u12g4\"",
        "\"\\ud83d\\u12\"",
        "\"\\",
        "'a'",
        "\u{feff}{}",
        "\u{a0}1",
        "/* c */ 1",
        "[1] // c",
        "[1],",
    ];

    fn decoded(text: &str) -> Node {
        let value: Value = serde_json::from_str(text).expect("valid JSON");
        from_value(&value, DEEP)
    }

    fn string(value: &str, lone_surrogate: bool) -> Node {
        Node::String(Text {
            value: value.to_owned(),
            lone_surrogate,
        })
    }

    #[test]
    fn reads_valid_text_like_serde_json() {
        for text in VALID {
            assert_eq!(from_text(text, DEEP), Ok(decoded(text)), "{text:?}");
        }
    }

    #[test]
    fn rejects_text_that_is_not_json() {
        for text in INVALID {
            assert_eq!(from_text(text, DEEP), Err(NotJson), "{text:?}");
            assert!(serde_json::from_str::<Value>(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn checks_the_syntax_of_what_is_too_deep_to_keep() {
        let deep = Ok(Node::Array(vec![Node::Deep]));
        for text in VALID {
            assert_eq!(from_text(&format!("[[{text}]]"), 0), deep, "{text:?}");
            assert_eq!(
                from_text(&format!("[{{\"a\":{text}}}]"), 0),
                deep,
                "{text:?}"
            );
        }
        for text in INVALID {
            if !text.trim().is_empty() {
                assert_eq!(
                    from_text(&format!("[[{text}]]"), 0),
                    Err(NotJson),
                    "{text:?}"
                );
            }
            assert_eq!(
                from_text(&format!("[{{\"a\":{text}}}]"), 0),
                Err(NotJson),
                "{text:?}"
            );
        }
    }

    #[test]
    fn a_repeated_key_keeps_its_last_value() {
        let Ok(Node::Object(object)) = from_text(r#"{"a": 1, "b": 2, "a": [3]}"#, DEEP) else {
            panic!("expected an object");
        };
        assert_eq!(object.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(object.get("a"), Some(&Node::Array(vec![Node::Number(3.0)])));
        // A value that was too deep and is then replaced leaves nothing behind.
        assert_eq!(
            from_text(r#"{"a": [[1]], "a": 2}"#, 1),
            from_text(r#"{"a": 2}"#, 1)
        );
    }

    #[test]
    fn keys_are_sorted_by_code_point() {
        let Ok(Node::Object(object)) = from_text(
            r#"{"b": 1, "\ud83d\ude00": 2, "a": 3, "\uff5e": 4, "B": 5}"#,
            DEEP,
        ) else {
            panic!("expected an object");
        };
        assert_eq!(
            object.keys().collect::<Vec<_>>(),
            ["B", "a", "b", "\u{ff5e}", "\u{1f600}"]
        );
    }

    #[test]
    fn a_number_is_the_nearest_double() {
        let numbers = |text: &str| match from_text(text, DEEP) {
            Ok(Node::Array(items)) => items
                .iter()
                .map(|item| item.as_number().expect("a number"))
                .collect::<Vec<_>>(),
            other => panic!("expected an array, found {other:?}"),
        };
        assert_eq!(
            numbers("[1, 1.0, 1e0, -0, 0.1, 1.5e300]"),
            [1.0, 1.0, 1.0, 0.0, 0.1, 1.5e300]
        );
        assert_eq!(
            numbers("[9007199254740991, 9007199254740992, 9007199254740993, 18446744073709551616]"),
            [
                9007199254740991.0,
                9007199254740992.0,
                9007199254740992.0,
                18446744073709551616.0
            ]
        );
        assert_eq!(numbers(&format!("[1{}]", "0".repeat(30))), [1e30]);
        let huge = "9".repeat(10_000);
        assert_eq!(
            numbers(&format!("[{huge}, -{huge}, 1e400, -1e400, 1e-400]")),
            [
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                0.0
            ]
        );
    }

    #[test]
    fn a_decoded_integer_too_large_is_not_representable() {
        let number = |value: Value| from_value(&value, DEEP).as_number().expect("a number");
        assert_eq!(
            number(Value::from(9_007_199_254_740_991_u64)),
            9007199254740991.0
        );
        assert_eq!(
            number(Value::from(-9_007_199_254_740_991_i64)),
            -9007199254740991.0
        );
        assert_eq!(number(Value::from(1.0)), 1.0);
        for value in [
            Value::from(9_007_199_254_740_992_u64),
            Value::from(9_007_199_254_740_993_u64),
            Value::from(u64::MAX),
            Value::from(i64::MIN),
            Value::from(-9_007_199_254_740_993_i64),
        ] {
            assert!(number(value.clone()).abs() >= 9007199254740992.0, "{value}");
        }
    }

    #[test]
    fn a_surrogate_pair_is_one_character() {
        assert_eq!(
            from_text(r#""\ud83d\ude00""#, DEEP),
            Ok(string("\u{1f600}", false))
        );
        assert_eq!(
            from_text(r#""\uD83D\uDE00!""#, DEEP),
            Ok(string("\u{1f600}!", false))
        );
        assert_eq!(
            from_text(r#""\ufffd""#, DEEP),
            Ok(string("\u{fffd}", false))
        );
    }

    #[test]
    fn a_lone_surrogate_is_kept_as_a_mark() {
        assert_eq!(from_text(r#""\ud800""#, DEEP), Ok(string("\u{fffd}", true)));
        assert_eq!(
            from_text(r#""a\udfffb""#, DEEP),
            Ok(string("a\u{fffd}b", true))
        );
        assert_eq!(
            from_text(r#""\ud800\u0041""#, DEEP),
            Ok(string("\u{fffd}A", true))
        );
        assert_eq!(
            from_text(r#""\ud800\n""#, DEEP),
            Ok(string("\u{fffd}\n", true))
        );
        assert_eq!(
            from_text(r#""\ud800\ud800""#, DEEP),
            Ok(string("\u{fffd}\u{fffd}", true))
        );
        assert_eq!(
            from_text(r#""\ude00\ud83d""#, DEEP),
            Ok(string("\u{fffd}\u{fffd}", true))
        );
        assert_eq!(
            from_text(r#""\ud800\ud83d\ude00""#, DEEP),
            Ok(string("\u{fffd}\u{1f600}", true))
        );
        let Ok(Node::Object(object)) = from_text(r#"{"\ud800": 1, "a": 2}"#, DEEP) else {
            panic!("expected an object");
        };
        assert!(object.is_broken_key("\u{fffd}"));
        assert!(!object.is_broken_key("a"));
    }

    #[test]
    fn keeps_only_what_is_within_the_depth() {
        let text = r#"{"a": [1, [2], {"b": {}}], "c": {}, "d": 3}"#;
        let Ok(Node::Object(object)) = from_text(text, 1) else {
            panic!("expected an object");
        };
        assert_eq!(
            object.get("a"),
            Some(&Node::Array(vec![
                Node::Number(1.0),
                Node::Deep,
                Node::Deep
            ]))
        );
        assert_eq!(object.get("c"), Some(&Node::Object(Object::default())));
        assert_eq!(
            from_text(text, 1),
            Ok(from_value(&serde_json::from_str(text).unwrap(), 1))
        );
        assert_eq!(
            from_text(text, 0),
            Ok(from_value(&serde_json::from_str(text).unwrap(), 0))
        );
        assert_eq!(from_text(text, -1), Ok(Node::Deep));
        assert_eq!(from_text("[]", -1), Ok(Node::Deep));
        assert_eq!(from_text("1", -1), Ok(Node::Number(1.0)));
    }

    #[test]
    fn text_nested_very_deeply_is_read_without_recursion() {
        let depth = 200_000;
        let arrays = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
        let mut node = from_text(&arrays, 64).expect("valid JSON");
        for _ in 0..=64 {
            node = match node {
                Node::Array(mut items) => items.pop().expect("one item"),
                other => panic!("expected an array, found {other:?}"),
            };
        }
        assert_eq!(node, Node::Deep);

        let objects = format!("{}1{}", "{\"a\":".repeat(depth), "}".repeat(depth));
        assert!(from_text(&objects, 64).is_ok());

        assert_eq!(from_text(&"[".repeat(depth), 64), Err(NotJson));
        assert_eq!(
            from_text(
                &format!("{}{}", "[".repeat(depth), "]".repeat(depth - 1)),
                64
            ),
            Err(NotJson)
        );
        assert_eq!(from_text(&"{\"a\":".repeat(depth), 64), Err(NotJson));
    }
}
