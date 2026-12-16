//! PORT-STUB: stands in for `src/render/Colorizer.zig`.
//!
//! Only the untinted identity used by the ported code is extracted. The real
//! type carries 256x256 grass and foliage lookup tables loaded from PNGs and
//! indexed by temperature and humidity; with empty tables `lookup` returns
//! white, which is exactly what [`Colorizer::UNTINTED`] does here.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Colorizer;

impl Colorizer {
    pub const UNTINTED: Colorizer = Colorizer;

    pub fn grass_color(self, temperature: f64, humidity: f64) -> [u8; 3] {
        let _ = (temperature, humidity);
        [255, 255, 255]
    }

    pub fn foliage_color(self, temperature: f64, humidity: f64) -> [u8; 3] {
        let _ = (temperature, humidity);
        [255, 255, 255]
    }
}
