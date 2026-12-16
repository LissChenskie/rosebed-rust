//! Port of `tools/bench.zig`: time chunk generation, meshing and ticking over a
//! small fixed world and print a stable hash of the results.
//!
//! `src/game/`, `src/world/` and `src/render/` are being ported by other agents
//! in parallel, so this file carries the smallest local stand-ins for exactly
//! what the benchmark touches; each one is marked `PORT-STUB`.

use std::sync::OnceLock;
use std::time::Instant;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

const SEED: i64 = 123456789;
const RADIUS: i32 = 10;
const TICKS: usize = 2000;

#[derive(Debug)]
pub enum Error {
    /// Mirrors the allocator error Zig's `try` propagates.
    OutOfMemory,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::OutOfMemory => write!(f, "out of memory"),
        }
    }
}

impl std::error::Error for Error {}

/// Port of `nowNs`: nanoseconds of the monotonic `.awake` clock. Rust's
/// `Instant` is the same monotonic clock, measured from the first call here.
fn now_ns() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    start.elapsed().as_nanos() as u64
}

/// Port of `report`.
fn report(name: &str, start: u64, end: u64, hash: u64) {
    eprintln!(
        "{name:<6} {:>8.1} ms  {hash:016x}",
        (end - start) as f64 / 1_000_000.0
    );
}

/// Port of the `runs` helper struct.
mod runs {
    pub fn wanted(filter: Option<&str>, name: &str) -> bool {
        filter.is_none() || filter.unwrap() == name
    }
}

/// PORT-STUB: `std.hash.Wyhash` is not ported. This keeps the streaming
/// `init`/`update`/`final` shape with FNV-1a, so hashes are deterministic but
/// do not match the Zig tool's output.
pub struct Wyhash {
    state: u64,
}

impl Wyhash {
    pub fn init(seed: u64) -> Wyhash {
        Wyhash {
            state: 0xcbf2_9ce4_8422_2325 ^ seed,
        }
    }

    pub fn update(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= byte as u64;
            self.state = self.state.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    pub fn finalize(&self) -> u64 {
        self.state
    }
}

pub fn main(args: &[String]) -> Result<(), Error> {
    let only: Option<&str> = if args.len() > 1 {
        Some(&args[1])
    } else {
        None
    };

    let mut level = game::Level::init(world::Generator::init(world::Dimension::Overworld, SEED)?);
    level.attach();

    let mut start = now_ns();
    for cz in -RADIUS..=RADIUS {
        for cx in -RADIUS..=RADIUS {
            level.world_map.ensure_decorated(&mut level.generator, cx, cz)?;
        }
    }
    let mut hash = Wyhash::init(0);
    for cz in -RADIUS - 1..=RADIUS + 1 {
        for cx in -RADIUS - 1..=RADIUS + 1 {
            let Some(chunk) = level.world_map.get_chunk(cx, cz) else {
                continue;
            };
            hash.update(&chunk.blocks);
            hash.update(&chunk.metadata.data);
            hash.update(&chunk.sky_light.data);
            hash.update(&chunk.block_light.data);
        }
    }
    report("gen", start, now_ns(), hash.finalize());

    if runs::wanted(only, "mesh") {
        let mut mesh = render::chunk_mesher::Mesh::default();
        hash = Wyhash::init(0);
        start = now_ns();
        for smooth in [false, true] {
            for cz in -RADIUS + 1..RADIUS {
                for cx in -RADIUS + 1..RADIUS {
                    let chunk = level.world_map.get_chunk(cx, cz).unwrap();
                    render::chunk_mesher::build_into(
                        &mut mesh,
                        &level.world_map,
                        chunk,
                        render::chunk_mesher::Colorizer::Untinted,
                        render::chunk_mesher::Options { smooth, fancy: true },
                    )?;
                    for vertex in &mesh.solid.vertices {
                        hash.update(&vertex.as_bytes());
                    }
                    for vertex in &mesh.translucent.vertices {
                        hash.update(&vertex.as_bytes());
                    }
                }
            }
        }
        report("mesh", start, now_ns(), hash.finalize());
        // `defer mesh.deinit(gpa)` maps to dropping `mesh` at the end of scope.
        mesh.deinit();
    }

    if runs::wanted(only, "tick") {
        // `std.heap.ArenaAllocator`: a scratch buffer that is cleared (but keeps
        // its capacity) after every tick.
        let mut arena: Vec<u8> = Vec::new();
        let mut y: i32 = world::Chunk::HEIGHT - 2;
        while y > 0 && !level.world_map.get_block(BlockPos::new(8, y, 8)).is_solid() {
            y -= 1;
        }
        level.spawn = [8, y + 1, 8];
        let mut player = game::Player::spawn(Vec3::new(8.5, (y + 1) as f64, 8.5));
        level.enter(&mut player)?;

        start = now_ns();
        for _ in 0..TICKS {
            level.tick(&mut arena)?;
            arena.clear();
        }
        let end = now_ns();
        hash = Wyhash::init(0);
        hash.update(&level.world_map.rand_bytes());
        for entry in &level.entities.mobs {
            hash.update(&[entry.type_id]);
        }
        report("tick", start, end, hash.finalize());
    }

    Ok(())
}

// PORT-STUB shims: minimal stand-ins for the rosebed subsystems `bench.zig`
// imports (`world`, `render`, `game`). They keep the Zig field/method names and
// signatures that the benchmark uses, with simplified behavior.

mod world {
    #![allow(dead_code)]

