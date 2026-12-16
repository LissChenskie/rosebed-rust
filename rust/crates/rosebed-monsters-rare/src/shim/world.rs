//! PORT-STUB: minimal local stand-in for the `world` package.
//!
//! Covers the storage, light, pathfinding and save-record seam that the six
//! ported monsters (and their carried-over tests) reach. Chunk storage is a
//! plain map of owned chunks with full block/light arrays; lighting is the
//! stored-level model `light.zig` exposes; the pathfinder returns straight-line
//! paths instead of running the A* search. Block behaviour, fluid flow, world
//! generation, weather simulation, tile entities and the network layer are not
//! shimmed.

use std::collections::HashMap;

use rosebed_core::math::Vec3;

use crate::shim::gpa::Gpa;

pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;

pub mod block {
    //! PORT-STUB: the subset of `src/world/block.zig` these files touch.

    use rosebed_core::math::Aabb;

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub struct Block(pub u8);

    #[allow(non_upper_case_globals)]
    impl Block {
        pub const air: Block = Block(0);
        pub const stone: Block = Block(1);
        pub const grass: Block = Block(2);
        pub const flowing_water: Block = Block(8);
        pub const stationary_water: Block = Block(9);
        pub const flowing_lava: Block = Block(10);
        pub const stationary_lava: Block = Block(11);
        pub const web: Block = Block(30);
        pub const fire: Block = Block(51);
        pub const farmland: Block = Block(60);
        pub const ladder: Block = Block(65);
        pub const snow_layer: Block = Block(78);
        pub const cactus: Block = Block(81);
        pub const fence: Block = Block(85);
        pub const soul_sand: Block = Block(88);

        pub fn is_liquid(self) -> bool {
            matches!(self.0, 8..=11)
        }

        pub fn is_opaque_cube(self) -> bool {
            !matches!(self.0, 0 | 8 | 9 | 10 | 11 | 30 | 51 | 65 | 78)
        }

        pub fn has_collision(self) -> bool {
            !matches!(self.0, 0 | 8 | 9 | 10 | 11 | 30 | 51)
        }

        pub fn material(self) -> Material {
            match self.0 {
                0 => Material::air,
                8 | 9 => Material::water,
                10 | 11 => Material::lava,
                _ => Material::solid,
            }
        }

        pub fn slipperiness(self) -> f32 {
            0.6
        }

        pub fn selection_bounds(self, _metadata: u8) -> Aabb {
            Aabb::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
        }
    }

    /// PORT-STUB: subset of `block.zig`'s `Material` enum.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Material {
        air,
        water,
        lava,
        solid,
    }

    impl Material {
        pub fn is_liquid(self) -> bool {
            matches!(self, Material::water | Material::lava)
        }
    }

    pub const default_slipperiness: f32 = 0.6;
    pub const ladder_climb_cap: f64 = 0.15;
    pub const ladder_climb_lift: f64 = 0.2;
    pub const soul_sand_drag: f64 = 0.4;
    pub const web_drag: f64 = 0.25;
    pub const web_vertical_drag: f64 = 0.05;
}

pub use block::{Block, Material};

pub mod chunk {
    //! PORT-STUB: minimal `src/world/Chunk.zig`.

