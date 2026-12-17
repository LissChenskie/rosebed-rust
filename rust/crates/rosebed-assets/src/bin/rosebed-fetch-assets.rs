//! Fetch the Beta 1.7.3 assets with the ported tool and install them in
//! `rust/assets/`, where this crate's `build.rs` picks them up.
//!
//! The fetch tool (`rosebed_tools::fetch_assets`) still writes to `src/assets`
//! relative to the working directory, so this binary runs it in a staging
//! directory and moves the result into place.

use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use rosebed_assets::codegen::{self, ManifestEntry};

const HELP: &str = "\
rosebed-fetch-assets - download the Beta 1.7.3 client jar and asset index

Usage: rosebed-fetch-assets [OPTIONS]

Options:
  --rust-dir <DIR>      Rust workspace directory (default: discovered from the
                        current directory, else this binary's build directory)
  --resource-dir <DIR>  Where streamed resources (music) are downloaded
                        [default: <rust-dir>/target/rosebed-assets-resources]
  --manifest [<FILE>]   Also write a JSON manifest of the embedded assets
                        [default: <rust-dir>/target/rosebed-assets-manifest.json]
  --staging <DIR>       Working directory for the fetch tool
                        [default: <rust-dir>/target/rosebed-assets-fetch]
  -h, --help            Print this help

The assets are written to <rust-dir>/assets/ (git-ignored); nothing is
committed. Fetching needs network access to Mojang and `curl` on PATH.
";

fn main() {
    if let Err(error) = run() {
        eprintln!("rosebed-fetch-assets: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let options = Options::parse(env::args().skip(1))?;
    if options.help {
        print!("{HELP}");
        return Ok(());
    }

    fs::create_dir_all(&options.staging)?;

    let previous_dir = env::current_dir()?;
    env::set_current_dir(&options.staging)?;
    let fetch_args = [
        "rosebed-fetch-assets".to_string(),
        options.resource_dir.to_string_lossy().into_owned(),
    ];
    let fetched = rosebed_tools::fetch_assets::main(&fetch_args);
    env::set_current_dir(&previous_dir)?;
    fetched?;

    let staged_assets = options.staging.join("src").join("assets");
    // The fetch tool also writes the Zig manifest next to the assets; it is
    // generated output, not a game asset.
    let _ = fs::remove_file(staged_assets.join("root.zig"));

    let assets_dir = options.rust_dir.join("assets");
    install_assets(&staged_assets, &assets_dir)?;

    if let Some(manifest_path) = &options.manifest {
        write_manifest(&assets_dir, manifest_path)?;
    }

    let count = codegen::collect_files(&assets_dir).len();
    println!("installed {count} assets in {}", assets_dir.display());
    Ok(())
}

/// Replace `destination` with the freshly fetched `staged` directory.
fn install_assets(staged: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    if !staged.is_dir() {
        return Err(format!("fetch tool did not produce {}", staged.display()).into());
    }
    match fs::symlink_metadata(destination) {
        Ok(metadata) if metadata.is_dir() => fs::remove_dir_all(destination)?,
        Ok(_) => fs::remove_file(destination)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    // Same-volume moves are a rename; a staging dir on another volume has to
    // be copied first.
    if fs::rename(staged, destination).is_err() {
        copy_dir(staged, destination)?;
        fs::remove_dir_all(staged)?;
    }
    // Drop the now-empty staging `src/` directory.
    if let Some(src) = staged.parent() {
        let _ = fs::remove_dir(src);
    }
    Ok(())
}

fn copy_dir(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Write a JSON manifest of every embedded asset (path and byte length).
fn write_manifest(assets_dir: &Path, manifest_path: &Path) -> Result<(), Box<dyn Error>> {
    let mut entries = Vec::new();
    for path in codegen::collect_files(assets_dir) {
        let full = assets_dir.join(path.replace('/', std::path::MAIN_SEPARATOR_STR));
        let bytes = fs::metadata(&full)?.len();
        entries.push(ManifestEntry { path, bytes });
    }
    if let Some(parent) = manifest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(manifest_path, codegen::manifest_json(&entries))?;
    println!("wrote manifest {}", manifest_path.display());
    Ok(())
}

struct Options {
    rust_dir: PathBuf,
    resource_dir: PathBuf,
    manifest: Option<PathBuf>,
    staging: PathBuf,
    help: bool,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Result<Options, String> {
        let mut rust_dir: Option<PathBuf> = None;
        let mut resource_dir: Option<PathBuf> = None;
        let mut manifest: Option<Option<PathBuf>> = None;
        let mut staging: Option<PathBuf> = None;
        let mut help = false;

        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-h" | "--help" => help = true,
                "--rust-dir" => rust_dir = Some(PathBuf::from(next_value(&mut args, &arg)?)),
                "--resource-dir" => {
                    resource_dir = Some(PathBuf::from(next_value(&mut args, &arg)?))
                }
                "--staging" => staging = Some(PathBuf::from(next_value(&mut args, &arg)?)),
                "--manifest" => {
                    let path = match args.next() {
                        Some(next) if !next.starts_with('-') => Some(PathBuf::from(next)),
                        Some(next) => return Err(format!("unexpected argument `{next}`")),
                        None => None,
                    };
                    manifest = Some(path);
                }
                other => return Err(format!("unknown argument `{other}` (try --help)")),
            }
        }

        let rust_dir = rust_dir
            .or_else(discover_rust_dir)
            .unwrap_or_else(default_rust_dir);
        let resource_dir = resource_dir
            .unwrap_or_else(|| rust_dir.join("target").join("rosebed-assets-resources"));
        let staging =
            staging.unwrap_or_else(|| rust_dir.join("target").join("rosebed-assets-fetch"));
        let manifest = manifest.map(|path| {
            path.unwrap_or_else(|| rust_dir.join("target").join("rosebed-assets-manifest.json"))
        });

        Ok(Options {
            rust_dir,
            resource_dir,
            manifest,
            staging,
            help,
        })
    }
}

fn next_value(args: &mut impl Iterator<Item = String>, option: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("`{option}` needs a value"))
}

/// Walk up from the current directory looking for the `rust` workspace.
fn discover_rust_dir() -> Option<PathBuf> {
    let mut dir = env::current_dir().ok()?;
    loop {
        if is_rust_workspace(&dir) {
            return Some(dir);
        }
        let nested = dir.join("rust");
        if is_rust_workspace(&nested) {
            return Some(nested);
        }
        if !dir.pop() {
            return None;
        }
    }
}

fn is_rust_workspace(dir: &Path) -> bool {
    let Ok(cargo_toml) = fs::read_to_string(dir.join("Cargo.toml")) else {
        return false;
    };
    cargo_toml.contains("[workspace]") && dir.join("crates").is_dir()
}

/// `rust/crates/rosebed-assets` at build time -> `rust`.
fn default_rust_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}
