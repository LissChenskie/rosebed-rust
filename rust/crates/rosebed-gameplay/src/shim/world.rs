// PORT-STUB: the `World` below is the minimal world `explosion.zig` and
// `interact.zig` use.
//!
//! The surrounding types are the real workspace ports: `Block`/`Side`/`Bounds`
//! come from `rosebed-block`, `Item`/`Fill`/`MinecartKind` from `rosebed-item`
//! and `Chunk` from `rosebed-chunk`. `Id`/`Stack` are the `block.zig` pair
//! rebuilt over the real item registry, because `rosebed-block`'s own copy is
//! bound to its stub item module.
//! `rosebed-world::world::World` is also a full port, but it cannot be built
//! in this workspace (its `rosebed-light` -> `rosebed-terrain` chain does not
//! compile), and it is typed over `rosebed-world`'s own stack shim and
//! tile-entity family while the entity / level / player crates this crate talks
//! to are typed over their own shim families; the small chunk map here keeps
//! exactly the surface the two ported files use. The helper modules
//! (`block_update`, `jukebox`, `redstone`, `farming`, `tnt`) mirror the Zig
//! namespaces the same way.

#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use rosebed_core::math::Vec3;
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::assets::{self, Sound};

pub use rosebed_block::block::{Block, Bounds, Side};
pub use rosebed_chunk::chunk::Chunk;
pub use rosebed_core::world::dimension::Dimension;
pub use rosebed_item::item::{Fill, Item, MinecartKind};

/// `u4` in the original; kept as `u8` with values in `0..=15`.
pub type Metadata = u8;

// ---------------------------------------------------------------------------
// Stack / Id
// ---------------------------------------------------------------------------

/// `block.zig`'s `Id` union rebuilt over the real `rosebed-item` registry
/// (`rosebed-block`'s own copy is bound to its stub item module).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }

    pub fn numeric(self) -> i16 {
        match self {
            Id::Block(block) => block.id() as i16,
            Id::Item(item) => item.raw() as i16,
        }
    }

    pub fn from_numeric(value: i16) -> Id {
        let raw = value as u16;
        if raw < 256 {
            Id::Block(Block::from_id(raw as u8))
        } else {
            Id::Item(Item::from_raw(raw))
        }
    }

    pub fn max_stack_size(self) -> u8 {
        match self {
            Id::Block(_) => 64,
            Id::Item(id) => id.max_stack_size(),
        }
    }
}

/// `block.zig`'s `Stack`, the carried item stack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn new(id: Id, count: u8) -> Stack {
        Stack { id, count, meta: 0 }
    }

    pub fn block_meta(self) -> Metadata {
        (self.meta & 0xF) as Metadata
    }

    pub fn max_damage(self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => id.max_damage(),
        }
    }

    pub fn damage(&mut self, amount: u16) {
        if self.max_damage() == 0 {
            return;
        }
        self.meta += amount;
        if self.meta <= self.max_damage() {
            return;
        }
        self.count = self.count.saturating_sub(1);
        self.meta = 0;
    }
}

// ---------------------------------------------------------------------------
// Chunk
// ---------------------------------------------------------------------------

fn chunk_of(pos: BlockPos) -> Option<(i32, i32)> {
    if pos.y < 0 || pos.y >= rosebed_chunk::chunk::HEIGHT as i32 {
        return None;
    }
    Some((
        pos.x.div_euclid(rosebed_chunk::chunk::WIDTH as i32),
        pos.z.div_euclid(rosebed_chunk::chunk::WIDTH as i32),
    ))
}

fn local(pos: BlockPos) -> (u32, u32, u32) {
    (
        pos.x.rem_euclid(rosebed_chunk::chunk::WIDTH as i32) as u32,
        pos.y as u32,
        pos.z.rem_euclid(rosebed_chunk::chunk::WIDTH as i32) as u32,
    )
}

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

#[derive(Clone, Copy, Debug)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sign;

#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, Vec3, f32, f32),
    pub play_record: fn(*mut (), Option<&str>, BlockPos),
}

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub dropped: Vec<DroppedBlock>,
    pub changed: Vec<BlockPos>,
    pub evaporated: Vec<BlockPos>,
    pub primed: Vec<PrimedTnt>,
    pub signs: HashMap<BlockPos, Sign>,
    pub jukeboxes: HashMap<BlockPos, Item>,
    pub rand: JavaRandom,
    pub sound_sink: Option<SoundSink>,
    pub has_sky: bool,
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