    use super::block::Block;

    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        blocks: Vec<Block>,
        metadata: Vec<u8>,
        sky_light: Vec<u8>,
        block_light: Vec<u8>,
        height_map: Vec<u8>,
    }

    impl Chunk {
        pub const width: i32 = 16;
        pub const height: i32 = 128;

        fn volume() -> usize {
            (Chunk::width * Chunk::width * Chunk::height) as usize
        }

        fn index(x: u32, y: u32, z: u32) -> usize {
            (y as usize) * 256 + (z as usize) * 16 + x as usize
        }

        pub fn new(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: vec![Block::air; Chunk::volume()],
                metadata: vec![0; Chunk::volume()],
                sky_light: vec![0; Chunk::volume()],
                block_light: vec![0; Chunk::volume()],
                height_map: vec![0; 256],
            }
        }

        fn in_bounds(x: u32, y: u32, z: u32) -> bool {
            x < Chunk::width as u32 && y < Chunk::height as u32 && z < Chunk::width as u32
        }

        pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
            if !Chunk::in_bounds(x, y, z) {
                return Block::air;
            }
            self.blocks[Chunk::index(x, y, z)]
        }

        pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
            if !Chunk::in_bounds(x, y, z) {
                return;
            }
            self.blocks[Chunk::index(x, y, z)] = id;
        }

        pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
            if !Chunk::in_bounds(x, y, z) {
                return 0;
            }
            self.metadata[Chunk::index(x, y, z)]
        }

        pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
            if !Chunk::in_bounds(x, y, z) {
                return;
            }
            self.metadata[Chunk::index(x, y, z)] = value & 0xF;
        }

        pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
            if !Chunk::in_bounds(x, y, z) {
                return 0;
            }
            self.sky_light[Chunk::index(x, y, z)]
        }

        pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
            if !Chunk::in_bounds(x, y, z) {
                return;
            }
            self.sky_light[Chunk::index(x, y, z)] = value & 0xF;
        }

        pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
            if !Chunk::in_bounds(x, y, z) {
                return 0;
            }
            self.block_light[Chunk::index(x, y, z)]
        }

        pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
            if !Chunk::in_bounds(x, y, z) {
                return;
            }
            self.block_light[Chunk::index(x, y, z)] = value & 0xF;
        }

        pub fn get_height_value(&self, x: i32, z: i32) -> u8 {
            if !(0..16).contains(&x) || !(0..16).contains(&z) {
                return 0;
            }
            self.height_map[(z * 16 + x) as usize]
        }

        pub fn set_height_value(&mut self, x: i32, z: i32, value: u8) {
            if !(0..16).contains(&x) || !(0..16).contains(&z) {
                return;
            }
            self.height_map[(z * 16 + x) as usize] = value;
        }
    }
}

pub use chunk::Chunk;

pub mod item {
    //! PORT-STUB: subset of `src/world/item.zig`.

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum Item {
        pork_raw,
        pork_cooked,
        bone,
        bread,
        dye,
        gunpowder,
        slime_ball,
    }

    pub const dye_meta_ink: u16 = 0;
}

pub use item::Item;

pub mod stack {
    //! PORT-STUB: subset of `block.zig`'s `Id`/`Stack`.

    use super::block::Block;
    use super::item::Item;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Id {
        block(Block),
        item(Item),
    }

    impl Id {
        /// Mirrors the Zig union field access `.item`.
        pub fn item(self) -> Item {
            match self {
                Id::item(id) => id,
                Id::block(_) => panic!("Id is not an item"),
            }
        }

        /// Mirrors the Zig union field access `.block`.
        pub fn block(self) -> Block {
            match self {
                Id::block(id) => id,
                Id::item(_) => panic!("Id is not a block"),
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }
}

pub use stack::{Id, Stack};

pub mod nbt {
    //! PORT-STUB: `src/world/nbt.zig` is already ported into `rosebed-core`;
    //! this only re-exports it under the name the ported files use and keeps
    //! the Zig `deinit(gpa, &tag)` call shape (Rust tags own their memory).

    pub use rosebed_core::world::nbt::{Compound, List, Tag, TagId};

    use crate::shim::gpa::Gpa;

    pub fn deinit(_gpa: Gpa, _tag: &mut Tag) {}
}

pub mod entity_nbt {
    //! PORT-STUB: the `Living` record and the per-monster records these files
    //! store/load, extracted from `src/world/entity_nbt.zig`. Only the fields
    //! the ported code reads are kept.

    use rosebed_core::math::Vec3;
    use rosebed_core::world::nbt::{Compound, List, Tag, TagId};

    use crate::shim::gpa::Gpa;

