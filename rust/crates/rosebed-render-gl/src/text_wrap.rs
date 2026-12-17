//! Port of `src/render/text_wrap.zig`.
//!
//! Greedy word wrapping with a hard character split for words wider than the
//! target width, mirroring the Zig original byte for byte (including the
//! trailing space the word accumulator leaves on each emitted line).

pub const LINE_HEIGHT: f32 = 8.0;
pub const MAX_LINES: usize = 16;
pub const BUFFER_BYTES: usize = 512;

/// The one text metric `text_wrap` needs, `Font.stringWidth`. The real
/// `rosebed_font::font::Font` port implements it; the trait stays so test
/// doubles and the borrow adapters in crates that wrap a `Font` can pass
/// through the generic [`wrap`].
pub trait Font {
    fn string_width(&self, text: &[u8]) -> u32;
}

impl Font for rosebed_font::font::Font {
    fn string_width(&self, text: &[u8]) -> u32 {
        rosebed_font::font::Font::string_width(self, text)
    }
}

/// `text_wrap.Wrapped`: up to [`MAX_LINES`] lines stored back to back in
/// [`BUFFER_BYTES`] bytes, with `ends[i]` marking where line `i` stops.
#[derive(Clone)]
pub struct Wrapped {
    pub bytes: [u8; BUFFER_BYTES],
    pub ends: [usize; MAX_LINES],
    pub count: usize,
}

impl Default for Wrapped {
    fn default() -> Wrapped {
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

fn wrap_paragraph<F: Font + ?Sized>(font: &F, text: &[u8], width: u32, sink: &mut Sink<'_>) {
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

pub fn wrap<F: Font + ?Sized>(font: &F, text: &[u8], width: u32) -> Wrapped {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Stand-in for the real `Font`: every byte has the same advance.
    struct FixedWidth(u32);

    impl Font for FixedWidth {
        fn string_width(&self, text: &[u8]) -> u32 {
            text.len() as u32 * self.0
        }
    }

    #[test]
    fn words_are_joined_with_the_trailing_space_the_accumulator_leaves() {
        let wrapped = wrap(&FixedWidth(6), b"hello world", 100);
        assert_eq!(wrapped.count, 1);
        assert_eq!(wrapped.line(0), b"hello world ");
        assert_eq!(wrapped.height(), LINE_HEIGHT);
    }

    #[test]
    fn newlines_start_a_new_paragraph_and_each_paragraph_takes_a_line() {
        let wrapped = wrap(&FixedWidth(6), b"ab\ncd", 100);
        assert_eq!(wrapped.count, 2);
        assert_eq!(wrapped.line(0), b"ab ");
        assert_eq!(wrapped.line(1), b"cd ");
        assert_eq!(wrapped.height(), 2.0 * LINE_HEIGHT);
    }

    #[test]
    fn a_word_that_would_overflow_moves_to_the_next_line() {
        let wrapped = wrap(&FixedWidth(6), b"aaa bbb ccc", 40);
        assert_eq!(wrapped.count, 3);
        assert_eq!(wrapped.line(0), b"aaa ");
        assert_eq!(wrapped.line(1), b"bbb ");
        assert_eq!(wrapped.line(2), b"ccc ");
    }

    #[test]
    fn an_overlong_word_is_split_at_the_last_character_that_fits() {
        let wrapped = wrap(&FixedWidth(6), b"aaaaaaaa", 20);
        assert_eq!(wrapped.count, 3);
        assert_eq!(wrapped.line(0), b"aaa");
        assert_eq!(wrapped.line(1), b"aaa");
        assert_eq!(wrapped.line(2), b"aa ");
    }

    #[test]
    fn no_more_than_max_lines_are_emitted() {
        let mut text = Vec::new();
        for i in 0..MAX_LINES * 2 {
            if i > 0 {
                text.push(b'\n');
            }
            text.push(b'x');
        }
        let wrapped = wrap(&FixedWidth(1), &text, 100);
        assert_eq!(wrapped.count, MAX_LINES);
    }

    #[test]
    fn a_word_longer_than_the_buffer_is_clipped_and_terminated_with_a_space() {
        let text = [b'a'; BUFFER_BYTES + 88];
        let wrapped = wrap(&FixedWidth(1), &text, 10_000);
        assert_eq!(wrapped.count, 1);
        let line = wrapped.line(0);
        assert_eq!(line.len(), BUFFER_BYTES);
        assert_eq!(&line[..BUFFER_BYTES - 1], &[b'a'; BUFFER_BYTES - 1][..]);
        assert_eq!(line[BUFFER_BYTES - 1], b' ');
    }

    #[test]
    fn empty_and_space_only_text_emit_nothing_but_still_report_one_line_of_height() {
        for text in [&b""[..], &b"   "[..], &b" \n "[..]] {
            let wrapped = wrap(&FixedWidth(6), text, 100);
            assert_eq!(wrapped.count, 0);
            assert_eq!(wrapped.height(), LINE_HEIGHT);
        }
    }

    #[test]
    fn the_real_font_type_drives_the_wrap() {
        // `rosebed_font::font::Font` is the real `Font.zig` port; a synthetic
        // advance table keeps this independent of the glyph atlas.
        let mut char_width = [0u8; 256];
        char_width[usize::from(b'a')] = 6;
        char_width[usize::from(b' ')] = 6;
        let font = rosebed_font::font::Font {
            texture: 0,
            char_width,
        };

        assert_eq!(Font::string_width(&font, b"aaa"), 18);

        let wrapped = wrap(&font, b"aaa aaa", 40);
        assert_eq!(wrapped.count, 2);
        assert_eq!(wrapped.line(0), b"aaa ");
        assert_eq!(wrapped.line(1), b"aaa ");
    }
}
