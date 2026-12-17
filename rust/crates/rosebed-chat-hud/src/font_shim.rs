//! The real `rosebed-font` port of `Font.zig`.
//!
//! [`Font`] is `rosebed_font::font::Font`: the glyph metrics, the glyph UVs
//! and `string_width` all come from that crate. `rosebed_render_gl::text_wrap`
//! implements its local `Font` trait for the real font type itself, so no
//! adapter is needed at the call site.

pub use rosebed_font::font::Font;
