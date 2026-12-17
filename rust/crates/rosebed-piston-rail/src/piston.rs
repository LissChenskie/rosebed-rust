//! Port of `src/world/piston.zig`.

use std::cell::Cell;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

use crate::assets_shim::{Sound, sounds};
use crate::block_shim as block;
use crate::block_shim::{Block, Mobility, Side};
use crate::redstone_shim as redstone;
use crate::tile_shim as tile;
use crate::world_shim::{DroppedBlock, World};

/// From `id_key`.
pub const ID_KEY: &[u8] = b"Piston";
/// From `push_limit`.
pub const PUSH_LIMIT: u32 = 12;
/// From `progress_per_tick`.
pub const PROGRESS_PER_TICK: f32 = 0.5;
/// From `shove_lead`.
pub const SHOVE_LEAD: f32 = 1.0 / 16.0;
/// From `final_shove`.
pub const FINAL_SHOVE: f32 = 0.25;

/// From `Moving`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    pub stored: Block,
    pub stored_metadata: u8,
    pub facing: Side,
    pub extending: bool,
    pub source: bool,
    pub progress: f32,
    pub prev_progress: f32,
}

impl Default for Moving {
    fn default() -> Self {
        Moving {
            stored: Block::air,
            stored_metadata: 0,
            facing: Side::Up,
            extending: false,
            source: false,
            progress: 0.0,
            prev_progress: 0.0,
        }
    }
}

impl Moving {
    /// From `Moving.offsetAt`.
    pub fn offset_at(self, progress: f32) -> f32 {
        if self.extending {
            progress - 1.0
        } else {
            1.0 - progress
        }
    }

    /// From `Moving.offset`.
    pub fn offset(self, partial_ticks: f32) -> f32 {
        self.offset_at(self.render_progress(partial_ticks))
    }

    /// From `Moving.shoveAlong`.
    pub fn shove_along(self, amount: f32) -> Vec3 {
        let delta = self.facing.step();
        Vec3::new(
            f64::from(amount) * f64::from(delta[0]),
            f64::from(amount) * f64::from(delta[1]),
            f64::from(amount) * f64::from(delta[2]),
        )
    }

    /// From `Moving.renderProgress`.
    pub fn render_progress(self, partial_ticks: f32) -> f32 {
        let t = partial_ticks.min(1.0);
        self.prev_progress + (self.progress - self.prev_progress) * t
    }

    /// From `Moving.displacement`.
    pub fn displacement(self, partial_ticks: f32) -> [f32; 3] {
        let along = self.offset(partial_ticks);
        let delta = self.facing.step();
        [
            along * delta[0] as f32,
            along * delta[1] as f32,
            along * delta[2] as f32,
        ]
    }

    /// From `Moving.isFinished`.
    pub fn is_finished(self) -> bool {
        self.prev_progress >= 1.0
    }
}

/// From `Placed`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Moving,
}

/// From `store`.
pub fn store(pos: BlockPos, state: Moving) -> Tag {
    let mut compound = Compound::new();
    tile::header(&mut compound, ID_KEY, pos);
    nbt::put_duped(
        &mut compound,
        b"blockId",
        Tag::Int(i32::from(state.stored.id())),
    );
    nbt::put_duped(
        &mut compound,
        b"blockData",
        Tag::Int(i32::from(state.stored_metadata)),
    );
    nbt::put_duped(
        &mut compound,
        b"facing",
        Tag::Int(i32::from(block::piston_facing_value(state.facing))),
    );
    nbt::put_duped(&mut compound, b"progress", Tag::Float(state.prev_progress));
    nbt::put_duped(
        &mut compound,
        b"extending",
        Tag::Byte(i8::from(state.extending)),
    );
    Tag::Compound(compound)
}

/// From `isPiston`.
pub fn is_piston(compound: &Compound) -> bool {
    tile::is_kind(compound, ID_KEY)
}

/// From `floatField`.
fn float_field(compound: &Compound, key: &[u8]) -> f32 {
    match compound.get(key) {
        Some(Tag::Float(value)) => *value,
        _ => 0.0,
    }
}

/// From `boolField`.
fn bool_field(compound: &Compound, key: &[u8]) -> bool {
    match compound.get(key) {
        Some(Tag::Byte(value)) => *value != 0,
        _ => false,
    }
}

