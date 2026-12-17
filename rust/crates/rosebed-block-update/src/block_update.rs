//! Port of `src/world/block_update.zig`.
//!
//! Every function keeps the Zig original's name (in snake case), argument
//! order and control flow. Zig's `u4` metadata is carried as `u8` holding the
//! same 0..=15 values, and the allocator-error `!` return types become plain
//! returns because the shim World's operations cannot fail; both mappings
//! match the other Rust ports in this repository.

use rosebed_block::block::{self, Block};
use rosebed_chunk::chunk;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_item::item;
use rosebed_light::light;

use crate::shims::portal;
use crate::shims::rail;
use crate::shims::world::World;

const FALL_CHECK_RADIUS: i32 = 32;

fn plant_grows_on(id: Block, below: Block) -> bool {
    match id {
        Block::dead_bush => below == Block::sand,
        Block::mushroom_brown | Block::mushroom_red => below.is_opaque_cube(),
        Block::crops => below == Block::farmland,
        _ => below == Block::grass || below == Block::dirt || below == Block::farmland,
    }
}

fn reed_can_stay(world: &World, pos: BlockPos) -> bool {
    let below = world.get_block(pos.offset(0, -1, 0));
    if below == Block::reed {
        return true;
    }
    if below != Block::grass && below != Block::dirt {
        return false;
    }
    world.get_block(pos.offset(-1, -1, 0)).material() == block::Material::Water
        || world.get_block(pos.offset(1, -1, 0)).material() == block::Material::Water
        || world.get_block(pos.offset(0, -1, -1)).material() == block::Material::Water
        || world.get_block(pos.offset(0, -1, 1)).material() == block::Material::Water
}

fn cactus_can_stay(world: &World, pos: BlockPos) -> bool {
    if world.get_block(pos.offset(-1, 0, 0)).is_solid() {
        return false;
    }
    if world.get_block(pos.offset(1, 0, 0)).is_solid() {
        return false;
    }
    if world.get_block(pos.offset(0, 0, -1)).is_solid() {
        return false;
    }
    if world.get_block(pos.offset(0, 0, 1)).is_solid() {
        return false;
    }

    let below = world.get_block(pos.offset(0, -1, 0));
    below == Block::cactus || below == Block::sand
}

fn torch_support(metadata: u8) -> Option<[i32; 3]> {
    match metadata {
        1 => Some([-1, 0, 0]),
        2 => Some([1, 0, 0]),
        3 => Some([0, 0, -1]),
        4 => Some([0, 0, 1]),
        5 => Some([0, -1, 0]),
        _ => None,
    }
}

fn torch_holds(world: &World, pos: BlockPos, metadata: u8) -> bool {
    let Some(offset) = torch_support(metadata) else {
        return false;
    };
    world
        .get_block(pos.offset(offset[0], offset[1], offset[2]))
        .is_opaque_cube()
}

fn torch_any_support(world: &World, pos: BlockPos) -> Option<u8> {
    for metadata in [1u8, 2, 3, 4, 5] {
        if torch_holds(world, pos, metadata) {
            return Some(metadata);
        }
    }
    None
}

fn torch_can_stay(world: &World, pos: BlockPos) -> bool {
    let metadata = world.get_block_metadata(pos);
    if torch_support(metadata).is_none() {
        return torch_any_support(world, pos).is_some();
    }
    torch_holds(world, pos, metadata)
}

fn door_can_stay(world: &World, pos: BlockPos, id: Block) -> bool {
    if block::door_is_top(world.get_block_metadata(pos)) {
        return world.get_block(pos.offset(0, -1, 0)) == id;
    }
    world.get_block(pos.offset(0, 1, 0)) == id
        && world.get_block(pos.offset(0, -1, 0)).is_opaque_cube()
}

fn normal_cubes_beside(world: &World, pos: BlockPos) -> u8 {
    let mut count: u8 = 0;
    if world.get_block(pos).is_opaque_cube() {
        count += 1;
    }
    if world.get_block(pos.offset(0, 1, 0)).is_opaque_cube() {
        count += 1;
    }
    count
}

fn door_beside(world: &World, pos: BlockPos, id: Block) -> bool {
    world.get_block(pos) == id || world.get_block(pos.offset(0, 1, 0)) == id
}

pub fn can_place_door_at(world: &World, pos: BlockPos) -> bool {
    if pos.y < 1 || pos.y + 1 >= chunk::HEIGHT as i32 {
        return false;
    }
    if !world.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
        return false;
    }
    world.get_block(pos).is_replaceable() && world.get_block(pos.offset(0, 1, 0)).is_replaceable()
}

pub fn place_door(world: &mut World, pos: BlockPos, id: Block, yaw: f32) -> bool {
    if !can_place_door_at(world, pos) {
        return false;
    }

    let facing = block::door_facing_from_yaw(yaw);
    let step = block::door_hinge_step(facing);
    let behind_x = pos.x - step[0];
    let behind_z = pos.z - step[1];
    let ahead_x = pos.x + step[0];
    let ahead_z = pos.z + step[1];

    let behind_solid = normal_cubes_beside(world, BlockPos::new(behind_x, pos.y, behind_z));
    let ahead_solid = normal_cubes_beside(world, BlockPos::new(ahead_x, pos.y, ahead_z));
    let behind_door = door_beside(world, BlockPos::new(behind_x, pos.y, behind_z), id);
    let ahead_door = door_beside(world, BlockPos::new(ahead_x, pos.y, ahead_z), id);

    let hinged_right = (behind_door && !ahead_door) || ahead_solid > behind_solid;
    let metadata: u8 = if hinged_right {
        (facing.wrapping_sub(1) & 3) + block::door_open_bit
    } else {
        facing
    };

    world.set_block_and_metadata_with_notify(pos, id, metadata);
    world.set_block_and_metadata_with_notify(
        pos.offset(0, 1, 0),
        id,
        metadata + block::door_top_bit,
    );
    true
}

pub fn toggle_door(world: &mut World, pos: BlockPos) {
    let id = world.get_block(pos);
    let metadata = world.get_block_metadata(pos);

    if block::door_is_top(metadata) {
        if world.get_block(pos.offset(0, -1, 0)) == id {
            toggle_door(world, pos.offset(0, -1, 0));
        }
        return;
    }

    if world.get_block(pos.offset(0, 1, 0)) == id {
        world.set_block_metadata_with_notify(
            pos.offset(0, 1, 0),
            (metadata ^ block::door_open_bit) + block::door_top_bit,
        );
    }
    world.set_block_metadata_with_notify(pos, metadata ^ block::door_open_bit);
    world.play_door_toggle(pos);
}

