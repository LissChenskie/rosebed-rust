//! Port of `src/world/gen/decorate.zig`: terrain decoration - vein blobs,
//! ores, clay, trees and surface plants.
//!
//! The world pieces this module needs are still being ported in parallel, so
//! the smallest local shims live at the top of this file, each marked
//! `PORT-STUB` with the real Zig source it stands in for. Everything below
//! them is a faithful port: the same RNG draws in the same order, the same
//! f32/f64 mixing, the same loop bounds and the same block writes as the Zig
//! original.

use std::collections::HashMap;

use rosebed_block::block::{Block, Material};
use rosebed_core::math::util;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use self::biome::Biome;

// ---------------------------------------------------------------------------
// PORT-STUB: local shims for dependencies ported elsewhere
// ---------------------------------------------------------------------------

/// PORT-STUB: stands in for `src/world/gen/biome.zig`.
///
/// Only the enum itself and the variants `decorate.zig` matches on are
/// included, in the Zig enum's declaration order.
pub mod biome {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Biome {
        Tundra,
        Savanna,
        Desert,
        Swampland,
        Taiga,
        Shrubland,
        Forest,
        Plains,
        SeasonalForest,
        Rainforest,
    }
}

/// PORT-STUB: stands in for `src/world/light.zig`.
///
/// Only the two helpers `decorate.zig` calls are included; both are ported
/// faithfully from the Zig source.
pub mod light {
    use super::{Block, World};
    use rosebed_core::world::block_pos::BlockPos;

    pub fn opacity(id: Block) -> u8 {
        match id {
            Block::flowing_water | Block::stationary_water | Block::ice => 3,
            Block::leaves | Block::web => 1,
            Block::flowing_lava | Block::stationary_lava => 255,
            Block::stairs_wood | Block::stairs_cobblestone | Block::slab | Block::farmland => 255,
            _ => {
                if id.is_opaque_cube() {
                    255
                } else {
                    0
                }
            }
        }
    }

    pub fn column_sky_light(world_map: &World, pos: BlockPos) -> i32 {
        let mut value: i32 = 15;
        let mut above: i32 = 127;
        while above > pos.y {
            value -= opacity(world_map.get_block(BlockPos::new(pos.x, above, pos.z))) as i32;
            if value <= 0 {
                return 0;
            }
            above -= 1;
        }
        value
    }
}

// PORT-STUB: stands in for `src/world/Chunk.zig` (and `NibbleArray.zig`).
// Only the block and metadata storage the decoration routines and their tests
// touch is included: the same `(x << 11) | (z << 7) | y` indexing, 16x128x16
// dimensions and air/zero defaults. `u4` metadata is carried as `u8` and
// masked to four bits on write.
pub const WIDTH: usize = 16;
pub const HEIGHT: usize = 128;
pub const VOLUME: usize = WIDTH * HEIGHT * WIDTH;

pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: [Block; VOLUME],
    metadata: [u8; VOLUME],
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [Block::air; VOLUME],
            metadata: [0; VOLUME],
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata[Self::block_index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata[Self::block_index(x, y, z)] = value & 0xF;
    }
}

// PORT-STUB: stands in for `src/world/World.zig`.
//
// Only the chunk map and the block/metadata accessors `decorate.zig` and its
// tests use are included, with the Zig semantics preserved: chunk coordinates
// are floor-divided (negative positions wrap), out-of-range heights and
// missing chunks read as air / metadata 0, and writes outside the world or
// into missing chunks are ignored.
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
}

