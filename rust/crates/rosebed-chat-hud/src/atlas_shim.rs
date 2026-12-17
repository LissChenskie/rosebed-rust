//! `Atlas.Uv` from the real `rosebed-atlas` port of `src/render/Atlas.zig`.
//!
//! Texture creation, mip levels and tile allocation live in
//! [`rosebed_atlas::atlas`]; the UV rectangle the renderers touch is the same
//! type, re-exported here.

pub use rosebed_atlas::atlas::Uv;