    use std::collections::{HashMap, HashSet};

    use rosebed_core::world::JavaRandom;
    use rosebed_core::world::generation::PerlinNoise;

    use super::BlockPos;

    pub const CHUNK_WIDTH: usize = 16;
    pub const CHUNK_HEIGHT: usize = 128;
    pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

    /// PORT-STUB: `src/world/NibbleArray.zig` - the 4-bit light/metadata array.
    #[derive(Clone)]
    pub struct NibbleArray {
        pub data: [u8; CHUNK_VOLUME / 2],
    }

    impl NibbleArray {
        pub fn new() -> NibbleArray {
            NibbleArray {
                data: [0; CHUNK_VOLUME / 2],
            }
        }

        fn index(x: usize, y: usize, z: usize) -> usize {
            (x << 11) | (z << 7) | y
        }

        pub fn get(&self, x: usize, y: usize, z: usize) -> u8 {
            let i = Self::index(x, y, z);
            let byte = self.data[i >> 1];
            if i & 1 == 0 { byte & 0xF } else { byte >> 4 }
        }

        pub fn set(&mut self, x: usize, y: usize, z: usize, value: u8) {
            let i = Self::index(x, y, z);
            let b = i >> 1;
            if i & 1 == 0 {
                self.data[b] = (self.data[b] & 0xF0) | (value & 0xF);
            } else {
                self.data[b] = (self.data[b] & 0x0F) | ((value & 0xF) << 4);
            }
        }
    }

    /// PORT-STUB: `src/world/block.zig` `Block`, reduced to the ids the shim
    /// places (air/stone/grass).
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Block(pub u8);

    impl Block {
        pub const AIR: Block = Block(0);
        pub const STONE: Block = Block(1);
        pub const GRASS: Block = Block(2);

        /// PORT-STUB: the real `isSolid` reads the block's material; the shim
        /// treats everything that is not air as solid.
        pub fn is_solid(self) -> bool {
            self != Block::AIR
        }
    }

    /// PORT-STUB: `src/world/Chunk.zig`, reduced to the fields `bench.zig`
    /// hashes plus the block accessors the mesher needs.
    #[derive(Clone)]
    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        pub blocks: [u8; CHUNK_VOLUME],
        pub metadata: NibbleArray,
        pub sky_light: NibbleArray,
        pub block_light: NibbleArray,
    }

    impl Chunk {
        pub const HEIGHT: i32 = CHUNK_HEIGHT as i32;
        pub const WIDTH: i32 = CHUNK_WIDTH as i32;

        pub fn init(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: [0; CHUNK_VOLUME],
                metadata: NibbleArray::new(),
                sky_light: NibbleArray::new(),
                block_light: NibbleArray::new(),
            }
        }

        pub fn get_block(&self, x: usize, y: usize, z: usize) -> Block {
            Block(self.blocks[NibbleArray::index(x, y, z)])
        }

        pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: Block) {
            self.blocks[NibbleArray::index(x, y, z)] = id.0;
        }
    }

    /// PORT-STUB: `src/world/gen/generator.zig` `Dimension`, with the same
    /// discriminant values.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(i8)]
    pub enum Dimension {
        Overworld = 0,
        Nether = -1,
    }

    /// PORT-STUB: `src/world/gen/generator.zig` `Generator`. `generate_shape`
    /// uses rosebed-core's ported Perlin noise for a smooth heightmap instead
    /// of `TerrainGenerator`.
    pub struct Generator {
        dimension: Dimension,
        seed: i64,
        base: PerlinNoise,
    }

    impl Generator {
        pub fn init(dimension: Dimension, seed: i64) -> Result<Generator, super::Error> {
            let mut rand = JavaRandom::new(seed);
            Ok(Generator {
                dimension,
                seed,
                base: PerlinNoise::new(&mut rand),
            })
        }

        pub fn deinit(&mut self) {}

        pub fn dimension(&self) -> Dimension {
            self.dimension
        }

        pub fn world_seed(&self) -> i64 {
            self.seed
        }

        pub fn generate_shape(&mut self, chunk: &mut Chunk) {
            let base_x = chunk.x * Chunk::WIDTH;
            let base_z = chunk.z * Chunk::WIDTH;
            for x in 0..CHUNK_WIDTH {
                for z in 0..CHUNK_WIDTH {
                    let noise = self.base.noise(
                        f64::from(base_x + x as i32) * 0.05,
                        0.0,
                        f64::from(base_z + z as i32) * 0.05,
                    );
                    let surface = (64.0 + noise * 8.0).floor() as i32;
                    for y in 0..CHUNK_HEIGHT {
                        let y = y as i32;
                        let id = if y < surface {
                            Block::STONE
                        } else if y == surface {
                            Block::GRASS
                        } else {
                            Block::AIR
                        };
                        chunk.set_block(x, y as usize, z, id);
                        if y > surface {
                            chunk.sky_light.set(x, y as usize, z, 15);
                        }
                    }
                }
            }
        }
    }

    /// PORT-STUB: `src/world/World.zig`, reduced to the chunk map, the cached
    /// chunk lookup, `ensureDecorated` and `getBlock`.
    pub struct World {
        chunks: HashMap<(i32, i32), Chunk>,
        decorated: HashSet<(i32, i32)>,
        pub rand: JavaRandom,
    }

    impl World {
        pub fn init() -> World {
            World {
                chunks: HashMap::new(),
                decorated: HashSet::new(),
                rand: JavaRandom::new(0),
            }
        }

        pub fn deinit(&mut self) {
            self.chunks.clear();
            self.decorated.clear();
        }

        pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            self.chunks.get(&(chunk_x, chunk_z))
        }

        /// PORT-STUB: no persistence and no decoration pass; a missing chunk is
        /// shaped by the generator and then marked decorated.
        pub fn ensure_decorated(
            &mut self,
            generator: &mut Generator,
            chunk_x: i32,
            chunk_z: i32,
        ) -> Result<(), super::Error> {
            if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
                let mut chunk = Chunk::init(chunk_x, chunk_z);
                generator.generate_shape(&mut chunk);
                self.chunks.insert((chunk_x, chunk_z), chunk);
            }
            self.decorated.insert((chunk_x, chunk_z));
            Ok(())
        }

        pub fn get_block(&self, pos: BlockPos) -> Block {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return Block::AIR;
            }
            let Some(chunk) = self.get_chunk(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            ) else {
                return Block::AIR;
            };
            chunk.get_block(
                pos.x.rem_euclid(Chunk::WIDTH) as usize,
                pos.y as usize,
                pos.z.rem_euclid(Chunk::WIDTH) as usize,
            )
        }

        /// PORT-STUB: `JavaRandom` keeps its state private, so instead of
        /// hashing the raw bytes of `rand` this hashes values drawn from a
        /// clone of it.
        pub fn rand_bytes(&self) -> [u8; 16] {
            let mut copy = self.rand.clone();
            let mut out = [0u8; 16];
            for slot in out.chunks_exact_mut(4) {
                slot.copy_from_slice(&copy.next_int().to_le_bytes());
            }
            out
        }
    }
}

mod render {
    #![allow(dead_code)]

    pub mod chunk_mesher {
        use rosebed_core::world::block_pos::BlockPos;

        use super::super::world::{Chunk, World};

        /// PORT-STUB: `src/render/MeshBuilder.zig` `Vertex`.
        #[derive(Clone, Copy, Debug)]
        #[repr(C)]
        pub struct Vertex {
            pub x: f32,
            pub y: f32,
            pub z: f32,
            pub u: f32,
            pub v: f32,
            pub color: [u8; 4],
        }

        impl Vertex {
            /// The bytes Zig hashes with `std.mem.sliceAsBytes`; the struct has
            /// no padding, so this is its exact in-memory layout.
            pub fn as_bytes(&self) -> [u8; 24] {
                let mut out = [0u8; 24];
                out[0..4].copy_from_slice(&self.x.to_le_bytes());
                out[4..8].copy_from_slice(&self.y.to_le_bytes());
                out[8..12].copy_from_slice(&self.z.to_le_bytes());
                out[12..16].copy_from_slice(&self.u.to_le_bytes());
                out[16..20].copy_from_slice(&self.v.to_le_bytes());
                out[20..24].copy_from_slice(&self.color);
                out
            }
        }

