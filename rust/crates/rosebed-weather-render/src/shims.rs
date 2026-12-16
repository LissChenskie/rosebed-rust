//! Local shims for dependencies this crate cannot use yet.
//!
//! Each submodule stands in for exactly the surface the ported modules call,
//! with signatures extracted from the real Zig sources. All of them are
//! `PORT-STUB:`s: replace them with the real crate/module when the rest of the
//! port lands.

// PORT-STUB: `gl` is the external zigglgen OpenGL binding module. Only the
// entry point `anaglyph.zig` calls is extracted here, with the GLboolean
// constants it passes.
pub mod gl {
    /// `gl.TRUE`.
    pub const TRUE: u8 = 1;
    /// `gl.FALSE`.
    pub const FALSE: u8 = 0;

    /// The GL entry points `anaglyph.zig` calls. A real implementation arrives
    /// with the Rust gl bindings.
    pub trait Gl {
        fn color_mask(&mut self, red: u8, green: u8, blue: u8, alpha: u8);
    }
}

// PORT-STUB: `src/render/MeshBuilder.zig`. The full port lives in
// rosebed-render-core; this crate depends only on rosebed-core, so this is the
// smallest local copy of the surface `lightning.zig` and `weather.zig` use.
pub mod mesh_builder {
    use rosebed_core::math::Vec3;

