//! Rust port of rosebed's chat, HUD and achievement toast renderers.
//!
//! [`chat`], [`hud`] and [`achievement_toast`] mirror `src/render/chat.zig`,
//! `src/render/hud.zig` and `src/render/achievement_toast.zig` operation for
//! operation. The render dependencies are the real ports: `rosebed_gl` for the
//! `gl` bindings ([`rosebed_gl::Gl`] plus [`rosebed_gl::constants`]),
//! `rosebed_render_core` for `MeshBuilder`, `rosebed_render_gl` for
//! `text_wrap`, `rosebed_gui::gui` for `gui.zig` and `rosebed_font::font` for
//! `Font.zig`. The remaining not-yet-ported pieces (`Atlas.zig` and the
//! `game`/`world` pieces) stay as the small local shims below, each marked
//! `PORT-STUB` with the reason. `rosebed_core` supplies the already-ported
//! `JavaRandom`.

pub mod achievement_toast;
pub mod chat;
pub mod hud;

pub mod atlas_shim;
pub mod font_shim;
pub mod game_shim;
pub mod gui_shim;
