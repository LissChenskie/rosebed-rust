// PORT-STUB: minimal local stand-in for `src/world/block.zig`.
//!
//! Only the block variants, materials, shapes, bounds helpers and queries the
//! ported `player`, `entity`, `physics` and `raycast` modules reach are
//! extracted here, copied from the Zig original. The block registry (`Def`,
//! textures, items, ticking, redstone, ...) is not ported.

/// `u4` in the original; kept as `u8` with values in `0..=15`.
pub type Metadata = u8;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Air,
    Fire,
    Rock,
    Ground,
    Sand,
    Wood,
    Plants,
    Cloth,
    Water,
    Lava,
    Snow,
    Ice,
    Cactus,
    Circuits,
    Cake,
    Piston,
}

impl Material {
    /// The original also lists `.portal`; it is not part of this subset.
    pub fn blocks_grass(self) -> bool {
        !matches!(
            self,
            Material::Air
                | Material::Fire
                | Material::Plants
                | Material::Snow
                | Material::Circuits
        )
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cube,
    Cross,
    Fire,
    Torch,
    Door,
    Trapdoor,
    Stairs,
    Cake,
    Bed,
    Sign,
    Ladder,
    Fence,
    Plate,
    Piston,
    PistonHead,
    PistonMoving,
    Partial(f32),
}

impl Shape {
    pub fn height_scale(self) -> f32 {
        match self {
            Shape::Partial(height) => height,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    pub const FULL: Bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    };
}

/// Subset of `block.StepSound`; the sound itself lives in the `assets` shim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepSound {
    Powder,
    Wood,
    Gravel,
    Grass,
    Stone,
    Metal,
    Glass,
    Cloth,
    Sand,
}

impl StepSound {
    pub fn walk(self) -> crate::shims::assets::Sound {
        use crate::shims::assets::sounds;
        let sound = match self {
            StepSound::Powder | StepSound::Stone | StepSound::Metal | StepSound::Glass => {
                sounds::step::STONE
            }
            StepSound::Wood => sounds::step::WOOD,
            StepSound::Gravel => sounds::step::GRAVEL,
            StepSound::Grass => sounds::step::GRASS,
            StepSound::Cloth => sounds::step::CLOTH,
            StepSound::Sand => sounds::step::SAND,
        };
        sound
    }

    pub fn volume(self) -> f32 {
        1.0
    }

    pub fn pitch(self) -> f32 {
        match self {
            StepSound::Metal => 1.5,
            _ => 1.0,
        }
    }
}

/// Subset of `Block` from `block.zig`, in the original numeric-id spirit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air,
    Stone,
    FlowingWater,
    StationaryWater,
    FlowingLava,
    StationaryLava,
    Sand,
    Web,
    Bed,
    TallGrass,
    Farmland,
    SlabDouble,
    Slab,
    Fire,
    Torch,
    DoorWood,
    Ladder,
    StairsCobblestone,
    SnowLayer,
    Cactus,
    SoulSand,
    Fence,
    Piston,
    PistonHead,
    PistonMoving,
    Cake,
    Trapdoor,
    SignPost,
    WallSign,
    Ice,
}

impl Block {
    pub fn material(self) -> Material {
        match self {
            Block::Air => Material::Air,
            Block::Stone | Block::Slab | Block::SlabDouble | Block::StairsCobblestone => {
                Material::Rock
            }
            Block::Sand | Block::SoulSand => Material::Sand,
            Block::Farmland => Material::Ground,
            Block::Fence | Block::DoorWood | Block::Trapdoor | Block::SignPost
            | Block::WallSign => Material::Wood,
            Block::Ladder | Block::Torch => Material::Circuits,
            Block::Bed | Block::Web => Material::Cloth,
            Block::Cake => Material::Cake,
            Block::Piston | Block::PistonHead | Block::PistonMoving => Material::Piston,
            Block::Fire => Material::Fire,
            Block::SnowLayer => Material::Snow,
            Block::TallGrass => Material::Plants,
            Block::FlowingWater | Block::StationaryWater => Material::Water,
            Block::FlowingLava | Block::StationaryLava => Material::Lava,
            Block::Ice => Material::Ice,
            Block::Cactus => Material::Cactus,
        }
    }

