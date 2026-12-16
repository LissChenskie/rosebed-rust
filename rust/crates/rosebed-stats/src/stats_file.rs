//! Port of `src/game/stats_file.zig`: the on-disk `stats_<user>.dat` format
//! (a JSON document with a `local` session id and an MD5 checksum over the
//! achievement GUID/value pairs) plus its load/save dance through
//! `.dat`/`.old`/`.tmp`.
//!
//! Allocator parameters from the Zig original disappear (Rust owns its
//! buffers); `std.json` is replaced by the small parser at the bottom of this
//! file, which keeps `std.json.Object`'s insertion order so `decodeInto`'s
//! "first field wins" iteration is preserved.

#![allow(non_upper_case_globals)]

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::Path;

use crate::stats::{self, Stats};

// ---------------------------------------------------------------------------
// PORT-STUB: `assets`
// ---------------------------------------------------------------------------

/// PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`,
/// produced by the `fetch-assets` step from the Beta 1.7.3 client jar, which is
/// not checked in). Only the achievement id -> GUID map that [`guid`] reads is
/// named here.
mod assets {
    pub mod achievement {
        pub mod map_txt {
            /// The `achievement/map.txt` table: one `id,guid` pair per line.
            /// The real file is generated from the game jar; until the asset
            /// pipeline is ported this is empty, so [`super::super::super::guid`]
            /// always returns `None`.
            pub const bytes: &[u8] = b"";
        }
    }
}

pub const dir_name: &str = "stats";
pub const default_username: &str = "Player";

const session_id: &str = "local";
const max_file_bytes: u64 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    id: u32,
    value: i32,
}

pub fn guid(stat_id: u32) -> Option<&'static [u8]> {
    let prefix = format!("{stat_id},");
    let prefix = prefix.as_bytes();
    for line in assets::achievement::map_txt::bytes.split(|byte| *byte == b'\r' || *byte == b'\n') {
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// MD5 (the Zig original uses `std.crypto.hash.Md5`)
// ---------------------------------------------------------------------------

fn md5(input: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, //
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, //
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, //
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut message = input.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in message.chunks(64) {
        let mut m = [0u32; 16];
        for (index, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes(chunk[index * 4..index * 4 + 4].try_into().unwrap());
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f
                .wrapping_add(a)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    digest
}

fn md5_hex<'a>(buffer: &'a mut [u8; 32], input: &[u8]) -> &'a [u8] {
    let digest = md5(input);

    const ALPHABET: &[u8; 16] = b"0123456789abcdef";
    for (index, byte) in digest.iter().enumerate() {
        buffer[index * 2] = ALPHABET[usize::from(byte >> 4)];
        buffer[index * 2 + 1] = ALPHABET[usize::from(byte & 0xF)];
    }

    let mut start: usize = 0;
    while start + 1 < buffer.len() && buffer[start] == b'0' {
        start += 1;
    }
    &buffer[start..]
}

// ---------------------------------------------------------------------------
// Encoding
// ---------------------------------------------------------------------------

pub fn file_name(username: &str, extension: &str) -> String {
    let mut lowered = [0u8; 64];
    let bytes = username.as_bytes();
    let length = bytes.len().min(lowered.len());
    for (index, byte) in bytes[..length].iter().enumerate() {
        lowered[index] = byte.to_ascii_lowercase();
    }
    let lowered = String::from_utf8_lossy(&lowered[..length]);
    format!("stats_{lowered}{extension}")
}

fn sorted_entries(source: &Stats) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for (key, value) in &source.counts {
        if *value == 0 {
            continue;
        }
        entries.push(Entry {
            id: stats::stat_id(*key),
            value: *value,
        });
    }
    entries.sort_by_key(|entry| entry.id);
    entries
}