/// From `load`.
pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_piston(compound) {
        return None;
    }

    let raw_id = nbt::int_field(compound, b"blockId").unwrap_or(0);
    // Mirrors the Zig guard: only named enum tags load, everything else is air.
    let stored = match u8::try_from(raw_id) {
        Ok(raw) => {
            let candidate = Block::from_id(raw);
            if candidate.is_vanilla() {
                candidate
            } else {
                Block::air
            }
        }
        Err(_) => Block::air,
    };

    let progress = float_field(compound, b"progress");
    let state = Moving {
        stored,
        stored_metadata: (nbt::int_field(compound, b"blockData").unwrap_or(0) as u32 & 15) as u8,
        facing: block::piston_facing(
            (nbt::int_field(compound, b"facing").unwrap_or(0) as u32 & 15) as u8,
        ),
        extending: bool_field(compound, b"extending"),
        source: stored.is_piston_base(),
        progress,
        prev_progress: progress,
    };

    Some(Placed {
        pos: tile::position(compound)?,
        state,
    })
}

/// From `step`.
fn step(pos: BlockPos, facing: Side, times: i32) -> [i32; 3] {
    let delta = facing.step();
    [
        pos.x + delta[0] * times,
        pos.y + delta[1] * times,
        pos.z + delta[2] * times,
    ]
}

/// From `hasTileEntity`.
pub fn has_tile_entity(world_map: &World, pos: BlockPos) -> bool {
    if world_map.get_block(pos) == Block::chest {
        return true;
    }
    if world_map.furnaces.contains(&pos) {
        return true;
    }
    if world_map.signs.contains(&pos) {
        return true;
    }
    world_map.pistons.contains_key(&pos)
}

/// From `canPush`.
pub fn can_push(world_map: &World, pos: BlockPos, destroying: bool) -> bool {
    let id = world_map.get_block(pos);
    if id == Block::obsidian {
        return false;
    }

    if id.is_piston_base() {
        if block::piston_extended(world_map.get_block_metadata(pos)) {
            return false;
        }
    } else {
        if id.is_unbreakable() {
            return false;
        }
        match id.mobility() {
            Mobility::Immovable => return false,
            Mobility::Fragile => {
                if !destroying {
                    return false;
                }
            }
            Mobility::Movable => {}
        }
    }

    !has_tile_entity(world_map, pos)
}

/// From `isPowered`.
pub fn is_powered(world_map: &World, pos: BlockPos, facing: Side) -> bool {
    let facing_value = block::piston_facing_value(facing);
    let around: [([i32; 3], Side, u8); 6] = [
        ([pos.x, pos.y - 1, pos.z], Side::Down, 0),
        ([pos.x, pos.y + 1, pos.z], Side::Up, 1),
        ([pos.x, pos.y, pos.z - 1], Side::North, 2),
        ([pos.x, pos.y, pos.z + 1], Side::South, 3),
        ([pos.x + 1, pos.y, pos.z], Side::East, 5),
        ([pos.x - 1, pos.y, pos.z], Side::West, 4),
    ];
    for (at, side, skip) in around {
        if facing_value == skip {
            continue;
        }
        if redstone::is_block_indirectly_providing_power_to(
            world_map,
            BlockPos::new(at[0], at[1], at[2]),
            side,
        ) {
            return true;
        }
    }

    let above: [([i32; 3], Side); 6] = [
        ([pos.x, pos.y, pos.z], Side::Down),
        ([pos.x, pos.y + 2, pos.z], Side::Up),
        ([pos.x, pos.y + 1, pos.z - 1], Side::North),
        ([pos.x, pos.y + 1, pos.z + 1], Side::South),
        ([pos.x - 1, pos.y + 1, pos.z], Side::West),
        ([pos.x + 1, pos.y + 1, pos.z], Side::East),
    ];
    for (at, side) in above {
        if redstone::is_block_indirectly_providing_power_to(
            world_map,
            BlockPos::new(at[0], at[1], at[2]),
            side,
        ) {
            return true;
        }
    }

    false
}

/// From `canExtend`.
pub fn can_extend(world_map: &World, pos: BlockPos, facing: Side) -> bool {
    let mut at = step(pos, facing, 1);

    let mut travelled: u32 = 0;
    while travelled <= PUSH_LIMIT {
        if at[1] <= 0 || at[1] >= 127 {
            return false;
        }

        let id = world_map.get_block(BlockPos::new(at[0], at[1], at[2]));
        if id == Block::air {
            return true;
        }
        if !can_push(world_map, BlockPos::new(at[0], at[1], at[2]), true) {
            return false;
        }
        if id.mobility() == Mobility::Fragile {
            return true;
        }
        if travelled == PUSH_LIMIT {
            return false;
        }

        at = step(BlockPos::new(at[0], at[1], at[2]), facing, 1);
        travelled += 1;
    }

    true
}

