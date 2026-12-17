//! Standard-platform entry point for the rosebed client.
//!
//! The game lives in the library target (`src/lib.rs`) because Android loads
//! it as `libmain.so`; this binary is the same [`main::run`] call behind a
//! normal Rust `main`.

fn main() -> std::process::ExitCode {
    // The library target is named `main` (see Cargo.toml), while this crate's
    // own `fn main` lives in the value namespace only, so the path resolves to
    // the library crate.
    let code = ::main::run();
    std::process::ExitCode::from(code as u8)
}