impl World {
    pub fn new() -> World {
        World {
            chunks: HashMap::new(),
        }
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn floor_mod(value: i32, divisor: i32) -> i32 {
        value.rem_euclid(divisor)
    }

    fn chunk_at(&self, x: i32, z: i32) -> Option<&Chunk> {
        self.chunks
            .get(&(Self::floor_div(x, WIDTH as i32), Self::floor_div(z, WIDTH as i32)))
    }

    fn chunk_at_mut(&mut self, x: i32, z: i32) -> Option<&mut Chunk> {
        self.chunks
            .get_mut(&(Self::floor_div(x, WIDTH as i32), Self::floor_div(z, WIDTH as i32)))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.chunk_at(pos.x, pos.z) else {
            return Block::air;
        };
        chunk.get_block(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.chunk_at_mut(pos.x, pos.z) else {
            return;
        };
        chunk.set_block(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.chunk_at(pos.x, pos.z) else {
            return 0;
        };
        chunk.get_block_metadata(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.chunk_at_mut(pos.x, pos.z) else {
            return;
        };
        chunk.set_block_metadata(
            Self::floor_mod(pos.x, WIDTH as i32) as u32,
            pos.y as u32,
            Self::floor_mod(pos.z, WIDTH as i32) as u32,
            value,
        );
    }
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

// ---------------------------------------------------------------------------
// Vein blobs
// ---------------------------------------------------------------------------

fn try_place_if_matches(
    world_map: &mut World,
    wx: i32,
    wy: i32,
    wz: i32,
    match_id: Block,
    replace_id: Block,
) {
    if world_map.get_block(BlockPos::new(wx, wy, wz)) == match_id {
        world_map.set_block(BlockPos::new(wx, wy, wz), replace_id);
    }
}

pub fn generate_vein_blob(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
    match_id: Block,
    replace_id: Block,
    vein_size: i32,
) {
    let angle = rand.next_float() * std::f32::consts::PI;
    let size_f: f32 = vein_size as f32;

    let x_start: f64 = (pos.x + 8) as f64 + (util::sin(angle) * size_f / 8.0) as f64;
    let x_end: f64 = (pos.x + 8) as f64 - (util::sin(angle) * size_f / 8.0) as f64;
    let z_start: f64 = (pos.z + 8) as f64 + (util::cos(angle) * size_f / 8.0) as f64;
    let z_end: f64 = (pos.z + 8) as f64 - (util::cos(angle) * size_f / 8.0) as f64;
    let y_start: f64 = (pos.y + rand.next_int_bound(3) + 2) as f64;
    let y_end: f64 = (pos.y + rand.next_int_bound(3) + 2) as f64;

    for i in 0..=vein_size {
        let t: f64 = i as f64 / vein_size as f64;
        let cx = x_start + (x_end - x_start) * t;
        let cy = y_start + (y_end - y_start) * t;
        let cz = z_start + (z_end - z_start) * t;

        let step_f: f32 = i as f32;
        let jitter = rand.next_double() * size_f as f64 / 16.0;
        let radius =
            (util::sin(step_f * std::f32::consts::PI / size_f) as f64 + 1.0) * jitter + 1.0;
        let half_radius = radius / 2.0;

        let x0 = util::floor_double(cx - half_radius);
        let y0 = util::floor_double(cy - half_radius);
        let z0 = util::floor_double(cz - half_radius);
        let x1 = util::floor_double(cx + half_radius);
        let y1 = util::floor_double(cy + half_radius);
        let z1 = util::floor_double(cz + half_radius);

        for bx in x0..=x1 {
            let nx = (bx as f64 + 0.5 - cx) / half_radius;
            if nx * nx >= 1.0 {
                continue;
            }
            for by in y0..=y1 {
                let ny = (by as f64 + 0.5 - cy) / half_radius;
                if nx * nx + ny * ny >= 1.0 {
                    continue;
                }
                for bz in z0..=z1 {
                    let nz = (bz as f64 + 0.5 - cz) / half_radius;
                    if nx * nx + ny * ny + nz * nz >= 1.0 {
                        continue;
                    }
                    try_place_if_matches(world_map, bx, by, bz, match_id, replace_id);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Ores and clay
// ---------------------------------------------------------------------------

struct OreVein {
    id: Block,
    size: i32,
    count: i32,
    max_height: i32,
}

const ORE_VEINS: [OreVein; 7] = [
    OreVein { id: Block::dirt, size: 32, count: 20, max_height: 128 },
    OreVein { id: Block::gravel, size: 32, count: 10, max_height: 128 },
    OreVein { id: Block::ore_coal, size: 16, count: 20, max_height: 128 },
    OreVein { id: Block::ore_iron, size: 8, count: 20, max_height: 64 },
    OreVein { id: Block::ore_gold, size: 8, count: 2, max_height: 32 },
    OreVein { id: Block::ore_redstone, size: 7, count: 8, max_height: 16 },
    OreVein { id: Block::ore_diamond, size: 7, count: 1, max_height: 16 },
];

pub fn generate_ore_veins(world_map: &mut World, chunk_x: i32, chunk_z: i32, rand: &mut JavaRandom) {
    let base_x = chunk_x * 16;
    let base_z = chunk_z * 16;

    for vein in ORE_VEINS {
        for _ in 0..vein.count {
            let x = base_x + rand.next_int_bound(16);
            let y = rand.next_int_bound(vein.max_height);
            let z = base_z + rand.next_int_bound(16);
            generate_vein_blob(
                world_map,
                rand,
                BlockPos::new(x, y, z),
                Block::stone,
                vein.id,
                vein.size,
            );
        }
    }

    for _ in 0..1 {
        let x = base_x + rand.next_int_bound(16);
        let y = rand.next_int_bound(16) + rand.next_int_bound(16);
        let z = base_z + rand.next_int_bound(16);
        generate_vein_blob(
            world_map,
            rand,
            BlockPos::new(x, y, z),
            Block::stone,
            Block::ore_lapis,
            6,
        );
    }
}

pub fn generate_clay_patches(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
) {
    let base_x = chunk_x * 16;
    let base_z = chunk_z * 16;

    for _ in 0..10 {
        let x = base_x + rand.next_int_bound(16);
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16);
        if world_map.get_block(BlockPos::new(x, y, z)).material() != Material::Water {
            continue;
        }
        generate_vein_blob(
            world_map,
            rand,
            BlockPos::new(x, y, z),
            Block::sand,
            Block::clay,
            32,
        );
    }
}

pub fn height_value_at(world_map: &World, x: i32, z: i32) -> i32 {
    let mut y: i32 = 127;
    while y > 0 && light::opacity(world_map.get_block(BlockPos::new(x, y - 1, z))) == 0 {
        y -= 1;
    }
    y
}

// ---------------------------------------------------------------------------
// Small trees
// ---------------------------------------------------------------------------

pub fn generate_tree(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x: i32,
    y_in: i32,
    z: i32,
) -> bool {
    generate_tree_variant(world_map, rand, x, y_in, z, 4, 0)
}

pub fn generate_birch_tree(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x: i32,
    y_in: i32,
    z: i32,
) -> bool {
    generate_tree_variant(world_map, rand, x, y_in, z, 5, 2)
}

fn generate_tree_variant(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x: i32,
    y_in: i32,
    z: i32,
    height_base: i32,
    wood_metadata: u8,
) -> bool {
    let trunk_height = rand.next_int_bound(3) + height_base;
    if y_in < 1 || y_in + trunk_height + 1 > 128 {
        return false;
    }

    let mut can_grow = true;
    let mut check_y = y_in;
    while check_y <= y_in + 1 + trunk_height && can_grow {
        let mut margin: i32 = 1;
        if check_y == y_in {
            margin = 0;
        }
        if check_y >= y_in + 1 + trunk_height - 2 {
            margin = 2;
        }

        let mut dx = -margin;
        while dx <= margin && can_grow {
            let mut dz = -margin;
            while dz <= margin && can_grow {
                if check_y < 0 || check_y >= 128 {
                    can_grow = false;
                    dz += 1;
                    continue;
                }
                let id = world_map.get_block(BlockPos::new(x + dx, check_y, z + dz));
                if id != Block::air && id != Block::leaves {
                    can_grow = false;
                }
                dz += 1;
            }
            dx += 1;
        }
        check_y += 1;
    }
    if !can_grow {
        return false;
    }

    if y_in < 1 {
        return false;
    }
    let below = world_map.get_block(BlockPos::new(x, y_in - 1, z));
    if (below != Block::grass && below != Block::dirt) || y_in >= 128 - trunk_height - 1 {
        return false;
    }

    world_map.set_block(BlockPos::new(x, y_in - 1, z), Block::dirt);

    let mut ly = y_in - 3 + trunk_height;
    while ly <= y_in + trunk_height {
        let dy = ly - (y_in + trunk_height);
        let margin = 1 - dy / 2;

        for lx in x - margin..=x + margin {
            let dx = lx - x;
            for lz in z - margin..=z + margin {
                let dz = lz - z;
                if ly < 0 || ly >= 128 {
                    continue;
                }
                if dx.abs() != margin
                    || dz.abs() != margin
                    || (rand.next_int_bound(2) != 0 && dy != 0)
                {
                    if !world_map.get_block(BlockPos::new(lx, ly, lz)).is_opaque_cube() {
                        world_map.set_block(BlockPos::new(lx, ly, lz), Block::leaves);
                        world_map.set_block_metadata(BlockPos::new(lx, ly, lz), wood_metadata);
                    }
                }
            }
        }
        ly += 1;
    }

    let mut trunk_y: i32 = 0;
    while trunk_y < trunk_height {
        let ty = y_in + trunk_y;
        if ty < 0 || ty >= 128 {
            trunk_y += 1;
            continue;
        }
        let id = world_map.get_block(BlockPos::new(x, ty, z));
        if id == Block::air || id == Block::leaves {
            world_map.set_block(BlockPos::new(x, ty, z), Block::log);
            world_map.set_block_metadata(BlockPos::new(x, ty, z), wood_metadata);
        }
        trunk_y += 1;
    }

    true
}

// ---------------------------------------------------------------------------
// Taiga trees
// ---------------------------------------------------------------------------

const TAIGA_WOOD_METADATA: u8 = 1;

fn taiga_space_is_clear(
    world_map: &World,
    pos: BlockPos,
    height: i32,
    bare_height: i32,
    max_radius: i32,
) -> bool {
    if pos.y < 1 || pos.y + height + 1 > 128 {
        return false;
    }

    let mut cy = pos.y;
    while cy <= pos.y + 1 + height {
        if cy < 0 || cy >= 128 {
            return false;
        }
        let radius: i32 = if cy - pos.y < bare_height { 0 } else { max_radius };

        for cx in pos.x - radius..=pos.x + radius {
            for cz in pos.z - radius..=pos.z + radius {
                let id = world_map.get_block(BlockPos::new(cx, cy, cz));
                if id != Block::air && id != Block::leaves {
                    return false;
                }
            }
        }
        cy += 1;
    }
    true
}

fn taiga_ground_is_suitable(world_map: &World, pos: BlockPos, height: i32) -> bool {
    let below = world_map.get_block(pos.offset(0, -1, 0));
    (below == Block::grass || below == Block::dirt) && pos.y < 128 - height - 1
}

fn place_taiga_leaf_layer(world_map: &mut World, pos: BlockPos, radius: i32) {
    for cx in pos.x - radius..=pos.x + radius {
        for cz in pos.z - radius..=pos.z + radius {
            if (cx - pos.x).abs() == radius
                && (cz - pos.z).abs() == radius
                && radius > 0
            {
                continue;
            }
            if world_map
                .get_block(BlockPos::new(cx, pos.y, cz))
                .is_opaque_cube()
            {
                continue;
            }
            world_map.set_block(BlockPos::new(cx, pos.y, cz), Block::leaves);
            world_map.set_block_metadata(
                BlockPos::new(cx, pos.y, cz),
                TAIGA_WOOD_METADATA,
            );
        }
    }
}

fn place_taiga_trunk(world_map: &mut World, pos: BlockPos, height: i32) {
    let mut i: i32 = 0;
    while i < height {
        let id = world_map.get_block(pos.offset(0, i, 0));
        if id != Block::air && id != Block::leaves {
            i += 1;
            continue;
        }
        world_map.set_block(pos.offset(0, i, 0), Block::log);
        world_map.set_block_metadata(pos.offset(0, i, 0), TAIGA_WOOD_METADATA);
        i += 1;
    }
}

pub fn generate_pine_tree(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
) -> bool {
    let height = rand.next_int_bound(5) + 7;
    let bare_height = height - rand.next_int_bound(2) - 3;
    let max_radius = 1 + rand.next_int_bound(height - bare_height + 1);

    if !taiga_space_is_clear(world_map, pos, height, bare_height, max_radius) {
        return false;
    }
    if !taiga_ground_is_suitable(world_map, pos, height) {
        return false;
    }

    world_map.set_block(pos.offset(0, -1, 0), Block::dirt);

    let mut radius: i32 = 0;
    let mut ly = pos.y + height;
    while ly >= pos.y + bare_height {
        place_taiga_leaf_layer(world_map, BlockPos::new(pos.x, ly, pos.z), radius);
        if radius >= 1 && ly == pos.y + bare_height + 1 {
            radius -= 1;
        } else if radius < max_radius {
            radius += 1;
        }
        ly -= 1;
    }

    place_taiga_trunk(world_map, pos, height - 1);
    true
}

pub fn generate_spruce_tree(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
) -> bool {
    let height = rand.next_int_bound(4) + 6;
    let bare_height = 1 + rand.next_int_bound(2);
    let leaf_layers = height - bare_height;
    let max_radius = 2 + rand.next_int_bound(2);

    if !taiga_space_is_clear(world_map, pos, height, bare_height, max_radius) {
        return false;
    }
    if !taiga_ground_is_suitable(world_map, pos, height) {
        return false;
    }

    world_map.set_block(pos.offset(0, -1, 0), Block::dirt);

    let mut radius: i32 = rand.next_int_bound(2);
    let mut radius_limit: i32 = 1;
    let mut radius_after_reset: i32 = 0;

    let mut layer: i32 = 0;
    while layer <= leaf_layers {
        place_taiga_leaf_layer(
            world_map,
            BlockPos::new(pos.x, pos.y + height - layer, pos.z),
            radius,
        );
        if radius >= radius_limit {
            radius = radius_after_reset;
            radius_after_reset = 1;
            radius_limit += 1;
            if radius_limit > max_radius {
                radius_limit = max_radius;
            }
        } else {
            radius += 1;
        }
        layer += 1;
    }

    place_taiga_trunk(world_map, pos, height - rand.next_int_bound(3));
    true
}

// ---------------------------------------------------------------------------
// Big trees
// ---------------------------------------------------------------------------

const BIG_TREE_LEAF_CLUSTER_HEIGHT: i32 = 5;
const BIG_TREE_AXIS_PAIR: [usize; 6] = [2, 0, 0, 1, 2, 1];

fn big_tree_dominant_axis(delta: [i32; 3]) -> usize {
    let mut dominant: usize = 0;
    for axis in 0..3 {
        if delta[axis].abs() > delta[dominant].abs() {
            dominant = axis;
        }
    }
    dominant
}

fn big_tree_line_is_clear(world_map: &World, from: [i32; 3], to: [i32; 3]) -> bool {
    let mut delta: [i32; 3] = [0; 3];
    for axis in 0..3 {
        delta[axis] = to[axis] - from[axis];
    }

    let dominant = big_tree_dominant_axis(delta);
    if delta[dominant] == 0 {
        return true;
    }

    let first = BIG_TREE_AXIS_PAIR[dominant];
    let second = BIG_TREE_AXIS_PAIR[dominant + 3];
    let step: i32 = if delta[dominant] > 0 { 1 } else { -1 };
    let first_slope = delta[first] as f64 / delta[dominant] as f64;
    let second_slope = delta[second] as f64 / delta[dominant] as f64;

    // The Zig original leaves `at` undefined and only writes the dominant
    // axis plus the two paired axes; when x dominates, `at[1]` is read
    // uninitialized (undefined behavior in Zig). Rust requires
    // initialization, so `at` starts as `from`, making the untouched
    // coordinate deterministic.
    let mut at = from;
    let mut i: i32 = 0;
    let end = delta[dominant] + step;
    while i != end {
        at[dominant] = from[dominant] + i;
        at[first] = util::floor_double(from[first] as f64 + i as f64 * first_slope);
        at[second] = util::floor_double(from[second] as f64 + i as f64 * second_slope);
        let id = world_map.get_block(BlockPos::new(at[0], at[1], at[2]));
        if id != Block::air && id != Block::leaves {
            return false;
        }
        i += step;
    }
    true
}

fn big_tree_draw_log_line(world_map: &mut World, from: [i32; 3], to: [i32; 3]) {
    let mut delta: [i32; 3] = [0; 3];
    for axis in 0..3 {
        delta[axis] = to[axis] - from[axis];
    }

    let dominant = big_tree_dominant_axis(delta);
    if delta[dominant] == 0 {
        return;
    }

    let first = BIG_TREE_AXIS_PAIR[dominant];
    let second = BIG_TREE_AXIS_PAIR[dominant + 3];
    let step: i32 = if delta[dominant] > 0 { 1 } else { -1 };
    let first_slope = delta[first] as f64 / delta[dominant] as f64;
    let second_slope = delta[second] as f64 / delta[dominant] as f64;

    // Same uninitialized-element caveat as `big_tree_line_is_clear`.
    let mut at = from;
    let mut i: i32 = 0;
    let end = delta[dominant] + step;
    while i != end {
        at[dominant] = from[dominant] + i;
        at[first] = util::floor_double(from[first] as f64 + i as f64 * first_slope + 0.5);
        at[second] = util::floor_double(from[second] as f64 + i as f64 * second_slope + 0.5);
        world_map.set_block(BlockPos::new(at[0], at[1], at[2]), Block::log);
        i += step;
    }
}

fn big_tree_leaf_disc(world_map: &mut World, center: [i32; 3], radius: f32) {
    let reach: i32 = (radius as f64 + 0.618) as i32;
    for dx in -reach..=reach {
        for dz in -reach..=reach {
            let fdx = dx.abs() as f64 + 0.5;
            let fdz = dz.abs() as f64 + 0.5;
            if (fdx * fdx + fdz * fdz).sqrt() > radius as f64 {
                continue;
            }
            let id = world_map.get_block(BlockPos::new(
                center[0] + dx,
                center[1],
                center[2] + dz,
            ));
            if id != Block::air && id != Block::leaves {
                continue;
            }
            world_map.set_block(
                BlockPos::new(center[0] + dx, center[1], center[2] + dz),
                Block::leaves,
            );
        }
    }
}

fn big_tree_leaf_radius(offset: i32) -> f32 {
    if offset < 0 || offset >= BIG_TREE_LEAF_CLUSTER_HEIGHT {
        return -1.0;
    }
    if offset != 0 && offset != BIG_TREE_LEAF_CLUSTER_HEIGHT - 1 {
        3.0
    } else {
        2.0
    }
}

fn big_tree_layer_size(trunk_size: i32, layer: i32) -> f32 {
    let trunk_size_f: f32 = trunk_size as f32;
    if (layer as f64) < trunk_size_f as f64 * 0.3 {
        return -1.618;
    }

    let half = trunk_size_f / 2.0;
    let offset = half - layer as f32;

    let size: f32;
    if offset == 0.0 {
        size = half;
    } else if offset.abs() >= half {
        size = 0.0;
    } else {
        let h = (half as f64).abs();
        let o = (offset as f64).abs();
        size = (h * h - o * o).sqrt() as f32;
    }
    size * 0.5
}

pub fn generate_big_tree(
    world_map: &mut World,
    world_rand: &mut JavaRandom,
    x: i32,
    y_in: i32,
    z: i32,
) -> bool {
    let mut rand = JavaRandom::new(world_rand.next_long());
    let base = [x, y_in, z];

    let mut trunk_size: i32 = 5 + rand.next_int_bound(12);

    let below = world_map.get_block(BlockPos::new(x, y_in - 1, z));
    if below != Block::grass && below != Block::dirt {
        return false;
    }

    let mut probed: i32 = 0;
    while probed < trunk_size {
        let id = world_map.get_block(BlockPos::new(x, y_in + probed, z));
        if id == Block::air || id == Block::leaves {
            probed += 1;
            continue;
        }
        if probed < 6 {
            return false;
        }
        trunk_size = probed;
        break;
    }

    let crown_height: i32 =
        util::floor_double(trunk_size as f64 * 0.618).min(trunk_size - 1);
    let trunk_top = base[1] + crown_height;

    let quarter = trunk_size as f64 / 13.0;
    let branches_per_layer_f = 1.382 + quarter * quarter;
    let branches_per_layer: i32 = 1.max(branches_per_layer_f as i32);

    #[derive(Clone, Copy)]
    struct Cluster {
        x: i32,
        y: i32,
        z: i32,
        base_y: i32,
    }
    let mut clusters: [Cluster; 128] = [Cluster { x: 0, y: 0, z: 0, base_y: 0 }; 128];

    let mut cluster_y = base[1] + trunk_size - BIG_TREE_LEAF_CLUSTER_HEIGHT;
    let mut layer = cluster_y - base[1];
    clusters[0] = Cluster { x: base[0], y: cluster_y, z: base[2], base_y: trunk_top };
    let mut cluster_count: usize = 1;
    cluster_y -= 1;

    while layer >= 0 {
        let layer_size = big_tree_layer_size(trunk_size, layer);
        if layer_size < 0.0 {
            cluster_y -= 1;
            layer -= 1;
            continue;
        }

        let mut i: i32 = 0;
        while i < branches_per_layer {
            i += 1;

            let reach = layer_size as f64 * (rand.next_float() as f64 + 0.328);
            let angle = rand.next_float() as f64 * 2.0 * 3.14159;
            let tip = [
                util::floor_double(reach * angle.sin() + base[0] as f64 + 0.5),
                cluster_y,
                util::floor_double(reach * angle.cos() + base[2] as f64 + 0.5),
            ];
            if !big_tree_line_is_clear(
                world_map,
                tip,
                [tip[0], tip[1] + BIG_TREE_LEAF_CLUSTER_HEIGHT, tip[2]],
            ) {
                continue;
            }

            let spread_x = (base[0] - tip[0]).abs() as f64;
            let spread_z = (base[2] - tip[2]).abs() as f64;
            let spread = (spread_x * spread_x + spread_z * spread_z).sqrt();
            let tip_y_f = tip[1] as f64;
            let drop = spread * 0.381;
            let branch_base_y: i32 = if tip_y_f - drop > trunk_top as f64 {
                trunk_top
            } else {
                (tip_y_f - drop) as i32
            };

            if !big_tree_line_is_clear(
                world_map,
                [base[0], branch_base_y, base[2]],
                tip,
            ) {
                continue;
            }

            if cluster_count >= clusters.len() {
                break;
            }
            clusters[cluster_count] = Cluster {
                x: tip[0],
                y: tip[1],
                z: tip[2],
                base_y: branch_base_y,
            };
            cluster_count += 1;
        }

        cluster_y -= 1;
        layer -= 1;
    }

    for c in clusters[0..cluster_count].iter().copied() {
        for offset in 0..BIG_TREE_LEAF_CLUSTER_HEIGHT {
            big_tree_leaf_disc(
                world_map,
                [c.x, c.y + offset, c.z],
                big_tree_leaf_radius(offset),
            );
        }
    }

    big_tree_draw_log_line(world_map, base, [base[0], trunk_top, base[2]]);

    for c in clusters[0..cluster_count].iter().copied() {
        if ((c.base_y - base[1]) as f64) < trunk_size as f64 * 0.2 {
            continue;
        }
        big_tree_draw_log_line(
            world_map,
            [base[0], c.base_y, base[2]],
            [c.x, c.y, c.z],
        );
    }

    true
}

// ---------------------------------------------------------------------------
// Tree placement
// ---------------------------------------------------------------------------

pub fn tree_count_for(
    rand: &mut JavaRandom,
    density_noise: f64,
    surface_biome: Biome,
) -> i32 {
    let from_noise: i32 = ((density_noise / 8.0 + rand.next_double() * 4.0 + 4.0) / 3.0) as i32;

    let mut count: i32 = 0;
    if rand.next_int_bound(10) == 0 {
        count += 1;
    }

    count
        + match surface_biome {
            Biome::Forest | Biome::Rainforest | Biome::Taiga => from_noise + 5,
            Biome::SeasonalForest => from_noise + 2,
            Biome::Desert | Biome::Tundra | Biome::Plains => -20,
            _ => 0,
        }
}

fn grow_random_tree(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
    surface_biome: Biome,
) {
    match surface_biome {
        Biome::Forest => {
            if rand.next_int_bound(5) == 0 {
                let _ = generate_birch_tree(world_map, rand, pos.x, pos.y, pos.z);
            } else if rand.next_int_bound(3) == 0 {
                let _ = generate_big_tree(world_map, rand, pos.x, pos.y, pos.z);
            } else {
                let _ = generate_tree(world_map, rand, pos.x, pos.y, pos.z);
            }
        }
        Biome::Taiga => {
            if rand.next_int_bound(3) == 0 {
                let _ = generate_pine_tree(world_map, rand, pos);
            } else {
                let _ = generate_spruce_tree(world_map, rand, pos);
            }
        }
        Biome::Rainforest => {
            if rand.next_int_bound(3) == 0 {
                let _ = generate_big_tree(world_map, rand, pos.x, pos.y, pos.z);
            } else {
                let _ = generate_tree(world_map, rand, pos.x, pos.y, pos.z);
            }
        }
        _ => {
            if rand.next_int_bound(10) == 0 {
                let _ = generate_big_tree(world_map, rand, pos.x, pos.y, pos.z);
            } else {
                let _ = generate_tree(world_map, rand, pos.x, pos.y, pos.z);
            }
        }
    }
}

pub fn generate_trees(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
    surface_biome: Biome,
    count: i32,
) {
    let base_x = chunk_x * 16;
    let base_z = chunk_z * 16;

    for _ in 0..count {
        let x = base_x + rand.next_int_bound(16) + 8;
        let z = base_z + rand.next_int_bound(16) + 8;
        let y = height_value_at(world_map, x, z);
        grow_random_tree(world_map, rand, BlockPos::new(x, y, z), surface_biome);
    }
}

// ---------------------------------------------------------------------------
// Surface plants
// ---------------------------------------------------------------------------

fn descend_to_anchor(world_map: &World, x: i32, y_in: i32, z: i32) -> i32 {
    let mut y = y_in;
    while y > 0 {
        let id = world_map.get_block(BlockPos::new(x, y, z));
        if id != Block::air && id != Block::leaves {
            break;
        }
        y -= 1;
    }
    y
}

fn can_plant_stay_on(below: Block) -> bool {
    below == Block::grass || below == Block::dirt
}

fn flower_can_stay_at(world_map: &World, pos: BlockPos) -> bool {
    if light::column_sky_light(world_map, pos) < 8 {
        return false;
    }
    can_plant_stay_on(world_map.get_block(pos.offset(0, -1, 0)))
}

fn dead_bush_can_stay_at(world_map: &World, pos: BlockPos) -> bool {
    if light::column_sky_light(world_map, pos) < 8 {
        return false;
    }
    world_map.get_block(pos.offset(0, -1, 0)) == Block::sand
}

pub fn mushroom_can_stay_at(world_map: &World, pos: BlockPos) -> bool {
    if light::column_sky_light(world_map, pos) >= 13 {
        return false;
    }
    world_map
        .get_block(pos.offset(0, -1, 0))
        .is_opaque()
}

pub fn generate_tall_grass_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x: i32,
    y_in: i32,
    z: i32,
    metadata: u8,
) {
    let y = descend_to_anchor(world_map, x, y_in, z);
    for _ in 0..128 {
        let wx = x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if wy < 1 || wy >= 128 {
            continue;
        }
        if world_map.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }
        if !flower_can_stay_at(world_map, BlockPos::new(wx, wy, wz)) {
            continue;
        }
        world_map.set_block(BlockPos::new(wx, wy, wz), Block::tall_grass);
        world_map.set_block_metadata(BlockPos::new(wx, wy, wz), metadata);
    }
}

pub fn generate_dead_bush_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    x: i32,
    y_in: i32,
    z: i32,
) {
    let y = descend_to_anchor(world_map, x, y_in, z);
    for _ in 0..4 {
        let wx = x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if wy < 1 || wy >= 128 {
            continue;
        }
        if world_map.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }
        if !dead_bush_can_stay_at(world_map, BlockPos::new(wx, wy, wz)) {
            continue;
        }
        world_map.set_block(BlockPos::new(wx, wy, wz), Block::dead_bush);
    }
}

pub fn generate_flower_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
    flower_id: Block,
    stay_check: fn(&World, BlockPos) -> bool,
) {
    for _ in 0..64 {
        let wx = pos.x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = pos.y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = pos.z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if wy < 1 || wy >= 128 {
            continue;
        }
        if world_map.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }
        if !stay_check(world_map, BlockPos::new(wx, wy, wz)) {
            continue;
        }
        world_map.set_block(BlockPos::new(wx, wy, wz), flower_id);
    }
}

pub fn generate_pumpkin_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
) {
    for _ in 0..64 {
        let wx = pos.x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = pos.y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = pos.z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if wy < 1 || wy >= 128 {
            continue;
        }
        if world_map.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }
        let below = world_map.get_block(BlockPos::new(wx, wy - 1, wz));
        if below != Block::grass {
            continue;
        }
        world_map.set_block(BlockPos::new(wx, wy, wz), Block::pumpkin);
        world_map.set_block_metadata(
            BlockPos::new(wx, wy, wz),
            rand.next_int_bound(4) as u8,
        );
    }
}

fn cactus_can_stay(world_map: &World, pos: BlockPos) -> bool {
    if world_map.get_block(pos.offset(-1, 0, 0)).is_solid() {
        return false;
    }
    if world_map.get_block(pos.offset(1, 0, 0)).is_solid() {
        return false;
    }
    if world_map.get_block(pos.offset(0, 0, -1)).is_solid() {
        return false;
    }
    if world_map.get_block(pos.offset(0, 0, 1)).is_solid() {
        return false;
    }

    let below = world_map.get_block(pos.offset(0, -1, 0));
    below == Block::cactus || below == Block::sand
}

pub fn generate_cactus_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
) {
    for _ in 0..10 {
        let wx = pos.x + rand.next_int_bound(8) - rand.next_int_bound(8);
        let wy = pos.y + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = pos.z + rand.next_int_bound(8) - rand.next_int_bound(8);
        if world_map.get_block(BlockPos::new(wx, wy, wz)) != Block::air {
            continue;
        }

        let inner = rand.next_int_bound(3) + 1;
        let height = 1 + rand.next_int_bound(inner);
        let mut k: i32 = 0;
        while k < height {
            if !cactus_can_stay(world_map, BlockPos::new(wx, wy + k, wz)) {
                k += 1;
                continue;
            }
            world_map.set_block(BlockPos::new(wx, wy + k, wz), Block::cactus);
            k += 1;
        }
    }
}

