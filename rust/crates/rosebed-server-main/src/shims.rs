//! PORT-STUB: local stand-ins for the `world` pieces that
//! `src/server/main.zig` uses but that `rosebed-server`'s shims do not cover.
//!
//! Every item here is extracted from the real Zig source named in its section
//! header. Pure functions (light, chunk payload, difficulty) are ported
//! operation for operation; the parts that would drag in unported subsystems
//! are reduced and marked `PORT-STUB:`.

use rosebed_server::shims::world::Block;

// ---------------------------------------------------------------------------
// world.Difficulty (src/world/World.zig)
// ---------------------------------------------------------------------------

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub const COUNT: u8 = 4;

    pub fn from_name(name: &str) -> Option<Difficulty> {
        match name {
            "peaceful" => Some(Difficulty::Peaceful),
            "easy" => Some(Difficulty::Easy),
            "normal" => Some(Difficulty::Normal),
            "hard" => Some(Difficulty::Hard),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "Peaceful",
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }

    /// Wrapping successor, matching `@backingInt(self) +% 1`.
    pub fn next(self) -> Difficulty {
        match self {
            Difficulty::Peaceful => Difficulty::Easy,
            Difficulty::Easy => Difficulty::Normal,
            Difficulty::Normal => Difficulty::Hard,
            Difficulty::Hard => Difficulty::Peaceful,
        }
    }

    pub fn at_least(self, floor: Difficulty) -> bool {
        self as u8 >= floor as u8
    }

    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => amount / 3 + 1,
            Difficulty::Normal => amount,
            Difficulty::Hard => amount * 3 / 2,
        }
    }
}

// ---------------------------------------------------------------------------
// world.World.AuxSfx (src/world/World.zig)
// ---------------------------------------------------------------------------

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuxSfx {
    DispenserDispense = 1000,
    DispenserFail = 1001,
    DispenserLaunch = 1002,
    DoorToggle = 1003,
    Fizz = 1004,
    RecordPlay = 1005,
    DispenserSmoke = 2000,
    BlockBreak = 2001,
}

impl AuxSfx {
    pub fn from_id(id: i32) -> Option<AuxSfx> {
        match id {
            1000 => Some(AuxSfx::DispenserDispense),
            1001 => Some(AuxSfx::DispenserFail),
            1002 => Some(AuxSfx::DispenserLaunch),
            1003 => Some(AuxSfx::DoorToggle),
            1004 => Some(AuxSfx::Fizz),
            1005 => Some(AuxSfx::RecordPlay),
            2000 => Some(AuxSfx::DispenserSmoke),
            2001 => Some(AuxSfx::BlockBreak),
            _ => None,
        }
    }

    pub fn backing_int(self) -> i32 {
        self as i32
    }
}

// ---------------------------------------------------------------------------
// world.Dimension helpers (src/world/gen/generator.zig)
// ---------------------------------------------------------------------------

pub mod dimension {
    use rosebed_server::shims::world;

    pub fn coordinate_scale(dimension: world::Dimension) -> f64 {
        match dimension {
            world::Dimension::Overworld => 1.0,
            world::Dimension::Nether => 8.0,
        }
    }

    pub fn ambient_light(dimension: world::Dimension) -> f32 {
        match dimension {
            world::Dimension::Overworld => 0.05,
            world::Dimension::Nether => 0.1,
        }
    }
}

/// `Block.isSolid()` from `src/world/block.zig`.
pub fn block_is_solid(block: Block) -> bool {
    block.material().is_solid()
}

// ---------------------------------------------------------------------------
// world.light (src/world/light.zig) - brightnessTable is a direct port.
// ---------------------------------------------------------------------------

pub mod light {
    pub fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        for (level, entry) in table.iter_mut().enumerate() {
            let darkness = 1.0 - level as f32 / 15.0;
            *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
        }
        table
    }
}

// ---------------------------------------------------------------------------
// world.chunk_payload (src/world/chunk_payload.zig)
// ---------------------------------------------------------------------------

pub mod chunk_payload {
    use std::io;

    use rosebed_core::world::deflate::{self, Container};
    use rosebed_server::shims::world::Chunk;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Box {
        pub x: u32,
        pub y: u32,
        pub z: u32,
        pub size_x: u32,
        pub size_y: u32,
        pub size_z: u32,
    }

    impl Box {
        pub fn len(self) -> usize {
            self.size_x as usize * self.size_y as usize * self.size_z as usize * 5 / 2
        }

        pub fn fits(self) -> bool {
            if self.size_y % 2 != 0 || self.y % 2 != 0 {
                return false;
            }
            if self.x + self.size_x > rosebed_chunk::chunk::WIDTH as u32 {
                return false;
            }
            if self.y + self.size_y > rosebed_chunk::chunk::HEIGHT as u32 {
                return false;
            }
            if self.z + self.size_z > rosebed_chunk::chunk::WIDTH as u32 {
                return false;
            }
            self.size_x > 0 && self.size_y > 0 && self.size_z > 0
        }
    }

    fn run_index(x: u32, y: u32, z: u32) -> usize {
        ((x as usize) << 11) | ((z as usize) << 7) | y as usize
    }

