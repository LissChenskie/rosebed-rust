//! Thin `PORT-STUB` adapters onto real workspace crates.
//!
//! Everything the three render files need now comes from a real port except
//! two boundary adapters, each documented with the exact reason it could not
//! be replaced outright:
//!
//! - [`chunk_mesher`]: `rosebed-chunk-mesher`'s entry points are typed
//!   against that crate's own local world/render shims.
//! - [`light`]: `rosebed-light`'s `brightness_at` takes its own `World`
//!   container, which cannot hold `rosebed_world::world::World`.

pub mod chunk_mesher;
pub mod light;