    pub const pig_id: &str = "Pig";
    pub const sheep_id: &str = "Sheep";
    pub const cow_id: &str = "Cow";
    pub const chicken_id: &str = "Chicken";
    pub const slime_id: &str = "Slime";
    pub const squid_id: &str = "Squid";
    pub const ghast_id: &str = "Ghast";
    pub const creeper_id: &str = "Creeper";
    pub const skeleton_id: &str = "Skeleton";
    pub const spider_id: &str = "Spider";
    pub const giant_id: &str = "Giant";
    pub const zombie_id: &str = "Zombie";
    pub const pig_zombie_id: &str = "PigZombie";
    pub const wolf_id: &str = "Wolf";

    pub const max_stored_motion: f64 = 10.0;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Living {
        pub position: Vec3,
        pub motion: Vec3,
        pub yaw: f32,
        pub pitch: f32,
        pub fall_distance: f32,
        pub fire: i16,
        pub air: i16,
        pub on_ground: bool,
        pub health: i16,
        pub hurt_time: i16,
        pub death_time: i16,
    }

    impl Living {
        pub fn at(position: Vec3) -> Living {
            Living {
                position,
                motion: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                fall_distance: 0.0,
                fire: 0,
                air: 300,
                on_ground: false,
                health: 10,
                hurt_time: 0,
                death_time: 0,
            }
        }
    }

    pub const max_owner: usize = 16;

    #[derive(Clone, Copy, Debug)]
    pub struct Owner {
        pub bytes: [u8; max_owner],
        pub len: u8,
    }

    impl Default for Owner {
        fn default() -> Owner {
            Owner { bytes: [0; max_owner], len: 0 }
        }
    }

    impl Owner {
        pub fn text(&self) -> &[u8] {
            &self.bytes[..self.len as usize]
        }

