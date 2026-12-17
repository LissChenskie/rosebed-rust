//! PORT-STUB: the local copy of `src/world/testing.zig`'s helpers.
//!
//! `flatWorld` and the recording `HeardSound` sink are extracted from the
//! original. `rosebed-world`'s equivalents are private to its own test module,
//! so there is no public port to share. `stoneFloor` and the allocator plumbing
//! are not shimmed. The sound sink is shared through `Rc<RefCell<..>>` so a
//! test can keep reading what the world heard after handing the sink over.

use std::cell::RefCell;
use std::rc::Rc;

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;

use crate::shims::block::{Block, Sound};
use crate::shims::chunk::WIDTH;
use crate::shims::world::{SoundSink, World};

pub fn flat_world(floor_height: u32) -> World {
    let mut w = World::new();
    {
        let chunk = w.create_chunk(0, 0);
        for x in 0..WIDTH as u32 {
            for z in 0..WIDTH as u32 {
                for y in 0..floor_height {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }
    }
    w
}

#[derive(Default, Debug)]
pub struct HeardSound {
    pub key: &'static str,
    pub volume: f32,
    pub pitch: f32,
}

pub type HeardHandle = Rc<RefCell<HeardSound>>;

pub struct HeardSink {
    heard: HeardHandle,
}

impl SoundSink for HeardSink {
    fn play_sound(&mut self, sound: Sound, _at: Vec3, volume: f32, pitch: f32) {
        let mut heard = self.heard.borrow_mut();
        heard.key = sound.key;
        heard.volume = volume;
        heard.pitch = pitch;
    }

    fn play_record(&mut self, _name: Option<&str>, _pos: BlockPos) {}
}

impl HeardSound {
    pub fn handle() -> HeardHandle {
        Rc::new(RefCell::new(HeardSound::default()))
    }

    pub fn sink(handle: &HeardHandle) -> HeardSink {
        HeardSink {
            heard: Rc::clone(handle),
        }
    }
}
