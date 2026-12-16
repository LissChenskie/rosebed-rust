//! PORT-STUB: stands in for `src/world/gen/biome.zig`.
//!
//! The file is tiny and only depends on `Block`, so this is a faithful port
//! (including the `classify` quantization) rather than a reduced stub.

use crate::block_shim::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Biome {
    Tundra,
    Savanna,
    Desert,
    Swampland,
    Taiga,
    Shrubland,
    Forest,
    #[default]
    Plains,
    SeasonalForest,
    Rainforest,
}

impl Biome {
    pub fn top_block(self) -> Block {
        match self {
            Biome::Desert => Block::sand,
            _ => Block::grass,
        }
    }

    pub fn filler_block(self) -> Block {
        match self {
            Biome::Desert => Block::sand,
            _ => Block::dirt,
        }
    }

    pub fn snows(self) -> bool {
        matches!(self, Biome::Tundra | Biome::Taiga)
    }

    pub fn rains(self) -> bool {
        self != Biome::Desert
    }

    pub fn can_spawn_lightning_bolt(self) -> bool {
        !self.snows() && self.rains()
    }
}

fn classify_exact(temperature: f32, humidity: f32) -> Biome {
    let rainfall = humidity * temperature;
    if temperature < 0.1 {
        return Biome::Tundra;
    }
    if rainfall < 0.2 {
        if temperature < 0.5 {
            return Biome::Tundra;
        }
        if temperature < 0.95 {
            return Biome::Savanna;
        }
        return Biome::Desert;
    }
    if rainfall > 0.5 && temperature < 0.7 {
        return Biome::Swampland;
    }
    if temperature < 0.5 {
        return Biome::Taiga;
    }
    if temperature < 0.97 {
        if rainfall < 0.35 {
            return Biome::Shrubland;
        }
        return Biome::Forest;
    }
    if rainfall < 0.45 {
        return Biome::Plains;
    }
    if rainfall < 0.9 {
        return Biome::SeasonalForest;
    }
    Biome::Rainforest
}

pub fn classify(temperature: f64, humidity: f64) -> Biome {
    let q_temp: i32 = (temperature * 63.0) as i32;
    let q_humidity: i32 = (humidity * 63.0) as i32;
    classify_exact(q_temp as f32 / 63.0, q_humidity as f32 / 63.0)
}
