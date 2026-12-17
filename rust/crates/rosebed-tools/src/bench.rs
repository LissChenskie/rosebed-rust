//! Port of `tools/bench.zig`: time chunk generation, meshing and ticking over a
//! small fixed world and print a stable hash of the results.
//!
//! The world, render and game subsystems `bench.zig` imports now have real
//! ports in the workspace, but this tool cannot depend on them: every
//! world-side crate builds on `rosebed-assets`, which has an optional `fetch`
//! dependency back on `rosebed-tools`, so Cargo rejects the package cycle.
//! This file therefore carries the smallest local stand-ins for exactly what
//! the benchmark touches; each one is marked `PORT-STUB` with the crate that
//! now ports it.

use std::sync::OnceLock;
use std::time::Instant;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_render_core::mesh_builder::Vertex;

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

/// The bytes Zig hashes with `std.mem.sliceAsBytes`: [`Vertex`] is `repr(C)`
/// with five `f32`s then four color bytes, so this is its exact in-memory
/// layout without reading uninitialized padding.
fn vertex_bytes(vertex: &Vertex) -> [u8; 24] {
    let mut out = [0u8; 24];
    out[0..4].copy_from_slice(&vertex.x.to_le_bytes());
    out[4..8].copy_from_slice(&vertex.y.to_le_bytes());
    out[8..12].copy_from_slice(&vertex.z.to_le_bytes());
    out[12..16].copy_from_slice(&vertex.u.to_le_bytes());
    out[16..20].copy_from_slice(&vertex.v.to_le_bytes());
    out[20..24].copy_from_slice(&vertex.color);
    out
}

/// Port of the `runs` helper struct.
mod runs {
    pub fn wanted(filter: Option<&str>, name: &str) -> bool {
        filter.is_none() || filter.unwrap() == name
    }
}

