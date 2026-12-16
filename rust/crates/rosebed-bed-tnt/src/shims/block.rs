// PORT-STUB: stands in for `src/world/block.zig`.
//!
//! Only the block ids and helpers `bed.zig`, `tnt.zig` and the local redstone
//! shim touch are extracted from the real file: the id space as a `u8`
//! newtype (the Zig enum is non-exhaustive), `bedFacing`/`bedStep`, and the
//! metadata helpers the power checks use. Textures, bounds, materials, drops
//! and the mutable block registry are omitted.

#![allow(non_upper_case_globals)]

/// `block.Block`: a non-exhaustive `enum(u8)`, so the port keeps the raw id.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Block(pub u8);

impl Block {
    pub const air: Block = Block(0);
    pub const stone: Block = Block(1);
    pub const bed: Block = Block(26);
    pub const rail_detector: Block = Block(28);
    pub const tnt: Block = Block(46);
    pub const redstone_wire: Block = Block(55);
    pub const lever: Block = Block(69);
    pub const pressure_plate_stone: Block = Block(70);
    pub const pressure_plate_planks: Block = Block(72);
    pub const torch_redstone_off: Block = Block(75);
    pub const torch_redstone_on: Block = Block(76);
    pub const button: Block = Block(77);
    pub const repeater_off: Block = Block(93);
    pub const repeater_on: Block = Block(94);

    /// `Block.isRepeater`: `shape() == .repeater`.
    pub fn is_repeater(self) -> bool {
        self == Self::repeater_off || self == Self::repeater_on
    }

    /// `Block.isNormalCube`: `material().buildsNormalCube()` and the shape is
    /// the full cube. Of the ids this shim knows, only stone qualifies.
    pub fn is_normal_cube(self) -> bool {
        self == Self::stone
    }
}

/// `block.Side`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

pub const bed_facing_mask: u8 = 3;
pub const bed_occupied_bit: u8 = 4;
pub const bed_pillow_bit: u8 = 8;

/// `block.bedFacing`: `metadata` is Zig's `u4`.
pub fn bed_facing(metadata: u8) -> u8 {
    metadata & bed_facing_mask
}

/// `block.bedStep`: the step from the pillow half to the foot half. The Zig
/// switch is exhaustive over a `u2`; the masked facing is always 0..=3.
pub fn bed_step(facing: u8) -> [i32; 2] {
    match facing {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

pub const power_bit: u8 = 8;
pub const facing_mask: u8 = 7;
pub const rail_flag_bit: u8 = 8;

/// `block.isPowered`.
pub fn is_powered(metadata: u8) -> bool {
    metadata & power_bit != 0
}

/// `block.repeaterFacing`.
pub fn repeater_facing(metadata: u8) -> u8 {
    metadata & 3
}