        /// PORT-STUB: `src/render/MeshBuilder.zig`.
        #[derive(Default)]
        pub struct MeshBuilder {
            pub vertices: Vec<Vertex>,
            pub indices: Vec<u32>,
        }

        impl MeshBuilder {
            pub fn deinit(&mut self) {
                self.vertices.clear();
                self.indices.clear();
            }

            pub fn clear_retaining_capacity(&mut self) {
                self.vertices.clear();
                self.indices.clear();
            }
        }

        /// PORT-STUB: `src/render/chunk_mesher.zig` `Mesh`.
        #[derive(Default)]
        pub struct Mesh {
            pub solid: MeshBuilder,
            pub translucent: MeshBuilder,
        }

        impl Mesh {
            pub fn deinit(&mut self) {
                self.solid.deinit();
                self.translucent.deinit();
            }

            pub fn clear_retaining_capacity(&mut self) {
                self.solid.clear_retaining_capacity();
                self.translucent.clear_retaining_capacity();
            }
        }

        /// PORT-STUB: `Colorizer` - only `.untinted` is named by the benchmark.
        #[derive(Clone, Copy)]
        pub enum Colorizer {
            Untinted,
        }

        /// PORT-STUB: `Options` - only `smooth` and `fancy` are set.
        #[derive(Clone, Copy, Default)]
        pub struct Options {
            pub smooth: bool,
            pub fancy: bool,
        }

        /// PORT-STUB: a minimal face-culling mesher. It emits the top face of
        /// every solid block with air above; brightness is a flat placeholder.
        pub fn build_into(
            mesh: &mut Mesh,
            world_map: &World,
            chunk: &Chunk,
            _colorizer: Colorizer,
            options: Options,
        ) -> Result<(), super::super::Error> {
            mesh.clear_retaining_capacity();

            let base_x = chunk.x * Chunk::WIDTH;
            let base_z = chunk.z * Chunk::WIDTH;

            for x in 0..super::super::world::CHUNK_WIDTH {
                for z in 0..super::super::world::CHUNK_WIDTH {
                    for y in 0..Chunk::HEIGHT {
                        let at = BlockPos::new(base_x + x as i32, y, base_z + z as i32);
                        if !world_map.get_block(at).is_solid() {
                            continue;
                        }
                        if world_map.get_block(at.offset(0, 1, 0)).is_solid() {
                            continue;
                        }

                        let brightness = if options.smooth { 0.5f32 } else { 1.0 };
                        let level = (255.0 * brightness) as u8;
                        let color = [level, level, level, 255];
                        let base = mesh.solid.vertices.len() as u32;
                        for (dx, dz) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                            mesh.solid.vertices.push(Vertex {
                                x: x as f32 + dx,
                                y: y as f32 + 1.0,
                                z: z as f32 + dz,
                                u: dx,
                                v: dz,
                                color,
                            });
                        }
                        mesh.solid
                            .indices
                            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
                    }
                }
            }
            Ok(())
        }
    }
}

mod game {
    #![allow(dead_code)]

    use rosebed_core::math::Vec3;

    use super::world;

    /// PORT-STUB: `src/game/Entity.zig` - only the id field `enter` assigns.
    pub struct EntityBase {
        pub id: u32,
    }

    /// PORT-STUB: `src/game/Player.zig` - only `spawn`.
    pub struct Player {
        pub base: EntityBase,
        pub position: Vec3,
    }

    impl Player {
        pub fn spawn(position: Vec3) -> Player {
            Player {
                base: EntityBase { id: 0 },
                position,
            }
        }
    }

    /// PORT-STUB: `src/game/Entities.zig` - only the mob list and id counter.
    #[derive(Default)]
    pub struct Entities {
        pub mobs: Vec<Mob>,
        next_id: u32,
    }

    /// PORT-STUB: `src/game/Entities.zig` `Mob`; `mob.Id` is reduced to its tag
    /// byte.
    pub struct Mob {
        pub type_id: u8,
    }

    impl Entities {
        pub fn deinit(&mut self) {
            self.mobs.clear();
        }

        pub fn take_id(&mut self) -> u32 {
            let id = self.next_id;
            self.next_id += 1;
            id
        }
    }

