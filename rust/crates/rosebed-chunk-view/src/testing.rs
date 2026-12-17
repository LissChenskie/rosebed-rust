//! Port of `src/world/testing.zig`.
//!
//! Built on the real workspace ports: `rosebed-world`'s `World` (and its
//! `SoundSink`), `rosebed-chunk`'s chunk column, `rosebed-block`'s registry,
//! and the key-only `Sound` adapter `World::SoundSink` carries (fronting the
//! generated `rosebed-assets` registry).

use rosebed_chunk::chunk::WIDTH;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_world::world::{SoundSink, World};

use crate::chunk_view::{Block, Sound};

/// `testing.flatWorld`.
pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::new();

    let chunk = w.create_chunk(0, 0);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            let mut y: u32 = 0;
            while y < floor_height {
                chunk.set_block(x as u32, y, z as u32, Block::stone);
                y += 1;
            }
        }
    }
    w
}

/// `testing.stoneFloor`. Zig's `?u4` becomes `Option<u8>` (values `0..=15`).
pub fn stone_floor(sky_light: Option<u8>) -> World {
    let mut w = World::new();

    let mut chunk_x: i32 = -2;
    while chunk_x <= 2 {
        let mut chunk_z: i32 = -2;
        while chunk_z <= 2 {
            let chunk = w.create_chunk(chunk_x, chunk_z);
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    chunk.set_block(x as u32, 0, z as u32, Block::stone);
                    if let Some(level) = sky_light {
                        chunk.set_sky_light(x as u32, 1, z as u32, level);
                    }
                }
            }
            chunk_z += 1;
        }
        chunk_x += 1;
    }
    w
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeardSound {
    pub key: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

impl HeardSound {
    fn record(context: *mut (), sound: Sound, _: Vec3, volume: f32, pitch: f32) {
        let self_: &mut HeardSound = unsafe { &mut *(context as *mut HeardSound) };
        self_.key = sound.key;
        self_.volume = volume;
        self_.pitch = pitch;
    }

    fn ignore_record(_: *mut (), _: Option<&[u8]>, _: BlockPos) {}

    pub fn sink(&mut self) -> SoundSink {
        SoundSink {
            context: self as *mut HeardSound as *mut (),
            play_sound: Self::record,
            play_record: Self::ignore_record,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_world_is_stone_up_to_the_floor_height() {
        let w = flat_world(3);
        let chunk = w.get_chunk(0, 0).unwrap();
        assert_eq!(chunk.get_block(0, 0, 0), Block::stone);
        assert_eq!(chunk.get_block(15, 2, 15), Block::stone);
        assert_eq!(chunk.get_block(0, 3, 0), Block::air);
        assert!(w.get_chunk(1, 0).is_none());
    }

    #[test]
    fn stone_floor_covers_five_by_five_chunks_and_sets_sky_light() {
        let w = stone_floor(Some(7));
        for x in -2..=2 {
            for z in -2..=2 {
                let chunk = w.get_chunk(x, z).unwrap();
                assert_eq!(chunk.get_block(3, 0, 4), Block::stone);
                assert_eq!(chunk.get_sky_light(3, 1, 4), 7);
            }
        }

        let dark = stone_floor(None);
        assert_eq!(dark.get_chunk(0, 0).unwrap().get_sky_light(3, 1, 4), 0);
    }

    #[test]
    fn heard_sound_records_the_sound_key_volume_and_pitch() {
        let mut heard = HeardSound::default();
        let sink = heard.sink();
        let sound = Sound { key: "random/click" };
        (sink.play_sound)(sink.context, sound, Vec3::new(1.0, 2.0, 3.0), 0.5, 1.25);
        (sink.play_record)(sink.context, Some(b"cat"), BlockPos::new(1, 2, 3));

        assert_eq!(heard.key, "random/click");
        assert_eq!(heard.volume, 0.5);
        assert_eq!(heard.pitch, 1.25);
    }
}
