//! PORT-STUB: minimal extraction of `src/world/` covering exactly what
//! `edit_sign.zig` uses.
//!
//! `BlockPos` is already ported in `rosebed-core` and is reused as-is. The
//! `Block` enum and the sign state are local shims: the real `block.zig` has
//! hundreds of variants and the sign tile entity lives beside the world.

#![allow(non_upper_case_globals)]

pub use rosebed_core::world::block_pos::BlockPos;

/// PORT-STUB: subset of `block.Block` (`src/world/block.zig`). Only the sign
/// variants are named by these screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    SignPost,
    WallSign,
}

/// PORT-STUB: minimal `sign` shim, extracted from `src/world/sign.zig`.
pub mod sign {
    pub const id_key: &str = "Sign";
    pub const line_count: usize = 4;
    pub const max_line_length: usize = 15;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sign {
        pub lines: [[u8; max_line_length]; line_count],
        pub lengths: [u8; line_count],
    }

    impl Default for Sign {
        fn default() -> Sign {
            Sign {
                lines: [[0; max_line_length]; line_count],
                lengths: [0; line_count],
            }
        }
    }

    impl Sign {
        pub fn line(&self, index: usize) -> &[u8] {
            &self.lines[index][..self.lengths[index] as usize]
        }

        pub fn set_line(&mut self, index: usize, text: &[u8]) {
            let kept = text.len().min(max_line_length);
            self.lines[index][..kept].copy_from_slice(&text[..kept]);
            self.lengths[index] = kept as u8;
        }

        pub fn append(&mut self, index: usize, char: u8) {
            if self.lengths[index] as usize >= max_line_length {
                return;
            }
            self.lines[index][self.lengths[index] as usize] = char;
            self.lengths[index] += 1;
        }

        pub fn backspace(&mut self, index: usize) {
            if self.lengths[index] == 0 {
                return;
            }
            self.lengths[index] -= 1;
        }
    }
}
