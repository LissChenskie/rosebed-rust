//! SHA-1 and SHA-256 for the tools, backed by the RustCrypto `sha1` and `sha2`
//! crates (the Rust counterparts of Zig's `std.crypto.hash.Sha1` and
//! `std.crypto.hash.sha2.Sha256`; Rust's std has no hash functions).
//!
//! Both crates implement FIPS 180-4 and are checked against the usual test
//! vectors below.

use sha1::{Digest, Sha1};
use sha2::Sha256;

/// SHA-1 digest of `bytes` (FIPS 180-4 §6.1).
pub fn sha1(bytes: &[u8]) -> [u8; 20] {
    Sha1::digest(bytes).into()
}

/// SHA-256 digest of `bytes` (FIPS 180-4 §6.2).
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Lowercase hex of a digest, the Rust equivalent of Zig's
/// `std.mem.print(out, "{x}", .{digest})`.
fn hex(digest: &[u8], out: &mut [u8]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    assert!(out.len() >= digest.len() * 2);
    for (i, byte) in digest.iter().enumerate() {
        out[2 * i] = DIGITS[(byte >> 4) as usize];
        out[2 * i + 1] = DIGITS[(byte & 0xF) as usize];
    }
}

/// Port of `fetch_assets.zig`'s `sha1Hex`.
pub fn sha1_hex(bytes: &[u8], out: &mut [u8; 40]) {
    hex(&sha1(bytes), out);
}

/// Port of the SDL fetchers' `sha256Hex`.
pub fn sha256_hex(bytes: &[u8], out: &mut [u8; 64]) {
    hex(&sha256(bytes), out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_matches_fips_vectors() {
        let mut hex = [0u8; 40];
        sha1_hex(b"", &mut hex);
        assert_eq!(&hex, b"da39a3ee5e6b4b0d3255bfef95601890afd80709");
        sha1_hex(b"abc", &mut hex);
        assert_eq!(&hex, b"a9993e364706816aba3e25717850c26c9cd0d89d");
        sha1_hex(b"The quick brown fox jumps over the lazy dog", &mut hex);
        assert_eq!(&hex, b"2fd4e1c67a2d28fced849ee1bb76e7391b93eb12");
    }

    #[test]
    fn sha256_matches_fips_vectors() {
        let mut hex = [0u8; 64];
        sha256_hex(b"", &mut hex);
        assert_eq!(
            &hex,
            b"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        sha256_hex(b"abc", &mut hex);
        assert_eq!(
            &hex,
            b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn multi_block_input_is_processed_in_order() {
        // 1000 bytes: exercises padding across several 64-byte blocks.
        let data: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
        let mut hex = [0u8; 40];
        sha1_hex(&data, &mut hex);
        assert_eq!(&hex, b"c9c960a0b925474fab83942cc27d504fc24ac37b");
        let mut hex256 = [0u8; 64];
        sha256_hex(&data, &mut hex256);
        assert_eq!(
            &hex256,
            b"4e4c294b331f7a2099a379bec34b9f9fc03dc46ab465d998f4d683da53487e6d"
        );
    }
}