pub fn encode(username: &str, source: &Stats) -> Vec<u8> {
    let entries = sorted_entries(source);

    let mut checksum_input: Vec<u8> = Vec::new();
    checksum_input.extend_from_slice(session_id.as_bytes());

    let mut document: Vec<u8> = Vec::new();

    document.extend_from_slice(b"{\r\n");
    document.extend_from_slice(b"  \"user\":{\r\n");
    document.extend_from_slice(format!("    \"name\":\"{username}\",\r\n").as_bytes());
    document.extend_from_slice(format!("    \"sessionid\":\"{session_id}\"\r\n").as_bytes());
    document.extend_from_slice(b"  },\r\n");
    document.extend_from_slice(b"  \"stats-change\":[");

    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            document.extend_from_slice(b"},");
        }
        document.extend_from_slice(format!("\r\n    {{\"{}\":{}", entry.id, entry.value).as_bytes());
        checksum_input.extend_from_slice(guid(entry.id).unwrap_or(b"null"));
        checksum_input.push(b',');
        checksum_input.extend_from_slice(entry.value.to_string().as_bytes());
        checksum_input.push(b',');
    }
    if !entries.is_empty() {
        document.push(b'}');
    }

    document.extend_from_slice(b"\r\n  ],\r\n");
    let mut hex = [0u8; 32];
    let checksum = md5_hex(&mut hex, &checksum_input);
    document.extend_from_slice(b"  \"checksum\":\"");
    document.extend_from_slice(checksum);
    document.extend_from_slice(b"\"\r\n");
    document.push(b'}');

    document
}

// ---------------------------------------------------------------------------
// JSON (stand-in for `std.json`'s dynamic `Value`)
// ---------------------------------------------------------------------------

/// The subset of `std.json.Value` `decodeInto` inspects. Objects keep their
/// fields in insertion order, like `std.json.Object` (a `StringArrayHashMap`);
/// a repeated key keeps its first position and takes the last value, which is
/// what `ArrayHashMap.put` does.
#[derive(Clone, Debug, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    NumberString(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

fn get_field<'a>(fields: &'a [(String, JsonValue)], name: &str) -> Option<&'a JsonValue> {
    fields
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

struct JsonParser<'a> {
    input: &'a [u8],
    at: usize,
}

impl<'a> JsonParser<'a> {
    fn parse(input: &'a [u8]) -> Result<JsonValue, ()> {
        let mut parser = JsonParser { input, at: 0 };
        let value = parser.parse_value()?;
        parser.skip_whitespace();
        if parser.at != input.len() {
            return Err(());
        }
        Ok(value)
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.at).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if !matches!(byte, b' ' | b'\t' | b'\r' | b'\n') {
                break;
            }
            self.at += 1;
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), ()> {
        if self.peek() == Some(byte) {
            self.at += 1;
            Ok(())
        } else {
            Err(())
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, ()> {
        self.skip_whitespace();
        match self.peek().ok_or(())? {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => Ok(JsonValue::String(self.parse_string()?)),
            b't' => {
                self.parse_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            b'f' => {
                self.parse_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            b'n' => {
                self.parse_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(()),
        }
    }

    fn parse_literal(&mut self, literal: &[u8]) -> Result<(), ()> {
        if self.input.get(self.at..self.at + literal.len()) == Some(literal) {
            self.at += literal.len();
            Ok(())
        } else {
            Err(())
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, ()> {
        self.expect(b'{')?;
        let mut fields: Vec<(String, JsonValue)> = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.at += 1;
            return Ok(JsonValue::Object(fields));
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect(b':')?;
            let value = self.parse_value()?;
            if let Some(slot) = fields.iter_mut().find(|(existing, _)| *existing == key) {
                slot.1 = value;
            } else {
                fields.push((key, value));
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b'}') => {
                    self.at += 1;
                    break;
                }
                _ => return Err(()),
            }
        }
        Ok(JsonValue::Object(fields))
    }

    fn parse_array(&mut self) -> Result<JsonValue, ()> {
        self.expect(b'[')?;
        let mut items: Vec<JsonValue> = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.at += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.at += 1,
                Some(b']') => {
                    self.at += 1;
                    break;
                }
                _ => return Err(()),
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_string(&mut self) -> Result<String, ()> {
        self.expect(b'"')?;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let byte = self.peek().ok_or(())?;
            self.at += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let escape = self.peek().ok_or(())?;
                    self.at += 1;
                    match escape {
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        b'/' => out.push(b'/'),
                        b'b' => out.push(0x08),
                        b'f' => out.push(0x0c),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let first = self.parse_hex4()?;
                            let code = if (0xD800..=0xDBFF).contains(&first) {
                                if self.peek() != Some(b'\\') {
                                    return Err(());
                                }
                                self.at += 1;
                                if self.peek() != Some(b'u') {
                                    return Err(());
                                }
                                self.at += 1;
                                let second = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&second) {
                                    return Err(());
                                }
                                0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
                            } else if (0xDC00..=0xDFFF).contains(&first) {
                                return Err(());
                            } else {
                                first
                            };
                            let ch = char::from_u32(code).ok_or(())?;
                            let mut encoded = [0u8; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut encoded).as_bytes());
                        }
                        _ => return Err(()),
                    }
                }
                0x00..=0x1f => return Err(()),
                _ => out.push(byte),
            }
        }
        String::from_utf8(out).map_err(|_| ())
    }

    fn parse_hex4(&mut self) -> Result<u32, ()> {
        let mut code: u32 = 0;
        for _ in 0..4 {
            let byte = self.peek().ok_or(())?;
            self.at += 1;
            let digit = (byte as char).to_digit(16).ok_or(())?;
            code = code * 16 + digit;
        }
        Ok(code)
    }

    fn parse_number(&mut self) -> Result<JsonValue, ()> {
        let start = self.at;
        if self.peek() == Some(b'-') {
            self.at += 1;
        }
        match self.peek() {
            Some(b'0') => self.at += 1,
            Some(b'1'..=b'9') => {
                self.at += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.at += 1;
                }
            }
            _ => return Err(()),
        }
        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.at += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(());
            }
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
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(());
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.at += 1;
            }
        }
        let text = std::str::from_utf8(&self.input[start..self.at]).map_err(|_| ())?;
        if !is_float {
            if let Ok(integer) = text.parse::<i64>() {
                return Ok(JsonValue::Integer(integer));
            }
        }
        if let Ok(float) = text.parse::<f64>() {
            return Ok(JsonValue::Float(float));
        }
        Ok(JsonValue::NumberString(text.to_owned()))
    }
}

