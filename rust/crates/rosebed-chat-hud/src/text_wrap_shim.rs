// PORT-STUB: local stand-in for `src/render/text_wrap.zig`.
//
// The full port lives in `rosebed-render-gl`; this crate is standalone, so the
// algorithm is mirrored here against [`crate::font_shim::Font`]. Greedy word
// wrapping with a hard character split for words wider than the target width,
// byte for byte like the Zig original (including the trailing space the word
// accumulator leaves on each emitted line).

use crate::font_shim::Font;

pub const LINE_HEIGHT: f32 = 8.0;
pub const MAX_LINES: usize = 16;
pub const BUFFER_BYTES: usize = 512;

/// `text_wrap.Wrapped`: up to [`MAX_LINES`] lines stored back to back in
/// [`BUFFER_BYTES`] bytes, with `ends[i]` marking where line `i` stops.
#[derive(Clone)]
pub struct Wrapped {
    pub bytes: [u8; BUFFER_BYTES],
    pub ends: [usize; MAX_LINES],
    pub count: usize,
}

impl Default for Wrapped {
    fn default() -> Self {
        Wrapped {
            bytes: [0; BUFFER_BYTES],
            ends: [0; MAX_LINES],
            count: 0,
        }
    }
}

impl Wrapped {
    pub fn line(&self, index: usize) -> &[u8] {
        let start = if index == 0 { 0 } else { self.ends[index - 1] };
        &self.bytes[start..self.ends[index]]
    }

    pub fn height(&self) -> f32 {
        let drawn = self.count as f32;
        (drawn * LINE_HEIGHT).max(LINE_HEIGHT)
    }
}

/// `std.mem.trim(u8, text, " ").len`: spaces only, both ends.
fn trimmed_len(text: &[u8]) -> usize {
    let start = text.iter().position(|&b| b != b' ').unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|&b| b != b' ')
        .map_or(start, |index| index + 1);
    end - start
}

struct Sink<'a> {
    out: &'a mut Wrapped,
    written: usize,
}

impl Sink<'_> {
    fn emit(&mut self, text: &[u8]) {
        if self.out.count == MAX_LINES {
            return;
        }
        let room = self.out.bytes.len() - self.written;
        let length = text.len().min(room);
        self.out.bytes[self.written..self.written + length].copy_from_slice(&text[..length]);
        self.written += length;
        self.out.ends[self.out.count] = self.written;
        self.out.count += 1;
    }
}

fn append_word(buffer: &mut [u8], at: usize, word: &[u8]) -> usize {
    let room = buffer.len() - at;
    let taken = (word.len() + 1).min(room);
    if taken == 0 {
        return at;
    }
    buffer[at..at + taken - 1].copy_from_slice(&word[..taken - 1]);
    buffer[at + taken - 1] = b' ';
    at + taken
}

fn wrap_paragraph(font: &Font, text: &[u8], width: u32, sink: &mut Sink<'_>) {
    let mut joined = [0u8; BUFFER_BYTES];

    let mut words = text.split(|&b| b == b' ');
    let mut pending = words.next();

    while let Some(first) = pending {
        let mut length = append_word(&mut joined, 0, first);
        pending = words.next();

        while let Some(next) = pending {
            let probe = append_word(&mut joined, length, next);
            if font.string_width(&joined[..probe - 1]) >= width {
                break;
            }
            length = probe;
            pending = words.next();
        }

        let mut line = &joined[..length];
        while font.string_width(line) > width {
            let mut fits: usize = 0;
            while fits < line.len() && font.string_width(&line[..fits + 1]) <= width {
                fits += 1;
            }
            if fits == 0 {
                break;
            }
            if trimmed_len(&line[..fits]) > 0 {
                sink.emit(&line[..fits]);
            }
            line = &line[fits..];
        }
        if trimmed_len(line) > 0 {
            sink.emit(line);
        }
    }
}

pub fn wrap(font: &Font, text: &[u8], width: u32) -> Wrapped {
    let mut out = Wrapped::default();
    {
        let mut sink = Sink {
            out: &mut out,
            written: 0,
        };
        for paragraph in text.split(|&b| b == b'\n') {
            wrap_paragraph(font, paragraph, width, &mut sink);
        }
    }
    out
}
