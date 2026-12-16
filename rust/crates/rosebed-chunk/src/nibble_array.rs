//! Port of `src/world/NibbleArray.zig`: four bits per chunk cell, two cells
//! packed per byte (the low nibble holds the even index).

use crate::chunk::VOLUME;

pub const DATA_LEN: usize = VOLUME / 2;

#[derive(Clone, Copy)]
pub struct NibbleArray {
    pub data: [u8; DATA_LEN],
}

impl Default for NibbleArray {
    fn default() -> Self {
        NibbleArray { data: [0; DATA_LEN] }
    }
}

impl NibbleArray {
    pub fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let i = index(x, y, z);
        let byte = self.data[i >> 1];
        if i & 1 == 0 { byte & 0x0F } else { byte >> 4 }
    }

    pub fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let i = index(x, y, z);
        let b = i >> 1;
        if i & 1 == 0 {
            self.data[b] = (self.data[b] & 0xF0) | (value & 0x0F);
        } else {
            self.data[b] = (self.data[b] & 0x0F) | ((value & 0x0F) << 4);
        }
    }
}

fn index(x: u32, y: u32, z: u32) -> usize {
    ((x << 11) | (z << 7) | y) as usize
}