/// From `dropBlockAt`.
fn drop_block_at(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    let metadata = world_map.get_block_metadata(pos);
    if let Some(stack) = id.drop(metadata, &mut world_map.rand) {
        world_map.dropped.push(DroppedBlock { pos, stack });
    }
}

// From `var pushing: bool` (thread-local here so parallel Rust tests stay
// isolated, which the single-threaded Zig test runner never had to consider).
thread_local! {
    static PUSHING: Cell<bool> = const { Cell::new(false) };
}

fn pushing() -> bool {
    PUSHING.with(Cell::get)
}

fn set_pushing(value: bool) {
    PUSHING.with(|cell| cell.set(value));
}

/// From `extend`.
fn extend(world_map: &mut World, pos: BlockPos, id: Block, facing: Side) -> bool {
    if !can_extend(world_map, pos, facing) {
        return false;
    }

    let mut far = step(pos, facing, 1);
    let mut travelled: u32 = 0;
    while travelled <= PUSH_LIMIT {
        let at_id = world_map.get_block(BlockPos::new(far[0], far[1], far[2]));
        if at_id == Block::air {
            break;
        }
        if at_id.mobility() == Mobility::Fragile {
            drop_block_at(world_map, BlockPos::new(far[0], far[1], far[2]));
            world_map.set_block_with_notify(BlockPos::new(far[0], far[1], far[2]), Block::air);
            break;
        }
        far = step(BlockPos::new(far[0], far[1], far[2]), facing, 1);
        travelled += 1;
    }

    let facing_value = block::piston_facing_value(facing);
    let head_metadata = facing_value
        | if id == Block::piston_sticky {
            block::piston_flag
        } else {
            0
        };

    while far[0] != pos.x || far[1] != pos.y || far[2] != pos.z {
        let behind = step(BlockPos::new(far[0], far[1], far[2]), facing, -1);
        let behind_pos = BlockPos::new(behind[0], behind[1], behind[2]);
        let behind_id = world_map.get_block(behind_pos);
        let behind_metadata = world_map.get_block_metadata(behind_pos);

        let at_base = behind[0] == pos.x && behind[1] == pos.y && behind[2] == pos.z;
        let moving: Moving = if at_base && behind_id == id {
            Moving {
                stored: Block::piston_head,
                stored_metadata: head_metadata,
                facing,
                extending: true,
                ..Default::default()
            }
        } else {
            Moving {
                stored: behind_id,
                stored_metadata: behind_metadata,
                facing,
                extending: true,
                ..Default::default()
            }
        };

        let far_pos = BlockPos::new(far[0], far[1], far[2]);
        world_map.set_block_and_metadata_with_notify(
            far_pos,
            Block::piston_moving,
            moving.stored_metadata,
        );
        world_map.add_moving_piston(far_pos, moving);

        far = behind;
    }

    true
}

/// From `clearHead`.
fn clear_head(world_map: &mut World, head: [i32; 3]) {
    set_pushing(false);
    world_map.set_block_with_notify(BlockPos::new(head[0], head[1], head[2]), Block::air);
    set_pushing(true);
}

/// From `retract`.
fn retract(world_map: &mut World, pos: BlockPos, id: Block, facing: Side) {
    let head = step(pos, facing, 1);
    let head_pos = BlockPos::new(head[0], head[1], head[2]);
    if world_map.moving_piston_at(head_pos).is_some() {
        world_map.finish_moving_piston(head_pos);
    }

    let facing_value = block::piston_facing_value(facing);
    world_map.set_block_and_metadata_with_notify(pos, Block::piston_moving, facing_value);
    world_map.add_moving_piston(
        pos,
        Moving {
            stored: id,
            stored_metadata: facing_value,
            facing,
            extending: false,
            source: true,
            ..Default::default()
        },
    );

    if id != Block::piston_sticky {
        clear_head(world_map, head);
        return;
    }

    let pulled = step(pos, facing, 2);
    let pulled_pos = BlockPos::new(pulled[0], pulled[1], pulled[2]);
    let mut pulled_id = world_map.get_block(pulled_pos);
    let mut pulled_metadata = world_map.get_block_metadata(pulled_pos);

    let mut already_moving = false;
    if pulled_id == Block::piston_moving {
        if let Some(state) = world_map.moving_piston_at(pulled_pos).copied() {
            if state.facing == facing && state.extending {
                let carried = state;
                world_map.finish_moving_piston(pulled_pos);
                pulled_id = carried.stored;
                pulled_metadata = carried.stored_metadata;
                already_moving = true;
            }
        }
    }

    let pullable = !already_moving
        && pulled_id != Block::air
        && can_push(world_map, pulled_pos, false)
        && (pulled_id.mobility() == Mobility::Movable || pulled_id.is_piston_base());

    if !pullable {
        if !already_moving {
            clear_head(world_map, head);
        }
        return;
    }

    world_map.set_block_with_notify(pulled_pos, Block::air);
    world_map.set_block_and_metadata_with_notify(head_pos, Block::piston_moving, pulled_metadata);
    world_map.add_moving_piston(
        head_pos,
        Moving {
            stored: pulled_id,
            stored_metadata: pulled_metadata,
            facing,
            extending: false,
            ..Default::default()
        },
    );
}