    pub fn shape(self) -> Shape {
        match self {
            Block::TallGrass | Block::Web => Shape::Cross,
            Block::Fire => Shape::Fire,
            Block::Torch => Shape::Torch,
            Block::Ladder => Shape::Ladder,
            Block::Fence => Shape::Fence,
            Block::Farmland => Shape::Partial(15.0 / 16.0),
            Block::DoorWood => Shape::Door,
            Block::Trapdoor => Shape::Trapdoor,
            Block::Bed => Shape::Bed,
            Block::SignPost | Block::WallSign => Shape::Sign,
            Block::StairsCobblestone => Shape::Stairs,
            Block::Cake => Shape::Cake,
            Block::SnowLayer => Shape::Partial(0.125),
            Block::Slab => Shape::Partial(0.5),
            Block::Piston => Shape::Piston,
            Block::PistonHead => Shape::PistonHead,
            Block::PistonMoving => Shape::PistonMoving,
            _ => Shape::Cube,
        }
    }

    pub fn step_sound(self) -> StepSound {
        match self {
            Block::Stone
            | Block::Slab
            | Block::SlabDouble
            | Block::StairsCobblestone
            | Block::Bed
            | Block::Ice => StepSound::Stone,
            Block::Ladder | Block::Fence | Block::DoorWood | Block::Trapdoor => StepSound::Wood,
            Block::Farmland | Block::Sand => StepSound::Gravel,
            Block::TallGrass => StepSound::Grass,
            Block::SnowLayer | Block::Cactus => StepSound::Cloth,
            Block::SoulSand => StepSound::Sand,
            _ => StepSound::Powder,
        }
    }

    /// `vanillaOpaqueCube` from `block.zig`, restricted to the variants here.
    pub fn is_opaque_cube(self) -> bool {
        match self {
            Block::Ice
            | Block::Cactus
            | Block::Trapdoor
            | Block::Cake
            | Block::Bed
            | Block::SignPost
            | Block::WallSign
            | Block::Web
            | Block::Ladder
            | Block::Fence
            | Block::Farmland
            | Block::StairsCobblestone
            | Block::Slab
            | Block::Piston
            | Block::PistonHead
            | Block::PistonMoving => false,
            _ => self.material().blocks_grass() && !self.material().is_liquid(),
        }
    }

    pub fn height_scale(self) -> f32 {
        self.shape().height_scale()
    }

    pub fn has_collision(self) -> bool {
        if self.shape() == Shape::Plate || self == Block::Web {
            return false;
        }
        if self == Block::Ladder {
            return true;
        }
        self.is_solid() && !self.is_sign()
    }

    pub fn is_sign(self) -> bool {
        self.shape() == Shape::Sign
    }

    pub fn is_liquid(self) -> bool {
        self.material().is_liquid()
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    pub fn slipperiness(self) -> f32 {
        match self {
            Block::Ice => ICE_SLIPPERINESS,
            _ => DEFAULT_SLIPPERINESS,
        }
    }

    pub fn selection_bounds(self, metadata: Metadata) -> Bounds {
        match self {
            Block::TallGrass => plant_bounds(0.4, 0.8),
            Block::Cactus => plant_bounds(7.0 / 16.0, 1.0),
            Block::Torch => torch_bounds(metadata),
            Block::DoorWood => door_bounds(metadata),
            Block::Trapdoor => trapdoor_bounds(metadata),
            Block::Ladder => ladder_bounds(metadata),
            Block::Cake => cake_bounds(metadata),
            Block::Bed => BED_BOUNDS,
            Block::SignPost => SIGN_POST_BOUNDS,
            Block::WallSign => wall_sign_bounds(metadata),
            Block::Piston => piston_base_bounds(metadata),
            Block::PistonHead => piston_head_plate_bounds(metadata),
            _ => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, self.height_scale(), 1.0],
            },
        }
    }
}