        pub fn from(name: &[u8]) -> Owner {
            let mut owner = Owner::default();
            owner.len = name.len().min(max_owner) as u8;
            owner.bytes[..owner.len as usize].copy_from_slice(&name[..owner.len as usize]);
            owner
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Ghast {
        pub living: Living,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Giant {
        pub living: Living,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct PigZombie {
        pub living: Living,
        pub anger: i16,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Slime {
        pub living: Living,
        pub size: i32,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Squid {
        pub living: Living,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Wolf {
        pub living: Living,
        pub angry: bool,
        pub sitting: bool,
        pub owner: Owner,
    }

    fn put(compound: &mut Compound, key: &[u8], tag: Tag) {
        compound.insert(key.to_vec(), tag);
    }

    fn double_list(vector: Vec3) -> Tag {
        Tag::List(List {
            element_type: TagId::Double,
            items: vec![Tag::Double(vector.x), Tag::Double(vector.y), Tag::Double(vector.z)],
        })
    }

    fn float_list(values: [f32; 2]) -> Tag {
        Tag::List(List {
            element_type: TagId::Float,
            items: values.iter().map(|value| Tag::Float(*value)).collect(),
        })
    }

    fn store_living(compound: &mut Compound, id: &str, living: Living) {
        put(compound, b"id", Tag::String(id.as_bytes().to_vec()));
        put(compound, b"Pos", double_list(living.position));
        put(compound, b"Motion", double_list(living.motion));
        put(compound, b"Rotation", float_list([living.yaw, living.pitch]));
        put(compound, b"FallDistance", Tag::Float(living.fall_distance));
        put(compound, b"Fire", Tag::Short(living.fire));
        put(compound, b"Air", Tag::Short(living.air));
        put(compound, b"OnGround", Tag::Byte(living.on_ground as i8));
        put(compound, b"Health", Tag::Short(living.health));
        put(compound, b"HurtTime", Tag::Short(living.hurt_time));
        put(compound, b"DeathTime", Tag::Short(living.death_time));
        put(compound, b"AttackTime", Tag::Short(0));
    }

    fn has_id(compound: &Compound, id: &str) -> bool {
        matches!(compound.get(b"id".as_slice()), Some(Tag::String(bytes)) if bytes == id.as_bytes())
    }

    fn doubles_field(compound: &Compound, key: &[u8], out: &mut Vec3) -> bool {
        let Some(Tag::List(list)) = compound.get(key) else { return false };
        if list.items.len() < 3 {
            return false;
        }
        let mut values = [0.0f64; 3];
        for (slot, item) in values.iter_mut().zip(list.items.iter()) {
            match item {
                Tag::Double(value) => *slot = *value,
                _ => return false,
            }
        }
        *out = Vec3::new(values[0], values[1], values[2]);
        true
    }

    fn floats_field(compound: &Compound, key: &[u8], out: &mut [f32; 2]) {
        let Some(Tag::List(list)) = compound.get(key) else { return };
        for (slot, item) in out.iter_mut().zip(list.items.iter()) {
            if let Tag::Float(value) = item {
                *slot = *value;
            }
        }
    }

    fn short_field(compound: &Compound, key: &[u8], fallback: i16) -> i16 {
        match compound.get(key) {
            Some(Tag::Short(value)) => *value,
            _ => fallback,
        }
    }

    fn int_field(compound: &Compound, key: &[u8], fallback: i32) -> i32 {
        match compound.get(key) {
            Some(Tag::Int(value)) => *value,
            _ => fallback,
        }
    }

    fn float_field(compound: &Compound, key: &[u8], fallback: f32) -> f32 {
        match compound.get(key) {
            Some(Tag::Float(value)) => *value,
            _ => fallback,
        }
    }

    fn bool_field(compound: &Compound, key: &[u8]) -> bool {
        match compound.get(key) {
            Some(Tag::Byte(value)) => *value != 0,
            _ => false,
        }
    }

    fn string_field<'a>(compound: &'a Compound, key: &[u8]) -> Option<&'a [u8]> {
        match compound.get(key) {
            Some(Tag::String(value)) => Some(value),
            _ => None,
        }
    }

    fn drop_wild_motion(motion: Vec3) -> Vec3 {
        Vec3::new(
            if motion.x.abs() > max_stored_motion { 0.0 } else { motion.x },
            if motion.y.abs() > max_stored_motion { 0.0 } else { motion.y },
            if motion.z.abs() > max_stored_motion { 0.0 } else { motion.z },
        )
    }

    fn load_living(compound: &Compound) -> Option<Living> {
        let mut living = Living::at(Vec3::ZERO);
        if !doubles_field(compound, b"Pos", &mut living.position) {
            return None;
        }
        if doubles_field(compound, b"Motion", &mut living.motion) {
            living.motion = drop_wild_motion(living.motion);
        }

        let mut rotation = [0.0f32; 2];
        floats_field(compound, b"Rotation", &mut rotation);
        living.yaw = rotation[0];
        living.pitch = rotation[1];

        living.fall_distance = float_field(compound, b"FallDistance", 0.0);
        living.fire = short_field(compound, b"Fire", 0);
        living.air = short_field(compound, b"Air", 300);
        living.on_ground = bool_field(compound, b"OnGround");
        living.health = short_field(compound, b"Health", 10);
        living.hurt_time = short_field(compound, b"HurtTime", 0);
        living.death_time = short_field(compound, b"DeathTime", 0);
        Some(living)
    }

    fn store_monster(id: &str, living: Living) -> crate::shim::AnyResult<Tag> {
        let mut compound = Compound::new();
        store_living(&mut compound, id, living);
        Ok(Tag::Compound(compound))
    }

    pub fn store_ghast(_gpa: Gpa, ghast: Ghast) -> crate::shim::AnyResult<Tag> {
        store_monster(ghast_id, ghast.living)
    }

    pub fn store_giant(_gpa: Gpa, giant: Giant) -> crate::shim::AnyResult<Tag> {
        store_monster(giant_id, giant.living)
    }

    pub fn store_pig_zombie(_gpa: Gpa, pig_zombie: PigZombie) -> crate::shim::AnyResult<Tag> {
        let mut compound = Compound::new();
        store_living(&mut compound, pig_zombie_id, pig_zombie.living);
        put(&mut compound, b"Anger", Tag::Short(pig_zombie.anger));
        Ok(Tag::Compound(compound))
    }

    pub fn store_slime(_gpa: Gpa, slime: Slime) -> crate::shim::AnyResult<Tag> {
        let mut compound = Compound::new();
        store_living(&mut compound, slime_id, slime.living);
        put(&mut compound, b"Size", Tag::Int(slime.size));
        Ok(Tag::Compound(compound))
    }

    pub fn store_squid(_gpa: Gpa, squid: Squid) -> crate::shim::AnyResult<Tag> {
        store_monster(squid_id, squid.living)
    }

    pub fn store_wolf(_gpa: Gpa, wolf: Wolf) -> crate::shim::AnyResult<Tag> {
        let mut compound = Compound::new();
        store_living(&mut compound, wolf_id, wolf.living);
        put(&mut compound, b"Angry", Tag::Byte(wolf.angry as i8));
        put(&mut compound, b"Sitting", Tag::Byte(wolf.sitting as i8));
        put(&mut compound, b"Owner", Tag::String(wolf.owner.text().to_vec()));
        Ok(Tag::Compound(compound))
    }

    pub fn load_ghast(compound: &Compound) -> Option<Ghast> {
        if !has_id(compound, ghast_id) {
            return None;
        }
        Some(Ghast { living: load_living(compound)? })
    }

    pub fn load_giant(compound: &Compound) -> Option<Giant> {
        if !has_id(compound, giant_id) {
            return None;
        }
        Some(Giant { living: load_living(compound)? })
    }

    pub fn load_pig_zombie(compound: &Compound) -> Option<PigZombie> {
        if !has_id(compound, pig_zombie_id) {
            return None;
        }
        Some(PigZombie {
            living: load_living(compound)?,
            anger: short_field(compound, b"Anger", 0),
        })
    }

    pub fn load_slime(compound: &Compound) -> Option<Slime> {
        if !has_id(compound, slime_id) {
            return None;
        }
        Some(Slime { living: load_living(compound)?, size: int_field(compound, b"Size", 0) })
    }

    pub fn load_squid(compound: &Compound) -> Option<Squid> {
        if !has_id(compound, squid_id) {
            return None;
        }
        Some(Squid { living: load_living(compound)? })
    }

    pub fn load_wolf(compound: &Compound) -> Option<Wolf> {
        if !has_id(compound, wolf_id) {
            return None;
        }
        let owner = string_field(compound, b"Owner").unwrap_or(b"");
        Some(Wolf {
            living: load_living(compound)?,
            angry: bool_field(compound, b"Angry"),
            sitting: bool_field(compound, b"Sitting"),
            owner: Owner::from(owner),
        })
    }
}

pub mod light {
    //! PORT-STUB: minimal `src/world/light.zig`, keeping the stored-level
    //! brightness model the tests read.

    use super::{Block, BlockPos, Chunk, World};

    pub const max_level: u8 = 15;

    pub fn opacity(id: Block) -> u8 {
        match id {
            Block::flowing_water | Block::stationary_water => 3,
            Block::web => 1,
            Block::flowing_lava | Block::stationary_lava => 255,
            other if other.is_opaque_cube() => 255,
            _ => 0,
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

    pub fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        for (level, entry) in table.iter_mut().enumerate() {
            let darkness = 1.0 - level as f32 / 15.0;
            *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        }
        table
    }

    fn stored_level_at(world_map: &World, pos: BlockPos) -> u8 {
        let sky = world_map.get_sky_light(pos).saturating_sub(world_map.skylight_subtracted);
        sky.max(world_map.get_block_light(pos))
    }

    pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
        stored_level_at(world_map, pos)
    }

    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
    }

    /// PORT-STUB: recomputes the height map and sky light of one chunk.
    pub fn relight_chunk(_gpa: crate::shim::Gpa, world_map: &mut World, chunk_x: i32, chunk_z: i32) {
        let Some(_) = world_map.get_chunk(chunk_x, chunk_z) else {
            return;
        };

        let mut heights = [[0u8; 16]; 16];
        let mut sky = vec![0u8; (Chunk::width * Chunk::width * Chunk::height) as usize];
        for x in 0..Chunk::width {
            for z in 0..Chunk::width {
                let mut level: i32 = max_level as i32;
                let mut y: i32 = Chunk::height - 1;
                let mut height: u8 = 0;
                loop {
                    let id = world_map.get_block(BlockPos::new(
                        chunk_x * Chunk::width + x,
                        y,
                        chunk_z * Chunk::width + z,
                    ));
                    if height == 0 && opacity(id) == 0 && y > 0 {
                        height = y as u8;
                    }
                    level -= opacity(id) as i32;
                    if level > 0 {
                        sky[((y as usize) * 256) + (z as usize) * 16 + x as usize] = level as u8;
                    }
                    y -= 1;
                    if y <= 0 || level <= 0 {
                        break;
                    }
                }
                heights[z as usize][x as usize] = height;
            }
        }

        if let Some(chunk) = world_map.get_chunk_mut(chunk_x, chunk_z) {
            for x in 0..Chunk::width {
                for z in 0..Chunk::width {
                    chunk.set_height_value(x, z, heights[z as usize][x as usize]);
                    for y in 0..Chunk::height {
                        let value = sky[((y as usize) * 256) + (z as usize) * 16 + x as usize];
                        chunk.set_sky_light(x as u32, y as u32, z as u32, value);
                    }
                }
            }
        }
    }

}

pub mod testing {
    //! PORT-STUB: minimal `src/world/testing.zig`.

    use crate::shim::gpa::Gpa;

    use super::{Block, World};

    pub fn flat_world(gpa: Gpa, floor_height: u32) -> World {
        let mut w = World::init(gpa);
        let chunk = w.create_chunk(0, 0);
        for x in 0..16u32 {
            for z in 0..16u32 {
                for y in 0..floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
        w
    }

    pub fn stone_floor(gpa: Gpa, sky_light: Option<u8>) -> World {
        let mut w = World::init(gpa);
        for chunk_x in -2..=2 {
            for chunk_z in -2..=2 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        chunk.set_block(x, 0, z, Block::stone);
                        if let Some(level) = sky_light {
                            chunk.set_sky_light(x, 1, z, level);
                        }
                    }
                }
            }
        }
        w
    }
}

pub mod pathfinder {
    //! PORT-STUB: minimal `src/world/pathfinder.zig`. The real A* search is
    //! replaced by a straight line of block positions towards the target; the
    //! `Path` surface (position/increment/finish) matches the original.

    use rosebed_core::math::Vec3;

    use crate::shim::gpa::Gpa;
    use crate::shim::AnyResult;

    use super::{BlockPos, World};

    #[derive(Clone, Copy, Debug)]
    pub struct Mob {
        pub min_x: f64,
        pub min_y: f64,
        pub min_z: f64,
        pub width: f32,
        pub height: f32,
    }

    impl Mob {
        fn footprint_offset(self) -> f64 {
            ((self.width + 1.0) as i32) as f64 * 0.5
        }
    }

    #[derive(Clone, Debug)]
    pub struct Path {
        pub points: Vec<BlockPos>,
        pub index: usize,
    }

    impl Path {
        pub fn deinit(&mut self, _gpa: Gpa) {
            self.points.clear();
        }

        pub fn increment_index(&mut self) {
            self.index += 1;
        }

        pub fn is_finished(&self) -> bool {
            self.index >= self.points.len()
        }

        pub fn destination(&self) -> Option<BlockPos> {
            self.points.last().copied()
        }

        pub fn position(&self, mob: Mob) -> Vec3 {
            let offset = mob.footprint_offset();
            let point = self.points[self.index];
            Vec3::new(point.x as f64 + offset, point.y as f64, point.z as f64 + offset)
        }
    }

    pub fn to_position(
        _gpa: Gpa,
        _world_map: &World,
        mob: Mob,
        target_x: f64,
        target_y: f64,
        target_z: f64,
        max_distance: f32,
    ) -> AnyResult<Option<Path>> {
        let start = BlockPos::new(
            mob.min_x.floor() as i32,
            mob.min_y.floor() as i32,
            mob.min_z.floor() as i32,
        );
        let target = BlockPos::new(
            (target_x - mob.width as f64 / 2.0).floor() as i32,
            target_y.floor() as i32,
            (target_z - mob.width as f64 / 2.0).floor() as i32,
        );

        let dx = target.x - start.x;
        let dy = target.y - start.y;
        let dz = target.z - start.z;
        let span = ((dx * dx + dy * dy + dz * dz) as f64).sqrt();
        if span > max_distance as f64 {
            return Ok(None);
        }

        let steps = span.ceil().max(1.0) as i32;
        let mut points = Vec::new();
        for step in 1..=steps {
            let t = step as f64 / steps as f64;
            points.push(BlockPos::new(
                start.x + (dx as f64 * t).round() as i32,
                start.y + (dy as f64 * t).round() as i32,
                start.z + (dz as f64 * t).round() as i32,
            ));
        }
        Ok(Some(Path { points, index: 0 }))
    }

    pub fn to_block(
        gpa: Gpa,
        world_map: &World,
        mob: Mob,
        pos: BlockPos,
        max_distance: f32,
    ) -> AnyResult<Option<Path>> {
        to_position(
            gpa,
            world_map,
            mob,
            pos.x as f64 + 0.5,
            pos.y as f64 + 0.5,
            pos.z as f64 + 0.5,
            max_distance,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Difficulty {
    peaceful,
    easy,
    normal,
    hard,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::peaceful => "Peaceful",
            Difficulty::easy => "Easy",
            Difficulty::normal => "Normal",
            Difficulty::hard => "Hard",
        }
    }

    pub fn at_least(self, floor: Difficulty) -> bool {
        self >= floor
    }

    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Difficulty::peaceful => 0,
            Difficulty::easy => amount / 3 + 1,
            Difficulty::normal => amount,
            Difficulty::hard => amount * 3 / 2,
        }
    }
}

/// PORT-STUB: `src/world/Weather.zig` reduced to the fields the light
/// calculation reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct Weather {
    pub raining: bool,
    pub rain_strength: f32,
    pub thunder_strength: f32,
}

impl Weather {
    pub fn rain_strength(&self, _partial_ticks: f32) -> f32 {
        self.rain_strength
    }