fn has_adjacent_water(world_map: &World, pos: BlockPos) -> bool {
    world_map.get_block(pos.offset(-1, 0, 0)).material() == Material::Water
        || world_map.get_block(pos.offset(1, 0, 0)).material() == Material::Water
        || world_map.get_block(pos.offset(0, 0, -1)).material() == Material::Water
        || world_map.get_block(pos.offset(0, 0, 1)).material() == Material::Water
}

fn reed_can_stay_at(world_map: &World, pos: BlockPos) -> bool {
    let below = world_map.get_block(pos.offset(0, -1, 0));
    if below == Block::reed {
        return true;
    }
    if below != Block::grass && below != Block::dirt {
        return false;
    }
    has_adjacent_water(world_map, pos.offset(0, -1, 0))
}

pub fn generate_reed_patch(
    world_map: &mut World,
    rand: &mut JavaRandom,
    pos: BlockPos,
) {
    for _ in 0..20 {
        let wx = pos.x + rand.next_int_bound(4) - rand.next_int_bound(4);
        let wz = pos.z + rand.next_int_bound(4) - rand.next_int_bound(4);
        if world_map.get_block(BlockPos::new(wx, pos.y, wz)) != Block::air {
            continue;
        }
        if !has_adjacent_water(world_map, BlockPos::new(wx, pos.y - 1, wz)) {
            continue;
        }

        let inner = rand.next_int_bound(3) + 1;
        let height = 2 + rand.next_int_bound(inner);
        let mut k: i32 = 0;
        while k < height {
            if !reed_can_stay_at(world_map, BlockPos::new(wx, pos.y + k, wz)) {
                k += 1;
                continue;
            }
            world_map.set_block(BlockPos::new(wx, pos.y + k, wz), Block::reed);
            k += 1;
        }
    }
}

