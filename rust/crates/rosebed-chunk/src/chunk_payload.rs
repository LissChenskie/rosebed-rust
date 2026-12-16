//! Port of `src/world/chunk_payload.zig`: a chunk (or a box inside one)
//! serialized as blocks, then metadata, then block light, then sky light,
//! optionally zlib-compressed.

use std::io;

use rosebed_core::world::deflate;

use crate::block_shim::Block;
use crate::chunk::{Chunk, HEIGHT, VOLUME, WIDTH};

pub const BLOCKS_LEN: usize = VOLUME;
pub const SIZE_X: u8 = WIDTH as u8;
pub const SIZE_Y: u8 = HEIGHT as u8;
pub const SIZE_Z: u8 = WIDTH as u8;
pub const NIBBLES_LEN: usize = VOLUME / 2;
pub const FULL_LEN: usize = BLOCKS_LEN + NIBBLES_LEN * 3;

pub fn write_full(chunk: &Chunk, out: &mut [u8; FULL_LEN]) {
    for (block, byte) in chunk.blocks.iter().zip(out[..BLOCKS_LEN].iter_mut()) {
        *byte = block.backing_int();
    }
    out[BLOCKS_LEN..BLOCKS_LEN + NIBBLES_LEN].copy_from_slice(&chunk.metadata.data);
    out[BLOCKS_LEN + NIBBLES_LEN..BLOCKS_LEN + NIBBLES_LEN * 2]
        .copy_from_slice(&chunk.block_light.data);
    out[BLOCKS_LEN + NIBBLES_LEN * 2..BLOCKS_LEN + NIBBLES_LEN * 3]
        .copy_from_slice(&chunk.sky_light.data);
}

pub fn compress_full(chunk: &Chunk) -> io::Result<Vec<u8>> {
    let mut raw = [0u8; FULL_LEN];
    write_full(chunk, &mut raw);
    deflate::compress(deflate::Container::Zlib, &raw)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    WrongSize,
}

#[derive(Clone, Copy)]
pub struct Box {
    pub x: u32,
    pub y: u32,
    pub z: u32,
    pub size_x: u32,
    pub size_y: u32,
    pub size_z: u32,
}

impl Box {
    pub fn len(&self) -> usize {
        (self.size_x as usize) * (self.size_y as usize) * (self.size_z as usize) * 5 / 2
    }

    fn fits(&self) -> bool {
        if self.size_y % 2 != 0 || self.y % 2 != 0 {
            return false;
        }
        if self.x + self.size_x > WIDTH as u32 {
            return false;
        }
        if self.y + self.size_y > HEIGHT as u32 {
            return false;
        }
        if self.z + self.size_z > WIDTH as u32 {
            return false;
        }
        self.size_x > 0 && self.size_y > 0 && self.size_z > 0
    }
}

fn run_index(x: u32, y: u32, z: u32) -> usize {
    ((x as usize) << 11) | ((z as usize) << 7) | (y as usize)
}

pub fn write_box(chunk: &Chunk, b: Box, out: &mut [u8]) {
    let mut at: usize = 0;

    for x in b.x..b.x + b.size_x {
        for z in b.z..b.z + b.size_z {
            let start = run_index(x, b.y, z);
            let run = b.size_y as usize;
            for (id, byte) in chunk.blocks[start..start + run]
                .iter()
                .zip(out[at..at + run].iter_mut())
            {
                *byte = id.backing_int();
            }
            at += run;
        }
    }

    for nibbles in [
        &chunk.metadata.data,
        &chunk.block_light.data,
        &chunk.sky_light.data,
    ] {
        for x in b.x..b.x + b.size_x {
            for z in b.z..b.z + b.size_z {
                let start = run_index(x, b.y, z) / 2;
                let run = b.size_y as usize / 2;
                out[at..at + run].copy_from_slice(&nibbles[start..start + run]);
                at += run;
            }
        }
    }
}

pub fn compress_box(chunk: &Chunk, b: Box) -> io::Result<Vec<u8>> {
    assert!(b.fits());

    let mut raw = vec![0u8; b.len()];
    write_box(chunk, b, &mut raw);
    deflate::compress(deflate::Container::Zlib, &raw)
}

