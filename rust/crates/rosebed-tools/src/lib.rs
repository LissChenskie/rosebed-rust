//! Rust port of rosebed's developer tools (`tools/`).
//!
//! Each module mirrors one Zig file operation for operation. Where a tool
//! reaches into a subsystem that has not been ported yet, the smallest local
//! stand-in lives next to the code that needs it and is marked `PORT-STUB`.

pub mod bench;
pub mod fetch_assets;
pub mod fetch_android_sdl;
pub mod fetch_ios_sdl;

mod shim;
