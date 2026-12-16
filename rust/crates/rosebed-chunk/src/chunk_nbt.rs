//! Port of `src/world/chunk_nbt.zig`: a chunk as the NBT `Level` compound
//! used by the Beta 1.7.3 save format, plus the modded block palette.

use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

use rosebed_block::block::Block;
use crate::chunk::{Chunk, VOLUME, WIDTH};

pub const LEVEL_KEY: &str = "Level";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    MissingLevel,
    MissingField,
    WrongFieldType,
    WrongArrayLength,
}

fn field<'a>(compound: &'a Compound, key: &[u8]) -> Result<&'a Tag, Error> {
    compound.get(key).ok_or(Error::MissingField)
}

fn int_field(compound: &Compound, key: &[u8]) -> Result<i32, Error> {
    match field(compound, key)? {
        Tag::Int(value) => Ok(*value),
        _ => Err(Error::WrongFieldType),
    }
}

fn bytes_field<'a>(
    compound: &'a Compound,
    key: &[u8],
    expected: usize,
) -> Result<&'a [u8], Error> {
    let bytes = match field(compound, key)? {
        Tag::ByteArray(value) => value,
        _ => return Err(Error::WrongFieldType),
    };
    if bytes.len() != expected {
        return Err(Error::WrongArrayLength);
    }
    Ok(bytes)
}

pub const PALETTE_KEY: &str = "BlockPalette";

fn modded_palette(chunk: &Chunk) -> Option<Tag> {
    let mut used = [false; 256];
    for id in chunk.blocks.iter() {
        used[id.id() as usize] = true;
    }

    let mut entries: Vec<Tag> = Vec::new();
    for raw in 0..256usize {
        if !used[raw] {
            continue;
        }
        let id = Block::from_id(raw as u8);
        if id.is_vanilla() {
            continue;
        }
        let key = id.def().key;
        if key.is_empty() {
            continue;
        }

        let mut entry = Compound::new();
        nbt::put_duped(&mut entry, b"Id", Tag::Short(raw as i16));
        nbt::put_duped(&mut entry, b"Key", Tag::String(key.as_bytes().to_vec()));
        entries.push(Tag::Compound(entry));
    }

    if entries.is_empty() {
        return None;
    }
    Some(Tag::List(List {
        element_type: TagId::Compound,
        items: entries,
    }))
}

fn remap_from_palette(level: &Compound, chunk: &mut Chunk) {
    let list = match level.get(PALETTE_KEY.as_bytes()) {
        Some(Tag::List(value)) => value,
        _ => return,
    };

    let mut remap: [Block; 256] = std::array::from_fn(|id| Block::from_id(id as u8));

    let mut changed = false;
    for item in &list.items {
        let entry = match item {
            Tag::Compound(value) => value,
            _ => continue,
        };
        let saved: u8 = match entry.get(b"Id".as_slice()) {
            Some(Tag::Short(value)) => u8::try_from(*value).expect("saved block id out of range"),
            Some(Tag::Byte(value)) => *value as u8,
            _ => continue,
        };
        let key = match entry.get(b"Key".as_slice()) {
            Some(Tag::String(value)) => value,
            _ => continue,
        };

        let current = std::str::from_utf8(key)
            .ok()
            .and_then(Block::from_key)
            .unwrap_or(Block::air);
        if current == Block::from_id(saved) {
            continue;
        }
        remap[saved as usize] = current;
        changed = true;
    }
    if !changed {
        return;
    }

    for id in chunk.blocks.iter_mut() {
        *id = remap[id.id() as usize];
    }
}

pub fn store(
    chunk: &Chunk,
    world_time: i64,
    populated: bool,
    entities: &[Tag],
    tile_entities: &[Tag],
) -> Tag {
    let mut level = Compound::new();

    nbt::put_duped(&mut level, b"xPos", Tag::Int(chunk.x));
    nbt::put_duped(&mut level, b"zPos", Tag::Int(chunk.z));
    nbt::put_duped(&mut level, b"LastUpdate", Tag::Long(world_time));
    nbt::put_duped(
        &mut level,
        b"Blocks",
        Tag::ByteArray(chunk.blocks.iter().map(|id| id.id()).collect()),
    );
    nbt::put_duped(
        &mut level,
        b"Data",
        Tag::ByteArray(chunk.metadata.data.to_vec()),
    );
    nbt::put_duped(
        &mut level,
        b"SkyLight",
        Tag::ByteArray(chunk.sky_light.data.to_vec()),
    );
    nbt::put_duped(
        &mut level,
        b"BlockLight",
        Tag::ByteArray(chunk.block_light.data.to_vec()),
    );
    nbt::put_duped(
        &mut level,
        b"HeightMap",
        Tag::ByteArray(chunk.height_map.to_vec()),
    );
    nbt::put_duped(
        &mut level,
        b"TerrainPopulated",
        Tag::Byte(if populated { 1 } else { 0 }),
    );
    if let Some(palette) = modded_palette(chunk) {
        nbt::put_duped(&mut level, PALETTE_KEY.as_bytes(), palette);
    }
    nbt::put_duped(
        &mut level,
        b"Entities",
        Tag::List(List {
            element_type: TagId::Compound,
            items: entities.to_vec(),
        }),
    );
    nbt::put_duped(
        &mut level,
        b"TileEntities",
        Tag::List(List {
            element_type: TagId::Compound,
            items: tile_entities.to_vec(),
        }),
    );

    let mut root = Compound::new();
    nbt::put_duped(&mut root, LEVEL_KEY.as_bytes(), Tag::Compound(level));
    Tag::Compound(root)
}