impl World {
    pub fn new() -> World {
        World {
            chunks: HashMap::new(),
            dropped: Vec::new(),
            changed: Vec::new(),
            evaporated: Vec::new(),
            primed: Vec::new(),
            signs: HashMap::new(),
            jukeboxes: HashMap::new(),
            rand: JavaRandom::new(0),
            sound_sink: None,
            has_sky: true,
        }
    }

    pub fn deinit(&mut self) {}

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        let Some(coord) = chunk_of(pos) else {
            return Block::air;
        };
        let Some(chunk) = self.chunks.get(&coord) else {
            return Block::air;
        };
        let (x, y, z) = local(pos);
        chunk.get_block(x, y, z)
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        let Some(coord) = chunk_of(pos) else {
            return;
        };
        let Some(chunk) = self.chunks.get_mut(&coord) else {
            return;
        };
        let (x, y, z) = local(pos);
        chunk.set_block(x, y, z, id);
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> Metadata {
        let Some(coord) = chunk_of(pos) else {
            return 0;
        };
        let Some(chunk) = self.chunks.get(&coord) else {
            return 0;
        };
        let (x, y, z) = local(pos);
        chunk.get_block_metadata(x, y, z)
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: Metadata) {
        let Some(coord) = chunk_of(pos) else {
            return;
        };
        let Some(chunk) = self.chunks.get_mut(&coord) else {
            return;
        };
        let (x, y, z) = local(pos);
        chunk.set_block_metadata(x, y, z, value);
    }

    pub fn play_sound_effect(&self, at: Vec3, sound: Sound, volume: f32, pitch: f32) {
        let Some(sink) = self.sound_sink else { return };
        (sink.play_sound)(sink.context, sound, at, volume, pitch);
    }

    pub fn play_record(&self, name: Option<&str>, pos: BlockPos) {
        let Some(sink) = self.sound_sink else { return };
        (sink.play_record)(sink.context, name, pos);
    }

    pub fn play_ignite_at(&mut self, pos: BlockPos) {
        let pitch = self.rand.next_float() * 0.4 + 0.8;
        self.play_sound_effect(pos.center(), assets::sounds::fire::ignite, 1.0, pitch);
    }

