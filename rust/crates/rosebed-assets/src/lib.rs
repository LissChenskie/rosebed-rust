//! Embedded Minecraft Beta 1.7.3 game assets.
//!
//! This is the Rust home of the `assets` module the Zig build generates into
//! `src/assets/root.zig`. `build.rs` walks `rust/assets/` (the output of the
//! `rosebed-fetch-assets` binary) and writes a nested module tree to
//! `OUT_DIR/assets.rs`, which is included below.
//!
//! Every file becomes `Asset { path, bytes: include_bytes!(..) }` and every
//! `newsound` sound key becomes `Sound { key, variants }`. Without
//! `rust/assets/` the generated module only sets [`IS_STUB`], so downstream
//! crates always compile.

#![allow(non_upper_case_globals)]

/// One embedded game asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Asset {
    /// Path relative to the assets directory, e.g. `gui/gui.png`.
    pub path: &'static str,
    /// File contents; empty when the assets were not fetched (see [`IS_STUB`]).
    pub bytes: &'static [u8],
}

/// A sound key with one entry per variant file (`click.ogg`, `click2.ogg`...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sound {
    pub key: &'static str,
    pub variants: &'static [Asset],
}

impl Sound {
    /// A sound that only carries a key, for call sites that have no bytes yet.
    pub const fn new(key: &'static str) -> Sound {
        Sound { key, variants: &[] }
    }
}

pub mod codegen;

include!(concat!(env!("OUT_DIR"), "/assets.rs"));
