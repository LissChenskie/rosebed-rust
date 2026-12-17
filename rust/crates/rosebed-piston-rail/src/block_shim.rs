//! Adapter over the `rosebed-block` registry for the piston and rail ports.
//!
//! `rosebed-block` is the full Rust port of `src/world/block.zig`, so this
//! module no longer extracts a subset of the registry: it re-exports the
//! registry types and helpers under the names `piston.rs`, `rail.rs` and the
//! local world/redstone shims use, plus the one conversion helper the
//! registry does not carry (`Side` from a backing integer).

pub use rosebed_block::block::{
    Block, Id, Material, Mobility, Shape, Side, Stack, facing_mask, furnace_facing_from_yaw,
    is_powered, is_rail, piston_extended, piston_facing, piston_facing_mask, piston_facing_value,
    piston_flag, power_bit, rail_flag_bit, rail_is_flagged, rail_is_sloped, rail_shape,
    rail_shape_mask, repeater_facing,
};

/// Stands in for `@fromBackingInt` on `enum(u3) Side`.
pub fn side_from_backing(value: u8) -> Side {
    Side::ALL[usize::from(value)]
}
