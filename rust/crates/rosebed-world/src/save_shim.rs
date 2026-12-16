//! PORT-STUB: stands in for `src/world/save.zig` and `src/world/chunk_nbt.zig`.
//!
//! Only the slice `World.zig` uses is covered: opening a save directory,
//! reading/writing a chunk, and reading/writing a data tag. The real save
//! writes region files and a full chunk NBT payload; this shim keeps the same
//! observable contract (`readChunk` returns the chunk plus its entity and tile
//! entity tags and whether it was populated, missing chunks read as null) with
//! one NBT file per chunk, so the World save/load tests exercise the real
//! World bookkeeping. The Zig visitor callbacks are replaced by returning the
//! tag lists - the World restores them itself.

use std::fs;
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rosebed_core::world::nbt::{self, Compound, List, NamedTag, Tag, TagId};

use crate::block_shim::Block;
use crate::chunk_shim::{Chunk, NibbleArray, VOLUME, WIDTH};

pub struct Loaded {
    pub chunk: Chunk,
    pub entities: Vec<Tag>,
    pub tile_entities: Vec<Tag>,
    pub populated: bool,
}

pub struct Save {
    dir: PathBuf,
}

fn put(compound: &mut Compound, key: &[u8], tag: Tag) {
    nbt::put_duped(compound, key, tag);
}

fn byte_array_field<'a>(compound: &'a Compound, key: &[u8]) -> Option<&'a [u8]> {
    match compound.get(key) {
        Some(Tag::ByteArray(value)) => Some(value),
        _ => None,
    }
}

fn list_field(compound: &Compound, key: &[u8]) -> Vec<Tag> {
    match compound.get(key) {
        Some(Tag::List(list)) => list.items.clone(),
        _ => Vec::new(),
    }
}

fn chunk_to_tag(
    chunk: &Chunk,
    world_time: i64,
    populated: bool,
    entities: &[Tag],
    tile_entities: &[Tag],
) -> Tag {
    let mut compound = Compound::new();
    put(&mut compound, b"x", Tag::Int(chunk.x));
    put(&mut compound, b"z", Tag::Int(chunk.z));
    put(
        &mut compound,
        b"Blocks",
        Tag::ByteArray(chunk.blocks.iter().map(|block| block.0).collect()),
    );
    put(
        &mut compound,
        b"Data",
        Tag::ByteArray(chunk.metadata.raw().to_vec()),
    );
    put(
        &mut compound,
        b"SkyLight",
        Tag::ByteArray(chunk.sky_light.raw().to_vec()),
    );
    put(
        &mut compound,
        b"BlockLight",
        Tag::ByteArray(chunk.block_light.raw().to_vec()),
    );
    put(
        &mut compound,
        b"HeightMap",
        Tag::ByteArray(chunk.height_map.to_vec()),
    );
    put(
        &mut compound,
        b"Temperature",
        Tag::ByteArray(
            chunk
                .temperature
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
        ),
    );
    put(
        &mut compound,
        b"Humidity",
        Tag::ByteArray(
            chunk
                .humidity
                .iter()
                .flat_map(|value| value.to_le_bytes())
                .collect(),
        ),
    );
    put(&mut compound, b"Time", Tag::Long(world_time));
    put(
        &mut compound,
        b"Populated",
        Tag::Byte(if populated { 1 } else { 0 }),
    );
    put(
        &mut compound,
        b"Entities",
        Tag::List(List {
            element_type: TagId::Compound,
            items: entities.to_vec(),
        }),
    );
    put(
        &mut compound,
        b"TileEntities",
        Tag::List(List {
            element_type: TagId::Compound,
            items: tile_entities.to_vec(),
        }),
    );
    Tag::Compound(compound)
}

