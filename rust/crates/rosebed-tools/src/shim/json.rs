//! JSON parsing for the tools, backed by `serde_json` (the Rust counterpart of
//! Zig's `std.json`, which has no Rust std equivalent).
//!
//! `Value` is `serde_json::Value` and `parse` mirrors
//! `std.json.parseFromSlice(std.json.Value, ...)`. Its accessors (`get`,
//! `as_str`, `as_i64`, `as_array`, `as_object`) cover the field access the fetch
//! tools do.

pub use serde_json::Value;

/// Parse error: `serde_json`'s, with line/column position and message.
pub type Error = serde_json::Error;

/// Port of `std.json.parseFromSlice(std.json.Value, ...)`.
pub fn parse(bytes: &[u8]) -> Result<Value, Error> {
    serde_json::from_slice(bytes)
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

        let versions = value.get("versions").unwrap().as_array().unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[0].get("id").unwrap().as_str(), Some("b1.7.3"));
        assert_eq!(
            versions[0].get("url").unwrap().as_str(),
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

        let objects = value.get("objects").unwrap().as_object().unwrap();
        assert_eq!(objects.len(), 2);
        assert_eq!(
            objects["music/calm1.ogg"].get("size").unwrap().as_i64(),
            Some(4096)
        );
    }

    #[test]
    fn handles_escapes_and_surrogate_pairs() {
        let value = parse(br#""a\"b\\c\/d\n\t\u00e9\uD83D\uDE00""#).unwrap();
        assert_eq!(
            value.as_str(),
            Some("a\"b\\c/d\n\t\u{e9}\u{1F600}")
        );
    }

    #[test]
    fn numbers_split_into_integers_and_floats() {
        let integer = parse(b"42").unwrap();
        assert_eq!(integer.as_i64(), Some(42));
        let negative = parse(b"-7").unwrap();
        assert_eq!(negative.as_i64(), Some(-7));
        let float = parse(b"1.5").unwrap();
        assert_eq!(float.as_f64(), Some(1.5));
        let exponent = parse(b"1e3").unwrap();
        assert_eq!(exponent.as_f64(), Some(1000.0));
    }

    #[test]
    fn rejects_malformed_input() {
        assert!(parse(b"{").is_err());
        assert!(parse(b"[1,]").is_err());
        assert!(parse(b"\"unterminated").is_err());
        assert!(parse(b"{} trailing").is_err());
    }
}