pub struct Loaded<'a> {
    pub chunk: Chunk,
    pub populated: bool,
    pub entities: &'a [Tag],
    pub tile_entities: &'a [Tag],
}

fn compound_list<'a>(level: &'a Compound, key: &[u8]) -> &'a [Tag] {
    let Some(tag) = level.get(key) else {
        return &[];
    };
    match tag {
        Tag::List(list) => &list.items,
        _ => &[],
    }
}

pub fn load<'a>(root: &'a Tag) -> Result<Loaded<'a>, Error> {
    let outer = match root {
        Tag::Compound(c) => c,
        _ => return Err(Error::WrongFieldType),
    };
    let level = match outer.get(LEVEL_KEY.as_bytes()).ok_or(Error::MissingLevel)? {
        Tag::Compound(c) => c,
        _ => return Err(Error::WrongFieldType),
    };

    let mut chunk = Chunk::init(int_field(level, b"xPos")?, int_field(level, b"zPos")?);

    for (block, &raw) in chunk
        .blocks
        .iter_mut()
        .zip(bytes_field(level, b"Blocks", VOLUME)?)
    {
        *block = Block::from_id(raw);
    }
    chunk
        .metadata
        .data
        .copy_from_slice(bytes_field(level, b"Data", VOLUME / 2)?);
    chunk
        .sky_light
        .data
        .copy_from_slice(bytes_field(level, b"SkyLight", VOLUME / 2)?);
    chunk
        .block_light
        .data
        .copy_from_slice(bytes_field(level, b"BlockLight", VOLUME / 2)?);
    chunk
        .height_map
        .copy_from_slice(bytes_field(level, b"HeightMap", WIDTH * WIDTH)?);

    let populated = match field(level, b"TerrainPopulated")? {
        Tag::Byte(value) => *value != 0,
        _ => return Err(Error::WrongFieldType),
    };

    remap_from_palette(level, &mut chunk);

    Ok(Loaded {
        chunk,
        populated,
        entities: compound_list(level, b"Entities"),
        tile_entities: compound_list(level, b"TileEntities"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_block::block::Def;
    use std::sync::{Mutex, MutexGuard};

    /// The block registry is process-global (the Zig test runner is
    /// sequential, cargo's is not), so tests that register modded ids take
    /// this lock to keep from seeing each other's entries.
    static REGISTRY_LOCK: Mutex<()> = Mutex::new(());

    fn registry_guard() -> MutexGuard<'static, ()> {
        REGISTRY_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sample_chunk() -> Chunk {
        let mut chunk = Chunk::init(-3, 7);
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                chunk.set_block(x, 0, z, Block::bedrock);
                chunk.set_block(x, 1, z, Block::stone);
                chunk.set_block_metadata(x, 1, z, (x % 16) as u8);
                chunk.set_sky_light(x, 2, z, 15);
                chunk.set_block_light(x, 1, z, (z % 16) as u8);
                chunk.set_height_value(x, z, (2 + x) as u8);
            }
        }
        chunk
    }

    fn level_of(tag: &Tag) -> &Compound {
        let Tag::Compound(root) = tag else {
            panic!("root is not a compound");
        };
        let Some(Tag::Compound(level)) = root.get(LEVEL_KEY.as_bytes()) else {
            panic!("missing Level compound");
        };
        level
    }

    #[test]
    fn a_chunk_survives_a_round_trip_through_nbt_tags() {
        let original = sample_chunk();

        let tag = store(&original, 1234, true, &[], &[]);

        let loaded = load(&tag).unwrap();
        assert_eq!(original.x, loaded.chunk.x);
        assert_eq!(original.z, loaded.chunk.z);
        assert!(loaded.populated);
        assert_eq!(original.blocks, loaded.chunk.blocks);
        assert_eq!(original.metadata.data, loaded.chunk.metadata.data);
        assert_eq!(original.sky_light.data, loaded.chunk.sky_light.data);
        assert_eq!(original.block_light.data, loaded.chunk.block_light.data);
        assert_eq!(original.height_map, loaded.chunk.height_map);
    }

    #[test]
    fn a_chunk_survives_a_round_trip_through_the_nbt_wire_format() {
        let original = sample_chunk();

        let tag = store(&original, 99, false, &[], &[]);

        let mut buffer: Vec<u8> = Vec::new();
        nbt::write_named(&mut buffer, b"", &tag).unwrap();

        let mut reader = std::io::Cursor::new(&buffer);
        let decoded = nbt::read_named(&mut reader).unwrap();

        let loaded = load(&decoded.tag).unwrap();
        assert_eq!(original.x, loaded.chunk.x);
        assert!(!loaded.populated);
        assert_eq!(original.blocks, loaded.chunk.blocks);
        assert_eq!(original.sky_light.data, loaded.chunk.sky_light.data);
    }

    #[test]
    fn the_stored_layout_is_the_originals_level_compound() {
        let original = sample_chunk();

        let tag = store(&original, 5, true, &[], &[]);

        let level = level_of(&tag);
        assert_eq!(Some(&Tag::Int(-3)), level.get(b"xPos".as_slice()));
        assert_eq!(Some(&Tag::Int(7)), level.get(b"zPos".as_slice()));
        assert_eq!(Some(&Tag::Long(5)), level.get(b"LastUpdate".as_slice()));
        match level.get(b"Blocks".as_slice()) {
            Some(Tag::ByteArray(blocks)) => assert_eq!(VOLUME, blocks.len()),
            other => panic!("Blocks is {other:?}"),
        }
        match level.get(b"Data".as_slice()) {
            Some(Tag::ByteArray(data)) => assert_eq!(VOLUME / 2, data.len()),
            other => panic!("Data is {other:?}"),
        }
        match level.get(b"HeightMap".as_slice()) {
            Some(Tag::ByteArray(height_map)) => assert_eq!(256, height_map.len()),
            other => panic!("HeightMap is {other:?}"),
        }
        match level.get(b"Entities".as_slice()) {
            Some(Tag::List(entities)) => assert_eq!(0, entities.items.len()),
            other => panic!("Entities is {other:?}"),
        }
    }

    #[test]
    fn a_truncated_block_array_is_rejected() {
        let original = sample_chunk();

        let mut tag = store(&original, 0, true, &[], &[]);

        let Tag::Compound(root) = &mut tag else {
            panic!("root is not a compound");
        };
        let Some(Tag::Compound(level)) = root.get_mut(LEVEL_KEY.as_bytes()) else {
            panic!("missing Level compound");
        };
        let Some(Tag::ByteArray(blocks)) = level.get_mut(b"Blocks".as_slice()) else {
            panic!("missing Blocks byte array");
        };
        *blocks = vec![1, 2, 3];

        assert!(matches!(load(&tag), Err(Error::WrongArrayLength)));
    }

    #[test]
    fn a_registered_block_writes_its_key_into_the_palette() {
        let _guard = registry_guard();
        Block::reset_registry();

        let quartz = Block::from_id(200);
        quartz.register(Def {
            key: "rosebed:quartz",
            name: "Rose Quartz",
            ..Default::default()
        });

        let mut chunk = sample_chunk();
        chunk.set_block(3, 5, 3, quartz);

        let tag = store(&chunk, 1, true, &[], &[]);

        let level = level_of(&tag);
        let Some(Tag::List(palette)) = level.get(PALETTE_KEY.as_bytes()) else {
            panic!("missing BlockPalette list");
        };
        assert_eq!(1, palette.items.len());

        let Tag::Compound(entry) = &palette.items[0] else {
            panic!("palette entry is not a compound");
        };
        assert_eq!(Some(&Tag::Short(200)), entry.get(b"Id".as_slice()));
        assert_eq!(
            Some(&Tag::String(b"rosebed:quartz".to_vec())),
            entry.get(b"Key".as_slice())
        );

        Block::reset_registry();
    }

    #[test]
    fn a_block_whose_id_moved_between_runs_comes_back_at_its_new_id() {
        let _guard = registry_guard();
        Block::reset_registry();

        let was = Block::from_id(200);
        was.register(Def {
            key: "rosebed:quartz",
            name: "Rose Quartz",
            ..Default::default()
        });

        let mut chunk = sample_chunk();
        chunk.set_block(3, 5, 3, was);

        let tag = store(&chunk, 1, true, &[], &[]);

        Block::reset_registry();
        let now = Block::from_id(213);
        now.register(Def {
            key: "rosebed:quartz",
            name: "Rose Quartz",
            ..Default::default()
        });

        let loaded = load(&tag).unwrap();
        assert_eq!(now, loaded.chunk.get_block(3, 5, 3));
        assert_eq!(Block::stone, loaded.chunk.get_block(3, 1, 3));

        Block::reset_registry();
    }

    #[test]
    fn a_block_whose_mod_is_gone_loads_as_air_rather_than_as_whatever_took_its_id() {
        let _guard = registry_guard();
        Block::reset_registry();

        let quartz = Block::from_id(200);
        quartz.register(Def {
            key: "rosebed:quartz",
            name: "Rose Quartz",
            ..Default::default()
        });

        let mut chunk = sample_chunk();
        chunk.set_block(3, 5, 3, quartz);

        let tag = store(&chunk, 1, true, &[], &[]);

        Block::reset_registry();
        let squatter = Block::from_id(200);
        squatter.register(Def {
            key: "othermod:copper",
            name: "Copper",
            ..Default::default()
        });

        let loaded = load(&tag).unwrap();
        assert_eq!(Block::air, loaded.chunk.get_block(3, 5, 3));

        Block::reset_registry();
    }
}
