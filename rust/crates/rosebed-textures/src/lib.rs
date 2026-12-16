//! Rust port of rosebed's texture loading (`src/render/`).
//!
//! Three Zig modules are ported here: [`textures`] (the atlas set and its
//! resource table), [`texture_pack`] (reading texture-pack zips) and
//! [`texture_fx`] (the animated water/lava/fire/portal/compass/clock tiles).
//!
//! The modules beside them are small local shims for the parts that have not
//! been ported yet (`assets`, `Atlas`, `gl`, `sdl3`, `anaglyph` and a couple of
//! `world` pieces). Each one is marked `PORT-STUB` with the real Zig file it
//! stands in for.

pub mod anaglyph_shim;
pub mod assets_shim;
pub mod atlas_shim;
pub mod gl_shim;
pub mod sdl3_shim;
pub mod texture_fx;
pub mod texture_pack;
pub mod textures;
pub mod world_shim;
