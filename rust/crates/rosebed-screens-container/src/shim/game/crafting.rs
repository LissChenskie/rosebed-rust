//! PORT-STUB: stands in for `src/game/crafting.zig`.
//!
//! Only the grid sizes and the `findMatch` entry point are needed by the
//! crafting and inventory screens. The recipe table itself belongs to the
//! not-yet-ported game crate, so `findMatch` returns no result here.

use crate::shim::world::Stack;

pub const PLAYER_GRID_SIZE: u8 = 2;
pub const WORKBENCH_GRID_SIZE: u8 = 3;

pub fn find_match(_grid: &[Option<Stack>], _size: u8) -> Option<Stack> {
    // PORT-STUB: the shaped/shapeless recipe tables from crafting.zig.
    None
}
