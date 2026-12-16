//! PORT-STUB: thin adapter onto the real `rosebed-save` port.
//!
//! `rosebed-save` owns world folders, the session lock, region-backed chunk
//! storage and the `data/` payloads. Its chunk entry points speak its local
//! `Chunk`/`block::Id` stand-ins, so this adapter converts between those and
//! the real `rosebed-chunk`/`rosebed-block` types, and flattens `SaveError`
//! into the `std::io::Result` the World port returns. No save format logic is
//! duplicated here.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rosebed_block::block::Block;
use rosebed_chunk::chunk::Chunk;
use rosebed_core::world::nbt::Tag;
use rosebed_save::save::{self, SaveError};

fn io_error(error: SaveError) -> io::Error {
    match error {
        SaveError::Io(err) => err,
        other => io::Error::other(other),
    }
}

pub struct Loaded {
    pub chunk: Chunk,
    pub entities: Vec<Tag>,
    pub tile_entities: Vec<Tag>,
    pub populated: bool,
}

pub struct Save {
    inner: save::Save,
    dir: PathBuf,
}

fn to_save_chunk(chunk: &Chunk) -> save::Chunk {
    let mut stored = save::Chunk::init(chunk.x, chunk.z);
    for (slot, block) in stored.blocks.iter_mut().zip(chunk.blocks.iter()) {
        *slot = block.id();
    }
    stored.metadata.data = chunk.metadata.data;
    stored.sky_light.data = chunk.sky_light.data;
    stored.block_light.data = chunk.block_light.data;
    stored.height_map = chunk.height_map;
    stored
}

fn from_save_chunk(stored: &save::Chunk) -> Chunk {
    let mut chunk = Chunk::init(stored.x, stored.z);
    for (slot, raw) in chunk.blocks.iter_mut().zip(stored.blocks.iter()) {
        *slot = Block::from_id(*raw);
    }
    chunk.metadata.data = stored.metadata.data;
    chunk.sky_light.data = stored.sky_light.data;
    chunk.block_light.data = stored.block_light.data;
    chunk.height_map = stored.height_map;
    chunk
}

impl Save {
    pub fn open(saves_dir: &Path, folder: &str) -> io::Result<Save> {
        let inner = save::open(saves_dir, folder).map_err(io_error)?;
        Ok(Save {
            inner,
            dir: saves_dir.join(folder),
        })
    }

    pub fn has_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        self.inner.has_chunk(chunk_x, chunk_z)
    }

    pub fn read_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> io::Result<Option<Loaded>> {
        let loaded = self
            .inner
            .read_chunk(chunk_x, chunk_z, None, None)
            .map_err(io_error)?;
        Ok(loaded.map(|loaded| Loaded {
            chunk: from_save_chunk(&loaded.chunk),
            entities: loaded.entities,
            tile_entities: loaded.tile_entities,
            populated: loaded.populated,
        }))
    }

    pub fn write_chunk(
        &mut self,
        chunk: &Chunk,
        world_time: i64,
        populated: bool,
        entities: &[Tag],
        tile_entities: &[Tag],
    ) -> io::Result<()> {
        self.inner
            .write_chunk(
                &to_save_chunk(chunk),
                world_time,
                populated,
                entities.to_vec(),
                tile_entities.to_vec(),
            )
            .map_err(io_error)
    }

    pub fn read_data_tag(&self, name: &str, compressed: bool) -> io::Result<Tag> {
        save::read_data_tag(&self.dir, name, compressed).map_err(io_error)
    }

    pub fn write_data_tag(&self, name: &str, tag: &Tag, compressed: bool) -> io::Result<()> {
        save::write_data_tag(&self.dir, name, tag, compressed).map_err(io_error)
    }
}

// ---------------------------------------------------------------------------
// Test scratch directory (stands in for `std.testing.tmpDir`)
// ---------------------------------------------------------------------------

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new() -> TempDir {
        let mut path = std::env::temp_dir();
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        path.push(format!(
            "rosebed-world-{}-{}-{}",
            std::process::id(),
            id,
            nanos
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
