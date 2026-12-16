//! Rust port of rosebed's menu screens.
//!
//! Covers the four Zig files `src/render/screen.zig`,
//! `src/render/screen/achievements.zig`, `src/render/screen/options.zig` and
//! `src/render/screen/video_settings.zig`.
//!
//! The screens still lean on render and game modules that have not been ported
//! as crates yet (`gui`, `button`, `Font`, `Atlas`, `MeshBuilder`, `text_wrap`,
//! `game` and `world`). Those stand-ins live in [`shims`], each marked
//! `PORT-STUB:` with the signature it mirrors from the real Zig source.

pub mod achievements;
pub mod options;
pub mod screen;
pub mod video_settings;

pub mod shims;