    pub fn write_box(chunk: &Chunk, box_: Box, out: &mut [u8]) {
        let mut at: usize = 0;

        for x in box_.x..box_.x + box_.size_x {
            for z in box_.z..box_.z + box_.size_z {
                let start = run_index(x, box_.y, z);
                for index in 0..box_.size_y as usize {
                    out[at] = chunk.blocks[start + index].id();
                    at += 1;
                }
            }
        }

        for nibbles in [
            &chunk.metadata.data,
            &chunk.block_light.data,
            &chunk.sky_light.data,
        ] {
            for x in box_.x..box_.x + box_.size_x {
                for z in box_.z..box_.z + box_.size_z {
                    let start = run_index(x, box_.y, z) / 2;
                    let run = box_.size_y as usize / 2;
                    out[at..at + run].copy_from_slice(&nibbles[start..start + run]);
                    at += run;
                }
            }
        }
    }

    pub fn compress_box(chunk: &Chunk, box_: Box) -> io::Result<Vec<u8>> {
        assert!(box_.fits());

        let mut raw = vec![0u8; box_.len()];
        write_box(chunk, box_, &mut raw);
        deflate::compress(Container::Zlib, &raw)
    }
}

// ---------------------------------------------------------------------------
// world.save (src/world/save.zig)
// ---------------------------------------------------------------------------

pub mod save {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use rosebed_server::shims::world;

    pub const SAVES_DIR_NAME: &str = "saves";
    pub const REGION_DIR_NAME: &str = "region";
    pub const LEVEL_FILE: &str = "level.dat";

    /// The subset of `save.LevelInfo` that `main.zig` reads and writes.
    #[derive(Clone, Debug, Default)]
    pub struct LevelInfo {
        pub seed: i64,
        pub spawn: [i32; 3],
        pub time: i64,
        pub last_played: i64,
        pub size_on_disk: i64,
        pub name: Vec<u8>,
        pub raining: bool,
        pub rain_time: i32,
        pub thundering: bool,
        pub thunder_time: i32,
    }

    impl LevelInfo {
        /// The Zig signature takes the allocator; Rust frees itself.
        pub fn deinit(&mut self) {}
    }

    /// PORT-STUB: the real handle owns NBT-backed region files. The port keeps
    /// the folder layout and the lock stamp, and the level file I/O is reduced
    /// (see `read_level` / `write_level`).
    pub struct Save {
        pub dir: PathBuf,
        pub region_dir: PathBuf,
        pub lock_stamp: i64,
    }

    impl Save {
        pub fn use_dimension(&mut self, which: world::Dimension) -> io::Result<()> {
            let opened = self.dir.join(region_path(which));
            fs::create_dir_all(&opened)?;
            self.region_dir = opened;
            Ok(())
        }

        pub fn close(&mut self) {}

        /// Sums the files in the dimension's region directory, like the Zig
        /// `diskSize`.
        pub fn disk_size(&self) -> u64 {
            let mut total: u64 = 0;
            let Ok(entries) = fs::read_dir(&self.region_dir) else {
                return 0;
            };
            for entry in entries.flatten() {
                if let Ok(stat) = entry.metadata() {
                    if stat.is_file() {
                        total += stat.len();
                    }
                }
            }
            total
        }

        /// PORT-STUB: decoding `level.dat` belongs to the save layer; until it
        /// is wired in, no stored level is reported and the server starts a
        /// world from the CLI seed (or the clock).
        pub fn read_level(&self) -> io::Result<LevelInfo> {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "level.dat decoding is not ported",
            ))
        }

        /// PORT-STUB: persisting `level.dat` belongs to the save layer.
        pub fn write_level(&mut self, _info: &LevelInfo) -> io::Result<()> {
            Ok(())
        }
    }

    fn region_path(which: world::Dimension) -> &'static str {
        match which {
            world::Dimension::Overworld => "region",
            world::Dimension::Nether => "DIM-1/region",
        }
    }

    pub fn open_saves_dir(base: &Path) -> io::Result<PathBuf> {
        let dir = base.join(SAVES_DIR_NAME);
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn open(saves_dir: &Path, folder: &str) -> io::Result<Save> {
        let dir = saves_dir.join(folder);
        fs::create_dir_all(&dir)?;

        let region_dir = dir.join(REGION_DIR_NAME);
        fs::create_dir_all(&region_dir)?;

        Ok(Save {
            dir,
            region_dir,
            lock_stamp: 0,
        })
    }
}

// ---------------------------------------------------------------------------
// world.World save hooks (src/world/World.zig)
// ---------------------------------------------------------------------------

/// PORT-STUB: `world.World` from `rosebed-server` has no persistence yet, so
/// the save hooks have nothing to write. The signatures mirror the Zig
/// originals (`saveQueuedChunks` returns the number of queued chunks left).
pub trait WorldSaveExt {
    fn save_dirty_maps(&mut self) -> std::io::Result<()>;
    fn begin_save_round(&mut self) -> std::io::Result<()>;
    fn save_queued_chunks(&mut self, limit: usize) -> std::io::Result<usize>;
}

impl WorldSaveExt for rosebed_server::shims::world::World {
    fn save_dirty_maps(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    fn begin_save_round(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    fn save_queued_chunks(&mut self, _limit: usize) -> std::io::Result<usize> {
        Ok(0)
    }
}