    pub fn play_fizz_at(&mut self, pos: BlockPos) {
        let pitch = self.rand.next_float() * 0.4 + 0.8;
        self.play_sound_effect(pos.center(), assets::sounds::random::fizz, 0.5, pitch);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(
        &mut self,
        pos: BlockPos,
        id: Block,
        meta: Metadata,
    ) {
        let Some(coord) = chunk_of(pos) else {
            return;
        };
        {
            let Some(chunk) = self.chunks.get_mut(&coord) else {
                return;
            };
            let (x, y, z) = local(pos);
            chunk.set_block(x, y, z, id);
            chunk.set_block_metadata(x, y, z, meta);
        }
        // PORT-STUB: redstone, leaf decay and per-block `onBlockAdded` hooks
        // are separate subsystems whose crates are shim-bound to their own
        // world types (or behind the broken `rosebed-terrain` chain); only the
        // change notification the Level drains is kept.
        self.changed.push(pos);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: Metadata) {
        let Some(coord) = chunk_of(pos) else {
            return;
        };
        if !self.chunks.contains_key(&coord) {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.changed.push(pos);
    }

    pub fn remove_sign(&mut self, pos: BlockPos) -> Option<Sign> {
        self.signs.remove(&pos)
    }
}

// ---------------------------------------------------------------------------
// block.zig helpers
// ---------------------------------------------------------------------------

pub mod block {
    pub use rosebed_block::block::{cake_slices, is_rail};
}

// ---------------------------------------------------------------------------
// block_update.zig
// ---------------------------------------------------------------------------

pub mod block_update {
    use rosebed_block::block as real_block;

    use super::{Block, BlockPos, Fill, Side, World};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Placement {
        pub pos: BlockPos,
        pub face: Side,
    }

    pub fn placement_target(world_map: &World, pos: BlockPos, face: Side) -> Placement {
        if world_map.get_block(pos) == Block::snow_layer {
            return Placement {
                pos,
                face: Side::Down,
            };
        }

        let pos = match face {
            Side::Down => pos.offset(0, -1, 0),
            Side::Up => pos.offset(0, 1, 0),
            Side::North => pos.offset(0, 0, -1),
            Side::South => pos.offset(0, 0, 1),
            Side::West => pos.offset(-1, 0, 0),
            Side::East => pos.offset(1, 0, 0),
        };
        Placement { pos, face }
    }

    pub fn scoop_liquid(world_map: &mut World, pos: BlockPos) -> Option<Fill> {
        if world_map.get_block_metadata(pos) != 0 {
            return None;
        }
        let filled = match world_map.get_block(pos).id() {
            8 | 9 => Fill::Water,
            10 | 11 => Fill::Lava,
            _ => return None,
        };
        world_map.set_block_with_notify(pos, Block::air);
        Some(filled)
    }

    pub fn pour_liquid(world_map: &mut World, pos: BlockPos, fill: Fill) -> bool {
        let Some(poured) = fill.poured() else {
            return false;
        };
        let target = world_map.get_block(pos);
        if target != Block::air && target.is_solid() {
            return false;
        }

        if fill == Fill::Water && !world_map.has_sky {
            world_map.play_fizz_at(pos);
            world_map.evaporated.push(pos);
            return true;
        }

        world_map.set_block_and_metadata_with_notify(pos, poured, 0);
        true
    }

    fn normal_cubes_beside(world_map: &World, pos: BlockPos) -> u8 {
        let mut count: u8 = 0;
        if world_map.get_block(pos).is_opaque_cube() {
            count += 1;
        }
        if world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube() {
            count += 1;
        }
        count
    }

    fn door_beside(world_map: &World, pos: BlockPos, id: Block) -> bool {
        world_map.get_block(pos) == id || world_map.get_block(pos.offset(0, 1, 0)) == id
    }

    pub fn can_place_door_at(world_map: &World, pos: BlockPos) -> bool {
        if pos.y < 1 || pos.y + 1 >= rosebed_chunk::chunk::HEIGHT as i32 {
            return false;
        }
        if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
            return false;
        }
        world_map.get_block(pos).is_replaceable()
            && world_map.get_block(pos.offset(0, 1, 0)).is_replaceable()
    }

    pub fn place_door(world_map: &mut World, pos: BlockPos, id: Block, yaw: f32) -> bool {
        if !can_place_door_at(world_map, pos) {
            return false;
        }

        let facing = real_block::door_facing_from_yaw(yaw);
        let step = real_block::door_hinge_step(facing);
        let behind = BlockPos::new(pos.x - step[0], pos.y, pos.z - step[1]);
        let ahead = BlockPos::new(pos.x + step[0], pos.y, pos.z + step[1]);

        let behind_solid = normal_cubes_beside(world_map, behind);
        let ahead_solid = normal_cubes_beside(world_map, ahead);
        let behind_door = door_beside(world_map, behind, id);
        let ahead_door = door_beside(world_map, ahead, id);

        let hinged_right = (behind_door && !ahead_door) || ahead_solid > behind_solid;
        let metadata = if hinged_right {
            (facing.wrapping_sub(1) & 3) + real_block::door_open_bit
        } else {
            facing
        };

        world_map.set_block_and_metadata_with_notify(pos, id, metadata);
        world_map.set_block_and_metadata_with_notify(
            pos.offset(0, 1, 0),
            id,
            metadata + real_block::door_top_bit,
        );
        true
    }

    pub fn can_place_bed_at(world_map: &World, pos: BlockPos, facing: u8) -> bool {
        let step = real_block::bed_step(facing);
        if !world_map.get_block(pos).is_replaceable() {
            return false;
        }
        if !world_map
            .get_block(pos.offset(step[0], 0, step[1]))
            .is_replaceable()
        {
            return false;
        }
        if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
            return false;
        }
        if !world_map
            .get_block(pos.offset(step[0], -1, step[1]))
            .is_opaque_cube()
        {
            return false;
        }
        true
    }

