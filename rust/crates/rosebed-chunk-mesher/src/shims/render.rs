//! PORT-STUB: render-side dependencies of `chunk_mesher.zig` that are not
//! ported to Rust yet. Each module reproduces exactly the pieces the mesher
//! uses, extracted from the real Zig sources:
//!
//! - `anaglyph` from `src/render/anaglyph.zig` (only `tint`)
//! - `atlas` from `src/render/Atlas.zig` (only `tileUv` and `tiles_per_row`)
//! - `colorizer` from `src/render/Colorizer.zig` (the lookup tables and the
//!   fixed colors, not the PNG loading)
//!
//! The Zig names are kept in snake_case; `Atlas.tileUv` is `atlas::tile_uv`.

pub mod anaglyph {
    //! PORT-STUB: `anaglyph.tint` from `src/render/anaglyph.zig`.

    /// Reddens the image for the cyan/red anaglyph pass.
    pub fn tint(enabled: bool, rgb: [u8; 3]) -> [u8; 3] {
        if !enabled {
            return rgb;
        }
        let r = u32::from(rgb[0]);
        let g = u32::from(rgb[1]);
        let b = u32::from(rgb[2]);
        [
            ((r * 30 + g * 59 + b * 11) / 100) as u8,
            ((r * 30 + g * 70) / 100) as u8,
            ((r * 30 + b * 70) / 100) as u8,
        ]
    }
}

pub mod atlas {
    //! PORT-STUB: `Atlas.tileUv` / `Atlas.tiles_per_row` from
    //! `src/render/Atlas.zig`.

    pub const TILES_PER_ROW: u8 = 16;
    pub const TILE_PIXELS: u8 = 16;
    pub const TILE_COUNT: usize = TILES_PER_ROW as usize * TILES_PER_ROW as usize;

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Uv {
        pub u0: f32,
        pub v0: f32,
        pub u1: f32,
        pub v1: f32,
    }

    pub fn tile_uv(index: u8) -> Uv {
        let tile_size: f32 = 1.0 / f32::from(TILES_PER_ROW);
        let col = f32::from(index % TILES_PER_ROW);
        let row = f32::from(index / TILES_PER_ROW);
        Uv {
            u0: col * tile_size,
            v0: row * tile_size,
            u1: (col + 1.0) * tile_size,
            v1: (row + 1.0) * tile_size,
        }
    }
}

pub mod colorizer {
    //! PORT-STUB: `src/render/Colorizer.zig` without the PNG loading.

    /// The colorizer holds the 256x256 grass and foliage color tables; an
    /// empty table means "no biome tint" and yields white.
    pub struct Colorizer<'a> {
        pub grass: &'a [[u8; 3]],
        pub foliage: &'a [[u8; 3]],
    }

    pub const WHITE: [u8; 3] = [255, 255, 255];
    pub const PINE: [u8; 3] = unpack(6396257);
    pub const BIRCH: [u8; 3] = unpack(8431445);
    pub const FOLIAGE_DEFAULT: [u8; 3] = unpack(4764952);

    pub const UNTINTED: Colorizer<'static> = Colorizer {
        grass: &[],
        foliage: &[],
    };

    const fn unpack(color: u32) -> [u8; 3] {
        [
            ((color >> 16) & 255) as u8,
            ((color >> 8) & 255) as u8,
            (color & 255) as u8,
        ]
    }

    fn lookup(table: &[[u8; 3]], temperature: f64, humidity: f64) -> [u8; 3] {
        if table.is_empty() {
            return WHITE;
        }
        let scaled_humidity = humidity * temperature;
        let column = ((1.0 - temperature) * 255.0) as usize;
        let row = ((1.0 - scaled_humidity) * 255.0) as usize;
        table[(row << 8) | column]
    }

    impl Colorizer<'_> {
        pub fn grass_color(&self, temperature: f64, humidity: f64) -> [u8; 3] {
            lookup(self.grass, temperature, humidity)
        }

        pub fn foliage_color(&self, temperature: f64, humidity: f64) -> [u8; 3] {
            lookup(self.foliage, temperature, humidity)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_lookup_indexes_the_way_colorizer_grass_does() {
            let mut table = vec![[0u8; 3]; 256 * 256];
            for (i, entry) in table.iter_mut().enumerate() {
                *entry = [(i >> 8) as u8, (i & 255) as u8, 0];
            }
            let colorizer = Colorizer {
                grass: &table,
                foliage: &table,
            };

            assert_eq!([0, 0, 0], colorizer.grass_color(1.0, 1.0));
            assert_eq!([255, 255, 0], colorizer.grass_color(0.0, 1.0));
            assert_eq!([127, 127, 0], colorizer.grass_color(0.5, 1.0));
        }
    }
}
