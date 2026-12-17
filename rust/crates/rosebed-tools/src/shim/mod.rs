//! Local helpers for the facilities the tools use that Rust's std does not
//! provide (HTTP, JSON, ZIP and cryptographic hashes, which the Zig tools get
//! from `std`). The modules wrap well-known crates; `delete_tree` mirrors
//! `std.Io.Dir.deleteTree`.

use std::fs;
use std::io;
use std::path::Path;

pub mod hash;
pub mod http;
pub mod json;
pub mod zip;

/// Mirrors `std.Io.Dir.deleteTree`: recursive delete that treats a missing
/// path as success (the tools call it on directories that may not exist yet).
pub fn delete_tree(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
    }
}