    pub fn place_bed(world_map: &mut World, pos: BlockPos, yaw: f32) -> bool {
        let facing = real_block::bed_facing_from_yaw(yaw);
        if !can_place_bed_at(world_map, pos, facing) {
            return false;
        }

        let step = real_block::bed_step(facing);
        world_map.set_block_and_metadata_with_notify(pos, Block::bed, facing);
        world_map.set_block_and_metadata_with_notify(
            pos.offset(step[0], 0, step[1]),
            Block::bed,
            facing + real_block::bed_pillow_bit,
        );
        true
    }
}

// ---------------------------------------------------------------------------
// jukebox.zig
// ---------------------------------------------------------------------------

pub mod jukebox {
    use super::{BlockPos, Item, World};

    pub fn insert_record(world_map: &mut World, pos: BlockPos, record: Item) {
        world_map.jukeboxes.insert(pos, record);
        world_map.set_block_metadata(pos, 1);
    }

    pub fn take_record(world_map: &mut World, pos: BlockPos) -> Option<Item> {
        let record = world_map.jukeboxes.remove(&pos);
        if record.is_some() {
            world_map.set_block_metadata(pos, 0);
        }
        record
    }
}

// ---------------------------------------------------------------------------
// redstone.zig
// ---------------------------------------------------------------------------

pub mod redstone {
    use super::{Block, BlockPos, World};

    pub fn light_redstone_ore(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos) != Block::ore_redstone {
            return;
        }
        world_map.set_block_with_notify(pos, Block::ore_redstone_glowing);
    }
}

// ---------------------------------------------------------------------------
// farming.zig
// ---------------------------------------------------------------------------

pub mod farming {
    use super::{Block, BlockPos, Side, Sound, World};

    const bone_meal_attempts: usize = 128;
    const bone_meal_steps_per: usize = 16;
    const tall_grass_odds: i32 = 10;
    const dandelion_odds: i32 = 3;
    const tall_grass_metadata: u8 = 1;

    pub fn apply_bone_meal(world_map: &mut World, pos: BlockPos) -> bool {
        match world_map.get_block(pos) {
            Block::sapling => grow_tree(world_map, pos),
            Block::crops => {
                world_map.set_block_metadata_with_notify(
                    pos,
                    rosebed_block::block::crops_ripe,
                );
                true
            }
            Block::grass => {
                scatter_over_grass(world_map, pos);
                true
            }
            _ => false,
        }
    }

    /// Grow a sapling into a tree with the real `rosebed-decorate` generators.
    ///
    /// The decorate passes are typed over their own small world shim (a chunk
    /// map), so the chunks around the sapling are mirrored in, the generator
    /// runs, and the affected chunks are copied back.
    fn grow_tree(world_map: &mut World, pos: BlockPos) -> bool {
        use rosebed_decorate::decorate::{self, World as TreeWorld};

        const SAPLING_KIND_MASK: u8 = 3;
        const SAPLING_SPRUCE: u8 = 1;
        const SAPLING_BIRCH: u8 = 2;
        const BIG_TREE_ODDS: i32 = 10;

        let width = rosebed_chunk::chunk::WIDTH as i32;
        let center_x = pos.x.div_euclid(width);
        let center_z = pos.z.div_euclid(width);
        let around = || {
            (center_x - 1..=center_x + 1)
                .flat_map(move |x| (center_z - 1..=center_z + 1).map(move |z| (x, z)))
        };

        let mut mirror = TreeWorld::new();
        for (cx, cz) in around() {
            if let Some(chunk) = world_map.chunks.get(&(cx, cz)) {
                *mirror.create_chunk(cx, cz) = chunk.clone();
            }
        }

        let kind = world_map.get_block_metadata(pos) & SAPLING_KIND_MASK;
        world_map.set_block(pos, Block::air);

        let mut rand = world_map.rand.clone();
        let grown = match kind {
            SAPLING_SPRUCE => decorate::generate_spruce_tree(&mut mirror, &mut rand, pos),
            SAPLING_BIRCH => {
                decorate::generate_birch_tree(&mut mirror, &mut rand, pos.x, pos.y, pos.z)
            }
            _ => {
                if rand.next_int_bound(BIG_TREE_ODDS) == 0 {
                    decorate::generate_big_tree(&mut mirror, &mut rand, pos.x, pos.y, pos.z)
                } else {
                    decorate::generate_tree(&mut mirror, &mut rand, pos.x, pos.y, pos.z)
                }
            }
        };
        world_map.rand = rand;

        if !grown {
            world_map.set_block_and_metadata_with_notify(pos, Block::sapling, kind);
            return false;
        }

        for (cx, cz) in around() {
            let Some(chunk) = world_map.chunks.get_mut(&(cx, cz)) else {
                continue;
            };
            for x in 0..rosebed_chunk::chunk::WIDTH as u32 {
                for y in 0..rosebed_chunk::chunk::HEIGHT as u32 {
                    for z in 0..rosebed_chunk::chunk::WIDTH as u32 {
                        let at = BlockPos::new(cx * width + x as i32, y as i32, cz * width + z as i32);
                        chunk.set_block(x, y, z, mirror.get_block(at));
                        chunk.set_block_metadata(x, y, z, mirror.get_block_metadata(at));
                    }
                }
            }
        }
        world_map.changed.push(pos);
        true
    }

