//! Port of `tools/fetch_ios_sdl.zig`: download the SDL3 iOS `.dmg`, verify it,
//! mount it with `hdiutil` and copy the arm64 framework (binary, bundle files
//! and headers) into the destination directory. Only runs on macOS, exactly
//! like the Zig original.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::shim::delete_tree;
use crate::shim::hash::sha256_hex;
use crate::shim::http::{self, Client};

const VERSION: &str = "3.4.18";
const ARCHIVE_URL: &str =
    "https://github.com/libsdl-org/SDL/releases/download/release-3.4.18/SDL3-3.4.18.dmg";
const ARCHIVE_SHA256: &str =
    "c1adf3da91108dbc3e4205da5dacebc203085d283fa89e86eb2c889abd03a853";
const TMP_DIR_NAME: &str = ".zig-cache/tmp";
const ARCHIVE_NAME: &str = "fetched-sdl-ios.dmg";
const MOUNT_NAME: &str = ".zig-cache/tmp/sdl-ios-mount";
const FRAMEWORK_PREFIX: &str = "SDL3.xcframework/ios-arm64/SDL3.framework";
const BUNDLE_FILES: [&str; 4] = ["SDL3", "Info.plist", "default.metallib", "LICENSE.txt"];
const LINK_NAME: &str = "lib/libsdl3.dylib";

#[derive(Debug)]
pub enum Error {
    MacOsRequired,
    HttpRequestFailed,
    ChecksumMismatch,
    MissingDestination,
    CommandFailed,
    Io(std::io::Error),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Error {
        Error::Io(error)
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
            Error::MacOsRequired => write!(f, "this tool only runs on macOS"),
            Error::HttpRequestFailed => write!(f, "HTTP request failed"),
            Error::ChecksumMismatch => write!(f, "checksum mismatch"),
            Error::MissingDestination => write!(f, "missing destination directory argument"),
            Error::CommandFailed => write!(f, "command failed"),
            Error::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for Error {}

/// Port of `run`: spawn `argv` with stdout ignored and fail on a non-zero exit.
fn run(argv: &[&str]) -> Result<(), Error> {
    let (program, rest) = argv.split_first().ok_or(Error::CommandFailed)?;
    let status = Command::new(program)
        .args(rest)
        .stdout(Stdio::null())
        .status()?;
    if !status.success() {
        return Err(Error::CommandFailed);
    }
    Ok(())
}

pub fn main(args: &[String]) -> Result<(), Error> {
    if !cfg!(target_os = "macos") {
        return Err(Error::MacOsRequired);
    }

    let dest_root = args.get(1).ok_or(Error::MissingDestination)?.clone();
    let dest_root = Path::new(&dest_root);

    let mut client = Client::init();

    let archive_bytes = http::fetch_alloc(&mut client, ARCHIVE_URL)?;

    let mut actual_hex = [0u8; 64];
    sha256_hex(&archive_bytes, &mut actual_hex);
    if actual_hex.as_slice() != ARCHIVE_SHA256.as_bytes() {
        return Err(Error::ChecksumMismatch);
    }

    let tmp_dir = Path::new(TMP_DIR_NAME);
    fs::create_dir_all(tmp_dir)?;
    fs::write(tmp_dir.join(ARCHIVE_NAME), &archive_bytes)?;

    let mount = Path::new(MOUNT_NAME);
    delete_tree(mount)?;
    fs::create_dir_all(mount)?;

    let archive_path = format!("{TMP_DIR_NAME}/{ARCHIVE_NAME}");
    run(&[
        "hdiutil",
        "attach",
        &archive_path,
        "-readonly",
        "-nobrowse",
        "-noverify",
        "-noautoopen",
        "-mountpoint",
        MOUNT_NAME,
    ])?;

    delete_tree(dest_root)?;

    // `defer run(io, &.{ "hdiutil", "detach", mount_name, "-quiet" }) catch {};`
    let staged = (|| -> Result<(), Error> {
        let framework = Path::new(MOUNT_NAME).join(FRAMEWORK_PREFIX);

        fs::create_dir_all(dest_root)?;

        for name in BUNDLE_FILES {
            let to = format!("SDL3.framework/{name}");
            copy_file(&framework.join(name), &dest_root.join(to))?;
        }
        copy_file(&framework.join("SDL3"), &dest_root.join(LINK_NAME))?;

        let headers = framework.join("Headers");
        let mut count: usize = 0;
        for entry in fs::read_dir(&headers)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name();
            let to = format!("include/SDL3/{}", name.to_string_lossy());
            copy_file(&entry.path(), &dest_root.join(to))?;
            count += 1;
        }
        eprintln!("info: sdl {VERSION} ios-arm64, {count} headers");
        Ok(())
    })();

    let _ = run(&["hdiutil", "detach", MOUNT_NAME, "-quiet"]);
    staged?;

    delete_tree(mount)?;
    fs::remove_file(tmp_dir.join(ARCHIVE_NAME))?;
    Ok(())
}

/// Mirrors `Dir.copyFile` with `.make_path = true`.
fn copy_file(from: &Path, to: &Path) -> Result<(), Error> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(from, to)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_constants_are_consistent() {
        assert!(ARCHIVE_URL.contains(VERSION));
        assert!(ARCHIVE_URL.ends_with(".dmg"));
        assert_eq!(ARCHIVE_SHA256.len(), 64);
    }

    #[test]
    fn run_fails_for_a_missing_program() {
        assert!(matches!(
            run(&["this-program-does-not-exist-rosebed"]),
            Err(Error::CommandFailed) | Err(Error::Io(_))
        ));
    }
}
