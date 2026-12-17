//! PORT-STUB: thin adapters for the `src/world/` dependencies of
//! `chunk_mesher.zig` that do not line up one-to-one with the real workspace
//! crates. Everything that could be replaced now comes from the real ports;
//! each adapter in [`world`] carries the exact reason it is still here.

pub mod world;
