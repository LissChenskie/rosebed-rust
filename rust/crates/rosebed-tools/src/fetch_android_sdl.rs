//! Port of `tools/fetch_android_sdl.zig`: download the SDL3 Android devel
//! archive, verify it, unwrap the `.aar` inside and stage headers, `classes.jar`
//! and the per-ABI `libSDL3.so` (plus the `libsdl3.so` link name) into the
//! destination directory.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};

use crate::shim::hash::sha256_hex;
use crate::shim::http::{self, Client};
use crate::shim::zip::{self, ExtractOptions, MAX_PATH_BYTES};
use crate::shim::delete_tree;

// PORT-STUB note: the Zig file composes this into `archive_url`/`aar_name` at
// comptime; Rust const strings cannot concatenate, so the URL and AAR name
// below spell the version out and this stays as their source of truth.
#[allow(dead_code)]
const VERSION: &str = "3.4.18";
const ARCHIVE_URL: &str = "https://github.com/libsdl-org/SDL/releases/download/release-3.4.18/SDL3-devel-3.4.18-android.zip";
const ARCHIVE_SHA256: &str =
    "e09e4d6593335d089ba124375e8b8abd0fd75173dffcd2c17012b45af121d4e9";
const AAR_NAME: &str = "SDL3-3.4.18.aar";
const TMP_DIR_NAME: &str = ".zig-cache/tmp";
const STAGING_NAME: &str = ".zig-cache/tmp/sdl-android";
const HEADER_PREFIX: &str = "prefab/modules/SDL3-Headers/include";
const LIB_PREFIX: &str = "prefab/modules/SDL3-shared/libs/android.";
const LIB_NAME: &str = "libSDL3.so";
const LINK_NAME: &str = "libsdl3.so";
const ABIS: [&str; 4] = ["arm64-v8a", "armeabi-v7a", "x86_64", "x86"];

#[derive(Debug)]
pub enum Error {
    HttpRequestFailed,
    ChecksumMismatch,
    MissingDestination,
    Io(std::io::Error),
    Zip(zip::Error),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Error {
        Error::Io(error)
    }
}

impl From<zip::Error> for Error {
    fn from(error: zip::Error) -> Error {
        Error::Zip(error)
    }
}

impl From<http::Error> for Error {
    fn from(_: http::Error) -> Error {
        Error::HttpRequestFailed
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::HttpRequestFailed => write!(f, "HTTP request failed"),
            Error::ChecksumMismatch => write!(f, "checksum mismatch"),
            Error::MissingDestination => write!(f, "missing destination directory argument"),
            Error::Io(error) => write!(f, "{error}"),
            Error::Zip(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

/// Port of `extractInto`: walk every zip entry, optionally filtering by name,
/// and extract the accepted ones into `dest`.
fn extract_into(
    file: &mut File,
    dest: &std::path::Path,
    filter: Option<fn(&str) -> bool>,
) -> Result<(), Error> {
    let mut iter = zip::Iterator::init(file)?;
    let mut filename_buffer = [0u8; MAX_PATH_BYTES];
    while let Some(entry) = iter.next() {
        let filename_len = entry.filename_len;
        file.seek(SeekFrom::Start(
            entry.header_zip_offset + zip::CENTRAL_DIRECTORY_FILE_HEADER_SIZE,
        ))?;
        file.read_exact(&mut filename_buffer[..filename_len])?;
        if let Some(accept) = filter {
            let name = String::from_utf8_lossy(&filename_buffer[..filename_len]);
            if !accept(&name) {
                continue;
            }
        }
        entry.extract(file, ExtractOptions {}, &mut filename_buffer, dest)?;
    }
    Ok(())
}

/// Port of `wanted`: keep the AAR's classes jar, headers and shared libs.
fn wanted(name: &str) -> bool {
    if name == "classes.jar" {
        return true;
    }
    if name.starts_with(HEADER_PREFIX) {
        return true;
    }
    name.starts_with(LIB_PREFIX) && name.ends_with(LIB_NAME)
}

pub fn main(args: &[String]) -> Result<(), Error> {
    let dest_root = args
        .get(1)
        .ok_or(Error::MissingDestination)?
        .clone();

    let mut client = Client::init();

    let archive_bytes = http::fetch_alloc(&mut client, ARCHIVE_URL)?;

    let mut actual_hex = [0u8; 64];
    sha256_hex(&archive_bytes, &mut actual_hex);
    if actual_hex.as_slice() != ARCHIVE_SHA256.as_bytes() {
        return Err(Error::ChecksumMismatch);
    }

    let tmp_dir = std::path::Path::new(TMP_DIR_NAME);
    fs::create_dir_all(tmp_dir)?;

    let archive_name = "fetched-sdl-android.zip";
    fs::write(tmp_dir.join(archive_name), &archive_bytes)?;

    delete_tree(std::path::Path::new(STAGING_NAME))?;
    let staging = std::path::Path::new(STAGING_NAME);
    fs::create_dir_all(staging)?;

    {
        let mut archive = File::open(tmp_dir.join(archive_name))?;
        extract_into(&mut archive, staging, None)?;
    }
    fs::remove_file(tmp_dir.join(archive_name))?;

    {
        let mut aar = File::open(staging.join(AAR_NAME))?;
        extract_into(&mut aar, staging, Some(wanted))?;
    }

    let dest_root = std::path::Path::new(&dest_root);
    delete_tree(dest_root)?;
    fs::create_dir_all(dest_root)?;

    fs::rename(staging.join(HEADER_PREFIX), dest_root.join("include"))?;
    fs::rename(staging.join("classes.jar"), dest_root.join("classes.jar"))?;

    for abi in ABIS {
        let from = format!("{LIB_PREFIX}{abi}/{LIB_NAME}");
        let into = format!("lib/{abi}");
        let to = format!("{into}/{LIB_NAME}");
        let link = format!("{into}/{LINK_NAME}");

        fs::create_dir_all(dest_root.join(&into))?;
        fs::rename(staging.join(&from), dest_root.join(&to))?;
        fs::copy(dest_root.join(&to), dest_root.join(&link))?;
        eprintln!("info: sdl {abi}");
    }

    delete_tree(std::path::Path::new(STAGING_NAME))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_keeps_headers_classes_and_shared_libs() {
        assert!(wanted("classes.jar"));
        assert!(wanted(
            "prefab/modules/SDL3-Headers/include/SDL3/SDL.h"
        ));
        assert!(wanted(
            "prefab/modules/SDL3-shared/libs/android.arm64-v8a/libSDL3.so"
        ));

        assert!(!wanted("prefab/modules/SDL3-Headers/README"));
        assert!(!wanted(
            "prefab/modules/SDL3-shared/libs/android.arm64-v8a/libsdl3.so"
        ));
        assert!(!wanted("prefab/modules/SDL3-static/libs/android.x86/libSDL3.a"));
        assert!(!wanted("AndroidManifest.xml"));
    }

    #[test]
    fn version_constants_are_consistent() {
        assert_eq!(AAR_NAME, format!("SDL3-{VERSION}.aar"));
        assert!(ARCHIVE_URL.contains(VERSION));
        assert_eq!(ARCHIVE_SHA256.len(), 64);
    }
}