pub fn read_box(chunk: &mut Chunk, b: Box, raw: &[u8]) -> Result<(), ReadError> {
    if !b.fits() || raw.len() != b.len() {
        return Err(ReadError::WrongSize);
    }

    let mut at: usize = 0;

    for x in b.x..b.x + b.size_x {
        for z in b.z..b.z + b.size_z {
            let start = run_index(x, b.y, z);
            let run = b.size_y as usize;
            for (byte, id) in raw[at..at + run]
                .iter()
                .zip(chunk.blocks[start..start + run].iter_mut())
            {
                *id = Block::from_backing_int(*byte);
            }
            at += run;
        }
    }

    for nibbles in [
        &mut chunk.metadata.data,
        &mut chunk.block_light.data,
        &mut chunk.sky_light.data,
    ] {
        for x in b.x..b.x + b.size_x {
            for z in b.z..b.z + b.size_z {
                let start = run_index(x, b.y, z) / 2;
                let run = b.size_y as usize / 2;
                nibbles[start..start + run].copy_from_slice(&raw[at..at + run]);
                at += run;
            }
        }
    }

    Ok(())
}

#[derive(Debug)]
pub enum PayloadError {
    WrongSize,
    Io(io::Error),
}

impl From<io::Error> for PayloadError {
    fn from(err: io::Error) -> Self {
        PayloadError::Io(err)
    }
}

impl From<ReadError> for PayloadError {
    fn from(_: ReadError) -> Self {
        PayloadError::WrongSize
    }
}

pub fn decompress_box(chunk: &mut Chunk, b: Box, compressed: &[u8]) -> Result<(), PayloadError> {
    if !b.fits() {
        return Err(PayloadError::WrongSize);
    }

    let raw = deflate::decompress(deflate::Container::Zlib, compressed, b.len())?;
    read_box(chunk, b, &raw)?;
    Ok(())
}

pub fn read_full(chunk: &mut Chunk, raw: &[u8]) -> Result<(), ReadError> {
    if raw.len() != FULL_LEN {
        return Err(ReadError::WrongSize);
    }

    for (byte, block) in raw[..BLOCKS_LEN].iter().zip(chunk.blocks.iter_mut()) {
        *block = Block::from_backing_int(*byte);
    }
    chunk
        .metadata
        .data
        .copy_from_slice(&raw[BLOCKS_LEN..BLOCKS_LEN + NIBBLES_LEN]);
    chunk
        .block_light
        .data
        .copy_from_slice(&raw[BLOCKS_LEN + NIBBLES_LEN..BLOCKS_LEN + NIBBLES_LEN * 2]);
    chunk
        .sky_light
        .data
        .copy_from_slice(&raw[BLOCKS_LEN + NIBBLES_LEN * 2..BLOCKS_LEN + NIBBLES_LEN * 3]);

    Ok(())
}

