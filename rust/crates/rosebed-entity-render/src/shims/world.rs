//! PORT-STUB: stands in for `src/world/` (World, Chunk, ChunkView, block,
//! light, piston, item, testing).
//!
//! Covers exactly the surface `entity_render.zig` touches. The world/chunk
//! storage, light attenuation and moving-piston state are real ports of the
//! small self-contained pieces; block texture tables, block shapes and the
//! lighting flood fill are reduced to what the entity renderer needs.

#![allow(dead_code)]
use std::collections::HashMap;

pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;

pub const chunk_width: usize = 16;
pub const chunk_height: usize = 128;

// ---------------------------------------------------------------------------
// block
// ---------------------------------------------------------------------------

pub mod block {
    #![allow(non_upper_case_globals)]

    use super::BlockPos;

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
    pub enum Side {
        Down,
        Up,
        North,
        South,
        West,
        East,
        #[default]
        Missing,
    }

    impl Side {
        pub fn step(self) -> [i32; 3] {
            match self {
                Side::Down => [0, -1, 0],
                Side::Up => [0, 1, 0],
                Side::North => [0, 0, -1],
                Side::South => [0, 0, 1],
                Side::West => [-1, 0, 0],
                Side::East => [1, 0, 0],
                Side::Missing => [0, 0, 0],
            }
        }

        pub fn opposite(self) -> Side {
            match self {
                Side::Down => Side::Up,
                Side::Up => Side::Down,
                Side::North => Side::South,
                Side::South => Side::North,
                Side::West => Side::East,
                Side::East => Side::West,
                Side::Missing => Side::Missing,
            }
        }

        pub fn from_backing(value: u8) -> Side {
            match value {
                0 => Side::Down,
                1 => Side::Up,
                2 => Side::North,
                3 => Side::South,
                4 => Side::West,
                5 => Side::East,
                _ => Side::Missing,
            }
        }
    }

    pub const SIDE_COUNT: usize = 6;

    /// `std.EnumArray(Side, u8)`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FaceTextures([u8; SIDE_COUNT]);

    impl FaceTextures {
        pub fn init(values: [u8; SIDE_COUNT]) -> FaceTextures {
            FaceTextures(values)
        }

        pub fn init_fill(tile: u8) -> FaceTextures {
            FaceTextures([tile; SIDE_COUNT])
        }

        fn index(side: Side) -> usize {
            match side {
                Side::Down => 0,
                Side::Up => 1,
                Side::North => 2,
                Side::South => 3,
                Side::West => 4,
                Side::East => 5,
                Side::Missing => 0,
            }
        }

        pub fn get(self, side: Side) -> u8 {
            self.0[Self::index(side)]
        }

        pub fn set(&mut self, side: Side, tile: u8) {
            self.0[Self::index(side)] = tile;
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Default)]
    pub struct Bounds {
        pub min: [f32; 3],
        pub max: [f32; 3],
    }