    fn scatter_over_grass(world_map: &mut World, pos: BlockPos) {
        for attempt in 0..bone_meal_attempts {
            let mut at = pos.offset(0, 1, 0);
            let steps = attempt / bone_meal_steps_per;

            let mut wandered = true;
            for _ in 0..steps {
                let dx = world_map.rand.next_int_bound(3) - 1;
                let dy =
                    ((world_map.rand.next_int_bound(3) - 1) * world_map.rand.next_int_bound(3)) / 2;
                let dz = world_map.rand.next_int_bound(3) - 1;
                at = at.offset(dx, dy, dz);

                if world_map.get_block(at.offset(0, -1, 0)) != Block::grass {
                    wandered = false;
                    break;
                }
                if world_map.get_block(at).is_normal_cube() {
                    wandered = false;
                    break;
                }
            }

            if !wandered || world_map.get_block(at) != Block::air {
                continue;
            }

            if world_map.rand.next_int_bound(tall_grass_odds) != 0 {
                world_map.set_block_and_metadata_with_notify(
                    at,
                    Block::tall_grass,
                    tall_grass_metadata,
                );
            } else if world_map.rand.next_int_bound(dandelion_odds) != 0 {
                world_map.set_block_with_notify(at, Block::dandelion);
            } else {
                world_map.set_block_with_notify(at, Block::rose);
            }
        }
    }

    pub fn till(world_map: &mut World, pos: BlockPos, face: Side) -> bool {
        let target = world_map.get_block(pos);
        let tillable = target == Block::dirt
            || (target == Block::grass
                && face != Side::Down
                && world_map.get_block(pos.offset(0, 1, 0)) == Block::air);
        if !tillable {
            return false;
        }

        let step_sound = Block::farmland.step_sound();
        world_map.play_sound_effect(
            pos.center(),
            Sound {
                key: step_sound.walk().0,
            },
            (step_sound.volume() + 1.0) / 2.0,
            step_sound.pitch() * 0.8,
        );
        world_map.set_block_with_notify(pos, Block::farmland);
        true
    }

    pub fn plant(world_map: &mut World, pos: BlockPos, face: Side) -> bool {
        if face != Side::Up {
            return false;
        }
        if world_map.get_block(pos) != Block::farmland {
            return false;
        }
        if world_map.get_block(pos.offset(0, 1, 0)) != Block::air {
            return false;
        }

        world_map.set_block_and_metadata_with_notify(pos.offset(0, 1, 0), Block::crops, 0);
        true
    }
}

// ---------------------------------------------------------------------------
// tnt.zig
// ---------------------------------------------------------------------------

pub mod tnt {
    use super::{BlockPos, PrimedTnt, World};
    use rosebed_core::world::JavaRandom;

    pub const fuse_ticks: i32 = 80;

