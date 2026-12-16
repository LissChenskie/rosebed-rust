//! Local stand-ins for the facilities the tools use that have no Rust std
//! equivalent (or that belong to rosebed subsystems not ported yet). Every
//! item is marked `PORT-STUB` at its definition and listed in the port report.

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
