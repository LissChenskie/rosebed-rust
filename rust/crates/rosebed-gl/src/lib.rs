//! OpenGL layer for the rosebed Rust port.
//!
//! The Zig project imports `zigglgen`-generated bindings as the `gl` module.
//! The port had been modelling that module as an ad-hoc trait in every crate
//! that touched GL; this crate is the single replacement:
//!
//! - [`types`]: GL scalar aliases (`GLuint`, `GLint`, `GLsizei`, ...).
//! - [`constants`]: every `GL_*` constant the Zig sources use.
//! - [`Gl`]: one trait with all surveyed entry points in snake_case, taking
//!   slices and Rust scalars instead of pointers.
//! - [`enums`]: optional typed enums (`Capability`, `BlendFactor`, ...) that
//!   convert to and from raw tokens.
//! - [`NullGl`]: a no-op implementation for tests and mesh-only code paths.
//! - [`GlowGl`]: the real implementation, loaded at runtime from the platform
//!   OpenGL library through `glow`; all driver-facing `unsafe` stays inside
//!   this crate.
//!
//! # Migrating a ported crate
//!
//! Crates currently declare a local `Gl` trait (e.g. `rosebed-render-gl`'s
//! shader trait or `rosebed-chunk-renderer`'s mesh trait). To migrate:
//!
//! 1. Add `rosebed-gl = { path = "../rosebed-gl" }` to the crate's
//!    `Cargo.toml`.
//! 2. Delete the local trait and its local GL type/constant module, and
//!    `use rosebed_gl::{Gl, ...}` instead. Signatures match the existing
//!    ports' shapes (slices, `usize` offsets, `GLboolean = u8`).
//! 3. Rename the few entry points that used a different spelling:
//!    `pixel_store` -> [`Gl::pixel_store_i`], `get_string_i` is unchanged,
//!    and mesh code keeps `buffer_data` / `draw_elements` as-is.
//! 4. Keep the crate's mock as `impl Gl for MockGl`; `NullGl` covers the
//!    "no GL" default. At runtime pass a [`GlowGl`] from the app.
//!
//! # Loading
//!
//! [`GlowGl::load`] opens `opengl32.dll` (Windows), `libGL.so.1` (Linux) or
//! `OpenGL.framework` (macOS) at runtime, resolves the entry points with
//! `wglGetProcAddress` / `glXGetProcAddressARB` (falling back to the library's
//! exported symbols), and keeps the library loaded for the lifetime of the
//! value. The GL context must already be current on the calling thread.
//!
//! # Surface coverage
//!
//! The survey of `rosebed-rust/src` found 59 GL entry points and 52 GL
//! constants named through `gl.`; all of them are in [`Gl`] and
//! [`constants`]. Two more constants `Atlas.zig` defines locally
//! (`GL_TEXTURE_MAX_ANISOTROPY_EXT`, `GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT`) and
//! `GL_VERSION` (used by the loader) are included as well.
//!
//! The remaining `gl.` names in the Zig sources are not GL entry points:
//! `gl.Context`, `gl.Profile`, `gl.setAttribute` and `gl.swapWindow` belong to
//! SDL3's windowing layer, and `gl.PROC` / `gl.ProcTable` /
//! `gl.makeProcTableCurrent` are `zigglgen`'s function-table plumbing. That
//! plumbing is what this crate's [`GlowGl`] loader replaces.
//!
//! `get_shader_iv` and `get_string_i` resolve `glGetShaderiv` / `glGetStringi`
//! through the same platform loader rather than through `glow`, which only
//! exposes compile/completion status for shader objects and panics when an
//! indexed string is null. A missing entry point (or a null string) surfaces
//! as a zeroed parameter / `None`, matching the Zig `orelse` handling.

pub mod constants;
pub mod enums;
pub mod gl;
pub mod null;
pub mod types;

#[cfg(not(target_family = "wasm"))]
mod glow_backend;
#[cfg(not(target_family = "wasm"))]
mod loader;

pub use gl::Gl;
pub use null::NullGl;
pub use types::*;

#[cfg(not(target_family = "wasm"))]
pub use glow_backend::GlowGl;
#[cfg(not(target_family = "wasm"))]
pub use loader::LoadError;