fn trapdoor_holds(world: &World, pos: BlockPos, metadata: u8) -> bool {
    let step = block::trapdoor_support_step(metadata);
    world
        .get_block(pos.offset(step[0], step[1], step[2]))
        .is_opaque_cube()
}

fn trapdoor_can_stay(world: &World, pos: BlockPos) -> bool {
    trapdoor_holds(world, pos, world.get_block_metadata(pos))
}

pub fn toggle_trapdoor(world: &mut World, pos: BlockPos) {
    let metadata = world.get_block_metadata(pos);
    world.set_block_metadata_with_notify(pos, metadata ^ block::trapdoor_open_bit);
    world.play_door_toggle(pos);
}

pub fn merge_slab_below(world: &mut World, pos: BlockPos) -> bool {
    if world.get_block(pos) != Block::slab {
        return false;
    }
    if world.get_block(pos.offset(0, -1, 0)) != Block::slab {
        return false;
    }

    let metadata = world.get_block_metadata(pos);
    if metadata != world.get_block_metadata(pos.offset(0, -1, 0)) {
        return false;
    }

    world.set_block_with_notify(pos, Block::air);
    world.set_block_and_metadata_with_notify(pos.offset(0, -1, 0), Block::slab_double, metadata);
    true
}

pub fn scoop_liquid(world: &mut World, pos: BlockPos) -> Option<item::Fill> {
    if world.get_block_metadata(pos) != 0 {
        return None;
    }
    let filled: item::Fill = match world.get_block(pos).material() {
        block::Material::Water => item::Fill::Water,
        block::Material::Lava => item::Fill::Lava,
        _ => return None,
    };
    world.set_block_with_notify(pos, Block::air);
    Some(filled)
}

pub fn pour_liquid(world: &mut World, pos: BlockPos, fill: item::Fill) -> bool {
    let Some(poured) = fill.poured() else {
        return false;
    };
    let target = world.get_block(pos);
    if target != Block::air && target.material().is_solid() {
        return false;
    }

    if fill == item::Fill::Water && !world.has_sky {
        world.play_fizz_at(pos);
        world.evaporated.push(pos);
        return true;
    }

    world.set_block_and_metadata_with_notify(pos, poured, 0);
    true
}

pub fn placement_metadata(
    world: &mut World,
    pos: BlockPos,
    id: Block,
    face: block::Side,
    metadata: u8,
) -> u8 {
    if id == Block::trapdoor {
        return block::trapdoor_facing_from_face(face).unwrap_or(0);
    }
    if id == Block::lever {
        return lever_placement_facing(world, pos, face).unwrap_or(0);
    }
    if id == Block::button {
        return button_placement_facing(world, pos, face);
    }
    if id == Block::ladder {
        return ladder_placement_facing(world, pos, face)
            .unwrap_or_else(|| ladder_any_support(world, pos));
    }
    if !id.is_torch() {
        return metadata;
    }

    let facing: u8 = match face {
        block::Side::Up => 5,
        block::Side::North => 4,
        block::Side::South => 3,
        block::Side::West => 2,
        block::Side::East => 1,
        block::Side::Down => 0,
    };
    if torch_holds(world, pos, facing) {
        return facing;
    }
    torch_any_support(world, pos).unwrap_or(0)
}