    /// PORT-STUB: `src/game/Level.zig` - only the fields and methods the
    /// benchmark drives. Occupants are kept as ids because the Zig code stores
    /// pointers to the players.
    pub struct Level {
        pub world_map: world::World,
        pub generator: world::Generator,
        pub entities: Entities,
        pub spawn: [i32; 3],
        tick_count: u64,
        occupant_ids: Vec<u32>,
    }

    impl Level {
        pub fn init(generator: world::Generator) -> Level {
            Level {
                world_map: world::World::init(),
                generator,
                entities: Entities::default(),
                spawn: [0, 64, 0],
                tick_count: 0,
                occupant_ids: Vec::new(),
            }
        }

        /// PORT-STUB: the entity IO/probe wiring needs the full `Entities`.
        pub fn attach(&mut self) {}

        pub fn enter(&mut self, player: &mut Player) -> Result<(), super::Error> {
            player.base.id = self.entities.take_id();
            self.occupant_ids.push(player.base.id);
            Ok(())
        }

        /// PORT-STUB: the real tick is the whole world/entity simulation. This
        /// advances the RNG, occasionally adds a mob and records the mob count
        /// in the scratch buffer, so the benchmark still has state to hash.
        pub fn tick(&mut self, scratch: &mut Vec<u8>) -> Result<(), super::Error> {
            self.tick_count += 1;
            let roll = self.world_map.rand.next_int_bound(4);
            if self.tick_count % 50 == 0 {
                self.entities.mobs.push(Mob {
                    type_id: roll as u8,
                });
                scratch.extend_from_slice(&(self.entities.mobs.len() as u32).to_le_bytes());
            }
            Ok(())
        }
    }

    impl Drop for Level {
        fn drop(&mut self) {
            // `defer level.deinit(gpa)`.
            self.entities.deinit();
            self.world_map.deinit();
            self.generator.deinit();
            self.occupant_ids.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wanted_matches_the_optional_filter() {
        assert!(runs::wanted(None, "mesh"));
        assert!(runs::wanted(None, "tick"));
        assert!(runs::wanted(Some("mesh"), "mesh"));
        assert!(!runs::wanted(Some("mesh"), "tick"));
    }

    #[test]
    fn wyhash_is_deterministic_and_seed_dependent() {
        let mut a = Wyhash::init(0);
        a.update(b"hello");
        a.update(b" world");
        let mut b = Wyhash::init(0);
        b.update(b"hello world");
        assert_eq!(a.finalize(), b.finalize());

        let mut c = Wyhash::init(1);
        c.update(b"hello world");
        assert_ne!(a.finalize(), c.finalize());
    }

    #[test]
    fn vertex_bytes_match_the_no_padding_layout() {
        let vertex = render::chunk_mesher::Vertex {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            u: 4.0,
            v: 5.0,
            color: [6, 7, 8, 9],
        };
        assert_eq!(std::mem::size_of::<render::chunk_mesher::Vertex>(), 24);
        let bytes = vertex.as_bytes();
        assert_eq!(bytes[0..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[20..24], [6, 7, 8, 9]);
    }

    #[test]
    fn world_generation_fills_a_chunk_deterministically() {
        let mut generator = world::Generator::init(world::Dimension::Overworld, SEED).unwrap();
        let mut first = world::Chunk::init(3, -2);
        generator.generate_shape(&mut first);
        let mut second = world::Chunk::init(3, -2);
        generator.generate_shape(&mut second);
        assert_eq!(first.blocks, second.blocks);
        assert!(first.blocks.iter().any(|&id| id == world::Block::STONE.0));

        let mut elsewhere = world::Chunk::init(4, -2);
        generator.generate_shape(&mut elsewhere);
        assert_ne!(first.blocks, elsewhere.blocks);
    }

    #[test]
    fn get_block_bounds_follow_chunk_geometry() {
        let mut world_map = world::World::init();
        let mut generator = world::Generator::init(world::Dimension::Overworld, SEED).unwrap();
        world_map.ensure_decorated(&mut generator, 0, 0).unwrap();
        // Out of range y is always air; inside is the generated chunk.
        assert_eq!(world_map.get_block(BlockPos::new(0, -1, 0)), world::Block::AIR);
        assert_eq!(
            world_map.get_block(BlockPos::new(0, world::Chunk::HEIGHT, 0)),
            world::Block::AIR
        );
        assert!(world_map.get_chunk(0, 0).is_some());
        assert!(world_map.get_chunk(1, 0).is_none());
    }
}