    impl Bounds {
        pub const CUBE: Bounds = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };
    }

    pub const piston_facing_mask: u8 = 7;
    pub const piston_flag: u8 = 8;
    pub const piston_head_depth: f32 = 4.0 / 16.0;
    pub const piston_shaft_half: f32 = 2.0 / 16.0;

    pub fn piston_facing(metadata: u8) -> Side {
        match metadata & piston_facing_mask {
            0 => Side::Down,
            1 => Side::Up,
            2 => Side::North,
            3 => Side::South,
            4 => Side::West,
            _ => Side::East,
        }
    }

    pub fn piston_facing_value(side: Side) -> u8 {
        match side {
            Side::Down => 0,
            Side::Up => 1,
            Side::North => 2,
            Side::South => 3,
            Side::West => 4,
            Side::East => 5,
            Side::Missing => 0,
        }
    }

    pub fn piston_head_textures(metadata: u8) -> FaceTextures {
        let facing = piston_facing(metadata);
        let mut textures = FaceTextures::init_fill(piston_side_tile);
        textures.set(facing.opposite(), piston_top_tile);
        textures.set(
            facing,
            if metadata & piston_flag != 0 {
                piston_top_sticky_tile
            } else {
                piston_top_tile
            },
        );
        textures
    }

    pub fn shrunk_towards(side: Side, depth: f32) -> Bounds {
        match side {
            Side::Down => Bounds { min: [0.0, depth, 0.0], max: [1.0, 1.0, 1.0] },
            Side::Up => Bounds { min: [0.0, 0.0, 0.0], max: [1.0, 1.0 - depth, 1.0] },
            Side::North => Bounds { min: [0.0, 0.0, depth], max: [1.0, 1.0, 1.0] },
            Side::South => Bounds { min: [0.0, 0.0, 0.0], max: [1.0, 1.0, 1.0 - depth] },
            Side::West => Bounds { min: [depth, 0.0, 0.0], max: [1.0, 1.0, 1.0] },
            Side::East => Bounds { min: [0.0, 0.0, 0.0], max: [1.0 - depth, 1.0, 1.0] },
            Side::Missing => Bounds::CUBE,
        }
    }

    pub const piston_item_metadata: u8 = 1;
    pub const piston_top_sticky_tile: u8 = 106;
    pub const piston_top_tile: u8 = 107;
    pub const piston_side_tile: u8 = 108;
    pub const piston_back_tile: u8 = 109;
    pub const piston_inner_tile: u8 = 110;

    /// `enum(u8)` of block ids. Kept as a newtype so every backing id is valid,
    /// like the original's `_` fallback.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
    pub struct Block(pub u8);

    impl Block {
        pub const air: Block = Block(0);
        pub const stone: Block = Block(1);
        pub const grass: Block = Block(2);
        pub const dirt: Block = Block(3);
        pub const cobblestone: Block = Block(4);
        pub const planks: Block = Block(5);
        pub const sapling: Block = Block(6);
        pub const sand: Block = Block(12);
        pub const gravel: Block = Block(13);
        pub const log: Block = Block(17);
        pub const leaves: Block = Block(18);
        pub const glass: Block = Block(20);
        pub const bed: Block = Block(26);
        pub const piston_sticky: Block = Block(29);
        pub const piston: Block = Block(33);
        pub const piston_head: Block = Block(34);
        pub const wool: Block = Block(35);
        pub const piston_moving: Block = Block(36);
        pub const rose: Block = Block(38);
        pub const dandelion: Block = Block(37);
        pub const slab_double: Block = Block(43);
        pub const slab: Block = Block(44);
        pub const tnt: Block = Block(46);
        pub const fire: Block = Block(51);
        pub const chest: Block = Block(54);
        pub const furnace: Block = Block(61);
        pub const pumpkin: Block = Block(86);

        pub fn from_u8(value: u8) -> Block {
            Block(value)
        }

        pub fn numeric(self) -> u8 {
            self.0
        }

        pub fn material(self) -> Material {
            match self.0 {
                0 => Material::Air,
                51 => Material::Fire,
                90 => Material::Portal,
                8 | 9 => Material::Water,
                10 | 11 => Material::Lava,
                2 => Material::Grass,
                3 => Material::Ground,
                12 | 13 => Material::Sand,
                5 | 17 | 25 | 47 | 54 | 58 | 63 | 64 | 68 | 84 | 95 | 72 => Material::Wood,
                18 => Material::Leaves,
                19 => Material::Sponge,
                35 | 26 => Material::Cloth,
                20 => Material::Glass,
                46 => Material::Tnt,
                78 => Material::Snow,
                80 => Material::BuiltSnow,
                79 => Material::Ice,
                82 => Material::Clay,
                86 | 91 => Material::Pumpkin,
                81 => Material::Cactus,
                50 | 55 | 69 | 75 | 76 | 77 | 93 | 94 | 27 | 28 | 65 | 66 => Material::Circuits,
                92 => Material::Cake,
                33 | 29 | 34 | 36 => Material::Piston,
                30 => Material::Web,
                _ => Material::Rock,
            }
        }

        pub fn is_opaque_cube(self) -> bool {
            !matches!(
                self.0,
                18 | 20 | 79 | 81 | 64 | 71 | 96 | 92 | 26 | 52 | 63 | 68 | 30 | 65 | 85 | 59
                    | 60 | 53 | 67 | 44 | 70 | 72 | 33 | 29 | 34 | 36 | 0 | 51 | 90
            )
        }

        pub fn render_as_normal_block(self) -> bool {
            if self == Block::cactus || self.material().is_liquid() {
                return false;
            }
            !matches!(
                self.0,
                6 | 30 | 31 | 32 | 37 | 38 | 39 | 40 | 83 | 51 | 90 | 50 | 75 | 76 | 55 | 66
                    | 27 | 28 | 69 | 77 | 70 | 72 | 65 | 85 | 59 | 60 | 93 | 94 | 64 | 71 | 96
                    | 26 | 63 | 68 | 53 | 67 | 92 | 78 | 44 | 33 | 29 | 34 | 36
            )
        }

        pub const cactus: Block = Block(81);

        pub fn side_inset(self) -> f32 {
            match self.0 {
                81 => 1.0 / 16.0,
                _ => 0.0,
            }
        }

        /// Only the vanilla cases the entity renderer can reach are kept.
        pub fn face_textures(self) -> FaceTextures {
            match self.0 {
                1 => FaceTextures::init_fill(1),                       // stone
                2 => top_and_side(0, 2, 3),                           // grass
                12 => FaceTextures::init_fill(18),                     // sand
                17 => top_and_side(21, 21, 20),                       // log
                26 => FaceTextures::init_fill(26),                     // bed
                35 => FaceTextures::init_fill(wool_tile(0)),           // wool
                44 | 43 => slab_textures(0),                          // slab / slab_double
                46 => top_and_side(9, 10, 8),                         // tnt
                51 => FaceTextures::init_fill(31),                     // fire
                54 => chest_item_textures(),                         // chest
                61 => top_and_side(62, 45, 44),                       // furnace
                81 => top_and_side(69, 71, 70),                       // cactus
                86 => pumpkin_textures(),                            // pumpkin
                33 | 29 => FaceTextures::init(
                    [piston_back_tile, piston_side_tile, piston_side_tile, piston_side_tile, piston_side_tile, piston_side_tile],
                ),
                34 => piston_head_textures(piston_item_metadata),
                36 => FaceTextures::init_fill(piston_side_tile),
                _ => FaceTextures::init_fill(0),
            }
        }

        pub fn flat_item_tile(self, metadata: u8) -> Option<u8> {
            match self.0 {
                // cross-shaped plants, from `vanillaCrossTile`
                6 => Some(match metadata & 3 {
                    1 => 63,
                    2 => 79,
                    _ => 15,
                }),
                31 => Some(39), // tall_grass
                30 => Some(11), // web
                32 => Some(55), // dead_bush
                37 => Some(13), // dandelion
                38 => Some(12), // rose
                39 => Some(29), // mushroom_brown
                40 => Some(28), // mushroom_red
                83 => Some(73), // reed
                // torch / fire / wire / lever / repeater / rail / ladder / crops
                50 | 51 | 55 | 69 | 93 | 94 | 66 | 27 | 28 | 65 | 59 => {
                    Some(self.face_textures().get(Side::Down))
                }
                _ => None,
            }
        }

        pub fn item_render_boxes(self) -> &'static [Bounds] {
            match self.0 {
                // fence: four posts; stairs: two slabs; everything else: a cube.
                85 => &FENCE_BOXES,
                53 | 67 => &STAIRS_BOXES,
                96 => &TRAPDOOR_BOXES,
                _ => &CUBE_BOXES,
            }
        }

        pub fn chest_item_textures() -> FaceTextures {
            chest_item_textures()
        }
    }

    fn top_and_side(top: u8, bottom: u8, side: u8) -> FaceTextures {
        FaceTextures::init([bottom, top, side, side, side, side])
    }

    fn chest_item_textures() -> FaceTextures {
        let mut textures = FaceTextures::init_fill(26);
        textures.set(Side::Down, 25);
        textures.set(Side::Up, 25);
        textures.set(Side::South, 27);
        textures
    }

    fn pumpkin_textures() -> FaceTextures {
        let mut textures = FaceTextures::init_fill(118);
        textures.set(Side::Down, 102);
        textures.set(Side::Up, 102);
        textures.set(Side::South, 119);
        textures
    }

    pub fn wool_tile(metadata: u8) -> u8 {
        if metadata == 0 {
            return 64;
        }
        let inverted: u8 = !metadata;
        (113 + ((inverted & 8) >> 3)).wrapping_add((inverted & 7).wrapping_mul(16))
    }

    pub fn log_side_tile(metadata: u8) -> u8 {
        match metadata {
            1 => 116,
            2 => 117,
            _ => 20,
        }
    }

    pub fn slab_textures(metadata: u8) -> FaceTextures {
        let _ = metadata;
        FaceTextures::init_fill(6)
    }

    pub const bed_pillow_bit: u8 = 8;

    pub fn bed_step(facing: u8) -> [i32; 2] {
        match facing {
            0 => [0, 1],
            1 => [-1, 0],
            2 => [0, -1],
            _ => [1, 0],
        }
    }

    pub fn bed_facing(metadata: u8) -> u8 {
        metadata & 3
    }

    static CUBE_BOXES: [Bounds; 1] = [Bounds::CUBE];
    static FENCE_BOXES: [Bounds; 4] = [
        Bounds { min: [0.0, 0.0, 6.0 / 16.0], max: [6.0 / 16.0, 1.0, 10.0 / 16.0] },
        Bounds { min: [10.0 / 16.0, 0.0, 6.0 / 16.0], max: [1.0, 1.0, 10.0 / 16.0] },
        Bounds { min: [6.0 / 16.0, 0.0, 0.0], max: [10.0 / 16.0, 1.0, 6.0 / 16.0] },
        Bounds { min: [6.0 / 16.0, 0.0, 10.0 / 16.0], max: [10.0 / 16.0, 1.0, 1.0] },
    ];
    static STAIRS_BOXES: [Bounds; 2] = [
        Bounds { min: [0.0, 0.0, 0.0], max: [1.0, 0.5, 1.0] },
        Bounds { min: [0.0, 0.5, 0.0], max: [1.0, 1.0, 0.5] },
    ];
    static TRAPDOOR_BOXES: [Bounds; 1] = [Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 3.0 / 16.0, 1.0],
    }];

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum Material {
        Air,
        Fire,
        Portal,
        Rock,
        Iron,
        Grass,
        Ground,
        Sand,
        Wood,
        Leaves,
        Plants,
        Sponge,
        Cloth,
        Glass,
        Tnt,
        Water,
        Lava,
        Snow,
        BuiltSnow,
        Ice,
        Clay,
        Pumpkin,
        Cactus,
        Circuits,
        Cake,
        Piston,
        Web,
    }

    impl Material {
        pub fn is_liquid(self) -> bool {
            matches!(self, Material::Water | Material::Lava)
        }
    }

    /// `block.TileTurn` used by the box-quad helper.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct TileTurn {
        pub mirrored: bool,
    }

    // A few helpers shared with the piston mesh builder signature.
    pub fn piston_extended(metadata: u8) -> bool {
        metadata & piston_flag != 0
    }

    pub fn piston_head_plate_bounds(metadata: u8) -> Bounds {
        let facing = piston_facing(metadata);
        shrunk_towards(facing.opposite(), 1.0 - piston_head_depth)
    }

    pub fn _unused(_pos: BlockPos) {}
}

