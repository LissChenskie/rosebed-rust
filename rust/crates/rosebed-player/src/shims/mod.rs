// PORT-STUB: local stand-ins for the modules `src/game/Player.zig` imports
// that are not ported into this crate.
//!
//! `math`, `BlockPos` and `JavaRandom` come from the already-ported
//! `rosebed-core`. Everything else Player.zig reaches (`world`, `block`,
//! `block_update`, `Chunk`, `Entity`, `physics`, `raycast`, `Inventory`,
//! `achievements`, `assets`) is extracted here from the corresponding Zig
//! source, keeping the original behavior for exactly the touched pieces.
//! Each module is marked `// PORT-STUB:`.

pub mod achievements;
pub mod assets;
pub mod block;
pub mod block_update;
pub mod entity;
pub mod fluid;
pub mod inventory;
pub mod item;
pub mod physics;
pub mod raycast;
pub mod world;