fn loaded_from_tag(tag: Tag) -> Loaded {
    let Tag::Compound(compound) = tag else {
        return Loaded {
            chunk: Chunk::new(0, 0),
            entities: Vec::new(),
            tile_entities: Vec::new(),
            populated: false,
        };
    };

    let x = nbt::int_field(&compound, b"x").unwrap_or(0);
    let z = nbt::int_field(&compound, b"z").unwrap_or(0);
    let mut chunk = Chunk::new(x, z);

    if let Some(blocks) = byte_array_field(&compound, b"Blocks") {
        for (slot, value) in chunk.blocks.iter_mut().zip(blocks.iter()) {
            *slot = Block(*value);
        }
    }
    if let Some(data) = byte_array_field(&compound, b"Data") {
        if let Ok(raw) = <[u8; VOLUME / 2]>::try_from(data) {
            chunk.metadata = NibbleArray::from_raw(raw);
        }
    }
    if let Some(data) = byte_array_field(&compound, b"SkyLight") {
        if let Ok(raw) = <[u8; VOLUME / 2]>::try_from(data) {
            chunk.sky_light = NibbleArray::from_raw(raw);
        }
    }
    if let Some(data) = byte_array_field(&compound, b"BlockLight") {
        if let Ok(raw) = <[u8; VOLUME / 2]>::try_from(data) {
            chunk.block_light = NibbleArray::from_raw(raw);
        }
    }
    if let Some(heights) = byte_array_field(&compound, b"HeightMap") {
        if heights.len() == WIDTH * WIDTH {
            chunk.height_map.copy_from_slice(heights);
        }
    }
    if let Some(raw) = byte_array_field(&compound, b"Temperature") {
        for (slot, bytes) in chunk.temperature.iter_mut().zip(raw.chunks_exact(4)) {
            *slot = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
    }
    if let Some(raw) = byte_array_field(&compound, b"Humidity") {
        for (slot, bytes) in chunk.humidity.iter_mut().zip(raw.chunks_exact(4)) {
            *slot = f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
    }

    let populated = matches!(compound.get(b"Populated".as_slice()), Some(Tag::Byte(value)) if *value != 0);
    chunk.modified = false;

    Loaded {
        chunk,
        entities: list_field(&compound, b"Entities"),
        tile_entities: list_field(&compound, b"TileEntities"),
        populated,
    }
}

impl Save {
    pub fn open(saves_dir: &Path, folder: &str) -> io::Result<Save> {
        let dir = saves_dir.join(folder);
        fs::create_dir_all(dir.join("region"))?;
        fs::create_dir_all(dir.join("data"))?;
        Ok(Save { dir })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn chunk_path(&self, chunk_x: i32, chunk_z: i32) -> PathBuf {
        self.dir
            .join("region")
            .join(format!("c_{chunk_x}_{chunk_z}.nbt"))
    }

    pub fn has_chunk(&self, chunk_x: i32, chunk_z: i32) -> bool {
        self.chunk_path(chunk_x, chunk_z).exists()
    }

    pub fn read_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> io::Result<Option<Loaded>> {
        let path = self.chunk_path(chunk_x, chunk_z);
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err),
        };
        let mut reader = BufReader::new(file);
        let NamedTag { tag, .. } = nbt::read_named(&mut reader)?;
        Ok(Some(loaded_from_tag(tag)))
    }

    pub fn write_chunk(
        &mut self,
        chunk: &Chunk,
        world_time: i64,
        populated: bool,
        entities: &[Tag],
        tile_entities: &[Tag],
    ) -> io::Result<()> {
        let tag = chunk_to_tag(chunk, world_time, populated, entities, tile_entities);
        let path = self.chunk_path(chunk.x, chunk.z);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = BufWriter::new(fs::File::create(path)?);
        nbt::write_named(&mut file, b"", &tag)?;
        file.flush()
    }

    fn data_path(&self, name: &str) -> PathBuf {
        self.dir.join("data").join(format!("{name}.dat"))
    }

    pub fn read_data_tag(&self, name: &str, _compressed: bool) -> io::Result<Tag> {
        let file = fs::File::open(self.data_path(name))?;
        let mut reader = BufReader::new(file);
        Ok(nbt::read_named(&mut reader)?.tag)
    }

    pub fn write_data_tag(&self, name: &str, tag: &Tag, _compressed: bool) -> io::Result<()> {
        let mut file = BufWriter::new(fs::File::create(self.data_path(name))?);
        nbt::write_named(&mut file, b"", tag)?;
        file.flush()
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