pub fn decompress_full(chunk: &mut Chunk, compressed: &[u8]) -> Result<(), PayloadError> {
    let raw = deflate::decompress(deflate::Container::Zlib, compressed, FULL_LEN)?;
    read_full(chunk, &raw)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::WIDTH;

    #[test]
    fn the_payload_is_blocks_then_metadata_then_block_light_then_sky_light() {
        let mut chunk = Chunk::init(0, 0);

        chunk.set_block(1, 2, 3, Block::STONE);
        chunk.set_block_metadata(1, 2, 3, 9);
        chunk.set_block_light(1, 2, 3, 7);
        chunk.set_sky_light(1, 2, 3, 15);

        let mut out = [0u8; FULL_LEN];
        write_full(&chunk, &mut out);

        let index = (1usize << 11) | (3usize << 7) | 2;
        assert_eq!(Block::STONE.backing_int(), out[index]);
        assert_eq!(9u8, out[BLOCKS_LEN + index / 2] & 0x0f);
        assert_eq!(7u8, out[BLOCKS_LEN + NIBBLES_LEN + index / 2] & 0x0f);
        assert_eq!(15u8, out[BLOCKS_LEN + NIBBLES_LEN * 2 + index / 2] & 0x0f);
    }

    #[test]
    fn a_compressed_chunk_inflates_back_to_exactly_what_was_written() {
        let mut chunk = Chunk::init(0, 0);

        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                chunk.set_block(x, 0, z, Block::BEDROCK);
                chunk.set_block(x, 1, z, Block::DIRT);
                chunk.set_sky_light(x, 2, z, 15);
            }
        }

        let compressed = compress_full(&chunk).unwrap();
        assert!(compressed.len() < FULL_LEN);

        let inflated = deflate::decompress(deflate::Container::Zlib, &compressed, FULL_LEN).unwrap();

        let mut expected = [0u8; FULL_LEN];
        write_full(&chunk, &mut expected);

        assert_eq!(expected, inflated[..]);
    }

    #[test]
    fn a_chunk_read_back_from_its_payload_matches_the_one_that_was_written() {
        let mut sent = Chunk::init(3, -4);

        let mut seed: u32 = 1;
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..40u32 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    sent.set_block(x, y, z, Block::from_backing_int((seed >> 16) as u8));
                    sent.set_block_metadata(x, y, z, ((seed >> 8) & 0x0F) as u8);
                    sent.set_block_light(x, y, z, ((seed >> 4) & 0x0F) as u8);
                    sent.set_sky_light(x, y, z, (seed & 0x0F) as u8);
                }
            }
        }

        let compressed = compress_full(&sent).unwrap();

        let mut received = Chunk::init(3, -4);
        decompress_full(&mut received, &compressed).unwrap();

        assert_eq!(sent.blocks, received.blocks);
        assert_eq!(sent.metadata.data, received.metadata.data);
        assert_eq!(sent.block_light.data, received.block_light.data);
        assert_eq!(sent.sky_light.data, received.sky_light.data);
    }

    fn speckled_chunk(chunk: &mut Chunk) {
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..HEIGHT as u32 {
                    let seed: u32 = x * 31 + z * 17 + y * 7;
                    chunk.set_block(x, y, z, Block::from_backing_int(seed as u8));
                    chunk.set_block_metadata(x, y, z, (seed & 0x0F) as u8);
                    chunk.set_block_light(x, y, z, ((seed >> 1) & 0x0F) as u8);
                    chunk.set_sky_light(x, y, z, ((seed >> 2) & 0x0F) as u8);
                }
            }
        }
    }

    #[test]
    fn a_box_round_trips_through_the_payload_the_way_a_whole_chunk_does() {
        let mut source = Chunk::init(0, 0);
        speckled_chunk(&mut source);

        let b = Box {
            x: 3,
            y: 40,
            z: 11,
            size_x: 4,
            size_y: 6,
            size_z: 2,
        };
        let mut raw = vec![0u8; b.len()];
        write_box(&source, b, &mut raw);

        let mut target = Chunk::init(0, 0);
        read_box(&mut target, b, &raw).unwrap();

        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..HEIGHT as u32 {
                    let inside = x >= b.x
                        && x < b.x + b.size_x
                        && y >= b.y
                        && y < b.y + b.size_y
                        && z >= b.z
                        && z < b.z + b.size_z;
                    let want = if inside {
                        source.get_block(x, y, z)
                    } else {
                        Block::AIR
                    };
                    assert_eq!(want, target.get_block(x, y, z));
                    if !inside {
                        continue;
                    }
                    assert_eq!(
                        source.get_block_metadata(x, y, z),
                        target.get_block_metadata(x, y, z),
                    );
                    assert_eq!(
                        source.get_block_light(x, y, z),
                        target.get_block_light(x, y, z),
                    );
                    assert_eq!(
                        source.get_sky_light(x, y, z),
                        target.get_sky_light(x, y, z),
                    );
                }
            }
        }
    }

    #[test]
    fn a_box_that_straddles_a_nibble_or_leaves_the_chunk_is_refused() {
        let mut chunk = Chunk::init(0, 0);

        let odd_height = Box {
            x: 0,
            y: 0,
            z: 0,
            size_x: 1,
            size_y: 3,
            size_z: 1,
        };
        let odd_start = Box {
            x: 0,
            y: 1,
            z: 0,
            size_x: 1,
            size_y: 2,
            size_z: 1,
        };
        let outside = Box {
            x: 14,
            y: 0,
            z: 0,
            size_x: 4,
            size_y: 2,
            size_z: 1,
        };

        for b in [odd_height, odd_start, outside] {
            let raw = vec![0u8; b.len()];
            assert_eq!(Err(ReadError::WrongSize), read_box(&mut chunk, b, &raw));
        }
    }

    #[test]
    fn a_box_payload_survives_being_compressed_and_blown_back_up() {
        let mut source = Chunk::init(0, 0);
        speckled_chunk(&mut source);

        let b = Box {
            x: 2,
            y: 60,
            z: 5,
            size_x: 3,
            size_y: 4,
            size_z: 3,
        };
        let compressed = compress_box(&source, b).unwrap();

        let mut target = Chunk::init(0, 0);
        decompress_box(&mut target, b, &compressed).unwrap();

        assert_eq!(
            source.get_block(b.x + 1, b.y + 2, b.z + 1),
            target.get_block(b.x + 1, b.y + 2, b.z + 1),
        );
    }
}