/// From `updatePowerState`.
pub fn update_power_state(world_map: &mut World, pos: BlockPos) {
    let id = world_map.get_block(pos);
    if !id.is_piston_base() {
        return;
    }

    let metadata = world_map.get_block_metadata(pos);
    if metadata == 7 {
        return;
    }

    let facing = block::piston_facing(metadata);
    let facing_value = block::piston_facing_value(facing);
    let powered = is_powered(world_map, pos, facing);
    let extended = block::piston_extended(metadata);

    if powered && !extended {
        if !can_extend(world_map, pos, facing) {
            return;
        }
        world_map.set_block_metadata(pos, facing_value | block::piston_flag);

        set_pushing(true);
        if extend(world_map, pos, id, facing) {
            world_map.set_block_metadata_with_notify(pos, facing_value | block::piston_flag);
            play_piston_sound(world_map, pos, sounds::tile::piston::OUT, 0.25, 0.6);
        }
        set_pushing(false);
    } else if !powered && extended {
        world_map.set_block_metadata(pos, facing_value);

        set_pushing(true);
        retract(world_map, pos, id, facing);
        play_piston_sound(world_map, pos, sounds::tile::piston::IN, 0.15, 0.6);
        set_pushing(false);
    }
}

/// From `playPistonSound`.
fn play_piston_sound(world_map: &mut World, pos: BlockPos, sound: Sound, spread: f32, floor: f32) {
    let pitch = world_map.rand.next_float() * spread + floor;
    world_map.play_sound_effect(pos.center(), sound, 0.5, pitch);
}

/// From `onNeighborChange`.
pub fn on_neighbor_change(world_map: &mut World, pos: BlockPos) {
    if pushing() {
        return;
    }
    update_power_state(world_map, pos);
}

/// From `onBlockAdded`.
pub fn on_block_added(world_map: &mut World, pos: BlockPos) {
    if world_map.moving_piston_at(pos).is_some() {
        return;
    }
    update_power_state(world_map, pos);
}

/// From `onHeadNeighborChange`.
pub fn on_head_neighbor_change(world_map: &mut World, pos: BlockPos) {
    let facing = block::piston_facing(world_map.get_block_metadata(pos));
    let behind = step(pos, facing, -1);

    if !world_map
        .get_block(BlockPos::new(behind[0], behind[1], behind[2]))
        .is_piston_base()
    {
        world_map.set_block_with_notify(pos, Block::air);
        return;
    }

    on_neighbor_change(world_map, BlockPos::new(behind[0], behind[1], behind[2]));
}

/// From `onHeadRemoved`.
pub fn on_head_removed(world_map: &mut World, pos: BlockPos, metadata: u8) {
    let facing = block::piston_facing(metadata);
    let base = step(pos, facing, -1);
    let base_pos = BlockPos::new(base[0], base[1], base[2]);

    let id = world_map.get_block(base_pos);
    if !id.is_piston_base() {
        return;
    }
    if !block::piston_extended(world_map.get_block_metadata(base_pos)) {
        return;
    }

    drop_block_at(world_map, base_pos);
    world_map.set_block_with_notify(base_pos, Block::air);
}

/// From `placement_reach`.
pub const PLACEMENT_REACH: f32 = 2.0;
/// From `placement_eye_height`.
pub const PLACEMENT_EYE_HEIGHT: f64 = 1.82;

