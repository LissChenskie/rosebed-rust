//! PORT-STUB: stands in for `src/render/Colorizer.zig`.
//!
//! The real colorizer holds 256x256 grass and foliage lookup tables loaded
//! from the assets. Only the `untinted` value is used by the entity renderer,
//! so the tables are kept as empty slices here.

#![allow(dead_code)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Colorizer {
    pub grass: &'static [[u8; 3]],
    pub foliage: &'static [[u8; 3]],
}

pub const white: [u8; 3] = [255, 255, 255];

pub const untinted: Colorizer = Colorizer {
    grass: &[],
    foliage: &[],
};

impl Colorizer {
    pub const WHITE: [u8; 3] = white;

    pub fn grass_color(&self, _temperature: f64, _humidity: f64) -> [u8; 3] {
        white
    }

    pub fn foliage_color(&self, _temperature: f64, _humidity: f64) -> [u8; 3] {
        white
    }
}