fn dandelion_count_for(surface_biome: Biome) -> i32 {
    match surface_biome {
        Biome::Forest => 2,
        Biome::SeasonalForest => 4,
        Biome::Taiga => 2,
        Biome::Plains => 3,
        _ => 0,
    }
}

fn tall_grass_count_for(surface_biome: Biome) -> i32 {
    match surface_biome {
        Biome::Forest => 2,
        Biome::Rainforest | Biome::Plains => 10,
        Biome::SeasonalForest => 2,
        Biome::Taiga => 1,
        _ => 0,
    }
}

pub fn generate_surface_plants(
    world_map: &mut World,
    chunk_x: i32,
    chunk_z: i32,
    rand: &mut JavaRandom,
    surface_biome: Biome,
) {
    let base_x = chunk_x * 16;
    let base_z = chunk_z * 16;

    let dandelion_count = dandelion_count_for(surface_biome);
    for _ in 0..dandelion_count {
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_flower_patch(
            world_map,
            rand,
            BlockPos::new(x, y, z),
            Block::dandelion,
            flower_can_stay_at,
        );
    }

    let grass_count = tall_grass_count_for(surface_biome);
    for _ in 0..grass_count {
        let is_fern = surface_biome == Biome::Rainforest && rand.next_int_bound(3) != 0;
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_tall_grass_patch(world_map, rand, x, y, z, if is_fern { 2 } else { 1 });
    }

    if surface_biome == Biome::Desert {
        for _ in 0..2 {
            let x = base_x + rand.next_int_bound(16) + 8;
            let y = rand.next_int_bound(128);
            let z = base_z + rand.next_int_bound(16) + 8;
            generate_dead_bush_patch(world_map, rand, x, y, z);
        }
    }

    if rand.next_int_bound(2) == 0 {
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_flower_patch(
            world_map,
            rand,
            BlockPos::new(x, y, z),
            Block::rose,
            flower_can_stay_at,
        );
    }

    if rand.next_int_bound(4) == 0 {
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_flower_patch(
            world_map,
            rand,
            BlockPos::new(x, y, z),
            Block::mushroom_brown,
            mushroom_can_stay_at,
        );
    }

    if rand.next_int_bound(8) == 0 {
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_flower_patch(
            world_map,
            rand,
            BlockPos::new(x, y, z),
            Block::mushroom_red,
            mushroom_can_stay_at,
        );
    }

    for _ in 0..10 {
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_reed_patch(world_map, rand, BlockPos::new(x, y, z));
    }

    if rand.next_int_bound(32) == 0 {
        let x = base_x + rand.next_int_bound(16) + 8;
        let y = rand.next_int_bound(128);
        let z = base_z + rand.next_int_bound(16) + 8;
        generate_pumpkin_patch(world_map, rand, BlockPos::new(x, y, z));
    }

    if surface_biome == Biome::Desert {
        for _ in 0..10 {
            let x = base_x + rand.next_int_bound(16) + 8;
            let y = rand.next_int_bound(128);
            let z = base_z + rand.next_int_bound(16) + 8;
            generate_cactus_patch(world_map, rand, BlockPos::new(x, y, z));
        }
    }
}

