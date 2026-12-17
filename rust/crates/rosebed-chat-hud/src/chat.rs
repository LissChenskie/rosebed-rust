//! Port of `src/render/chat.zig`.
//!
//! The chat backlog: lines fade out over [`FADE_TICKS`] ticks, history is
//! navigated by depth (newest first) and the open input line is drawn with a
//! blinking cursor. The GL bindings are the real `rosebed-gl` crate,
//! `MeshBuilder` is the real `rosebed-render-core` port, and `gui` and `Font`
//! are the real `rosebed-gui` and `rosebed-font` ports; see the crate root.

use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::font_shim::Font;
use crate::gui_shim::{self as gui, Ui};

pub const MAX_MESSAGE_LENGTH: usize = 100;
pub const MAX_LINES: usize = 50;
pub const WRAP_WIDTH: u32 = 320;
pub const FADE_TICKS: u32 = 200;

const LINE_HEIGHT: f32 = 9.0;
const CLOSED_LINE_LIMIT: usize = 10;
const OPEN_LINE_LIMIT: usize = 20;
const CURSOR_BLINK_TICKS: u32 = 6;

const LINE_COLOR: [u8; 4] = [255, 255, 255, 255];
const INPUT_COLOR: [u8; 4] = [224, 224, 224, 255];
const INPUT_BACKGROUND: [u8; 4] = [0, 0, 0, 128];

/// One backlog line: up to [`MAX_MESSAGE_LENGTH`] bytes, their length and how
/// many ticks the line has been alive.
#[derive(Clone, Copy)]
pub struct Line {
    pub bytes: [u8; MAX_MESSAGE_LENGTH],
    pub len: usize,
    pub age: u32,
}

impl Default for Line {
    fn default() -> Self {
        Line {
            bytes: [0; MAX_MESSAGE_LENGTH],
            len: 0,
            age: 0,
        }
    }
}

impl Line {
    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// `chat.isAllowed`: printable ASCII except the command backtick.
pub fn is_allowed(c: u8) -> bool {
    c >= 32 && c < 127 && c != b'`'
}

/// `chat.lineAlpha`: open chat is fully opaque; a closed line fades over
/// [`FADE_TICKS`] ticks with the squared falloff the overlay uses.
pub fn line_alpha(age: u32, open: bool) -> u8 {
    if open {
        return 255;
    }
    if age >= FADE_TICKS {
        return 0;
    }
    let faded = 1.0 - f64::from(age) / 200.0;
    let opacity = (faded * 10.0).clamp(0.0, 1.0);
    (255.0 * opacity * opacity) as u8
}

/// Byte-for-byte helper matching `std.ascii.isWhitespace` (the Rust std one
/// differs on the vertical tab).
fn is_ascii_whitespace(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C)
}

/// `chat.State`: the backlog, the input line and the command history.
#[derive(Clone)]
pub struct State {
    pub lines: [Line; MAX_LINES],
    pub line_count: usize,
    pub open: bool,
    pub scroll: usize,

    pub message_bytes: [u8; MAX_MESSAGE_LENGTH],
    pub message_len: usize,
    pub blink: u32,

    pub history: [[u8; MAX_MESSAGE_LENGTH]; MAX_LINES],
    pub history_lengths: [usize; MAX_LINES],
    pub history_line_count: usize,
    pub history_pointer: usize,
}

impl Default for State {
    fn default() -> Self {
        State {
            lines: [Line::default(); MAX_LINES],
            line_count: 0,
            open: false,
            scroll: 0,
            message_bytes: [0; MAX_MESSAGE_LENGTH],
            message_len: 0,
            blink: 0,
            history: [[0; MAX_MESSAGE_LENGTH]; MAX_LINES],
            history_lengths: [0; MAX_LINES],
            history_line_count: 0,
            history_pointer: 0,
        }
    }
}

impl State {
    pub fn message(&self) -> &[u8] {
        &self.message_bytes[..self.message_len]
    }

    pub fn open_input(&mut self) {
        self.open = true;
        self.scroll = 0;
        self.message_len = 0;
        self.blink = 0;
        self.history_pointer = 0;
    }

    pub fn close_input(&mut self) {
        self.open = false;
        self.scroll = 0;
        self.message_len = 0;
        self.history_pointer = 0;
    }

    pub fn type_text(&mut self, value: &[u8]) {
        for &c in value {
            if self.message_len == MAX_MESSAGE_LENGTH {
                return;
            }
            if !is_allowed(c) {
                continue;
            }

            self.message_bytes[self.message_len] = c;
            self.message_len += 1;
        }
    }

    pub fn set_text(&mut self, text: &[u8]) {
        let len = text.len().min(MAX_MESSAGE_LENGTH);
        self.message_bytes[..len].copy_from_slice(&text[..len]);
        self.message_len = len;
    }

