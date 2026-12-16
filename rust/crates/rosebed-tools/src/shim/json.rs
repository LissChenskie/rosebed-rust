//! PORT-STUB: `std.json` has no Rust std equivalent, so this is the minimal
//! JSON DOM the fetch tools use, mirroring `std.json.Value`'s field access:
//! `object`, `array`, `string` and `integer`.

use std::collections::BTreeMap;
use std::fmt;

/// Mirrors `std.json.Value` (without the `number_string` variant, which the
/// tools never see: every number in the Mojang manifests fits an `i64`/`f64`).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    pub fn object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Object(fields) => Some(fields),
            _ => None,
        }
    }

    pub fn array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn string(&self) -> Option<&str> {
        match self {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn integer(&self) -> Option<i64> {
        match self {
            Value::Integer(number) => Some(*number),
            _ => None,
        }
    }

    /// Shorthand for `value.object.get(key)`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.object().and_then(|fields| fields.get(key))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub at: usize,
    pub message: &'static str,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid json at byte {}: {}", self.at, self.message)
    }
}

impl std::error::Error for Error {}

/// Port of `std.json.parseFromSlice(std.json.Value, ...)`.
pub fn parse(bytes: &[u8]) -> Result<Value, Error> {
    let mut parser = Parser { bytes, at: 0 };
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.at != bytes.len() {
        return Err(parser.error("trailing bytes"));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Parser<'a> {
    fn error(&self, message: &'static str) -> Error {
        Error {
            at: self.at,
            message,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek();
        if byte.is_some() {
            self.at += 1;
        }
        byte
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), Error> {
        if self.bump() == Some(byte) {
            Ok(())
        } else {
            Err(self.error("unexpected byte"))
        }
    }

    fn expect_keyword(&mut self, word: &[u8]) -> Result<(), Error> {
        if self.bytes[self.at..].starts_with(word) {
            self.at += word.len();
            Ok(())
        } else {
            Err(self.error("invalid keyword"))
        }
    }

    fn parse_value(&mut self) -> Result<Value, Error> {
        self.skip_whitespace();
        match self.peek() {
            None => Err(self.error("unexpected end of input")),
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => Ok(Value::String(self.parse_string()?)),
            Some(b't') => {
                self.expect_keyword(b"true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.expect_keyword(b"false")?;
                Ok(Value::Bool(false))
            }
            Some(b'n') => {
                self.expect_keyword(b"null")?;
                Ok(Value::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(_) => Err(self.error("unexpected byte")),
        }
    }

    fn parse_number(&mut self) -> Result<Value, Error> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.at += 1;
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.at += 1;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.at += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.at += 1;
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }

        // Every byte in the range is ASCII, so the slice is valid UTF-8.
        let text = std::str::from_utf8(&self.bytes[start..self.at]).unwrap();
        if !is_float
            && let Ok(integer) = text.parse::<i64>()
        {
            return Ok(Value::Integer(integer));
        }
        text.parse::<f64>()
            .map(Value::Float)
            .map_err(|_| self.error("invalid number"))
    }

    fn parse_string(&mut self) -> Result<String, Error> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            match self.bump() {
                None => return Err(self.error("unterminated string")),
                Some(b'"') => return Ok(out),
                Some(b'\\') => match self.bump() {
                    Some(b'"') => out.push('"'),
                    Some(b'\\') => out.push('\\'),
                    Some(b'/') => out.push('/'),
                    Some(b'b') => out.push('\u{8}'),
                    Some(b'f') => out.push('\u{c}'),
                    Some(b'n') => out.push('\n'),
                    Some(b'r') => out.push('\r'),
                    Some(b't') => out.push('\t'),
                    Some(b'u') => out.push(self.parse_unicode_escape()?),
                    _ => return Err(self.error("invalid escape")),
                },
                Some(first) => {
                    // Copy the raw UTF-8 sequence that starts with `first`.
                    let start = self.at - 1;
                    let len = utf8_len(first);
                    if len == 0 || start + len > self.bytes.len() {
                        return Err(self.error("invalid utf-8"));
                    }
                    let text = std::str::from_utf8(&self.bytes[start..start + len])
                        .map_err(|_| self.error("invalid utf-8"))?;
                    out.push_str(text);
                    self.at = start + len;
                }
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, Error> {
        let high = self.parse_hex4()?;
        let code = if (0xD800..0xDC00).contains(&high) {
            if self.bump() != Some(b'\\') || self.bump() != Some(b'u') {
                return Err(self.error("expected low surrogate"));
            }
            let low = self.parse_hex4()?;
            if !(0xDC00..0xE000).contains(&low) {
                return Err(self.error("invalid low surrogate"));
            }
            0x10000 + (((high - 0xD800) as u32) << 10) + (low - 0xDC00) as u32
        } else {
            high as u32
        };
        char::from_u32(code).ok_or_else(|| self.error("invalid unicode escape"))
    }

    fn parse_hex4(&mut self) -> Result<u16, Error> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let digit = self
                .bump()
                .and_then(|byte| (byte as char).to_digit(16))
                .ok_or_else(|| self.error("invalid unicode escape"))?;
            value = value * 16 + digit as u16;
        }
        Ok(value)
    }

    fn parse_array(&mut self) -> Result<Value, Error> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.bump() {
                Some(b',') => continue,
                Some(b']') => return Ok(Value::Array(items)),
                _ => return Err(self.error("expected ',' or ']'")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, Error> {
        self.expect(b'{')?;
        let mut fields = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(Value::Object(fields));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.parse_value()?;
            fields.insert(key, value);
            self.skip_whitespace();
            match self.bump() {
                Some(b',') => continue,
                Some(b'}') => return Ok(Value::Object(fields)),
                _ => return Err(self.error("expected ',' or '}'")),
            }
        }
    }
}

fn utf8_len(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_version_manifest_fragment() {
        let value = parse(
            br#"{
                "latest": { "release": "1.21", "snapshot": "24w14a" },
                "versions": [
                    { "id": "b1.7.3", "type": "old_beta", "url": "https://example/b1.7.3.json" },
                    { "id": "1.21",   "type": "release",  "url": "https://example/1.21.json" }
                ]
            }"#,
        )
        .unwrap();

        let versions = value.get("versions").unwrap().array().unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].get("id").unwrap().string(), Some("b1.7.3"));
        assert_eq!(
            versions[0].get("url").unwrap().string(),
            Some("https://example/b1.7.3.json")
        );
    }

    #[test]
    fn parses_an_asset_index_fragment() {
        let value = parse(
            br#"{"objects": {
                "music/calm1.ogg": { "hash": "abc123", "size": 4096 },
                "newsound/random/click.ogg": { "hash": "def456", "size": 12 }
            }}"#,
        )
        .unwrap();

        let objects = value.get("objects").unwrap().object().unwrap();
        assert_eq!(objects.len(), 2);
        assert_eq!(
            objects["music/calm1.ogg"].get("size").unwrap().integer(),
            Some(4096)
        );
    }

    #[test]
    fn handles_escapes_and_surrogate_pairs() {
        let value = parse(br#""a\"b\\c\/d\n\t\u00e9\uD83D\uDE00""#).unwrap();
        assert_eq!(
            value.string(),
            Some("a\"b\\c/d\n\t\u{e9}\u{1F600}")
        );
    }

    #[test]
    fn numbers_split_into_integers_and_floats() {
        assert_eq!(parse(b"42").unwrap(), Value::Integer(42));
        assert_eq!(parse(b"-7").unwrap(), Value::Integer(-7));
        assert_eq!(parse(b"1.5").unwrap(), Value::Float(1.5));
        assert_eq!(parse(b"1e3").unwrap(), Value::Float(1000.0));
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(parse(b"{").is_err());
        assert!(parse(b"[1,]").is_err());
        assert!(parse(b"\"unterminated").is_err());
        assert!(parse(b"{} trailing").is_err());
    }
}