/// From `facingForPlacement`.
pub fn facing_for_placement(player: Vec3, pos: BlockPos, yaw: f32) -> Side {
    let to_x = (player.x as f32 - pos.x as f32).abs();
    let to_z = (player.z as f32 - pos.z as f32).abs();

    if to_x < PLACEMENT_REACH && to_z < PLACEMENT_REACH {
        let eye = player.y + PLACEMENT_EYE_HEIGHT;
        let block_y = f64::from(pos.y);
        if eye - block_y > 2.0 {
            return Side::Up;
        }
        if block_y - eye > 0.0 {
            return Side::Down;
        }
    }

    block::side_from_backing(block::furnace_facing_from_yaw(yaw))
}

/// From `onBlockPlaced`.
pub fn on_block_placed(world_map: &mut World, pos: BlockPos, player: Vec3, yaw: f32) {
    let facing = facing_for_placement(player, pos, yaw);
    world_map.set_block_metadata_with_notify(pos, block::piston_facing_value(facing));
    update_power_state(world_map, pos);
}

#[cfg(test)]
mod tests {
    use crate::block_shim::Id;
    use crate::testing_shim::flat_world;

    use super::*;

    fn piston_world() -> World {
        flat_world(1)
    }

    fn settle(world_map: &mut World) {
        for _ in 0..4 {
            world_map.tick_pistons();
        }
    }

    #[test]
    fn a_powered_piston_throws_its_head_out_and_drops_it_again_when_the_power_goes() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        assert!(!block::piston_extended(
            w.get_block_metadata(BlockPos::new(8, 1, 8))
        ));

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
        assert!(block::piston_extended(
            w.get_block_metadata(BlockPos::new(8, 1, 8))
        ));
        assert_eq!(Block::piston_moving, w.get_block(BlockPos::new(8, 2, 8)));