// ---------------------------------------------------------------------------
// Decoding
// ---------------------------------------------------------------------------

fn decode_into(text: &[u8], loaded: &mut Stats) -> bool {
    let Ok(parsed) = JsonParser::parse(text) else {
        return false;
    };

    let JsonValue::Object(root) = &parsed else {
        return false;
    };
    let Some(JsonValue::Array(changes)) = get_field(root, "stats-change") else {
        return false;
    };

    let mut checksum_input: Vec<u8> = Vec::new();
    checksum_input.extend_from_slice(session_id.as_bytes());

    for change in changes {
        let JsonValue::Object(fields) = change else {
            return false;
        };
        let Some((key, value)) = fields.first() else {
            return false;
        };
        let Ok(id) = key.parse::<u32>() else {
            return false;
        };
        let value: i32 = match value {
            JsonValue::Integer(number) => match i32::try_from(*number) {
                Ok(value) => value,
                Err(_) => return false,
            },
            JsonValue::NumberString(number) | JsonValue::String(number) => {
                match number.parse::<i32>() {
                    Ok(value) => value,
                    Err(_) => return false,
                }
            }
            _ => return false,
        };

        checksum_input.extend_from_slice(guid(id).unwrap_or(b"null"));
        checksum_input.push(b',');
        checksum_input.extend_from_slice(value.to_string().as_bytes());
        checksum_input.push(b',');
        let Some(key) = stats::key_from_stat_id(id) else {
            continue;
        };
        loaded.add(key, value);
    }

    let Some(JsonValue::String(stored)) = get_field(root, "checksum") else {
        return false;
    };
    let mut hex = [0u8; 32];
    stored.as_bytes() == md5_hex(&mut hex, &checksum_input)
}