fn wall_facing(world: &World, pos: BlockPos, face: block::Side) -> Option<u8> {
    match face {
        block::Side::North => {
            if world.get_block(pos.offset(0, 0, 1)).is_normal_cube() {
                Some(4)
            } else {
                None
            }
        }
        block::Side::South => {
            if world.get_block(pos.offset(0, 0, -1)).is_normal_cube() {
                Some(3)
            } else {
                None
            }
        }
        block::Side::West => {
            if world.get_block(pos.offset(1, 0, 0)).is_normal_cube() {
                Some(2)
            } else {
                None
            }
        }
        block::Side::East => {
            if world.get_block(pos.offset(-1, 0, 0)).is_normal_cube() {
                Some(1)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn lever_can_place_on_side(world: &World, pos: BlockPos, face: block::Side) -> bool {
    if face == block::Side::Up {
        return world.get_block(pos.offset(0, -1, 0)).is_normal_cube();
    }
    wall_facing(world, pos, face).is_some()
}

fn lever_placement_facing(world: &mut World, pos: BlockPos, face: block::Side) -> Option<u8> {
    if face == block::Side::Up {
        if !world.get_block(pos.offset(0, -1, 0)).is_normal_cube() {
            return None;
        }
        return Some(5 + world.rand.next_int_bound(2) as u8);
    }
    wall_facing(world, pos, face)
}

fn button_placement_facing(world: &World, pos: BlockPos, face: block::Side) -> u8 {
    if let Some(facing) = wall_facing(world, pos, face) {
        return facing;
    }
    if world.get_block(pos.offset(-1, 0, 0)).is_normal_cube() {
        return 1;
    }
    if world.get_block(pos.offset(1, 0, 0)).is_normal_cube() {
        return 2;
    }
    if world.get_block(pos.offset(0, 0, -1)).is_normal_cube() {
        return 3;
    }
    if world.get_block(pos.offset(0, 0, 1)).is_normal_cube() {
        return 4;
    }
    1
}

fn fence_stands_on(world: &World, pos: BlockPos) -> bool {
    let below = world.get_block(pos.offset(0, -1, 0));
    below == Block::fence || below.material().is_solid()
}

fn ladder_placement_facing(world: &World, pos: BlockPos, face: block::Side) -> Option<u8> {
    match face {
        block::Side::North => {
            if world.get_block(pos.offset(0, 0, 1)).is_normal_cube() {
                Some(2)
            } else {
                None
            }
        }
        block::Side::South => {
            if world.get_block(pos.offset(0, 0, -1)).is_normal_cube() {
                Some(3)
            } else {
                None
            }
        }
        block::Side::West => {
            if world.get_block(pos.offset(1, 0, 0)).is_normal_cube() {
                Some(4)
            } else {
                None
            }
        }
        block::Side::East => {
            if world.get_block(pos.offset(-1, 0, 0)).is_normal_cube() {
                Some(5)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn ladder_any_support(world: &World, pos: BlockPos) -> u8 {
    if world.get_block(pos.offset(0, 0, 1)).is_normal_cube() {
        return 2;
    }
    if world.get_block(pos.offset(0, 0, -1)).is_normal_cube() {
        return 3;
    }
    if world.get_block(pos.offset(1, 0, 0)).is_normal_cube() {
        return 4;
    }
    if world.get_block(pos.offset(-1, 0, 0)).is_normal_cube() {
        return 5;
    }
    0
}

fn ladder_can_stay(world: &World, pos: BlockPos) -> bool {
    match world.get_block_metadata(pos) {
        2 => world.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
        3 => world.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
        4 => world.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
        5 => world.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
        _ => false,
    }
}

fn ladder_has_any_support(world: &World, pos: BlockPos) -> bool {
    world.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
        || world.get_block(pos.offset(1, 0, 0)).is_normal_cube()
        || world.get_block(pos.offset(0, 0, -1)).is_normal_cube()
        || world.get_block(pos.offset(0, 0, 1)).is_normal_cube()
}

fn lever_can_stay(world: &World, pos: BlockPos) -> bool {
    match world.get_block_metadata(pos) & block::facing_mask {
        1 => world.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
        2 => world.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
        3 => world.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
        4 => world.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
        _ => world.get_block(pos.offset(0, -1, 0)).is_normal_cube(),
    }
}

fn lever_has_any_support(world: &World, pos: BlockPos) -> bool {
    world.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
        || world.get_block(pos.offset(1, 0, 0)).is_normal_cube()
        || world.get_block(pos.offset(0, 0, -1)).is_normal_cube()
        || world.get_block(pos.offset(0, 0, 1)).is_normal_cube()
        || world.get_block(pos.offset(0, -1, 0)).is_normal_cube()
}

fn button_can_stay(world: &World, pos: BlockPos) -> bool {
    match world.get_block_metadata(pos) & block::facing_mask {
        1 => world.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
        2 => world.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
        3 => world.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
        4 => world.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
        _ => false,
    }
}

fn button_has_any_support(world: &World, pos: BlockPos) -> bool {
    world.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
        || world.get_block(pos.offset(1, 0, 0)).is_normal_cube()
        || world.get_block(pos.offset(0, 0, -1)).is_normal_cube()
        || world.get_block(pos.offset(0, 0, 1)).is_normal_cube()
}

pub fn can_stay_at(world: &World, pos: BlockPos, id: Block) -> bool {
    match id {
        Block::sapling | Block::dandelion | Block::rose | Block::tall_grass | Block::dead_bush
        | Block::crops => {
            (light::level_at(world, pos) >= 8 || world.can_block_see_the_sky(pos))
                && plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::mushroom_brown | Block::mushroom_red => {
            light::level_at(world, pos) <= 13
                && plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::reed => reed_can_stay(world, pos),
        Block::cactus => cactus_can_stay(world, pos),
        Block::snow_layer => world.get_block(pos.offset(0, -1, 0)).is_opaque_cube(),
        Block::torch | Block::torch_redstone_off | Block::torch_redstone_on => {
            torch_can_stay(world, pos)
        }
        Block::redstone_wire | Block::pressure_plate_stone | Block::pressure_plate_planks => {
            world.get_block(pos.offset(0, -1, 0)).is_normal_cube()
        }
        Block::rail | Block::rail_powered | Block::rail_detector => rail::can_stay(world, pos),
        Block::repeater_off | Block::repeater_on => {
            world.get_block(pos.offset(0, -1, 0)).is_normal_cube()
        }
        Block::lever => lever_can_stay(world, pos) && lever_has_any_support(world, pos),
        Block::button => button_can_stay(world, pos) && button_has_any_support(world, pos),
        Block::door_wood | Block::door_iron => door_can_stay(world, pos, id),
        Block::trapdoor => trapdoor_can_stay(world, pos),
        Block::ladder => ladder_can_stay(world, pos),
        Block::cake => world.get_block(pos.offset(0, -1, 0)).material().is_solid(),
        Block::sign_post => world.get_block(pos.offset(0, -1, 0)).material().is_solid(),
        Block::wall_sign => wall_sign_hangs_on(world, pos),
        Block::bed => bed_partner_stands(world, pos),
        _ => true,
    }
}

fn wall_sign_hangs_on(world: &World, pos: BlockPos) -> bool {
    match world.get_block_metadata(pos) {
        2 => world.get_block(pos.offset(0, 0, 1)).material().is_solid(),
        3 => world.get_block(pos.offset(0, 0, -1)).material().is_solid(),
        4 => world.get_block(pos.offset(1, 0, 0)).material().is_solid(),
        5 => world.get_block(pos.offset(-1, 0, 0)).material().is_solid(),
        _ => false,
    }
}

fn bed_partner_stands(world: &World, pos: BlockPos) -> bool {
    let metadata = world.get_block_metadata(pos);
    let step = block::bed_step(block::bed_facing(metadata));
    if block::bed_is_pillow(metadata) {
        world.get_block(pos.offset(-step[0], 0, -step[1])) == Block::bed
    } else {
        world.get_block(pos.offset(step[0], 0, step[1])) == Block::bed
    }
}

pub fn bed_partner(world: &World, pos: BlockPos) -> Option<[i32; 3]> {
    if world.get_block(pos) != Block::bed {
        return None;
    }
    let metadata = world.get_block_metadata(pos);
    let step = block::bed_step(block::bed_facing(metadata));
    let other: [i32; 3] = if block::bed_is_pillow(metadata) {
        [pos.x - step[0], pos.y, pos.z - step[1]]
    } else {
        [pos.x + step[0], pos.y, pos.z + step[1]]
    };
    if world.get_block(BlockPos::new(other[0], other[1], other[2])) == Block::bed {
        Some(other)
    } else {
        None
    }
}

pub struct Pillow {
    pub at: [i32; 3],
    pub metadata: u8,
}

pub fn bed_pillow_at(world: &World, pos: BlockPos) -> Option<Pillow> {
    let mut at: [i32; 3] = [pos.x, pos.y, pos.z];
    let mut metadata = world.get_block_metadata(BlockPos::new(at[0], at[1], at[2]));
    if !block::bed_is_pillow(metadata) {
        at = bed_partner(world, pos)?;
        metadata = world.get_block_metadata(BlockPos::new(at[0], at[1], at[2]));
    }
    Some(Pillow { at, metadata })
}

pub fn set_bed_occupied(world: &mut World, pos: BlockPos, occupied: bool) {
    let metadata = world.get_block_metadata(pos);
    world.set_block_metadata_with_notify(pos, block::bed_occupied(metadata, occupied));
}

pub fn bed_respawn_spot(world: &World, pos: BlockPos, skip: i32) -> Option<[i32; 3]> {
    if world.get_block(pos) != Block::bed {
        return None;
    }

    let step = block::bed_step(block::bed_facing(world.get_block_metadata(pos)));
    let mut remaining = skip;

    let mut ring: i32 = 0;
    while ring <= 1 {
        let from_x = pos.x - step[0] * ring - 1;
        let from_z = pos.z - step[1] * ring - 1;

        let mut sx = from_x;
        while sx <= from_x + 2 {
            let mut sz = from_z;
            while sz <= from_z + 2 {
                if world.get_block(BlockPos::new(sx, pos.y - 1, sz)).is_opaque_cube()
                    && world.get_block(BlockPos::new(sx, pos.y, sz)) == Block::air
                    && world.get_block(BlockPos::new(sx, pos.y + 1, sz)) == Block::air
                {
                    if remaining <= 0 {
                        return Some([sx, pos.y, sz]);
                    }
                    remaining -= 1;
                }
                sz += 1;
            }
            sx += 1;
        }
        ring += 1;
    }

    None
}

pub fn can_place_bed_at(world: &World, pos: BlockPos, facing: u8) -> bool {
    let step = block::bed_step(facing);
    if !world.get_block(pos).is_replaceable() {
        return false;
    }
    if !world
        .get_block(pos.offset(step[0], 0, step[1]))
        .is_replaceable()
    {
        return false;
    }
    if !world.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
        return false;
    }
    if !world
        .get_block(pos.offset(step[0], -1, step[1]))
        .is_opaque_cube()
    {
        return false;
    }
    true
}

pub fn place_bed(world: &mut World, pos: BlockPos, yaw: f32) -> bool {
    let facing = block::bed_facing_from_yaw(yaw);
    if !can_place_bed_at(world, pos, facing) {
        return false;
    }

    let step = block::bed_step(facing);
    world.set_block_and_metadata_with_notify(pos, Block::bed, facing);
    world.set_block_and_metadata_with_notify(
        pos.offset(step[0], 0, step[1]),
        Block::bed,
        facing + block::bed_pillow_bit,
    );
    true
}

pub struct Placement {
    pub pos: BlockPos,
    pub face: block::Side,
}

pub fn placement_target(world: &World, pos: BlockPos, face: block::Side) -> Placement {
    if world.get_block(pos) == Block::snow_layer {
        return Placement {
            pos,
            face: block::Side::Down,
        };
    }

    match face {
        block::Side::Down => Placement {
            pos: pos.offset(0, -1, 0),
            face,
        },
        block::Side::Up => Placement {
            pos: pos.offset(0, 1, 0),
            face,
        },
        block::Side::North => Placement {
            pos: pos.offset(0, 0, -1),
            face,
        },
        block::Side::South => Placement {
            pos: pos.offset(0, 0, 1),
            face,
        },
        block::Side::West => Placement {
            pos: pos.offset(-1, 0, 0),
            face,
        },
        block::Side::East => Placement {
            pos: pos.offset(1, 0, 0),
            face,
        },
    }
}

pub fn can_place_at(world: &World, pos: BlockPos, id: Block) -> bool {
    match id {
        Block::sapling | Block::dandelion | Block::rose | Block::tall_grass | Block::dead_bush
        | Block::mushroom_brown | Block::mushroom_red => {
            plant_grows_on(id, world.get_block(pos.offset(0, -1, 0)))
        }
        Block::torch | Block::torch_redstone_off | Block::torch_redstone_on => {
            torch_any_support(world, pos).is_some()
        }
        Block::lever => lever_has_any_support(world, pos),
        Block::button => button_has_any_support(world, pos),
        Block::ladder => ladder_has_any_support(world, pos),
        Block::fence => fence_stands_on(world, pos),
        _ => can_stay_at(world, pos, id),
    }
}

pub fn can_place_on_side(world: &World, pos: BlockPos, id: Block, face: block::Side) -> bool {
    if id == Block::lever {
        return lever_can_place_on_side(world, pos, face);
    }
    if id == Block::button {
        return wall_facing(world, pos, face).is_some();
    }
    if id == Block::ladder {
        return ladder_has_any_support(world, pos);
    }
    if id != Block::trapdoor {
        return can_place_at(world, pos, id);
    }
    let Some(facing) = block::trapdoor_facing_from_face(face) else {
        return false;
    };
    trapdoor_holds(world, pos, facing)
}

pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
    let id = world.get_block(pos);
    if id == Block::portal {
        portal::on_neighbor_change(world, pos);
        return;
    }
    if let Some(hook) = id.def().on_neighbor_change {
        hook(world, pos, id);
        if world.get_block(pos) != id {
            return;
        }
    }

    pop_if_unsupported(world, pos, id);
}

pub fn pop_if_unsupported(world: &mut World, pos: BlockPos, id: Block) {
    if can_stay_at(world, pos, id) {
        return;
    }

    let metadata = world.get_block_metadata(pos);
    if let Some(stack) = id.drop(metadata, &mut world.rand) {
        world.dropped.push(crate::shims::world::DroppedBlock {
            pos: BlockPos::new(pos.x, pos.y, pos.z),
            stack,
        });
    }
    if id.is_sign() {
        let _ = world.remove_sign(pos);
    }
    world.set_block_with_notify(pos, Block::air);
}

pub fn tick_falling(world: &mut World, pos: BlockPos) {
    if pos.y < 0 {
        return;
    }
    if !world.get_block(pos.offset(0, -1, 0)).can_fall_into() {
        return;
    }
    let id = world.get_block(pos);

    if !world.scheduled_updates_are_immediate
        && world.chunks_exist(
            pos.x - FALL_CHECK_RADIUS,
            pos.y - FALL_CHECK_RADIUS,
            pos.z - FALL_CHECK_RADIUS,
            pos.x + FALL_CHECK_RADIUS,
            pos.y + FALL_CHECK_RADIUS,
            pos.z + FALL_CHECK_RADIUS,
        )
    {
        world.falling.push(crate::shims::world::FallingBlock {
            pos: BlockPos::new(pos.x, pos.y, pos.z),
            id,
        });
        world.set_block_with_notify(pos, Block::air);
        return;
    }

    world.set_block_with_notify(pos, Block::air);
    let mut rest = pos.y;
    while rest > 0 && world.get_block(BlockPos::new(pos.x, rest - 1, pos.z)).can_fall_into() {
        rest -= 1;
    }
    if rest > 0 {
        world.set_block_with_notify(BlockPos::new(pos.x, rest, pos.z), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::testing;

    fn at(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    fn pillar_world() -> World {
        let mut w = World::init();

        for chunk_x in -3..=3 {
            for chunk_z in -3..=3 {
                w.create_chunk(chunk_x, chunk_z);
            }
        }

        for y in 0..12 {
            w.set_block(at(8, y, 8), Block::stone);
        }
        w
    }

    fn torch_world() -> World {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 12, 8), Block::stone);
        w
    }

    fn door_world() -> World {
        testing::flat_world(12)
    }

    fn trapdoor_world() -> World {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 12, 9), Block::stone);
        w
    }

    #[test]
    fn a_fence_needs_solid_ground_or_another_fence_under_it_and_never_pops_afterwards() {
        let mut w = testing::flat_world(12);

        assert!(can_place_at(&w, at(8, 12, 8), Block::fence));
        assert!(!can_place_at(&w, at(8, 14, 8), Block::fence));

        w.set_block_with_notify(at(8, 12, 8), Block::fence);
        assert!(can_place_at(&w, at(8, 13, 8), Block::fence));

        w.set_block_with_notify(at(8, 11, 8), Block::air);

        assert_eq!(Block::fence, w.get_block(at(8, 12, 8)));
        assert_eq!(0, w.dropped.len());
    }

    #[test]
    fn a_ladder_takes_the_facing_of_the_wall_it_was_hung_on() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 12, 9), Block::stone);
        w.set_block(at(9, 12, 8), Block::stone);

        assert_eq!(
            2,
            placement_metadata(&mut w, at(8, 12, 8), Block::ladder, block::Side::North, 0)
        );
        assert_eq!(
            4,
            placement_metadata(&mut w, at(8, 12, 8), Block::ladder, block::Side::West, 0)
        );

        assert_eq!(
            2,
            placement_metadata(&mut w, at(8, 12, 8), Block::ladder, block::Side::Up, 0)
        );
        assert!(can_place_at(&w, at(8, 12, 8), Block::ladder));
        assert!(!can_place_at(&w, at(4, 12, 4), Block::ladder));
    }

    #[test]
    fn a_ladder_pops_when_the_wall_behind_it_is_dug_out() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 12, 9), Block::stone);
        w.set_block_and_metadata_with_notify(at(8, 12, 8), Block::ladder, 2);

        assert!(can_stay_at(&w, at(8, 12, 8), Block::ladder));

        w.set_block_with_notify(at(8, 12, 9), Block::air);

        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(block::Id::Block(Block::ladder), w.dropped[0].stack.id);
    }

    #[test]
    fn a_flower_pops_and_drops_itself_when_the_dirt_under_it_is_dug_out() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::dirt);
        w.set_block(at(8, 12, 8), Block::rose);

        w.set_block_with_notify(at(8, 11, 8), Block::air);

        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(block::Id::Block(Block::rose), w.dropped[0].stack.id);
    }

    #[test]
    fn a_mushroom_needs_an_opaque_cube_under_it_a_flower_needs_grass_or_dirt() {
        let mut w = testing::flat_world(12);

        assert!(can_stay_at(&w, at(8, 12, 8), Block::mushroom_brown));
        assert!(!can_stay_at(&w, at(8, 12, 8), Block::rose));
        assert!(!can_stay_at(&w, at(8, 12, 8), Block::dead_bush));

        w.set_block(at(8, 11, 8), Block::grass);
        assert!(can_stay_at(&w, at(8, 12, 8), Block::rose));
        assert!(can_stay_at(&w, at(8, 12, 8), Block::tall_grass));

        w.set_block(at(8, 11, 8), Block::sand);
        assert!(can_stay_at(&w, at(8, 12, 8), Block::dead_bush));
        assert!(!can_stay_at(&w, at(8, 12, 8), Block::rose));
    }

    #[test]
    fn a_cactus_pops_when_a_solid_block_is_put_beside_it() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::sand);
        w.set_block(at(8, 12, 8), Block::cactus);
        w.set_block(at(8, 13, 8), Block::cactus);

        w.set_block_with_notify(at(9, 12, 8), Block::stone);

        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
        assert_eq!(Block::air, w.get_block(at(8, 13, 8)));
        assert_eq!(2, w.dropped.len());
    }

    #[test]
    fn placing_ignores_the_light_level_but_still_needs_the_right_block_below() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 11, 8), Block::grass);

        assert!(can_place_at(&w, at(8, 12, 8), Block::rose));
        assert!(!can_place_at(&w, at(8, 12, 8), Block::reed));
        assert!(can_place_at(&w, at(8, 12, 8), Block::stone));

        w.set_block(at(7, 11, 8), Block::stationary_water);
        assert!(can_place_at(&w, at(8, 12, 8), Block::reed));
    }

    #[test]
    fn digging_out_the_block_under_a_sand_column_drops_the_column_one_at_a_time() {
        let mut w = pillar_world();
        w.set_block(at(8, 12, 8), Block::sand);
        w.set_block(at(8, 13, 8), Block::sand);

        w.set_block_with_notify(at(8, 11, 8), Block::air);
        assert_eq!(0, w.falling.len());

        w.time += 3;
        w.tick_updates();
        assert_eq!(1, w.falling.len());
        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));

        w.time += 3;
        w.tick_updates();
        assert_eq!(2, w.falling.len());
        assert_eq!(Block::air, w.get_block(at(8, 13, 8)));
    }

    #[test]
    fn with_immediate_updates_sand_slides_down_to_its_resting_place_at_once() {
        let mut w = pillar_world();
        w.scheduled_updates_are_immediate = true;

        w.set_block_with_notify(at(8, 20, 8), Block::sand);

        assert_eq!(Block::air, w.get_block(at(8, 20, 8)));
        assert_eq!(Block::sand, w.get_block(at(8, 12, 8)));
        assert_eq!(0, w.falling.len());
    }

    #[test]
    fn a_torch_needs_one_of_the_five_faces_around_it_to_be_a_normal_cube() {
        let mut w = torch_world();

        assert!(can_place_at(&w, at(9, 12, 8), Block::torch));
        assert!(can_place_at(&w, at(8, 13, 8), Block::torch));
        assert!(!can_place_at(&w, at(8, 14, 8), Block::torch));

        w.set_block(at(8, 13, 8), Block::glass);
        assert!(!can_place_at(&w, at(9, 13, 8), Block::torch));
    }

    #[test]
    fn a_wall_torch_pops_when_its_own_wall_goes_even_with_another_wall_left() {
        let mut w = torch_world();
        w.set_block(at(10, 12, 8), Block::stone);
        w.set_block_and_metadata_with_notify(at(9, 12, 8), Block::torch, 1);

        assert!(can_stay_at(&w, at(9, 12, 8), Block::torch));
        w.set_block_with_notify(at(8, 12, 8), Block::air);

        assert_eq!(Block::air, w.get_block(at(9, 12, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(block::Id::Block(Block::torch), w.dropped[0].stack.id);
    }

    #[test]
    fn a_standing_torch_ignores_the_walls_beside_it_and_only_watches_the_floor() {
        let mut w = torch_world();
        w.set_block_and_metadata_with_notify(at(8, 13, 8), Block::torch, 5);

        w.set_block_with_notify(at(9, 13, 8), Block::stone);
        assert_eq!(Block::torch, w.get_block(at(8, 13, 8)));

        w.set_block_with_notify(at(8, 12, 8), Block::air);
        assert_eq!(Block::air, w.get_block(at(8, 13, 8)));
    }

    #[test]
    fn putting_a_second_torch_on_the_same_wall_leaves_the_first_one_alone() {
        let mut w = testing::flat_world(12);
        w.set_block(at(8, 12, 8), Block::stone);
        w.set_block(at(8, 13, 8), Block::stone);

        w.set_block_and_metadata_with_notify(at(9, 12, 8), Block::torch, 1);
        w.set_block_and_metadata_with_notify(at(9, 13, 8), Block::torch, 1);

        assert_eq!(Block::torch, w.get_block(at(9, 12, 8)));
        assert_eq!(Block::torch, w.get_block(at(9, 13, 8)));
        assert_eq!(1, w.get_block_metadata(at(9, 12, 8)));
        assert_eq!(0, w.dropped.len());
    }

    #[test]
    fn a_door_goes_up_as_two_halves_the_upper_one_flagged_in_its_metadata() {
        let mut w = door_world();

        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));

        assert_eq!(Block::door_wood, w.get_block(at(8, 12, 8)));
        assert_eq!(Block::door_wood, w.get_block(at(8, 13, 8)));
        let lower = w.get_block_metadata(at(8, 12, 8));
        assert!(!block::door_is_top(lower));
        assert_eq!(lower + block::door_top_bit, w.get_block_metadata(at(8, 13, 8)));
        assert_eq!(block::door_facing_from_yaw(0.0), lower & 3);
    }

    #[test]
    fn a_door_needs_a_normal_cube_under_it_and_two_free_cells_above() {
        let mut w = door_world();

        assert!(can_place_door_at(&w, at(8, 12, 8)));

        w.set_block(at(8, 13, 8), Block::stone);
        assert!(!can_place_door_at(&w, at(8, 12, 8)));
        w.set_block(at(8, 13, 8), Block::air);

        w.set_block(at(8, 11, 8), Block::glass);
        assert!(!can_place_door_at(&w, at(8, 12, 8)));

        w.set_block(at(8, 11, 8), Block::air);
        assert!(!can_place_door_at(&w, at(8, 12, 8)));
        assert!(!place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));
        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
    }

    #[test]
    fn a_door_hung_beside_another_one_takes_the_opposite_hinge() {
        let mut w = door_world();

        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));
        let first = w.get_block_metadata(at(8, 12, 8));

        let step = block::door_hinge_step(block::door_facing_from_yaw(0.0));
        let beside_x = 8 + step[0];
        let beside_z = 8 + step[1];
        assert!(place_door(
            &mut w,
            at(beside_x, 12, beside_z),
            Block::door_wood,
            0.0
        ));

        let second = w.get_block_metadata(at(beside_x, 12, beside_z));
        assert!(!block::door_is_open(first));
        assert!(block::door_is_open(second));
        assert_eq!(block::door_state(first), block::door_state(second));
    }

    #[test]
    fn a_wall_on_one_side_of_the_doorway_pushes_the_hinge_to_the_other() {
        let mut w = door_world();

        let step = block::door_hinge_step(block::door_facing_from_yaw(0.0));
        w.set_block(at(8 + step[0], 12, 8 + step[1]), Block::stone);
        w.set_block(at(8 + step[0], 13, 8 + step[1]), Block::stone);

        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));
        assert!(block::door_is_open(w.get_block_metadata(at(8, 12, 8))));
    }

    #[test]
    fn opening_a_door_from_either_half_swings_both_of_them() {
        let mut w = door_world();
        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));
        let closed = w.get_block_metadata(at(8, 12, 8));

        toggle_door(&mut w, at(8, 13, 8));
        assert_eq!(
            closed ^ block::door_open_bit,
            w.get_block_metadata(at(8, 12, 8))
        );
        assert_eq!(
            (closed ^ block::door_open_bit) + block::door_top_bit,
            w.get_block_metadata(at(8, 13, 8))
        );

        toggle_door(&mut w, at(8, 12, 8));
        assert_eq!(closed, w.get_block_metadata(at(8, 12, 8)));
        assert_eq!(
            closed + block::door_top_bit,
            w.get_block_metadata(at(8, 13, 8))
        );
    }

    #[test]
    fn an_open_door_stands_across_the_doorway_it_filled_when_closed() {
        let mut w = door_world();
        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));

        let closed = Block::door_wood.selection_bounds(w.get_block_metadata(at(8, 12, 8)));
        toggle_door(&mut w, at(8, 12, 8));
        let opened = Block::door_wood.selection_bounds(w.get_block_metadata(at(8, 12, 8)));

        assert!(closed.max[0] - closed.min[0] != opened.max[0] - opened.min[0]);
    }

    #[test]
    fn breaking_one_half_of_a_door_takes_the_other_dropping_a_single_door() {
        let mut w = door_world();
        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));

        w.set_block_with_notify(at(8, 13, 8), Block::air);

        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(
            block::Id::Item(rosebed_block::item::Item::door_wood),
            w.dropped[0].stack.id
        );
    }

    #[test]
    fn digging_out_the_block_under_a_door_drops_the_door_and_clears_both_halves() {
        let mut w = door_world();
        assert!(place_door(&mut w, at(8, 12, 8), Block::door_wood, 0.0));

        w.set_block_with_notify(at(8, 11, 8), Block::air);

        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
        assert_eq!(Block::air, w.get_block(at(8, 13, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(
            block::Id::Item(rosebed_block::item::Item::door_wood),
            w.dropped[0].stack.id
        );
    }

    #[test]
    fn a_trapdoor_only_goes_on_a_wall_never_on_a_floor_or_a_ceiling() {
        let w = trapdoor_world();

        assert!(can_place_on_side(
            &w,
            at(8, 12, 8),
            Block::trapdoor,
            block::Side::North
        ));
        assert!(!can_place_on_side(
            &w,
            at(8, 12, 8),
            Block::trapdoor,
            block::Side::Up
        ));
        assert!(!can_place_on_side(
            &w,
            at(8, 12, 8),
            Block::trapdoor,
            block::Side::Down
        ));
        assert!(!can_place_on_side(
            &w,
            at(8, 12, 8),
            Block::trapdoor,
            block::Side::South
        ));

        assert!(can_place_on_side(
            &w,
            at(8, 13, 8),
            Block::stone,
            block::Side::Up
        ));
    }

    #[test]
    fn swinging_a_trapdoor_keeps_the_wall_it_hangs_on() {
        let mut w = trapdoor_world();
        w.set_block_and_metadata_with_notify(at(8, 12, 8), Block::trapdoor, 0);

        toggle_trapdoor(&mut w, at(8, 12, 8));
        assert_eq!(
            block::trapdoor_open_bit,
            w.get_block_metadata(at(8, 12, 8))
        );
        assert!(block::trapdoor_is_open(
            w.get_block_metadata(at(8, 12, 8))
        ));
        assert_eq!(Block::trapdoor, w.get_block(at(8, 12, 8)));

        toggle_trapdoor(&mut w, at(8, 12, 8));
        assert_eq!(0, w.get_block_metadata(at(8, 12, 8)));
    }

    #[test]
    fn a_trapdoor_pops_when_the_wall_behind_it_goes() {
        let mut w = trapdoor_world();
        w.set_block_and_metadata_with_notify(at(8, 12, 8), Block::trapdoor, 0);
        assert!(can_stay_at(&w, at(8, 12, 8), Block::trapdoor));

        w.set_block_with_notify(at(8, 11, 8), Block::air);
        assert_eq!(Block::trapdoor, w.get_block(at(8, 12, 8)));

        w.set_block_with_notify(at(8, 12, 9), Block::air);

        assert_eq!(Block::air, w.get_block(at(8, 12, 8)));
        assert_eq!(1, w.dropped.len());
        assert_eq!(block::Id::Block(Block::trapdoor), w.dropped[0].stack.id);
    }

    #[test]
    fn a_block_placed_against_a_face_lands_in_the_cell_beyond_it() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 4, 8, Block::stone);

        let on_top = placement_target(&world_map, at(8, 4, 8), block::Side::Up);
        assert_eq!(5, on_top.pos.y);
        assert_eq!(block::Side::Up, on_top.face);

        let on_side = placement_target(&world_map, at(8, 4, 8), block::Side::East);
        assert_eq!(9, on_side.pos.x);
        assert_eq!(4, on_side.pos.y);
    }

    #[test]
    fn a_block_placed_on_a_snow_layer_takes_the_snows_own_cell() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 4, 8, Block::stone);
        chunk.set_block(8, 5, 8, Block::snow_layer);

        let target = placement_target(&world_map, at(8, 5, 8), block::Side::Up);
        assert_eq!(at(8, 5, 8), target.pos);
        assert_eq!(block::Side::Down, target.face);

        let from_side = placement_target(&world_map, at(8, 5, 8), block::Side::North);
        assert_eq!(5, from_side.pos.y);
        assert_eq!(8, from_side.pos.z);
    }

    #[test]
    fn a_slab_laid_on_a_matching_slab_collapses_the_pair_into_a_double_slab() {
        let mut w = testing::flat_world(12);

        w.set_block_and_metadata_with_notify(at(8, 12, 8), Block::slab, block::slab_wood);
        w.set_block_and_metadata_with_notify(at(8, 13, 8), Block::slab, block::slab_wood);

        assert!(merge_slab_below(&mut w, at(8, 13, 8)));
        assert_eq!(Block::air, w.get_block(at(8, 13, 8)));
        assert_eq!(Block::slab_double, w.get_block(at(8, 12, 8)));
        assert_eq!(block::slab_wood, w.get_block_metadata(at(8, 12, 8)));
    }

    #[test]
    fn slabs_cut_from_different_blocks_stack_instead_of_merging() {
        let mut w = testing::flat_world(12);

        w.set_block_and_metadata_with_notify(at(8, 12, 8), Block::slab, block::slab_stone);
        w.set_block_and_metadata_with_notify(at(8, 13, 8), Block::slab, block::slab_wood);

        assert!(!merge_slab_below(&mut w, at(8, 13, 8)));
        assert_eq!(Block::slab, w.get_block(at(8, 13, 8)));
        assert_eq!(Block::slab, w.get_block(at(8, 12, 8)));
    }

    #[test]
    fn a_slab_merges_only_downwards_and_never_into_a_double_slab() {
        let mut w = testing::flat_world(12);

        w.set_block_and_metadata_with_notify(at(8, 12, 8), Block::slab_double, block::slab_stone);
        w.set_block_and_metadata_with_notify(at(8, 13, 8), Block::slab, block::slab_stone);
        assert!(!merge_slab_below(&mut w, at(8, 13, 8)));

        w.set_block_and_metadata_with_notify(at(8, 14, 8), Block::slab, block::slab_stone);
        assert!(merge_slab_below(&mut w, at(8, 14, 8)));
        assert_eq!(Block::slab_double, w.get_block(at(8, 13, 8)));
        assert_eq!(Block::air, w.get_block(at(8, 14, 8)));
    }

    #[test]
    fn an_empty_bucket_scoops_a_still_source_and_leaves_air_behind() {
        for (id, fill) in [
            (Block::stationary_water, item::Fill::Water),
            (Block::flowing_water, item::Fill::Water),
            (Block::stationary_lava, item::Fill::Lava),
            (Block::flowing_lava, item::Fill::Lava),
        ] {
            let mut w = testing::flat_world(1);
            w.set_block_and_metadata_with_notify(at(8, 2, 8), id, 0);

            let scooped = scoop_liquid(&mut w, at(8, 2, 8));
            assert_eq!(Some(fill), scooped);
            assert_eq!(Block::air, w.get_block(at(8, 2, 8)));
        }
    }

    #[test]
    fn an_empty_bucket_cannot_scoop_flowing_liquid_or_dry_land() {
        let mut w = testing::flat_world(1);

        w.set_block_and_metadata_with_notify(at(8, 2, 8), Block::flowing_water, 1);
        assert_eq!(None, scoop_liquid(&mut w, at(8, 2, 8)));
        assert_eq!(Block::flowing_water, w.get_block(at(8, 2, 8)));

        assert_eq!(None, scoop_liquid(&mut w, at(8, 0, 8)));
        assert_eq!(Block::stone, w.get_block(at(8, 0, 8)));

        assert_eq!(None, scoop_liquid(&mut w, at(8, 5, 8)));
    }

    #[test]
    fn a_full_bucket_pours_a_source_into_air_but_not_into_stone() {
        let mut w = testing::flat_world(1);

        assert!(pour_liquid(&mut w, at(8, 2, 8), item::Fill::Water));
        assert_eq!(Block::flowing_water, w.get_block(at(8, 2, 8)));
        assert_eq!(0, w.get_block_metadata(at(8, 2, 8)));

        assert!(pour_liquid(&mut w, at(8, 3, 8), item::Fill::Lava));
        assert_eq!(Block::flowing_lava, w.get_block(at(8, 3, 8)));

        assert!(!pour_liquid(&mut w, at(8, 0, 8), item::Fill::Water));
        assert_eq!(Block::stone, w.get_block(at(8, 0, 8)));
    }

    #[test]
    fn scooping_and_pouring_return_the_world_to_where_it_started() {
        let mut w = testing::flat_world(1);
        w.set_block_and_metadata_with_notify(at(8, 2, 8), Block::stationary_water, 0);

        let scooped = scoop_liquid(&mut w, at(8, 2, 8)).unwrap();
        assert_eq!(Block::air, w.get_block(at(8, 2, 8)));
        assert!(pour_liquid(&mut w, at(8, 2, 8), scooped));

        assert_eq!(0, w.get_block_metadata(at(8, 2, 8)));
        assert_eq!(
            block::Material::Water,
            w.get_block(at(8, 2, 8)).material()
        );
    }

    #[test]
    fn a_cake_needs_something_solid_under_it_and_falls_off_when_that_goes() {
        let mut w = testing::flat_world(2);

        assert!(can_stay_at(&w, at(8, 2, 8), Block::cake));

        w.set_block_with_notify(at(8, 1, 8), Block::air);
        assert!(!can_stay_at(&w, at(8, 2, 8), Block::cake));

        w.set_block_with_notify(at(8, 1, 8), Block::tall_grass);
        assert!(!can_stay_at(&w, at(8, 2, 8), Block::cake));

        w.set_block_with_notify(at(8, 1, 8), Block::glass);
        assert!(can_stay_at(&w, at(8, 2, 8), Block::cake));
    }

    #[test]
    fn a_bed_needs_two_free_cells_with_solid_ground_under_both() {
        let mut w = testing::flat_world(2);

        assert!(can_place_bed_at(&w, at(8, 2, 8), 0));

        w.set_block_with_notify(at(8, 1, 9), Block::air);
        assert!(!can_place_bed_at(&w, at(8, 2, 8), 0));

        w.set_block_with_notify(at(8, 1, 9), Block::stone);
        w.set_block_with_notify(at(8, 2, 9), Block::stone);
        assert!(!can_place_bed_at(&w, at(8, 2, 8), 0));
        assert!(can_place_bed_at(&w, at(8, 2, 8), 2));
    }

    #[test]
    fn placing_a_bed_lays_both_ends_down_facing_the_same_way() {
        let mut w = testing::flat_world(2);

        assert!(place_bed(&mut w, at(8, 2, 8), 0.0));
        assert_eq!(Block::bed, w.get_block(at(8, 2, 8)));
        assert_eq!(Block::bed, w.get_block(at(8, 2, 9)));

        assert!(!block::bed_is_pillow(w.get_block_metadata(at(8, 2, 8))));
        assert!(block::bed_is_pillow(w.get_block_metadata(at(8, 2, 9))));
        assert_eq!(0, block::bed_facing(w.get_block_metadata(at(8, 2, 9))));
    }

    #[test]
    fn breaking_the_pillow_end_still_leaves_exactly_one_bed_behind() {
        let mut w = testing::flat_world(2);
        assert!(place_bed(&mut w, at(8, 2, 8), 0.0));
        w.dropped.clear();

        w.set_block_with_notify(at(8, 2, 9), Block::air);
        assert_eq!(Block::air, w.get_block(at(8, 2, 8)));

        let mut beds: usize = 0;
        for drop in &w.dropped {
            if drop
                .stack
                .id
                .eql(block::Id::Item(rosebed_block::item::Item::bed))
            {
                beds += 1;
            }
        }
        assert_eq!(1, beds);
    }

    #[test]
    fn a_respawn_spot_is_found_beside_the_bed_on_solid_ground_with_headroom() {
        let mut w = testing::flat_world(2);

        w.set_block_with_notify(at(8, 2, 8), Block::bed);
        w.set_block_metadata_with_notify(at(8, 2, 8), block::bed_pillow_bit);
        w.set_block_with_notify(at(8, 2, 7), Block::bed);

        let spot = bed_respawn_spot(&w, at(8, 2, 8), 0).unwrap();
        assert_eq!(2, spot[1]);
        assert!((spot[0] - 8).abs() <= 1);
        assert_eq!(Block::air, w.get_block(at(spot[0], spot[1], spot[2])));
        assert!(
            w.get_block(at(spot[0], spot[1] - 1, spot[2]))
                .is_opaque_cube()
        );
    }

    #[test]
    fn a_bed_walled_in_on_every_side_offers_no_respawn_spot() {
        let mut w = testing::flat_world(2);

        w.set_block_with_notify(at(8, 2, 8), Block::bed);
        w.set_block_metadata_with_notify(at(8, 2, 8), block::bed_pillow_bit);
        w.set_block_with_notify(at(8, 2, 7), Block::bed);

        for x in 5..=11 {
            for z in 4..=11 {
                if w.get_block(at(x, 2, z)) == Block::bed {
                    continue;
                }
                w.set_block_with_notify(at(x, 2, z), Block::stone);
            }
        }

        assert_eq!(None, bed_respawn_spot(&w, at(8, 2, 8), 0));
    }

    #[test]
    fn a_sign_post_falls_when_the_ground_under_it_goes() {
        let mut w = testing::flat_world(2);
        w.set_block_and_metadata_with_notify(at(8, 2, 8), Block::sign_post, 7);
        w.add_sign(at(8, 2, 8));
        w.dropped.clear();

        w.set_block_with_notify(at(8, 1, 8), Block::air);

        assert_eq!(Block::air, w.get_block(at(8, 2, 8)));
        assert_eq!(1, w.dropped.len());
        assert!(
            w.dropped[0]
                .stack
                .id
                .eql(block::Id::Item(rosebed_block::item::Item::sign))
        );
        assert!(w.sign_at(at(8, 2, 8)).is_none());
    }

    #[test]
    fn a_wall_sign_falls_when_the_wall_behind_it_goes_and_only_then() {
        let mut w = testing::flat_world(2);
        w.set_block_with_notify(at(8, 3, 9), Block::stone);
        w.set_block_and_metadata_with_notify(at(8, 3, 8), Block::wall_sign, 2);
        w.add_sign(at(8, 3, 8));

        w.set_block_with_notify(at(8, 3, 7), Block::air);
        assert_eq!(Block::wall_sign, w.get_block(at(8, 3, 8)));

        w.set_block_with_notify(at(8, 3, 9), Block::air);
        assert_eq!(Block::air, w.get_block(at(8, 3, 8)));
        assert!(w.sign_at(at(8, 3, 8)).is_none());
    }
}