/// PORT-STUB: `std.hash.Wyhash` has no Rust counterpart. Neither Rust's std
/// nor any workspace crate or current dependency provides it, so this keeps
/// the streaming `init`/`update`/`final` shape with FNV-1a: hashes are
/// deterministic but do not match the Zig tool's output.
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
                        hash.update(&vertex_bytes(vertex));
                    }
                    for vertex in &mesh.translucent.vertices {
                        hash.update(&vertex_bytes(vertex));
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
// imports (`world`, `render`, `game`). Their real ports exist in the
// workspace and are named on each marker, but this tool cannot depend on any
// of them: the world-side crates all reach `rosebed-assets`, which optionally
// depends back on `rosebed-tools` for its `fetch` feature, and Cargo rejects
// the resulting package cycle. Each shim keeps the Zig field/method names and
// signatures the benchmark uses, with simplified behavior.

mod world {
    #![allow(dead_code)]

    use std::collections::{HashMap, HashSet};

    use rosebed_core::world::JavaRandom;
    use rosebed_core::world::generation::PerlinNoise;

    use super::BlockPos;

    pub const CHUNK_WIDTH: usize = 16;
    pub const CHUNK_HEIGHT: usize = 128;
    pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

    /// PORT-STUB: `src/world/NibbleArray.zig` - now ported as
    /// `rosebed_chunk::nibble_array::NibbleArray`; kept for the package cycle
    /// (`rosebed-chunk` -> `rosebed-block` -> `rosebed-assets` ->
    /// `rosebed-tools`).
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

    /// PORT-STUB: `src/world/block.zig` `Block`, now ported as
    /// `rosebed_block::block::Block`; reduced to the ids the shim places
    /// (air/stone/grass) and kept for the package cycle.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Block(pub u8);

    impl Block {
        pub const AIR: Block = Block(0);
        pub const STONE: Block = Block(1);
        pub const GRASS: Block = Block(2);

        /// PORT-STUB: the real `isSolid` reads the block's material
        /// (`rosebed_block::block::Block::is_solid`); the shim treats
        /// everything that is not air as solid.
        pub fn is_solid(self) -> bool {
            self != Block::AIR
        }
    }

    /// PORT-STUB: `src/world/Chunk.zig`, now ported as
    /// `rosebed_chunk::chunk::Chunk`; reduced to the fields `bench.zig` hashes
    /// plus the block accessors the mesher needs, and kept for the package
    /// cycle.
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

    /// `src/world/gen/generator.zig` `Dimension` now lives in `rosebed-core`
    /// (already a dependency), so the shim re-exports the canonical enum
    /// instead of carrying a copy.
    pub use rosebed_core::world::dimension::Dimension;

    /// PORT-STUB: `src/world/gen/generator.zig` `Generator`, now ported as
    /// `rosebed_terrain::generator::Generator`; kept for the package cycle
    /// (`rosebed-terrain` -> `rosebed-block` -> `rosebed-assets` ->
    /// `rosebed-tools`). `generate_shape` uses
    /// rosebed-core's ported Perlin noise for a smooth heightmap instead of
    /// `TerrainGenerator`, whose entry points are also typed over
    /// rosebed-terrain's own shim `Chunk`/`World`.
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

    /// PORT-STUB: `src/world/World.zig`, now ported as
    /// `rosebed_world::world::World`; reduced to the chunk map, the cached
    /// chunk lookup, `ensureDecorated` and `getBlock`, and kept for the
    /// package cycle (`rosebed-world` -> `rosebed-assets` ->
    /// `rosebed-tools`).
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

        /// PORT-STUB: the real `rosebed_world::World` handles persistence and
        /// runs the decoration pass; this shim does neither and simply shapes a
        /// missing chunk with the generator, then marks it decorated.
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

        /// PORT-STUB: `rosebed_core::world::JavaRandom` still keeps its
        /// 48-bit seed private and exposes no raw-state accessor, so instead
        /// of hashing the bytes of `rand` this hashes values drawn from a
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
        use rosebed_render_core::mesh_builder::{MeshBuilder, Vertex};

        use super::super::world::{Chunk, World};

        /// PORT-STUB: `src/render/chunk_mesher.zig` `Mesh`, now ported as
        /// `rosebed_chunk_mesher::chunk_mesher::Mesh`; kept for the package
        /// cycle (`rosebed-chunk-mesher` -> `rosebed-world` ->
        /// `rosebed-assets` -> `rosebed-tools`).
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

        /// PORT-STUB: `Colorizer`, now ported as
        /// `rosebed_render_gl::colorizer::Colorizer` (only `.untinted` is
        /// named by the benchmark); kept for the package cycle
        /// (`rosebed-render-gl` -> `rosebed-assets` -> `rosebed-tools`).
        #[derive(Clone, Copy)]
        pub enum Colorizer {
            Untinted,
        }

        /// PORT-STUB: `Options`, now
        /// `rosebed_chunk_mesher::chunk_mesher::Options` (only `smooth` and
        /// `fancy` are set); kept for the package cycle.
        #[derive(Clone, Copy, Default)]
        pub struct Options {
            pub smooth: bool,
            pub fancy: bool,
        }

        /// PORT-STUB: a minimal face-culling mesher. The real
        /// `rosebed_chunk_mesher::chunk_mesher::build_into` takes the real
        /// `rosebed_world::World` and `rosebed_chunk::Chunk`, which this tool
        /// cannot depend on because of the package cycle. It emits the top
        /// face of every solid block with air above; brightness is a flat
        /// placeholder.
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

    /// PORT-STUB: `src/game/Entity.zig` - now ported as
    /// `rosebed_entity::entity::Entity`; only the id field `enter` assigns is
    /// needed. Kept for the package cycle (`rosebed-entity` ->
    /// `rosebed-world` -> `rosebed-assets` -> `rosebed-tools`).
    pub struct EntityBase {
        pub id: u32,
    }

    /// PORT-STUB: `src/game/Player.zig` - now ported as
    /// `rosebed_player::player::Player`; only `spawn` is needed. Kept for the
    /// package cycle (`rosebed-player` -> `rosebed-assets` ->
    /// `rosebed-tools`).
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

    /// PORT-STUB: `src/game/Entities.zig` - now ported as
    /// `rosebed_entities::entities::Entities`; only the mob list and id
    /// counter are needed. Kept for the package cycle (`rosebed-entities` ->
    /// `rosebed-assets` -> `rosebed-tools`).
    #[derive(Default)]
    pub struct Entities {
        pub mobs: Vec<Mob>,
        next_id: u32,
    }

    /// PORT-STUB: `src/game/Entities.zig` `Mob`, now
    /// `rosebed_entities::entities::Mob`, whose `type_id` is
    /// `rosebed_mobs::mob::Id` (`u16`); the shim reduces it to its tag byte.
    /// Kept for the package cycle.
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

    /// PORT-STUB: `src/game/Level.zig` - now ported as
    /// `rosebed_level::level::Level`; only the fields and methods the
    /// benchmark drives are mirrored. Kept for the package cycle
    /// (`rosebed-level` -> `rosebed-world` -> `rosebed-assets` ->
    /// `rosebed-tools`). Occupants are kept as ids because the Zig code stores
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

        /// PORT-STUB: the entity IO/probe wiring needs the full `Entities`;
        /// the real `rosebed_level::level::Level::attach` installs them.
        pub fn attach(&mut self) {}

        pub fn enter(&mut self, player: &mut Player) -> Result<(), super::Error> {
            player.base.id = self.entities.take_id();
            self.occupant_ids.push(player.base.id);
            Ok(())
        }

        /// PORT-STUB: the real tick is the whole world/entity simulation, now
        /// `rosebed_level::level::Level::tick`. This advances the RNG,
        /// occasionally adds a mob and records the mob count in the scratch
        /// buffer, so the benchmark still has state to hash.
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
        let vertex = Vertex {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            u: 4.0,
            v: 5.0,
            color: [6, 7, 8, 9],
        };
        assert_eq!(std::mem::size_of::<Vertex>(), 24);
        let bytes = vertex_bytes(&vertex);
        assert_eq!(bytes[0..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[20..24], [6, 7, 8, 9]);
    }

    #[test]
    fn rand_bytes_is_deterministic_and_leaves_the_random_untouched() {
        let mut world_map = world::World::init();
        world_map.rand = rosebed_core::world::JavaRandom::new(7);
        let first = world_map.rand_bytes();
        assert_eq!(first, world_map.rand_bytes());

        let mut other = world::World::init();
        other.rand = rosebed_core::world::JavaRandom::new(8);
        assert_ne!(first, other.rand_bytes());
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