    pub fn thunder_strength(&self, _partial_ticks: f32) -> f32 {
        self.thunder_strength
    }

    pub fn is_raining(&self) -> bool {
        self.raining
    }
}

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub time: i64,
    pub difficulty: Difficulty,
    pub pvp: bool,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
    pub weather: Weather,
    pub has_sky: bool,
}

impl World {
    pub const ticks_per_day: i64 = 24000;

    pub fn init(_gpa: Gpa) -> World {
        World {
            chunks: HashMap::new(),
            time: 0,
            difficulty: Difficulty::normal,
            pvp: true,
            skylight_subtracted: 0,
            brightness: light::brightness_table(0.05),
            weather: Weather::default(),
            has_sky: true,
        }
    }

    pub fn deinit(&mut self) {
        self.chunks.clear();
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::height {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return Block::air;
        };
        chunk.get_block(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32)
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= Chunk::height {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return;
        };
        chunk.set_block(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32, id);
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::height {
            return 0;
        }
        let Some(chunk) = self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return 0;
        };
        chunk.get_block_metadata(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32)
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::height {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return;
        };
        chunk.set_block_metadata(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32, value);
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::height {
            return 0;
        }
        let Some(chunk) = self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return 0;
        };
        chunk.get_sky_light(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32)
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::height {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return;
        };
        chunk.set_sky_light(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32, value);
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::height {
            return 0;
        }
        let Some(chunk) = self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return 0;
        };
        chunk.get_block_light(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32)
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::height {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(pos.x.div_euclid(16), pos.z.div_euclid(16)) else {
            return;
        };
        chunk.set_block_light(pos.x.rem_euclid(16) as u32, pos.y as u32, pos.z.rem_euclid(16) as u32, value);
    }

