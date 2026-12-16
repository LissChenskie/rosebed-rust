//! Rust port of rosebed's chat, HUD and achievement toast renderers.
//!
//! [`chat`], [`hud`] and [`achievement_toast`] mirror `src/render/chat.zig`,
//! `src/render/hud.zig` and `src/render/achievement_toast.zig` operation for
//! operation. Their not-yet-ported dependencies (`gui.zig`, `Font.zig`,
//! `Atlas.zig`, `MeshBuilder.zig`, `text_wrap.zig`, the generated `gl`
//! bindings and the `game`/`world` pieces) are replaced by the small local
//! shims below, each marked `PORT-STUB` with the real Zig file it stands in
//! for. `rosebed_core` supplies the already-ported `JavaRandom`.

pub mod achievement_toast;
pub mod chat;
pub mod hud;

pub mod atlas_shim;
pub mod font_shim;
pub mod game_shim;
pub mod gl_shim;
pub mod gui_shim;
pub mod mesh_builder_shim;
pub mod text_wrap_shim;