    pub fn backspace(&mut self, word_delete: bool) {
        if self.message_len == 0 {
            return;
        }
        if word_delete {
            while self.message_len > 0
                && is_ascii_whitespace(self.message_bytes[self.message_len - 1])
            {
                self.message_len -= 1;
            }
            while self.message_len > 0
                && !is_ascii_whitespace(self.message_bytes[self.message_len - 1])
            {
                self.message_len -= 1;
            }
        } else {
            self.message_len -= 1;
        }
    }

    /// `history_pointer` is a depth, not an index: 0 is the empty line the
    /// player is typing on, and depth `d` recalls `history[d - 1]`. History is
    /// newest-first, so walking back (offset -1) walks the depth forward.
    pub fn set_text_from_history(&mut self, offset: i32) {
        if self.history_line_count == 0 {
            return;
        }

        let current: i32 = self.history_pointer as i32;
        let oldest: i32 = self.history_line_count as i32;

        let next = (current - offset).clamp(0, oldest) as usize;
        self.history_pointer = next;

        if next == 0 {
            self.set_text(b"");
            return;
        }

        let index = next - 1;
        let len = self.history_lengths[index];
        let line = self.history[index];
        self.set_text(&line[..len]);
    }

    pub fn tick(&mut self) {
        for line in &mut self.lines[..self.line_count] {
            line.age = line.age.saturating_add(1);
        }
        if self.open {
            self.blink = self.blink.wrapping_add(1);
        }
    }

    pub fn clear(&mut self) {
        self.line_count = 0;
        self.scroll = 0;
    }

    pub fn scroll_by(&mut self, lines: i32) {
        let max_scroll = self.line_count.saturating_sub(OPEN_LINE_LIMIT);
        let next = self.scroll as i64 + i64::from(lines);
        self.scroll = next.clamp(0, max_scroll as i64) as usize;
    }

    pub fn add_message(&mut self, font: Font, text: &[u8]) {
        let mut rest = text;

        while font.string_width(rest) > WRAP_WIDTH {
            let mut split: usize = 1;
            while split < rest.len() && font.string_width(&rest[..split + 1]) <= WRAP_WIDTH {
                split += 1;
            }

            self.push_line(&rest[..split]);
            rest = &rest[split..];
        }

        self.push_line(rest);
    }

    fn push_line(&mut self, text: &[u8]) {
        if self.line_count < MAX_LINES {
            self.line_count += 1;
        }
        if self.scroll > 0 {
            self.scroll = (self.scroll + 1).min(self.line_count.saturating_sub(OPEN_LINE_LIMIT));
        }

        let mut i = self.line_count - 1;
        while i > 0 {
            self.lines[i] = self.lines[i - 1];
            i -= 1;
        }

        let len = text.len().min(MAX_MESSAGE_LENGTH);
        self.lines[0].bytes[..len].copy_from_slice(&text[..len]);
        self.lines[0].len = len;
        self.lines[0].age = 0;
    }

    pub fn push_history(&mut self, text: &[u8]) {
        let len = text.len().min(MAX_MESSAGE_LENGTH);

        if self.history_line_count < MAX_LINES {
            self.history_line_count += 1;
        }

        let mut i = self.history_line_count - 1;
        while i > 0 {
            let old_len = self.history_lengths[i - 1];

            self.history_lengths[i] = old_len;

            if old_len > 0 {
                let previous = self.history[i - 1];
                self.history[i][..old_len].copy_from_slice(&previous[..old_len]);
            }
            i -= 1;
        }

        if len > 0 {
            self.history[0][..len].copy_from_slice(&text[..len]);
        }
        self.history_lengths[0] = len;
        self.history_pointer = 0;
    }

    /// `chat.State.cursorVisible`: the cursor blinks in [`CURSOR_BLINK_TICKS`]
    /// stripes while the input is open.
    pub fn cursor_visible(&self) -> bool {
        (self.blink / CURSOR_BLINK_TICKS) % 2 == 0
    }
}