    pub fn chunks_exist(&self, min_x: i32, min_y: i32, min_z: i32, max_x: i32, max_y: i32, max_z: i32) -> bool {
        let corners = [
            (min_x, min_z),
            (max_x, min_z),
            (min_x, max_z),
            (max_x, max_z),
        ];
        corners.iter().all(|(x, z)| self.chunks.contains_key(&(x.div_euclid(16), z.div_euclid(16))))
    }

    pub fn is_daytime(&self) -> bool {
        self.skylight_subtracted < 4
    }

    pub fn set_time(&mut self, time: i64) {
        self.time = time;
    }

    pub fn celestial_angle(&self, partial_ticks: f32) -> f32 {
        let day_time: f32 = (self.time % World::ticks_per_day) as f32;
        let mut fraction = (day_time + partial_ticks) / World::ticks_per_day as f32 - 0.25;
        if fraction < 0.0 {
            fraction += 1.0;
        }
        if fraction > 1.0 {
            fraction -= 1.0;
        }

        let linear = fraction;
        let eased: f32 = 1.0 - (((linear as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
        linear + (eased - linear) / 3.0
    }

    pub fn calculate_skylight_subtracted(&self, partial_ticks: f32) -> u8 {
        let angle = self.celestial_angle(partial_ticks);
        let darkness = (1.0
            - (rosebed_core::math::util::cos(angle * std::f32::consts::PI * 2.0) as f64 * 2.0 + 0.5))
            .clamp(0.0, 1.0) as f32;

        let mut daylight: f64 = 1.0 - darkness as f64;
        daylight *= 1.0 - (self.weather.rain_strength(partial_ticks) * 5.0) as f64 / 16.0;
        daylight *= 1.0 - (self.weather.thunder_strength(partial_ticks) * 5.0) as f64 / 16.0;
        ((1.0 - daylight) * 11.0) as u8
    }

    pub fn can_block_see_the_sky(&self, pos: BlockPos) -> bool {
        let mut y = pos.y + 1;
        while y < Chunk::height {
            if light::opacity(self.get_block(BlockPos::new(pos.x, y, pos.z))) != 0 {
                return false;
            }
            y += 1;
        }
        true
    }

    pub fn find_top_solid_block(&self, x: i32, z: i32) -> i32 {
        let mut y: i32 = Chunk::height - 1;
        while y > 0 {
            let material = self.get_block(BlockPos::new(x, y, z)).material();
            if material == Material::solid || material.is_liquid() {
                return y + 1;
            }
            y -= 1;
        }
        -1
    }

    pub fn can_block_be_rained_on(&self, pos: BlockPos) -> bool {
        if !self.weather.is_raining() {
            return false;
        }
        if !self.can_block_see_the_sky(pos) {
            return false;
        }
        if self.find_top_solid_block(pos.x, pos.z) > pos.y {
            return false;
        }
        // PORT-STUB: the biome lightning check is dropped; every shimmed
        // biome allows rain.
        true
    }

    pub fn play_sound_effect(&self, _at: Vec3, _sound: crate::shim::assets::Sound, _volume: f32, _pitch: f32) {}

    pub fn tick_weather(&mut self) {}
}