pub fn decode(text: &[u8]) -> Option<Stats> {
    let mut loaded = Stats::default();

    if !decode_into(text, &mut loaded) {
        loaded.deinit();
        return None;
    }
    Some(loaded)
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

pub fn load(base: &Path, username: &str) -> Stats {
    let dir = base.join(dir_name);
    if !dir.is_dir() {
        return Stats::default();
    }

    for extension in [".dat", ".old", ".tmp"] {
        let name = file_name(username, extension);

        let Ok(mut file) = File::open(dir.join(&name)) else {
            continue;
        };

        let Ok(metadata) = file.metadata() else {
            continue;
        };
        let size = metadata.len();
        if size == 0 || size > max_file_bytes {
            continue;
        }

        let mut text = vec![0u8; size as usize];
        if file.read_exact(&mut text).is_err() {
            continue;
        }

        if let Some(loaded) = decode(&text) {
            return loaded;
        }
    }

    Stats::default()
}

pub fn save(base: &Path, username: &str, source: &Stats) -> io::Result<()> {
    let dir = base.join(dir_name);
    fs::create_dir_all(&dir)?;

    let text = encode(username, source);

    let current = file_name(username, ".dat");
    let previous = file_name(username, ".old");
    let pending = file_name(username, ".tmp");

    {
        let mut file = File::create(dir.join(&pending))?;
        file.write_all(&text)?;
    }

    let _ = fs::remove_file(dir.join(&previous));
    let _ = fs::rename(dir.join(&current), dir.join(&previous));
    fs::rename(dir.join(&pending), dir.join(&current))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{achievements, world, General, Key};

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    fn replace_all(haystack: &[u8], needle: &[u8], replacement: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut rest = haystack;
        while let Some(at) = find(rest, needle) {
            out.extend_from_slice(&rest[..at]);
            out.extend_from_slice(replacement);
            rest = &rest[at + needle.len()..];
        }
        out.extend_from_slice(rest);
        out
    }

    #[test]
    fn md5_matches_the_reference_vectors() {
        let mut hex = [0u8; 32];
        assert_eq!(
            std::str::from_utf8(md5_hex(&mut hex, b"")).unwrap(),
            "d41d8cd98f00b204e9800998ecf8427e"
        );
        assert_eq!(
            std::str::from_utf8(md5_hex(&mut hex, b"abc")).unwrap(),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(
            std::str::from_utf8(md5_hex(&mut hex, b"The quick brown fox jumps over the lazy dog"))
                .unwrap(),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[test]
    fn an_encoded_file_carries_the_user_block_the_sorted_changes_and_a_checksum() {
        let mut source = Stats::default();

        source.add(Key::General(General::Jump), 7);
        source.add(Key::General(General::StartGame), 2);

        let text = encode("Player", &source);

        assert!(find(&text, b"\"name\":\"Player\"").is_some());
        assert!(find(&text, b"\"sessionid\":\"local\"").is_some());
        assert!(find(&text, b"{\"1000\":2}").is_some());
        assert!(find(&text, b"{\"2010\":7}").is_some());
        assert!(
            find(&text, b"{\"1000\":2}").unwrap() < find(&text, b"{\"2010\":7}").unwrap()
        );
        assert!(find(&text, b"\"checksum\":\"").is_some());
    }

    #[test]
    fn an_empty_stat_set_still_encodes_a_valid_document() {
        let source = Stats::default();

        let text = encode("Player", &source);

        assert!(find(&text, b"\"stats-change\":[\r\n  ],").is_some());

        let restored = decode(&text).expect("the empty document decodes");
        assert_eq!(0, restored.counts.len());
    }

    #[test]
    fn counters_round_trip_through_the_encoded_file() {
        let mut source = Stats::default();

        source.add(Key::General(General::DistanceWalked), 12345);
        source.mine(world::Block::stone);
        source.craft(world::Id::Block(world::Block::planks), 4);
        source.use_item(world::Id::Item(world::Item::stick));

        let text = encode("Player", &source);

        let restored = decode(&text).expect("the document decodes");

        assert_eq!(12345, restored.get(Key::General(General::DistanceWalked)));
        assert_eq!(
            1,
            restored.get(Key::Mined(world::Id::Block(world::Block::stone)))
        );
        assert_eq!(
            4,
            restored.get(Key::Crafted(world::Id::Block(world::Block::planks)))
        );
        assert_eq!(
            1,
            restored.get(Key::Used(world::Id::Item(world::Item::stick)))
        );
    }

    #[test]
    fn unlocked_achievements_round_trip_through_the_encoded_file() {
        let mut source = Stats::default();

        assert!(source.award(achievements::Id::OpenInventory));
        assert!(source.award(achievements::Id::MineWood));

        let text = encode("Player", &source);

        let restored = decode(&text).expect("the document decodes");

        assert!(restored.has_achievement(achievements::Id::OpenInventory));
        assert!(restored.has_achievement(achievements::Id::MineWood));
        assert!(!restored.has_achievement(achievements::Id::BuildWorkBench));
        assert!(restored.can_unlock(achievements::Id::BuildWorkBench));
    }

    #[test]
    fn a_tampered_file_is_rejected_by_its_checksum() {
        let mut source = Stats::default();
        source.add(Key::General(General::Jump), 7);

        let text = encode("Player", &source);

        let tampered = replace_all(&text, b"\"2010\":7", b"\"2010\":700");

        assert!(decode(&tampered).is_none());
    }
}