        settle(&mut w);
        assert_eq!(Block::piston_head, w.get_block(BlockPos::new(8, 2, 8)));
        assert_eq!(
            Side::Up,
            block::piston_facing(w.get_block_metadata(BlockPos::new(8, 2, 8)))
        );

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::air);
        assert!(!block::piston_extended(
            w.get_block_metadata(BlockPos::new(8, 1, 8))
        ));

        settle(&mut w);
        assert_eq!(Block::piston, w.get_block(BlockPos::new(8, 1, 8)));
        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 2, 8)));
    }

    #[test]
    fn a_piston_shoves_the_block_in_front_of_it_one_along() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::wool);

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
        settle(&mut w);

        assert_eq!(Block::piston_head, w.get_block(BlockPos::new(8, 2, 8)));
        assert_eq!(Block::wool, w.get_block(BlockPos::new(8, 3, 8)));
    }

    #[test]
    fn a_piston_will_not_push_a_column_longer_than_twelve_blocks() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        for y in 2..2 + PUSH_LIMIT + 1 {
            w.set_block_with_notify(BlockPos::new(8, y as i32, 8), Block::wool);
        }

        assert!(!can_extend(&w, BlockPos::new(8, 1, 8), Side::Up));

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
        assert!(!block::piston_extended(
            w.get_block_metadata(BlockPos::new(8, 1, 8))
        ));
        assert_eq!(Block::wool, w.get_block(BlockPos::new(8, 2, 8)));
    }

    #[test]
    fn a_piston_pushing_into_a_torch_snaps_it_off_and_drops_it() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::torch);

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
        settle(&mut w);

        assert_eq!(Block::piston_head, w.get_block(BlockPos::new(8, 2, 8)));

        let mut dropped_torch = false;
        for drop in &w.dropped {
            if drop.stack.id.eql(Id::Block(Block::torch)) {
                dropped_torch = true;
            }
        }
        assert!(dropped_torch);
    }

    #[test]
    fn obsidian_and_bedrock_will_not_budge() {
        let mut w = piston_world();

        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::obsidian);
        assert!(!can_push(&w, BlockPos::new(8, 2, 8), true));

        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::bedrock);
        assert!(!can_push(&w, BlockPos::new(8, 2, 8), true));

        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::wool);
        assert!(can_push(&w, BlockPos::new(8, 2, 8), true));
    }

    #[test]
    fn a_sticky_piston_drags_its_block_back_a_plain_one_leaves_it_behind() {
        for kind in [Block::piston_sticky, Block::piston] {
            let mut w = piston_world();

            w.set_block_and_metadata_with_notify(
                BlockPos::new(8, 1, 8),
                kind,
                block::piston_facing_value(Side::Up),
            );
            w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::wool);

            w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
            settle(&mut w);
            assert_eq!(Block::wool, w.get_block(BlockPos::new(8, 3, 8)));

            w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::air);
            settle(&mut w);

            assert_eq!(kind, w.get_block(BlockPos::new(8, 1, 8)));
            if kind == Block::piston_sticky {
                assert_eq!(Block::wool, w.get_block(BlockPos::new(8, 2, 8)));
                assert_eq!(Block::air, w.get_block(BlockPos::new(8, 3, 8)));
            } else {
                assert_eq!(Block::air, w.get_block(BlockPos::new(8, 2, 8)));
                assert_eq!(Block::wool, w.get_block(BlockPos::new(8, 3, 8)));
            }
        }
    }

    #[test]
    fn breaking_the_head_takes_the_piston_with_it() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
        settle(&mut w);
        assert_eq!(Block::piston_head, w.get_block(BlockPos::new(8, 2, 8)));

        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::air);

        assert_eq!(Block::air, w.get_block(BlockPos::new(8, 1, 8)));
        let mut dropped_piston = false;
        for drop in &w.dropped {
            if drop.stack.id.eql(Id::Block(Block::piston)) {
                dropped_piston = true;
            }
        }
        assert!(dropped_piston);
    }

    #[test]
    fn a_pushed_block_slides_over_two_ticks_before_it_lands() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::wool);
        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);

        assert_eq!(Block::piston_moving, w.get_block(BlockPos::new(8, 3, 8)));
        let carried = *w.moving_piston_at(BlockPos::new(8, 3, 8)).unwrap();
        assert_eq!(Block::wool, carried.stored);
        assert!(carried.extending);
        assert!((carried.progress - 0.0).abs() < 1.0e-6);
        assert!((carried.offset(0.0) - -1.0).abs() < 1.0e-6);

        w.tick_pistons();
        assert!(
            (w.moving_piston_at(BlockPos::new(8, 3, 8)).unwrap().progress - 0.5).abs() < 1.0e-6
        );

        w.tick_pistons();
        assert!(
            (w.moving_piston_at(BlockPos::new(8, 3, 8)).unwrap().progress - 1.0).abs() < 1.0e-6
        );

        w.tick_pistons();
        assert_eq!(Block::wool, w.get_block(BlockPos::new(8, 3, 8)));
        assert!(w.moving_piston_at(BlockPos::new(8, 3, 8)).is_none());
    }

    #[test]
    fn an_extending_piston_asks_for_its_riders_to_be_shoved_along() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston,
            block::piston_facing_value(Side::Up),
        );
        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::wool);
        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);

        w.tick_pistons();

        let mut shoved_wool = false;
        for shove in &w.piston_shoves {
            if shove.state.stored != Block::wool {
                continue;
            }
            shoved_wool = true;
            assert_eq!(Side::Up, shove.state.facing);
            assert!(shove.amount > 0.5);
        }
        assert!(shoved_wool);
    }

    #[test]
    fn a_retracting_piston_asks_for_no_shove_at_all() {
        let mut w = piston_world();

        w.set_block_and_metadata_with_notify(
            BlockPos::new(8, 1, 8),
            Block::piston_sticky,
            block::piston_facing_value(Side::Up),
        );
        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::wool);
        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::torch_redstone_on);
        settle(&mut w);

        w.set_block_with_notify(BlockPos::new(9, 1, 8), Block::air);
        w.tick_pistons();

        for shove in &w.piston_shoves {
            assert!(shove.state.extending);
        }
    }

    #[test]
    fn a_moving_block_survives_a_record_round_trip() {
        let state = Moving {
            stored: Block::cobblestone,
            stored_metadata: 3,
            facing: Side::North,
            extending: true,
            progress: 0.5,
            prev_progress: 0.5,
            ..Default::default()
        };

        let tag = store(BlockPos::new(4, 70, -9), state);

        let Tag::Compound(compound) = &tag else {
            panic!("expected compound");
        };
        let restored = load(compound).unwrap();
        assert_eq!(BlockPos::new(4, 70, -9), restored.pos);
        assert_eq!(Block::cobblestone, restored.state.stored);
        assert_eq!(3, restored.state.stored_metadata);
        assert_eq!(Side::North, restored.state.facing);
        assert!(restored.state.extending);
        assert!((restored.state.progress - 0.5).abs() < 1.0e-6);
    }
}
