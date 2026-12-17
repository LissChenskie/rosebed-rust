//! Re-export of the generated `assets` module (`src/assets/root.zig`, produced
//! by `tools/fetch_assets.zig`) that `src/render/Textures.zig` imports.
//!
//! The registry now lives in `rosebed-assets`, whose `Asset { path, bytes }`
//! matches the shape the Zig generator emitted, so this module is just an
//! alias kept for the texture table's `assets::...` references.

pub use rosebed_assets::*;