// ---------------------------------------------------------------------------
// Tests (carried over from decorate.zig)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn filled_world(chunk_count: i32, fill: fn(&mut Chunk)) -> World {
        let mut w = World::new();
        let mut chunk_x: i32 = 0;
        while chunk_x < chunk_count {
            let mut chunk_z: i32 = 0;
            while chunk_z < chunk_count {
                fill(w.create_chunk(chunk_x, chunk_z));
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        w
    }

    fn fill_water_and_sand(chunk: &mut Chunk) {
        for x in 0..16 {
            for z in 0..16 {
                let mut y: u32 = 0;
                while y < 128 {
                    let id: Block = if y % 2 == 0 { Block::stationary_water } else { Block::sand };
                    chunk.set_block(x, y, z, id);
                    y += 1;
                }
            }
        }
    }

    #[test]
    fn clay_patches_replace_sand_only_where_the_origin_is_underwater() {
        let mut w = filled_world(1, fill_water_and_sand);

        let mut rand = JavaRandom::new(7);
        generate_clay_patches(&mut w, 0, 0, &mut rand);

        let mut found_clay = false;
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..128 {
                    if w.get_block(BlockPos::new(x, y, z)) == Block::clay {
                        found_clay = true;
                    }
                }
            }
        }
        assert!(found_clay);
    }

    fn fill_sand_at_sixty(chunk: &mut Chunk) {
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 60, z, Block::sand);
            }
        }
    }

    #[test]
    fn clay_patches_do_nothing_without_water_at_the_origin() {
        let mut w = filled_world(1, fill_sand_at_sixty);

        let mut rand = JavaRandom::new(7);
        generate_clay_patches(&mut w, 0, 0, &mut rand);

        for x in 0..16 {
            for z in 0..16 {
                assert!(w.get_block(BlockPos::new(x, 60, z)) != Block::clay);
            }
        }
    }

    fn fill_stone_to_sixty_four(chunk: &mut Chunk) {
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..64 {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
    }

    #[test]
    fn ore_veins_can_replace_stone_underground() {
        let mut w = filled_world(1, fill_stone_to_sixty_four);

        let mut rand = JavaRandom::new(42);
        generate_ore_veins(&mut w, 0, 0, &mut rand);

        let mut found_ore = false;
        for x in 0..16 {
            for z in 0..16 {
                for y in 0..64 {
                    let id = w.get_block(BlockPos::new(x, y, z));
                    if id == Block::ore_coal
                        || id == Block::ore_iron
                        || id == Block::dirt
                        || id == Block::gravel
                    {
                        found_ore = true;
                    }
                }
            }
        }
        assert!(found_ore);
    }

    #[test]
    fn an_ore_vein_rolled_near_the_edge_spills_into_the_neighbor_chunk() {
        let mut w = filled_world(2, fill_stone_to_sixty_four);

        let mut rand = JavaRandom::new(3);
        generate_vein_blob(
            &mut w,
            &mut rand,
            BlockPos::new(14, 32, 8),
            Block::stone,
            Block::ore_coal,
            32,
        );

        let mut found_across = false;
        for x in 16..32 {
            for z in 0..16 {
                for y in 0..64 {
                    if w.get_block(BlockPos::new(x, y, z)) == Block::ore_coal {
                        found_across = true;
                    }
                }
            }
        }
        assert!(found_across);
    }

    fn test_world_with_floor() -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 0, z, Block::grass);
            }
        }
        w
    }

    #[test]
    fn taiga_pines_and_spruces_grow_with_spruce_wood_metadata() {
        for pine in [true, false] {
            let mut w = test_world_with_floor();

            let mut rand = JavaRandom::new(3);
            let grew = if pine {
                generate_pine_tree(&mut w, &mut rand, BlockPos::new(8, 1, 8))
            } else {
                generate_spruce_tree(&mut w, &mut rand, BlockPos::new(8, 1, 8))
            };
            assert!(grew);

            assert_eq!(Block::log, w.get_block(BlockPos::new(8, 1, 8)));
            assert_eq!(
                TAIGA_WOOD_METADATA,
                w.get_block_metadata(BlockPos::new(8, 1, 8))
            );

            let mut leaves: usize = 0;
            for x in 0..16 {
                for y in 1..30 {
                    for z in 0..16 {
                        if w.get_block(BlockPos::new(x, y, z)) != Block::leaves {
                            continue;
                        }
                        leaves += 1;
                        assert_eq!(
                            TAIGA_WOOD_METADATA,
                            w.get_block_metadata(BlockPos::new(x, y, z))
                        );
                    }
                }
            }
            assert!(leaves > 0);
        }
    }

    #[test]
    fn a_tree_does_not_grow_without_clear_space_above() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::grass);
        chunk.set_block(8, 3, 8, Block::stone);

        let mut rand = JavaRandom::new(1);
        let grew = generate_tree(&mut w, &mut rand, 8, 1, 8);
        assert!(!grew);
    }

    #[test]
    fn a_big_tree_grows_a_taller_trunk_with_leaf_clusters() {
        let mut w = test_world_with_floor();

        let mut rand = JavaRandom::new(1);
        let grew = generate_big_tree(&mut w, &mut rand, 8, 1, 8);
        assert!(grew);

        let mut logs: usize = 0;
        let mut leaves: usize = 0;
        for x in 0..16 {
            for y in 1..40 {
                for z in 0..16 {
                    let id = w.get_block(BlockPos::new(x, y, z));
                    if id == Block::log {
                        logs += 1;
                    }
                    if id == Block::leaves {
                        leaves += 1;
                    }
                }
            }
        }
        assert!(logs > 0);
        assert!(leaves > 0);
    }

    #[test]
    fn a_big_tree_refuses_to_grow_with_an_obstruction_right_above_its_base() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::grass);
        chunk.set_block(8, 3, 8, Block::stone);

        let mut rand = JavaRandom::new(1);
        let grew = generate_big_tree(&mut w, &mut rand, 8, 1, 8);
        assert!(!grew);
    }

    #[test]
    fn a_big_tree_refuses_to_grow_on_anything_but_grass_or_dirt() {
        for ground in [Block::sand, Block::stone, Block::stationary_water] {
            let mut w = World::new();
            let chunk = w.create_chunk(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set_block(x, 0, z, ground);
                }
            }

            let mut rand = JavaRandom::new(1);
            assert!(!generate_big_tree(&mut w, &mut rand, 8, 1, 8));
        }
    }

    #[test]
    fn a_big_trees_trunk_runs_unbroken_from_the_ground_to_its_topmost_leaf_cluster() {
        let mut seed: i64 = 1;
        while seed <= 40 {
            let mut w = test_world_with_floor();

            let mut rand = JavaRandom::new(seed);
            assert!(generate_big_tree(&mut w, &mut rand, 8, 1, 8));

            let mut highest_leaf: i32 = 0;
            let mut y: i32 = 1;
            while y < 128 {
                let mut x: i32 = 0;
                while x < 16 {
                    let mut z: i32 = 0;
                    while z < 16 {
                        if w.get_block(BlockPos::new(x, y, z)) == Block::leaves {
                            highest_leaf = y;
                        }
                        z += 1;
                    }
                    x += 1;
                }
                y += 1;
            }

            let trunk_size = highest_leaf - 1 + 1;
            let crown_height = util::floor_double(trunk_size as f64 * 0.618);
            let trunk_top =
                1 + crown_height.max(trunk_size - BIG_TREE_LEAF_CLUSTER_HEIGHT);

            let mut y: i32 = 1;
            while y <= trunk_top {
                assert_eq!(Block::log, w.get_block(BlockPos::new(8, y, 8)));
                y += 1;
            }
            assert!(w.get_block(BlockPos::new(8, trunk_top + 1, 8)) != Block::log);

            seed += 1;
        }
    }

    fn flat_grass_world() -> World {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 10, z, Block::grass);
            }
        }
        w
    }

    #[test]
    fn the_height_value_ignores_blocks_that_do_not_block_light_like_the_originals_heightmap() {
        let mut w = flat_grass_world();

        assert_eq!(11, height_value_at(&w, 8, 8));

        w.set_block(BlockPos::new(8, 11, 8), Block::tall_grass);
        assert_eq!(11, height_value_at(&w, 8, 8));

        w.set_block(BlockPos::new(8, 11, 8), Block::dandelion);
        assert_eq!(11, height_value_at(&w, 8, 8));

        w.set_block(BlockPos::new(8, 11, 8), Block::stone);
        assert_eq!(12, height_value_at(&w, 8, 8));
    }

    #[test]
    fn generate_trees_places_trees_in_a_forest_biome_and_none_in_desert() {
        let mut forest_w = World::new();
        {
            let forest_chunk = forest_w.create_chunk(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    forest_chunk.set_block(x, 0, z, Block::grass);
                }
            }
        }
        let mut forest_rand = JavaRandom::new(1);
        let forest_count = tree_count_for(&mut forest_rand, 0.0, Biome::Forest);
        assert!(forest_count > 0);
        generate_trees(&mut forest_w, 0, 0, &mut forest_rand, Biome::Forest, forest_count);

        let mut forest_logs: usize = 0;
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    if forest_w.get_block(BlockPos::new(x, y, z)) == Block::log {
                        forest_logs += 1;
                    }
                }
            }
        }
        assert!(forest_logs > 0);

        let mut desert_w = World::new();
        {
            let desert_chunk = desert_w.create_chunk(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    desert_chunk.set_block(x, 0, z, Block::sand);
                }
            }
        }
        let mut desert_rand = JavaRandom::new(1);
        let desert_count = tree_count_for(&mut desert_rand, 0.0, Biome::Desert);
        assert!(desert_count <= 0);
        generate_trees(&mut desert_w, 0, 0, &mut desert_rand, Biome::Desert, desert_count);

        let mut desert_logs: usize = 0;
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    if desert_w.get_block(BlockPos::new(x, y, z)) == Block::log {
                        desert_logs += 1;
                    }
                }
            }
        }
        assert_eq!(0, desert_logs);
    }

    #[test]
    fn a_tree_whose_rolled_position_spills_into_the_neighbor_chunk_still_grows_there() {
        let mut w = World::new();
        {
            let a = w.create_chunk(0, 0);
            for x in 0..16 {
                for z in 0..16 {
                    a.set_block(x, 0, z, Block::grass);
                }
            }
        }
        {
            let b = w.create_chunk(1, 0);
            for x in 0..16 {
                for z in 0..16 {
                    b.set_block(x, 0, z, Block::grass);
                }
            }
        }

        let mut rand = JavaRandom::new(1);
        let grew = generate_tree(&mut w, &mut rand, 20, 1, 8);
        assert!(grew);
        assert_eq!(Block::log, w.get_block(BlockPos::new(20, 1, 8)));
    }

    #[test]
    fn tall_grass_patches_place_blades_on_grass_with_air_above() {
        let mut w = flat_grass_world();
        let mut rand = JavaRandom::new(1);
        generate_tall_grass_patch(&mut w, &mut rand, 8, 20, 8, 1);

        let mut found = false;
        for x in 0..16 {
            for z in 0..16 {
                if w.get_block(BlockPos::new(x, 11, z)) == Block::tall_grass {
                    found = true;
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn dead_bush_only_takes_root_on_sand() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 10, z, Block::sand);
            }
        }
        let mut rand = JavaRandom::new(1);
        generate_dead_bush_patch(&mut w, &mut rand, 8, 20, 8);

        let mut found = false;
        for x in 0..16 {
            for z in 0..16 {
                if w.get_block(BlockPos::new(x, 11, z)) == Block::dead_bush {
                    found = true;
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn dead_bush_does_not_take_root_on_grass() {
        let mut w = flat_grass_world();
        let mut rand = JavaRandom::new(1);
        generate_dead_bush_patch(&mut w, &mut rand, 8, 20, 8);

        for x in 0..16 {
            for z in 0..16 {
                assert!(w.get_block(BlockPos::new(x, 11, z)) != Block::dead_bush);
            }
        }
    }

    #[test]
    fn surface_plants_place_dandelions_in_plains_but_not_in_the_ocean() {
        let mut w = flat_grass_world();
        let mut rand = JavaRandom::new(1);
        generate_surface_plants(&mut w, 0, 0, &mut rand, Biome::Plains);

        let mut found_flower_or_grass = false;
        for x in 0..16 {
            for z in 0..16 {
                let id = w.get_block(BlockPos::new(x, 11, z));
                if id == Block::dandelion || id == Block::tall_grass || id == Block::rose {
                    found_flower_or_grass = true;
                }
            }
        }
        assert!(found_flower_or_grass);
    }

    #[test]
    fn mushrooms_can_stay_on_any_opaque_block_but_only_away_from_full_daylight() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 10, z, Block::stone);
                chunk.set_block(x, 14, z, Block::stone);
            }
        }
        let mut rand = JavaRandom::new(1);
        generate_flower_patch(
            &mut w,
            &mut rand,
            BlockPos::new(8, 11, 8),
            Block::mushroom_brown,
            mushroom_can_stay_at,
        );

        let mut found = false;
        for x in 0..16 {
            for z in 0..16 {
                if w.get_block(BlockPos::new(x, 11, z)) == Block::mushroom_brown {
                    found = true;
                }
            }
        }
        assert!(found);

        let mut uncovered = World::new();
        let open_chunk = uncovered.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                open_chunk.set_block(x, 10, z, Block::stone);
            }
        }
        let mut open_rand = JavaRandom::new(1);
        generate_flower_patch(
            &mut uncovered,
            &mut open_rand,
            BlockPos::new(8, 11, 8),
            Block::mushroom_brown,
            mushroom_can_stay_at,
        );

        for x in 0..16 {
            for z in 0..16 {
                assert!(uncovered.get_block(BlockPos::new(x, 11, z)) != Block::mushroom_brown);
            }
        }
    }

    #[test]
    fn reeds_only_take_root_on_grass_adjacent_to_water() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                let id: Block = if x % 2 == 0 {
                    Block::stationary_water
                } else {
                    Block::grass
                };
                chunk.set_block(x, 10, z, id);
            }
        }

        let mut rand = JavaRandom::new(1);
        generate_reed_patch(&mut w, &mut rand, BlockPos::new(8, 11, 8));

        let mut found = false;
        for x in 0..16 {
            for z in 0..16 {
                if w.get_block(BlockPos::new(x, 11, z)) == Block::reed {
                    found = true;
                }
            }
        }
        assert!(found);
    }

    #[test]
    fn reeds_do_not_take_root_on_grass_away_from_water() {
        let mut w = flat_grass_world();
        let mut rand = JavaRandom::new(1);
        generate_reed_patch(&mut w, &mut rand, BlockPos::new(8, 11, 8));

        for x in 0..16 {
            for z in 0..16 {
                assert!(w.get_block(BlockPos::new(x, 11, z)) != Block::reed);
            }
        }
    }

    #[test]
    fn cactus_grows_on_sand_in_stacks_of_at_most_three() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 10, z, Block::sand);
            }
        }

        let mut rand = JavaRandom::new(5);
        generate_cactus_patch(&mut w, &mut rand, BlockPos::new(8, 11, 8));

        let mut tallest: usize = 0;
        for x in 0..16 {
            for z in 0..16 {
                let mut height: usize = 0;
                for y in 11..16 {
                    if w.get_block(BlockPos::new(x, y, z)) != Block::cactus {
                        break;
                    }
                    height += 1;
                }
                tallest = tallest.max(height);
            }
        }
        assert!(tallest > 0);
        assert!(tallest <= 3);
    }

    #[test]
    fn cactus_refuses_to_grow_beside_a_solid_block() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 10, z, Block::sand);
                chunk.set_block(x, 11, z, Block::stone);
            }
        }
        chunk.set_block(8, 11, 8, Block::air);

        let mut rand = JavaRandom::new(5);
        generate_cactus_patch(&mut w, &mut rand, BlockPos::new(8, 11, 8));

        for x in 0..16 {
            for z in 0..16 {
                assert!(w.get_block(BlockPos::new(x, 11, z)) != Block::cactus);
            }
        }
    }

    #[test]
    fn pumpkins_only_take_root_on_grass_and_store_a_random_facing() {
        let mut w = flat_grass_world();
        let mut rand = JavaRandom::new(1);
        generate_pumpkin_patch(&mut w, &mut rand, BlockPos::new(8, 11, 8));

        let mut found = false;
        for x in 0..16 {
            for z in 0..16 {
                if w.get_block(BlockPos::new(x, 11, z)) == Block::pumpkin {
                    found = true;
                    assert!(w.get_block_metadata(BlockPos::new(x, 11, z)) < 4);
                }
            }
        }
        assert!(found);
    }
}
