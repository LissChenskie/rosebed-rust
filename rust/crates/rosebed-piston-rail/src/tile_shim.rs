// PORT-STUB: Minimal extraction of `src/world/tile.zig` covering exactly the
// header/kind/position helpers `piston.zig` uses for its tile-entity record.
// The full port lives elsewhere.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

/// From `tile.header`.
pub fn header(compound: &mut Compound, id_key: &[u8], pos: BlockPos) {
    nbt::put_duped(compound, b"id", Tag::String(id_key.to_vec()));
    nbt::put_duped(compound, b"x", Tag::Int(pos.x));
    nbt::put_duped(compound, b"y", Tag::Int(pos.y));
    nbt::put_duped(compound, b"z", Tag::Int(pos.z));
}

/// From `tile.isKind`.
pub fn is_kind(compound: &Compound, id_key: &[u8]) -> bool {
    match compound.get(b"id".as_slice()) {
        Some(Tag::String(value)) => value.as_slice() == id_key,
        _ => false,
    }
}

/// From `tile.position`.
pub fn position(compound: &Compound) -> Option<BlockPos> {
    Some(BlockPos::new(
        nbt::int_field(compound, b"x")?,
        nbt::int_field(compound, b"y")?,
        nbt::int_field(compound, b"z")?,
    ))
}