    pub fn prime_by_explosion(world_map: &mut World, pos: BlockPos, rand: &mut JavaRandom) {
        let shortened = rand.next_int_bound(fuse_ticks / 4) + fuse_ticks / 8;
        world_map.primed.push(PrimedTnt {
            pos,
            fuse: shortened,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> World {
        let mut world = World::new();
        world.create_chunk(0, 0);
        world
    }

    #[test]
    fn blocks_metadata_and_chunks_round_trip_through_the_real_chunk() {
        let mut world = flat();
        let pos = BlockPos::new(8, 64, 8);
        world.set_block(pos, Block::stone);
        world.set_block_metadata(pos, 3);
        assert_eq!(Block::stone, world.get_block(pos));
        assert_eq!(3, world.get_block_metadata(pos));

        // Out of range and unloaded chunks read as air / 0.
        assert_eq!(Block::air, world.get_block(BlockPos::new(8, 200, 8)));
        assert_eq!(Block::air, world.get_block(BlockPos::new(200, 64, 8)));
        assert_eq!(0, world.get_block_metadata(BlockPos::new(200, 64, 8)));
    }

    #[test]
    fn hoeing_turns_dirt_and_covered_grass_into_farmland() {
        let mut world = flat();
        let pos = BlockPos::new(8, 64, 8);

        world.set_block(pos, Block::dirt);
        assert!(farming::till(&mut world, pos, Side::Up));
        assert_eq!(Block::farmland, world.get_block(pos));

        let grass = BlockPos::new(9, 64, 8);
        world.set_block(grass, Block::grass);
        world.set_block(grass.offset(0, 1, 0), Block::stone);
        assert!(!farming::till(&mut world, grass, Side::Up));

        world.set_block(grass.offset(0, 1, 0), Block::air);
        assert!(farming::till(&mut world, grass, Side::Up));
        assert_eq!(Block::farmland, world.get_block(grass));
    }

    #[test]
    fn seeds_only_plant_on_farmland_from_above() {
        let mut world = flat();
        let soil = BlockPos::new(8, 64, 8);

        world.set_block(soil, Block::dirt);
        assert!(!farming::plant(&mut world, soil, Side::Up));

        world.set_block(soil, Block::farmland);
        assert!(!farming::plant(&mut world, soil, Side::Down));
        assert!(farming::plant(&mut world, soil, Side::Up));
        assert_eq!(Block::crops, world.get_block(soil.offset(0, 1, 0)));
    }

    #[test]
    fn bone_meal_ripens_crops_and_ignores_other_blocks() {
        let mut world = flat();
        let pos = BlockPos::new(8, 64, 8);

        world.set_block(pos, Block::stone);
        assert!(!farming::apply_bone_meal(&mut world, pos));

        world.set_block(pos, Block::crops);
        assert!(farming::apply_bone_meal(&mut world, pos));
        assert_eq!(rosebed_block::block::crops_ripe, world.get_block_metadata(pos));
    }

    #[test]
    fn a_door_needs_a_floor_and_two_free_cells_and_fills_both() {
        let mut world = flat();
        let pos = BlockPos::new(8, 64, 8);

        assert!(!block_update::place_door(&mut world, pos, Block::door_wood, 0.0));

        world.set_block(pos.offset(0, -1, 0), Block::stone);
        assert!(block_update::place_door(&mut world, pos, Block::door_wood, 0.0));
        assert_eq!(Block::door_wood, world.get_block(pos));
        assert_eq!(Block::door_wood, world.get_block(pos.offset(0, 1, 0)));
        assert!(world.get_block_metadata(pos.offset(0, 1, 0)) & rosebed_block::block::door_top_bit != 0);
    }

    #[test]
    fn a_bed_occupies_the_pillow_cell_in_front_of_it() {
        let mut world = flat();
        let pos = BlockPos::new(8, 64, 8);

        assert!(!block_update::place_bed(&mut world, pos, 0.0));

        world.set_block(pos.offset(0, -1, 0), Block::stone);
        world.set_block(pos.offset(0, -1, 1), Block::stone);
        assert!(block_update::place_bed(&mut world, pos, 0.0));
        assert_eq!(Block::bed, world.get_block(pos));
        assert_eq!(Block::bed, world.get_block(pos.offset(0, 0, 1)));
        assert!(world.get_block_metadata(pos.offset(0, 0, 1)) & rosebed_block::block::bed_pillow_bit != 0);
    }

    #[test]
    fn pouring_water_under_a_sky_evaporates_it() {
        let mut world = flat();
        world.has_sky = false;
        let pos = BlockPos::new(8, 64, 8);

        assert!(block_update::pour_liquid(&mut world, pos, Fill::Water));
        assert_eq!(Block::air, world.get_block(pos));
        assert_eq!(vec![pos], world.evaporated);

        world.has_sky = true;
        assert!(block_update::pour_liquid(&mut world, pos, Fill::Water));
        assert_eq!(Block::flowing_water, world.get_block(pos));
    }
}
