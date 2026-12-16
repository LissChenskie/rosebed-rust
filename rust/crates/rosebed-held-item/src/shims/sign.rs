//! PORT-STUB: stands in for `src/world/sign.zig`.
//!
//! Only the text state the sign renderer reads is extracted: the four lines of
//! fifteen bytes and `line`. NBT save/load and the editing helpers stay in the
//! real file.

pub const LINE_COUNT: usize = 4;
pub const MAX_LINE_LENGTH: usize = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sign {
    pub lines: [[u8; MAX_LINE_LENGTH]; LINE_COUNT],
    pub lengths: [u8; LINE_COUNT],
}

impl Default for Sign {
    fn default() -> Self {
        Sign {
            lines: [[0; MAX_LINE_LENGTH]; LINE_COUNT],
            lengths: [0; LINE_COUNT],
        }
    }
}

impl Sign {
    pub fn line(&self, index: usize) -> &[u8] {
        &self.lines[index][..self.lengths[index] as usize]
    }

    pub fn set_line(&mut self, index: usize, text: &[u8]) {
        let kept = text.len().min(MAX_LINE_LENGTH);
        self.lines[index][..kept].copy_from_slice(&text[..kept]);
        self.lengths[index] = kept as u8;
    }
}
