//! The real `rosebed-font` port of `Font.zig`.
//!
//! [`Font`] is `rosebed_font::font::Font`: the glyph metrics, the glyph UVs
//! and `string_width` all come from that crate. The only adapter left is
//! [`WrapFont`]: `rosebed_render_gl::text_wrap` takes its own local `Font`
//! trait, and the real font type cannot implement it here because both the
//! trait and the type are foreign to this crate (the orphan rule).

pub use rosebed_font::font::Font;

use rosebed_render_gl::text_wrap;

/// `text_wrap` takes its local `Font` trait; the real font crate cannot
/// implement it (both are foreign to this crate), so this borrow adapts one to
/// the other.
pub struct WrapFont<'a>(pub &'a Font);

impl text_wrap::Font for WrapFont<'_> {
    fn string_width(&self, text: &[u8]) -> u32 {
        self.0.string_width(text)
    }
}
