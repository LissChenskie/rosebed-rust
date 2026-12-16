//! PORT-STUB: stands in for `src/world/block.zig`.
//!
//! Only the surface the three ported render modules touch is extracted: the
//! `Side` enum, `Bounds`, `FaceTextures`, the `Block` variants those files
//! name, and the `Stack`/`Id` item-stack union with `blockMeta`. The full
//! 256-entry id space, materials, drops, registry hooks and the texture
//! tables stay in the real file; texture entries are only filled in where a
//! ported test reads them.

pub use crate::shims::item::Item;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Side {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

pub const FULL_CUBE: Bounds = Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.0, 1.0],
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FaceTextures {
    tiles: [u8; 6],
}

impl FaceTextures {
    pub fn init(tiles: [u8; 6]) -> FaceTextures {
        FaceTextures { tiles }
    }

    pub fn init_fill(tile: u8) -> FaceTextures {
        FaceTextures { tiles: [tile; 6] }
    }

    pub fn get(self, side: Side) -> u8 {
        self.tiles[side as usize]
    }

    pub fn set(&mut self, side: Side, tile: u8) {
        self.tiles[side as usize] = tile;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Block {
    Air,
    Stone,
    Dirt,
    Planks,
    Slab,
    SnowLayer,
    Cactus,
    Rose,
    Fence,
    Lever,
    PistonHead,
    SignPost,
    WallSign,
}

fn plant_bounds(half_width: f32, height: f32) -> Bounds {
    Bounds {
        min: [0.5 - half_width, 0.0, 0.5 - half_width],
        max: [0.5 + half_width, height, 0.5 + half_width],
    }
}

const SIGN_POST_BOUNDS: Bounds = Bounds {
    min: [0.25, 0.0, 0.25],
    max: [0.75, 1.0, 0.75],
};

const WALL_SIGN_LOW: f32 = 9.0 / 32.0;
const WALL_SIGN_HIGH: f32 = 25.0 / 32.0;
const WALL_SIGN_DEPTH: f32 = 2.0 / 16.0;

pub fn wall_sign_bounds(metadata: u8) -> Bounds {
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
        _ => FULL_CUBE,
    }
}

pub const PISTON_FACING_MASK: u8 = 7;

pub fn piston_facing_value(side: Side) -> u8 {
    match side {
        Side::Down => 0,
        Side::Up => 1,
        Side::North => 2,
        Side::South => 3,
        Side::West => 4,
        Side::East => 5,
    }
}

pub const FACING_MASK: u8 = 7;

pub fn lever_bounds(metadata: u8) -> Bounds {
    let wall: f32 = 3.0 / 16.0;
    match metadata & FACING_MASK {
        1 => Bounds {
            min: [0.0, 0.2, 0.5 - wall],
            max: [wall * 2.0, 0.8, 0.5 + wall],
        },
        2 => Bounds {
            min: [1.0 - wall * 2.0, 0.2, 0.5 - wall],
            max: [1.0, 0.8, 0.5 + wall],
        },
        3 => Bounds {
            min: [0.5 - wall, 0.2, 0.0],
            max: [0.5 + wall, 0.8, wall * 2.0],
        },
        4 => Bounds {
            min: [0.5 - wall, 0.2, 1.0 - wall * 2.0],
            max: [0.5 + wall, 0.8, 1.0],
        },
        _ => Bounds {
            min: [0.25, 0.0, 0.25],
            max: [0.75, 0.6, 0.75],
        },
    }
}

const FENCE_ITEM_BOXES: [Bounds; 4] = [
    Bounds {
        min: [0.5 - 2.0 / 16.0, 0.0, 0.0],
        max: [0.5 + 2.0 / 16.0, 1.0, 4.0 / 16.0],
    },
    Bounds {
        min: [0.5 - 2.0 / 16.0, 0.0, 1.0 - 4.0 / 16.0],
        max: [0.5 + 2.0 / 16.0, 1.0, 1.0],
    },
    Bounds {
        min: [0.5 - 1.0 / 16.0, 1.0 - 3.0 / 16.0, -2.0 / 16.0],
        max: [0.5 + 1.0 / 16.0, 1.0 - 1.0 / 16.0, 1.0 + 2.0 / 16.0],
    },
    Bounds {
        min: [0.5 - 1.0 / 16.0, 0.5 - 3.0 / 16.0, -2.0 / 16.0],
        max: [0.5 + 1.0 / 16.0, 0.5 - 1.0 / 16.0, 1.0 + 2.0 / 16.0],
    },
];

const SLAB_ITEM_BOXES: [Bounds; 1] = [Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 0.5, 1.0],
}];

const FULL_CUBE_BOXES: [Bounds; 1] = [FULL_CUBE];

impl Block {
    pub fn is_sign(self) -> bool {
        matches!(self, Block::SignPost | Block::WallSign)
    }

    pub fn height_scale(self) -> f32 {
        match self {
            Block::SnowLayer => 0.125,
            Block::Slab => 0.5,
            _ => 1.0,
        }
    }

    pub fn side_inset(self) -> f32 {
        match self {
            Block::Cactus => 1.0 / 16.0,
            _ => 0.0,
        }
    }

    pub fn face_textures(self) -> FaceTextures {
        match self {
            Block::Fence | Block::Planks | Block::Slab => FaceTextures::init_fill(4),
            Block::Stone => FaceTextures::init_fill(1),
            Block::Dirt => FaceTextures::init_fill(2),
            Block::SnowLayer => FaceTextures::init_fill(66),
            _ => FaceTextures::init_fill(0),
        }
    }

    pub fn selection_bounds(self, metadata: u8) -> Bounds {
        match self {
            Block::Rose => plant_bounds(0.2, 0.6),
            Block::Cactus => plant_bounds(7.0 / 16.0, 1.0),
            Block::SnowLayer => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, self.height_scale(), 1.0],
            },
            Block::SignPost => SIGN_POST_BOUNDS,
            Block::WallSign => wall_sign_bounds(metadata),
            Block::Lever => lever_bounds(metadata),
            Block::Slab => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 0.5, 1.0],
            },
            _ => FULL_CUBE,
        }
    }

    pub fn item_render_boxes(self) -> &'static [Bounds] {
        match self {
            Block::Fence => &FENCE_ITEM_BOXES,
            Block::Slab => &SLAB_ITEM_BOXES,
            _ => &FULL_CUBE_BOXES,
        }
    }

    pub fn cross_tile(self, metadata: u8) -> u8 {
        let _ = metadata;
        match self {
            Block::Rose => 12,
            _ => 0,
        }
    }

    pub fn flat_item_tile(self, metadata: u8) -> Option<u8> {
        match self {
            Block::Rose => Some(self.cross_tile(metadata)),
            Block::Lever => Some(self.face_textures().get(Side::Down)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn block_meta(self) -> u8 {
        (self.meta & 0xF) as u8
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }
}
