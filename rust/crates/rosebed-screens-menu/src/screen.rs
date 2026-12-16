//! Port of `src/render/screen.zig`: the screen namespace.
//!
//! The Zig file re-exports every screen module. Only achievements, options and
//! video settings are ported so far; the remaining screens (chest, confirm,
//! container, controls, crafting, create_world, death, dispenser, edit_sign,
//! furnace, inventory, loading, mojang, multiplayer, scroll_list,
//! select_world, stats, texture_packs, title) are not. The Zig test only
//! asserts that each module exists, so the ported test checks the ones that
//! do.

pub use crate::achievements;
pub use crate::options;
pub use crate::video_settings;

#[cfg(test)]
mod tests {
    use crate::screen;

    #[test]
    fn every_ported_screen_module_is_reachable() {
        let _ = screen::achievements::TITLE;
        let _ = screen::options::Slider::Music;
        let _ = screen::video_settings::Hit::Done;
    }
}