pub use block::{Block, Side};

// ---------------------------------------------------------------------------
// light
// ---------------------------------------------------------------------------

pub mod light {
    use super::block::Block;
    use super::{BlockPos, ChunkView, World};

    pub const max_level: u8 = 15;

    /// The read-only cell interface both `World` and `ChunkView` expose in the
    /// original (`anytype` there).
    pub trait LightAccess {
        fn get_block(&self, pos: BlockPos) -> Block;
        fn get_sky_light(&self, pos: BlockPos) -> u8;
        fn get_block_light(&self, pos: BlockPos) -> u8;
        fn skylight_subtracted(&self) -> u8;
        fn brightness(&self) -> &[f32; 16];
    }

    impl LightAccess for World {
        fn get_block(&self, pos: BlockPos) -> Block {
            World::get_block(self, pos)
        }
        fn get_sky_light(&self, pos: BlockPos) -> u8 {
            World::get_sky_light(self, pos)
        }
        fn get_block_light(&self, pos: BlockPos) -> u8 {
            World::get_block_light(self, pos)
        }
        fn skylight_subtracted(&self) -> u8 {
            self.skylight_subtracted
        }
        fn brightness(&self) -> &[f32; 16] {
            &self.brightness
        }
    }

    impl LightAccess for ChunkView<'_> {
        fn get_block(&self, pos: BlockPos) -> Block {
            ChunkView::get_block(self, pos)
        }
        fn get_sky_light(&self, pos: BlockPos) -> u8 {
            ChunkView::get_sky_light(self, pos)
        }
        fn get_block_light(&self, pos: BlockPos) -> u8 {
            ChunkView::get_block_light(self, pos)
        }
        fn skylight_subtracted(&self) -> u8 {
            self.world_map.skylight_subtracted
        }
        fn brightness(&self) -> &[f32; 16] {
            &self.world_map.brightness
        }
    }

    pub fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        for (level, entry) in table.iter_mut().enumerate() {
            let darkness = 1.0 - level as f32 / 15.0;
            *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        }
        table
    }

    pub fn opacity(id: Block) -> u8 {
        match id.numeric() {
            8 | 9 | 79 => 3,          // water, ice
            18 | 30 => 1,            // leaves, web
            10 | 11 => 255,          // lava
            53 | 67 | 44 | 60 => 255, // stairs, slab, farmland
            _ => {
                if id.is_opaque_cube() {
                    255
                } else {
                    0
                }
            }
        }
    }

    fn stored_level_at<W: LightAccess + ?Sized>(world_map: &W, pos: BlockPos) -> u8 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted());
        sky.max(world_map.get_block_light(pos))
    }

    fn borrows_neighbor_light(id: Block) -> bool {
        matches!(id.numeric(), 44 | 53 | 67)
    }

    pub fn level_at<W: LightAccess + ?Sized>(world_map: &W, pos: BlockPos) -> u8 {
        if !borrows_neighbor_light(world_map.get_block(pos)) {
            return stored_level_at(world_map, pos);
        }
        let mut level = stored_level_at(world_map, pos.offset(0, 1, 0));
        level = level.max(stored_level_at(world_map, pos.offset(1, 0, 0)));
        level = level.max(stored_level_at(world_map, pos.offset(-1, 0, 0)));
        level = level.max(stored_level_at(world_map, pos.offset(0, 0, 1)));
        level = level.max(stored_level_at(world_map, pos.offset(0, 0, -1)));
        level
    }

    pub fn brightness_at<W: LightAccess + ?Sized>(world_map: &W, pos: BlockPos, minimum: u8) -> f32 {
        world_map.brightness()[level_at(world_map, pos).max(minimum) as usize]
    }

    /// PORT: the flood-fill pass is ported from `light.zig`; the seed queues
    /// are collected first so the chunk borrow ends before propagation.
    pub fn relight_chunk(world_map: &mut World, chunk_x: i32, chunk_z: i32) {
        let min_x = chunk_x * super::Chunk::WIDTH as i32;
        let min_z = chunk_z * super::Chunk::WIDTH as i32;

        let mut sky_seeds: Vec<BlockPos> = Vec::new();
        let mut lamp_seeds: Vec<BlockPos> = Vec::new();

        {
            let chunk = match world_map.chunks.get_mut(&(chunk_x, chunk_z)) {
                Some(chunk) => chunk,
                None => return,
            };
            generate_height_map(chunk);

            chunk.sky_light.fill(0);
            chunk.block_light.fill(0);

            for lx in 0..super::Chunk::WIDTH {
                for lz in 0..super::Chunk::WIDTH {
                    let sky_floor = chunk.get_height_value(lx as u32, lz as u32);
                    let x = min_x + lx as i32;
                    let z = min_z + lz as i32;

                    for ly in 0..super::Chunk::HEIGHT {
                        let y = ly as i32;
                        if ly >= sky_floor as usize {
                            chunk.set_sky_light(lx as u32, ly as u32, lz as u32, max_level);
                            if sky_can_spread(chunk, lx, ly, lz, sky_floor) {
                                sky_seeds.push(BlockPos::new(x, y, z));
                            }
                        }
                        let emitted = emission(chunk.get_block(lx as u32, ly as u32, lz as u32));
                        if emitted > 0 {
                            chunk.set_block_light(lx as u32, ly as u32, lz as u32, emitted);
                            lamp_seeds.push(BlockPos::new(x, y, z));
                        }
                    }
                }
            }
        }

        seed_border(world_map, &mut sky_seeds, Kind::Sky, chunk_x, chunk_z);
        seed_border(world_map, &mut lamp_seeds, Kind::Block, chunk_x, chunk_z);

        propagate(world_map, sky_seeds, Kind::Sky, min_x, min_z);
        propagate(world_map, lamp_seeds, Kind::Block, min_x, min_z);
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Sky,
        Block,
    }

    fn get_level(world_map: &World, kind: Kind, pos: BlockPos) -> u8 {
        match kind {
            Kind::Sky => world_map.get_sky_light(pos),
            Kind::Block => world_map.get_block_light(pos),
        }
    }

    fn set_level(world_map: &mut World, kind: Kind, pos: BlockPos, value: u8) {
        match kind {
            Kind::Sky => world_map.set_sky_light(pos, value),
            Kind::Block => world_map.set_block_light(pos, value),
        }
    }

    fn inside(pos: BlockPos, min_x: i32, min_z: i32) -> bool {
        pos.y >= 0
            && pos.y < super::Chunk::HEIGHT as i32
            && pos.x >= min_x
            && pos.x < min_x + super::Chunk::WIDTH as i32
            && pos.z >= min_z
            && pos.z < min_z + super::Chunk::WIDTH as i32
    }

    fn propagate(world_map: &mut World, seeds: Vec<BlockPos>, kind: Kind, min_x: i32, min_z: i32) {
        const OFFSETS: [[i32; 3]; 6] = [
            [-1, 0, 0],
            [1, 0, 0],
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, -1],
            [0, 0, 1],
        ];

        let mut queue = seeds;
        let mut head = 0;
        while head < queue.len() {
            let node = queue[head];
            head += 1;
            let level = get_level(world_map, kind, node);
            if level <= 1 {
                continue;
            }

            for offset in OFFSETS {
                let next = node.offset(offset[0], offset[1], offset[2]);
                if !inside(next, min_x, min_z) {
                    continue;
                }

                let cost = spread_cost(world_map.get_block(next));
                if level <= cost {
                    continue;
                }

                let spread = level - cost;
                if spread <= get_level(world_map, kind, next) {
                    continue;
                }

                set_level(world_map, kind, next, spread);
                queue.push(next);
            }
        }
    }

    fn spread_cost(id: Block) -> u8 {
        opacity(id).max(1)
    }

    fn generate_height_map(chunk: &mut super::Chunk) {
        for x in 0..super::Chunk::WIDTH {
            for z in 0..super::Chunk::WIDTH {
                let mut y: u32 = super::Chunk::HEIGHT as u32 - 1;
                while y > 0 && opacity(chunk.get_block(x as u32, y - 1, z as u32)) == 0 {
                    y -= 1;
                }
                chunk.set_height_value(x as u32, z as u32, y as u8);
            }
        }
    }

    fn sky_can_spread(
        chunk: &super::Chunk,
        lx: usize,
        ly: usize,
        lz: usize,
        sky_floor: u8,
    ) -> bool {
        if ly == sky_floor as usize {
            return true;
        }
        let last = super::Chunk::WIDTH - 1;
        if lx > 0 && chunk.get_height_value((lx - 1) as u32, lz as u32) as usize > ly {
            return true;
        }
        if lx < last && chunk.get_height_value((lx + 1) as u32, lz as u32) as usize > ly {
            return true;
        }
        if lz > 0 && chunk.get_height_value(lx as u32, (lz - 1) as u32) as usize > ly {
            return true;
        }
        if lz < last && chunk.get_height_value(lx as u32, (lz + 1) as u32) as usize > ly {
            return true;
        }
        false
    }

    pub fn emission(id: Block) -> u8 {
        match id.numeric() {
            10 | 11 | 89 | 51 | 95 => 15, // lava, glowstone, fire, locked chest
            50 => 14,                    // torch
            90 => 11,                    // portal
            62 => 13,                    // burning furnace
            74 | 94 => 9,                // glowing redstone ore, repeater on
            76 => 7,                     // redstone torch on
            _ => 0,
        }
    }

    fn seed_border(
        world_map: &World,
        seeds: &mut Vec<BlockPos>,
        kind: Kind,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        let last = super::Chunk::WIDTH - 1;
        let sides: [(i32, i32, Option<usize>, Option<usize>); 4] = [
            (chunk_x - 1, chunk_z, Some(last), None),
            (chunk_x + 1, chunk_z, Some(0), None),
            (chunk_x, chunk_z - 1, None, Some(last)),
            (chunk_x, chunk_z + 1, None, Some(0)),
        ];

        for (side_x, side_z, local_x, local_z) in sides {
            let neighbor = match world_map.get_chunk(side_x, side_z) {
                Some(chunk) => chunk,
                None => continue,
            };
            let origin_x = side_x * super::Chunk::WIDTH as i32;
            let origin_z = side_z * super::Chunk::WIDTH as i32;

            for along in 0..super::Chunk::WIDTH {
                let lx = local_x.unwrap_or(along);
                let lz = local_z.unwrap_or(along);
                for ly in 0..super::Chunk::HEIGHT {
                    let level = match kind {
                        Kind::Sky => neighbor.get_sky_light(lx as u32, ly as u32, lz as u32),
                        Kind::Block => neighbor.get_block_light(lx as u32, ly as u32, lz as u32),
                    };
                    if level > 1 {
                        seeds.push(BlockPos::new(
                            origin_x + lx as i32,
                            ly as i32,
                            origin_z + lz as i32,
                        ));
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// piston
// ---------------------------------------------------------------------------

pub mod piston {
    use super::block::{Block, Side};

    #[derive(Clone, Copy, Debug)]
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
        pub fn offset_at(&self, progress: f32) -> f32 {
            if self.extending {
                progress - 1.0
            } else {
                1.0 - progress
            }
        }

        pub fn offset(&self, partial_ticks: f32) -> f32 {
            self.offset_at(self.render_progress(partial_ticks))
        }

        pub fn render_progress(&self, partial_ticks: f32) -> f32 {
            let t = partial_ticks.min(1.0);
            self.prev_progress + (self.progress - self.prev_progress) * t
        }

        pub fn displacement(&self, partial_ticks: f32) -> [f32; 3] {
            let along = self.offset(partial_ticks);
            let delta = self.facing.step();
            [
                along * delta[0] as f32,
                along * delta[1] as f32,
                along * delta[2] as f32,
            ]
        }

        pub fn is_finished(&self) -> bool {
            self.prev_progress >= 1.0
        }
    }
}

// ---------------------------------------------------------------------------
// item
// ---------------------------------------------------------------------------

pub mod item {
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub struct Item(pub u16);

    impl Item {
        pub const coal: Item = Item(263);
        pub const snowball: Item = Item(332);
        pub const egg: Item = Item(344);
        pub const feather: Item = Item(288);

        pub fn icon_tile(self, _metadata: u16) -> Option<u8> {
            // PORT-STUB: the items atlas is loaded at runtime in the original.
            Some((self.0 % 256) as u8)
        }

        pub fn numeric(self) -> u16 {
            self.0
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
    pub enum ArmorSlot {
        Helmet,
        Chestplate,
        Leggings,
        Boots,
    }
}

// ---------------------------------------------------------------------------
// testing
// ---------------------------------------------------------------------------

pub mod testing {
    use super::block::Block;
    use super::{Chunk, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x as u32, y, z as u32, Block::stone);
                    y += 1;
                }
            }
        }
        world_map
    }
}

// ---------------------------------------------------------------------------
// chunk
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<block::Block>,
    metadata: Vec<u8>,
    sky_light: Vec<u8>,
    block_light: Vec<u8>,
    height_map: [u8; 256],
    temperature: [f32; 256],
    humidity: [f32; 256],
}

impl Chunk {
    pub const WIDTH: usize = 16;
    pub const HEIGHT: usize = 128;
    pub const VOLUME: usize = Self::WIDTH * Self::HEIGHT * Self::WIDTH;

    fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: vec![block::Block::air; Self::VOLUME],
            metadata: vec![0; Self::VOLUME],
            sky_light: vec![0; Self::VOLUME],
            block_light: vec![0; Self::VOLUME],
            height_map: [0; 256],
            temperature: [0.5; 256],
            humidity: [0.5; 256],
        }
    }

    fn index(x: u32, y: u32, z: u32) -> usize {
        ((x as usize) << 11) | ((z as usize) << 7) | y as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> block::Block {
        self.blocks[Self::index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: block::Block) {
        self.blocks[Self::index(x, y, z)] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata[Self::index(x, y, z)] & 0xF
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata[Self::index(x, y, z)] = value & 0xF;
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light[Self::index(x, y, z)] & 0xF
    }

    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light[Self::index(x, y, z)] = value & 0xF;
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light[Self::index(x, y, z)] & 0xF
    }

    pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.block_light[Self::index(x, y, z)] = value & 0xF;
    }

    pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
        self.height_map[((z as usize) << 4) | x as usize]
    }

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[((z as usize) << 4) | x as usize] = value;
    }

    pub fn get_temperature(&self, x: u32, z: u32) -> f32 {
        self.temperature[((z as usize) << 4) | x as usize]
    }

    pub fn get_humidity(&self, x: u32, z: u32) -> f32 {
        self.humidity[((z as usize) << 4) | x as usize]
    }

    pub fn set_climate(&mut self, x: u32, z: u32, temperature: f32, humidity: f32) {
        self.temperature[((z as usize) << 4) | x as usize] = temperature;
        self.humidity[((z as usize) << 4) | x as usize] = humidity;
    }
}

