//! The real `rosebed-gui` port of `gui.zig`.
//!
//! `Ui`, `Scaled`, the mesh appenders (including `append_stack_icon`, which
//! takes the real `rosebed-inventory` `ItemStack`), the overlay helpers and
//! the draw calls are re-exported from [`rosebed_gui::gui`].

pub use rosebed_gui::gui::{
    append_rect, append_rect_color, append_stack_icon, append_text_color, begin_overlay,
    draw_color_mesh, draw_textured_mesh, end_overlay, pixel_uv, Scaled, Ui, GUI_TEXTURE_SIZE,
    OPAQUE_TEXEL,
};