/// `chat.draw`: the fading backlog and, when open, the input line.
pub fn draw(gl: &mut dyn Gl, ui: Ui, state: &State) {
    gui::begin_overlay(gl);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    let limit: usize = if state.open {
        OPEN_LINE_LIMIT
    } else {
        CLOSED_LINE_LIMIT
    };
    let base_y = ui.res.height - 48.0;
    let first = if state.open { state.scroll } else { 0 };
    let last = state.line_count.min(first + limit);
    for (i, line) in state.lines[first..last].iter().enumerate() {
        let alpha = line_alpha(line.age, state.open);
        if alpha == 0 {
            continue;
        }

        let y = base_y - i as f32 * LINE_HEIGHT;
        gui::append_rect_color(
            &mut backgrounds,
            2.0,
            y - 1.0,
            WRAP_WIDTH as f32,
            LINE_HEIGHT,
            gui::OPAQUE_TEXEL,
            [0, 0, 0, alpha / 2],
            ui.res,
        );
        gui::append_text_color(
            &mut text,
            &ui.font,
            line.text(),
            2.0,
            y,
            [LINE_COLOR[0], LINE_COLOR[1], LINE_COLOR[2], alpha],
            ui.res,
        );
    }

    if state.open {
        gui::append_rect_color(
            &mut backgrounds,
            2.0,
            ui.res.height - 14.0,
            ui.res.width - 4.0,
            12.0,
            gui::OPAQUE_TEXEL,
            INPUT_BACKGROUND,
            ui.res,
        );

        let mut shown = [0u8; MAX_MESSAGE_LENGTH + 3];
        let prompt = b"> ";
        shown[..prompt.len()].copy_from_slice(prompt);
        let mut shown_len = prompt.len();
        shown[shown_len..shown_len + state.message_len].copy_from_slice(state.message());
        shown_len += state.message_len;
        if state.cursor_visible() {
            shown[shown_len] = b'_';
            shown_len += 1;
        }
        gui::append_text_color(
            &mut text,
            &ui.font,
            &shown[..shown_len],
            4.0,
            ui.res.height - 12.0,
            INPUT_COLOR,
            ui.res,
        );
    }

    gui::draw_color_mesh(gl, &backgrounds, &ui.shader);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_FONT: Font = Font {
        texture: 0,
        char_width: [6; 256],
    };

    #[test]
    fn a_line_fades_out_over_two_hundred_ticks_the_way_the_overlay_squares_it() {
        assert_eq!(255, line_alpha(0, false));
        assert_eq!(255, line_alpha(179, false));
        assert_eq!(254, line_alpha(180, false));
        assert_eq!(163, line_alpha(184, false));
        assert_eq!(63, line_alpha(190, false));
        assert_eq!(2, line_alpha(198, false));
        assert_eq!(0, line_alpha(199, false));
        assert_eq!(0, line_alpha(200, false));
        assert_eq!(0, line_alpha(5000, false));
    }

    #[test]
    fn history_owns_copied_message_data() {
        let mut state = State::default();

        let mut input = [0u8; MAX_MESSAGE_LENGTH];
        input[..5].copy_from_slice(b"first");
        state.push_history(&input[..5]);

        input[..6].copy_from_slice(b"second");
        state.push_history(&input[..6]);

        assert_eq!(2, state.history_line_count);
        assert_eq!(
            &state.history[0][..state.history_lengths[0]],
            &b"second"[..]
        );
        assert_eq!(&state.history[1][..state.history_lengths[1]], &b"first"[..]);
    }

    #[test]
    fn history_navigation_goes_newest_to_oldest_and_back_to_empty() {
        let mut state = State::default();
        state.push_history(b"first");
        state.push_history(b"second");

        state.open_input();

        state.set_text_from_history(-1);
        assert_eq!(state.message(), &b"second"[..]);

        state.set_text_from_history(-1);
        assert_eq!(state.message(), &b"first"[..]);

        state.set_text_from_history(1);
        assert_eq!(state.message(), &b"second"[..]);

        state.set_text_from_history(1);
        assert_eq!(state.message(), &b""[..]);
    }

    #[test]
    fn history_navigation_stops_at_both_ends_rather_than_wrapping() {
        let mut state = State::default();
        state.push_history(b"first");
        state.push_history(b"second");
        state.open_input();

        for _ in 0..5 {
            state.set_text_from_history(-1);
        }
        assert_eq!(state.message(), &b"first"[..]);

        for _ in 0..5 {
            state.set_text_from_history(1);
        }
        assert_eq!(state.message(), &b""[..]);
    }

    #[test]
    fn sending_a_line_puts_history_back_at_the_empty_end() {
        let mut state = State::default();
        state.push_history(b"first");
        state.open_input();

        state.set_text_from_history(-1);
        assert_eq!(state.message(), &b"first"[..]);

        state.push_history(b"second");
        assert_eq!(0, state.history_pointer);

        state.set_text_from_history(-1);
        assert_eq!(state.message(), &b"second"[..]);
    }

    #[test]
    fn the_backlog_stops_at_fifty_lines_and_drops_the_oldest() {
        let mut state = State::default();
        for i in 0..MAX_LINES + 5 {
            state.add_message(TEST_FONT, i.to_string().as_bytes());
        }

        assert_eq!(MAX_LINES, state.line_count);
        assert_eq!(state.lines[0].text(), &b"54"[..]);
        assert_eq!(state.lines[MAX_LINES - 1].text(), &b"5"[..]);
    }

    #[test]
    fn only_an_open_input_blinks_the_cursor() {
        let mut state = State::default();
        for _ in 0..CURSOR_BLINK_TICKS {
            state.tick();
        }
        assert!(state.cursor_visible());

        state.open_input();
        assert!(state.cursor_visible());
        for _ in 0..CURSOR_BLINK_TICKS {
            state.tick();
        }
        assert!(!state.cursor_visible());
        for _ in 0..CURSOR_BLINK_TICKS {
            state.tick();
        }
        assert!(state.cursor_visible());
    }
}