// ---------------------------------------------------------------------------
// world
// ---------------------------------------------------------------------------

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub skylight_subtracted: u8,
    pub brightness: [f32; 16],
    pub has_sky: bool,
}

impl World {
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
            skylight_subtracted: 0,
            brightness: light::brightness_table(0.05),
            has_sky: true,
        }
    }

    pub fn deinit(&mut self) {
        self.chunks.clear();
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> block::Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return block::Block::air;
        }
        let chunk = match self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) {
            Some(chunk) => chunk,
            None => return block::Block::air,
        };
        chunk.get_block(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: block::Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.chunks.get_mut(&(pos.x.div_euclid(16), pos.z.div_euclid(16))) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
            id,
        );
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= Chunk::HEIGHT as i32 {
            return 15;
        }
        let chunk = match self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_sky_light(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.chunks.get_mut(&(pos.x.div_euclid(16), pos.z.div_euclid(16))) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_sky_light(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_light(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.chunks.get_mut(&(pos.x.div_euclid(16), pos.z.div_euclid(16))) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block_light(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
            value,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(pos.x.div_euclid(16), pos.z.div_euclid(16)) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_metadata(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.chunks.get_mut(&(pos.x.div_euclid(16), pos.z.div_euclid(16))) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block_metadata(
            pos.x.rem_euclid(16) as u32,
            pos.y as u32,
            pos.z.rem_euclid(16) as u32,
            value,
        );
    }
}

// ---------------------------------------------------------------------------
// ChunkView
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct ChunkView<'a> {
    pub world_map: &'a World,
    pub x: i32,
    pub z: i32,
}

impl<'a> ChunkView<'a> {
    pub fn at(world_map: &'a World, x: i32, z: i32) -> ChunkView<'a> {
        ChunkView { world_map, x, z }
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&'a Chunk> {
        self.world_map.get_chunk(chunk_x, chunk_z)
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        self.world_map.get_block(pos)
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        self.world_map.get_sky_light(pos)
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        self.world_map.get_block_light(pos)
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.world_map.get_block_metadata(pos)
    }
}
