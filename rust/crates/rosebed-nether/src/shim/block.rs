//! PORT-STUB: minimal `Block`, `Material`, `Side` and bounds shims, extracted
//! from `src/world/block.zig`.
//!
//! Only the pieces the ported `portal.zig` and `NetherGenerator.zig` (plus the
//! local carver/decoration shims they pull in) touch are included. Variant ids
//! are the real backing integers.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Block {
    #[default]
    Air = 0,
    Stone = 1,
    Grass = 2,
    Dirt = 3,
    Bedrock = 7,
    FlowingWater = 8,
    StationaryWater = 9,
    FlowingLava = 10,
    StationaryLava = 11,
    Gravel = 13,
    MushroomBrown = 39,
    MushroomRed = 40,
    Obsidian = 49,
    Fire = 51,
    Netherrack = 87,
    SoulSand = 88,
    Glowstone = 89,
    Portal = 90,
}

impl Block {
    /// `@backingInt(block)` in the original.
    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone
            | Block::Bedrock
            | Block::Obsidian
            | Block::Netherrack
            | Block::Glowstone => Material::Rock,
            Block::Grass => Material::Grass,
            Block::Dirt => Material::Ground,
            Block::Gravel | Block::SoulSand => Material::Sand,
            Block::FlowingWater | Block::StationaryWater => Material::Water,
            Block::FlowingLava | Block::StationaryLava => Material::Lava,
            Block::MushroomBrown | Block::MushroomRed => Material::Plants,
            Block::Fire => Material::Fire,
            Block::Portal => Material::Portal,
        }
    }

    pub fn is_opaque(self) -> bool {
        self.material().blocks_grass()
    }

    /// `vanillaOpaqueCube` restricted to the variants above: none of the
    /// special-cased non-cubes appear in this subset.
    pub fn is_opaque_cube(self) -> bool {
        self.material().blocks_grass() && !self.material().is_liquid()
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Air,
    Fire,
    Portal,
    Rock,
    Grass,
    Ground,
    Sand,
    Plants,
    Water,
    Lava,
}

impl Material {
    pub fn blocks_grass(self) -> bool {
        !matches!(
            self,
            Material::Air | Material::Fire | Material::Portal | Material::Plants
        )
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

impl Side {
    pub fn step(self) -> [i32; 3] {
        match self {
            Side::Down => [0, -1, 0],
            Side::Up => [0, 1, 0],
            Side::North => [0, 0, -1],
            Side::South => [0, 0, 1],
            Side::West => [-1, 0, 0],
            Side::East => [1, 0, 0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

pub const PORTAL_THICKNESS: f32 = 2.0 / 16.0;

pub fn portal_bounds(spans_x: bool) -> Bounds {
    if spans_x {
        Bounds {
            min: [0.0, 0.0, 0.5 - PORTAL_THICKNESS],
            max: [1.0, 1.0, 0.5 + PORTAL_THICKNESS],
        }
    } else {
        Bounds {
            min: [0.5 - PORTAL_THICKNESS, 0.0, 0.0],
            max: [0.5 + PORTAL_THICKNESS, 1.0, 1.0],
        }
    }
}
