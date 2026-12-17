//! Rust port of rosebed's texture loading (`src/render/`).
//!
//! Three Zig modules are ported here: [`textures`] (the atlas set and its
//! resource table), [`texture_pack`] (reading texture-pack zips) and
//! [`texture_fx`] (the animated water/lava/fire/portal/compass/clock tiles).
//!
//! The atlases come from `rosebed-atlas`, the GL interface from
//! `rosebed-gl`, the anaglyph tint from `rosebed-weather-render`, the block
//! and armor tables from `rosebed-block` / `rosebed-item`, the surface
//! format from `rosebed-sdl3`, and the embedded game assets from
//! `rosebed-assets` (re-exported through [`assets_shim`]).

pub mod assets_shim;
pub mod texture_fx;
pub mod texture_pack;
pub mod textures;

#[cfg(test)]
mod anaglyph_tests {
    use rosebed_weather_render::anaglyph::{pixels, tint};

    #[test]
    fn tint_keeps_colour_when_disabled_and_anaglyphs_it_when_enabled() {
        assert_eq!([10, 20, 30], tint(false, [10, 20, 30]));
        assert_eq!([18, 17, 24], tint(true, [10, 20, 30]));
    }

    #[test]
    fn pixels_only_touches_complete_rgba_pixels() {
        let mut bytes = [10, 20, 30, 40, 1, 2, 3];
        pixels(true, &mut bytes);
        assert_eq!([18, 17, 24, 40, 1, 2, 3], bytes);
    }
}