fn plant_bounds(half_width: f32, height: f32) -> Bounds {
    Bounds {
        min: [0.5 - half_width, 0.0, 0.5 - half_width],
        max: [0.5 + half_width, height, 0.5 + half_width],
    }
}

pub const CACTUS_INSET: f32 = 1.0 / 16.0;

pub const CACTUS_COLLISION_BOUNDS: Bounds = Bounds {
    min: [CACTUS_INSET, 0.0, CACTUS_INSET],
    max: [
        1.0 - CACTUS_INSET,
        1.0 - CACTUS_INSET,
        1.0 - CACTUS_INSET,
    ],
};

pub const SOUL_SAND_SINK: f32 = 2.0 / 16.0;

pub const SOUL_SAND_COLLISION_BOUNDS: Bounds = Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.0 - SOUL_SAND_SINK, 1.0],
};

pub const FENCE_COLLISION_BOUNDS: Bounds = Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.5, 1.0],
};

pub const LADDER_THICKNESS: f32 = 2.0 / 16.0;

pub const SOUL_SAND_DRAG: f64 = 0.4;

pub const WEB_DRAG: f64 = 0.25;
pub const WEB_VERTICAL_DRAG: f64 = 0.05_f32 as f64;

pub fn ladder_bounds(metadata: Metadata) -> Bounds {
    match metadata {
        2 => Bounds {
            min: [0.0, 0.0, 1.0 - LADDER_THICKNESS],
            max: [1.0, 1.0, 1.0],
        },
        3 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, LADDER_THICKNESS],
        },
        4 => Bounds {
            min: [1.0 - LADDER_THICKNESS, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        5 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [LADDER_THICKNESS, 1.0, 1.0],
        },
        _ => Bounds::FULL,
    }
}

pub const DEFAULT_SLIPPERINESS: f32 = 0.6;
pub const ICE_SLIPPERINESS: f32 = 0.98;

pub const LADDER_CLIMB_CAP: f64 = 0.15_f32 as f64;
pub const LADDER_CLIMB_LIFT: f64 = 0.2;

pub const BED_FACING_MASK: Metadata = 3;
pub const BED_OCCUPIED_BIT: Metadata = 4;
pub const BED_PILLOW_BIT: Metadata = 8;

pub fn bed_facing(metadata: Metadata) -> u8 {
    metadata & BED_FACING_MASK
}

pub fn bed_is_pillow(metadata: Metadata) -> bool {
    metadata & BED_PILLOW_BIT != 0
}

pub fn bed_is_occupied(metadata: Metadata) -> bool {
    metadata & BED_OCCUPIED_BIT != 0
}

pub fn bed_occupied(metadata: Metadata, occupied: bool) -> Metadata {
    if occupied {
        metadata | BED_OCCUPIED_BIT
    } else {
        metadata & !BED_OCCUPIED_BIT
    }
}