    /// `MeshBuilder.Vertex`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Vertex {
        pub x: f32,
        pub y: f32,
        pub z: f32,
        pub u: f32,
        pub v: f32,
        pub color: [u8; 4],
    }

    /// `MeshBuilder`: an indexed quad list with a float origin.
    #[derive(Debug)]
    pub struct MeshBuilder {
        pub vertices: Vec<Vertex>,
        pub indices: Vec<u32>,
        pub origin: Vec3,
    }

    impl Default for MeshBuilder {
        fn default() -> MeshBuilder {
            MeshBuilder {
                vertices: Vec::new(),
                indices: Vec::new(),
                origin: Vec3::ZERO,
            }
        }
    }

    impl MeshBuilder {
        pub fn new() -> MeshBuilder {
            MeshBuilder::default()
        }

        /// `MeshBuilder.local`: f64 subtraction, then narrowing to f32.
        pub fn local(&self, x: f64, y: f64, z: f64) -> [f32; 3] {
            [
                (x - self.origin.x) as f32,
                (y - self.origin.y) as f32,
                (z - self.origin.z) as f32,
            ]
        }

        /// `MeshBuilder.deinit`. Rust frees on drop; kept so the ported tests
        /// can mirror the original teardown.
        pub fn deinit(&mut self) {
            self.vertices = Vec::new();
            self.indices = Vec::new();
        }

        /// `MeshBuilder.quad`. The allocator parameter is dropped: allocation
        /// failure aborts in Rust, so the original `!void` is infallible.
        pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
            let base = u32::try_from(self.vertices.len()).expect("vertex count exceeds u32");
            for (p, uv) in positions.into_iter().zip(uvs) {
                self.vertices.push(Vertex {
                    x: p[0],
                    y: p[1],
                    z: p[2],
                    u: uv[0],
                    v: uv[1],
                    color,
                });
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}

// PORT-STUB: `src/world/World.zig`, `src/world/Chunk.zig`,
// `src/world/light.zig`, `src/world/gen/biome.zig` and `src/world/testing.zig`
// are not available to this crate yet. This module extracts exactly the
// surface `weather.zig` touches, plus a tiny flat world for the ported tests.
pub mod world {
    use rosebed_core::world::block_pos::BlockPos;

    /// `Chunk.height`.
    pub const CHUNK_HEIGHT: i32 = 128;
    /// `Chunk.width`.
    pub const CHUNK_WIDTH: i32 = 16;

    /// `biome.Biome`, in declaration order.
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

    impl Biome {
        /// `Biome.snows`.
        pub fn snows(self) -> bool {
            matches!(self, Biome::Tundra | Biome::Taiga)
        }

        /// `Biome.rains`.
        pub fn rains(self) -> bool {
            self != Biome::Desert
        }

        /// `Biome.canSpawnLightningBolt`.
        pub fn can_spawn_lightning_bolt(self) -> bool {
            !self.snows() && self.rains()
        }
    }

    /// `biome.classify`.
    pub fn classify(temperature: f64, humidity: f64) -> Biome {
        let q_temp: i32 = (temperature * 63.0) as i32;
        let q_humidity: i32 = (humidity * 63.0) as i32;
        classify_exact(q_temp as f32 / 63.0, q_humidity as f32 / 63.0)
    }

    fn classify_exact(temperature: f32, humidity: f32) -> Biome {
        let rainfall = humidity * temperature;
        if temperature < 0.1 {
            return Biome::Tundra;
        }
        if rainfall < 0.2 {
            if temperature < 0.5 {
                return Biome::Tundra;
            }
            if temperature < 0.95 {
                return Biome::Savanna;
            }
            return Biome::Desert;
        }
        if rainfall > 0.5 && temperature < 0.7 {
            return Biome::Swampland;
        }
        if temperature < 0.5 {
            return Biome::Taiga;
        }
        if temperature < 0.97 {
            if rainfall < 0.35 {
                return Biome::Shrubland;
            }
            return Biome::Forest;
        }
        if rainfall < 0.45 {
            return Biome::Plains;
        }
        if rainfall < 0.9 {
            return Biome::SeasonalForest;
        }
        Biome::Rainforest
    }

    /// `light.brightnessTable`.
    pub const fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        let mut level = 0;
        while level < 16 {
            let darkness = 1.0 - level as f32 / 15.0;
            table[level] = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
            level += 1;
        }
        table
    }

    /// `light.brightness_table`, the table `World.brightness` holds.
    pub const BRIGHTNESS_TABLE: [f32; 16] = brightness_table(0.05);

    /// The `World` operations `weather.zig` uses. `brightness_at` is
    /// `world.light.brightnessAt(world_map, pos, minimum)`.
    pub trait World {
        fn biome_at(&self, x: i32, z: i32) -> Biome;
        fn find_top_solid_block(&self, x: i32, z: i32) -> i32;
        fn brightness_at(&self, pos: BlockPos, minimum: u8) -> f32;
    }

    /// Minimal stand-in for `world.World` plus `world.testing.flatWorld`:
    /// chunks are either absent or entirely stone below `floor_height`.
    #[derive(Debug, Default)]
    pub struct FlatWorld {
        chunks: std::collections::HashSet<(i32, i32)>,
        floor_height: i32,
    }

    impl FlatWorld {
        /// `World.init`: no chunks at all.
        pub fn empty() -> FlatWorld {
            FlatWorld::default()
        }

        /// `world.testing.flatWorld`: one chunk at (0, 0) with stone stacked
        /// up to `floor_height`.
        pub fn flat(floor_height: u32) -> FlatWorld {
            let mut world = FlatWorld::empty();
            world.chunks.insert((0, 0));
            world.floor_height = floor_height as i32;
            world
        }

        fn has_chunk(&self, x: i32, z: i32) -> bool {
            self.chunks
                .contains(&(x.div_euclid(CHUNK_WIDTH), z.div_euclid(CHUNK_WIDTH)))
        }
    }

    impl World for FlatWorld {
        fn biome_at(&self, x: i32, z: i32) -> Biome {
            if !self.has_chunk(x, z) {
                return Biome::Plains;
            }
            // Chunk climate defaults: temperature and humidity are both 0.5.
            classify(0.5, 0.5)
        }

        fn find_top_solid_block(&self, x: i32, z: i32) -> i32 {
            if self.has_chunk(x, z) && self.floor_height > 0 {
                self.floor_height
            } else {
                -1
            }
        }

        fn brightness_at(&self, _pos: BlockPos, minimum: u8) -> f32 {
            // `light.levelAt` reads stored sky/block light, which a freshly
            // built flat world never sets, so only the minimum survives the
            // `@max`.
            BRIGHTNESS_TABLE[usize::from(minimum)]
        }
    }
}
