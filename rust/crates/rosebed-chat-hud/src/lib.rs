//! Rust port of rosebed's chat, HUD and achievement toast renderers.
//!
//! [`chat`], [`hud`] and [`achievement_toast`] mirror `src/render/chat.zig`,
//! `src/render/hud.zig` and `src/render/achievement_toast.zig` operation for
//! operation. Every dependency is the real port: `rosebed_gl` for the `gl`
//! bindings ([`rosebed_gl::Gl`] plus [`rosebed_gl::constants`]),
//! `rosebed_render_core` for `MeshBuilder`, `rosebed_render_gl` for
//! `text_wrap`, `rosebed_gui::gui` for `gui.zig`, `rosebed_font::font` for
//! `Font.zig`, `rosebed_inventory::inventory` for `Inventory.zig`,
//! `rosebed_player::player` for `Player.zig`, `rosebed_achievements` for
//! `achievements.zig` and `rosebed_atlas::atlas` for `Atlas.Uv`.
//! `rosebed_core` supplies the already-ported `JavaRandom`.

pub mod achievement_toast;
pub mod chat;
pub mod hud;

pub mod atlas_shim;
pub mod font_shim;
pub mod game_shim;
pub mod gui_shim;