pub fn bed_step(facing: u8) -> [i32; 2] {
    match facing {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

pub const DOOR_OPEN_BIT: Metadata = 4;
pub const DOOR_THICKNESS: f32 = 3.0 / 16.0;

pub fn door_state(metadata: Metadata) -> u8 {
    (if metadata & DOOR_OPEN_BIT == 0 {
        metadata.wrapping_sub(1)
    } else {
        metadata
    }) & 0b11
}

pub fn door_bounds(metadata: Metadata) -> Bounds {
    match door_state(metadata) {
        0 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, DOOR_THICKNESS],
        },
        1 => Bounds {
            min: [1.0 - DOOR_THICKNESS, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        2 => Bounds {
            min: [0.0, 0.0, 1.0 - DOOR_THICKNESS],
            max: [1.0, 1.0, 1.0],
        },
        _ => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [DOOR_THICKNESS, 1.0, 1.0],
        },
    }
}

pub const TRAPDOOR_OPEN_BIT: Metadata = 4;
pub const TRAPDOOR_THICKNESS: f32 = 3.0 / 16.0;

pub fn trapdoor_is_open(metadata: Metadata) -> bool {
    metadata & TRAPDOOR_OPEN_BIT != 0
}

pub fn trapdoor_bounds(metadata: Metadata) -> Bounds {
    if !trapdoor_is_open(metadata) {
        return Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, TRAPDOOR_THICKNESS, 1.0],
        };
    }
    match metadata & 0b11 {
        0 => Bounds {
            min: [0.0, 0.0, 1.0 - TRAPDOOR_THICKNESS],
            max: [1.0, 1.0, 1.0],
        },
        1 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, TRAPDOOR_THICKNESS],
        },
        2 => Bounds {
            min: [1.0 - TRAPDOOR_THICKNESS, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        _ => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [TRAPDOOR_THICKNESS, 1.0, 1.0],
        },
    }
}

pub fn stairs_boxes(metadata: Metadata) -> [Bounds; 2] {
    match metadata & 0b11 {
        0 => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [0.5, 0.5, 1.0],
            },
            Bounds {
                min: [0.5, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            },
        ],
        1 => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [0.5, 1.0, 1.0],
            },
            Bounds {
                min: [0.5, 0.0, 0.0],
                max: [1.0, 0.5, 1.0],
            },
        ],
        2 => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 0.5, 0.5],
            },
            Bounds {
                min: [0.0, 0.0, 0.5],
                max: [1.0, 1.0, 1.0],
            },
        ],
        _ => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, 0.5],
            },
            Bounds {
                min: [0.0, 0.0, 0.5],
                max: [1.0, 0.5, 1.0],
            },
        ],
    }
}

pub const CAKE_MARGIN: f32 = 1.0 / 16.0;
pub const CAKE_HEIGHT: f32 = 0.5;

pub fn cake_eaten(metadata: Metadata) -> f32 {
    (1 + metadata * 2) as f32 / 16.0
}

pub fn cake_bounds(metadata: Metadata) -> Bounds {
    Bounds {
        min: [cake_eaten(metadata), 0.0, CAKE_MARGIN],
        max: [1.0 - CAKE_MARGIN, CAKE_HEIGHT, 1.0 - CAKE_MARGIN],
    }
}

pub fn cake_collision_bounds(metadata: Metadata) -> Bounds {
    let mut bounds = cake_bounds(metadata);
    bounds.max[1] -= CAKE_MARGIN;
    bounds
}

pub const BED_HEIGHT: f32 = 9.0 / 16.0;
pub const BED_BOUNDS: Bounds = Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, BED_HEIGHT, 1.0],
};

pub const SIGN_POST_BOUNDS: Bounds = Bounds {
    min: [0.25, 0.0, 0.25],
    max: [0.75, 1.0, 0.75],
};
const WALL_SIGN_LOW: f32 = 9.0 / 32.0;
const WALL_SIGN_HIGH: f32 = 25.0 / 32.0;
const WALL_SIGN_DEPTH: f32 = 2.0 / 16.0;

pub fn wall_sign_bounds(metadata: Metadata) -> Bounds {
    match metadata {
        2 => Bounds {
            min: [0.0, WALL_SIGN_LOW, 1.0 - WALL_SIGN_DEPTH],
            max: [1.0, WALL_SIGN_HIGH, 1.0],
        },
        3 => Bounds {
            min: [0.0, WALL_SIGN_LOW, 0.0],
            max: [1.0, WALL_SIGN_HIGH, WALL_SIGN_DEPTH],
        },
        4 => Bounds {
            min: [1.0 - WALL_SIGN_DEPTH, WALL_SIGN_LOW, 0.0],
            max: [1.0, WALL_SIGN_HIGH, 1.0],
        },
        5 => Bounds {
            min: [0.0, WALL_SIGN_LOW, 0.0],
            max: [WALL_SIGN_DEPTH, WALL_SIGN_HIGH, 1.0],
        },
        _ => Bounds::FULL,
    }
}

