//! Rust port of rosebed's world map data.
//!
//! Mirrors `src/world/map.zig`: the 128x128 shaded color canvas per map,
//! the per-viewer column bookkeeping, the marker list, the map-data payloads
//! exchanged with clients and their NBT (de)serialization.

pub mod map;
