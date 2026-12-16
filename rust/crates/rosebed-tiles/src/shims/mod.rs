//! PORT-STUB: local stand-ins for dependencies that are not ported yet.
//!
//! Every module here is a placeholder until the real crate lands: it keeps the
//! Zig shape of the surface the ported tile modules touch, and nothing more.
//! Each one names the Zig file it stands in for.

pub mod assets;
pub mod block;
pub mod item;
pub mod testing;
pub mod world;