fn torch_bounds(metadata: Metadata) -> Bounds {
    const WALL: f32 = 0.15;
    match metadata & 7 {
        1 => Bounds {
            min: [0.0, 0.2, 0.5 - WALL],
            max: [WALL * 2.0, 0.8, 0.5 + WALL],
        },
        2 => Bounds {
            min: [1.0 - WALL * 2.0, 0.2, 0.5 - WALL],
            max: [1.0, 0.8, 0.5 + WALL],
        },
        3 => Bounds {
            min: [0.5 - WALL, 0.2, 0.0],
            max: [0.5 + WALL, 0.8, WALL * 2.0],
        },
        4 => Bounds {
            min: [0.5 - WALL, 0.2, 1.0 - WALL * 2.0],
            max: [0.5 + WALL, 0.8, 1.0],
        },
        _ => plant_bounds(0.1, 0.6),
    }
}

pub const PISTON_FACING_MASK: Metadata = 7;
pub const PISTON_FLAG: Metadata = 8;
pub const PISTON_HEAD_DEPTH: f32 = 4.0 / 16.0;

pub fn piston_facing(metadata: Metadata) -> Side {
    match metadata & PISTON_FACING_MASK {
        0 => Side::Down,
        1 => Side::Up,
        2 => Side::North,
        3 => Side::South,
        4 => Side::West,
        _ => Side::East,
    }
}

pub fn piston_extended(metadata: Metadata) -> bool {
    metadata & PISTON_FLAG != 0
}

fn shrunk_towards(side: Side, depth: f32) -> Bounds {
    match side {
        Side::Down => Bounds {
            min: [0.0, depth, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        Side::Up => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0 - depth, 1.0],
        },
        Side::North => Bounds {
            min: [0.0, 0.0, depth],
            max: [1.0, 1.0, 1.0],
        },
        Side::South => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0 - depth],
        },
        Side::West => Bounds {
            min: [depth, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        Side::East => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0 - depth, 1.0, 1.0],
        },
    }
}

pub fn piston_base_bounds(metadata: Metadata) -> Bounds {
    if !piston_extended(metadata) {
        return Bounds::FULL;
    }
    shrunk_towards(piston_facing(metadata), PISTON_HEAD_DEPTH)
}

pub fn piston_head_plate_bounds(metadata: Metadata) -> Bounds {
    let facing = piston_facing(metadata);
    let opposite = match facing {
        Side::Down => Side::Up,
        Side::Up => Side::Down,
        Side::North => Side::South,
        Side::South => Side::North,
        Side::West => Side::East,
        Side::East => Side::West,
    };
    shrunk_towards(opposite, 1.0 - PISTON_HEAD_DEPTH)
}

pub fn piston_head_shaft_bounds(metadata: Metadata) -> Bounds {
    let q: f32 = 4.0 / 16.0;
    let n: f32 = 6.0 / 16.0;
    let w: f32 = 10.0 / 16.0;
    let t: f32 = 12.0 / 16.0;
    match piston_facing(metadata) {
        Side::Down => Bounds {
            min: [n, q, n],
            max: [w, 1.0, w],
        },
        Side::Up => Bounds {
            min: [n, 0.0, n],
            max: [w, t, w],
        },
        Side::North => Bounds {
            min: [q, n, q],
            max: [t, w, 1.0],
        },
        Side::South => Bounds {
            min: [q, n, 0.0],
            max: [t, w, t],
        },
        Side::West => Bounds {
            min: [n, q, q],
            max: [w, t, 1.0],
        },
        Side::East => Bounds {
            min: [0.0, n, q],
            max: [t, w, t],
        },
    }
}
