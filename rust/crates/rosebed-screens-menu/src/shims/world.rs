//! PORT-STUB: minimal stand-in for `src/world/`.
//!
//! Only the block identities the achievements screen names and the difficulty
//! label the options screen shows are kept. The real block registry and world
//! code have not been ported as dependencies of this crate.

pub mod block {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    #[repr(u8)]
    pub enum Side {
        Down = 0,
        Up = 1,
        North = 2,
        South = 3,
        West = 4,
        East = 5,
    }

    /// `std.EnumArray(Side, u8)` from `src/world/block.zig`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FaceTextures(pub [u8; 6]);

    impl FaceTextures {
        pub const fn uniform(tile: u8) -> FaceTextures {
            FaceTextures([tile; 6])
        }

        pub fn get(&self, side: Side) -> u8 {
            self.0[side as usize]
        }

        pub fn set(&mut self, side: Side, tile: u8) {
            self.0[side as usize] = tile;
        }
    }

    /// The subset of `Block` the ported screens reference, with the original
    /// numeric ids.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    #[repr(u8)]
    pub enum Block {
        #[default]
        Air = 0,
        Stone = 1,
        Dirt = 3,
        Bedrock = 7,
        Sand = 12,
        OreIron = 15,
        OreCoal = 16,
        Log = 17,
        OreDiamond = 56,
        Workbench = 58,
        BurningFurnace = 62,
        Rail = 66,
        OreRedstone = 73,
    }

    impl Block {
        pub fn face_textures(self) -> FaceTextures {
            // PORT-STUB: the tile ids are copied from `vanillaFaceTextures`
            // for the handful of blocks kept here.
            match self {
                Block::Stone => FaceTextures::uniform(1),
                Block::Dirt => FaceTextures::uniform(2),
                Block::Bedrock => FaceTextures::uniform(17),
                Block::Sand => FaceTextures::uniform(18),
                Block::OreIron => FaceTextures::uniform(33),
                Block::OreCoal => FaceTextures::uniform(34),
                Block::OreDiamond => FaceTextures::uniform(50),
                Block::OreRedstone => FaceTextures::uniform(51),
                Block::Log => FaceTextures::uniform(20),
                Block::Workbench => FaceTextures::uniform(59),
                Block::BurningFurnace | Block::Rail | Block::Air => FaceTextures::uniform(0),
            }
        }
    }

    /// The subset of `Item` used as achievement icons.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Item {
        Book,
        PickaxeWood,
        IngotIron,
        HoeWood,
        Bread,
        Cake,
        PickaxeStone,
        FishCooked,
        SwordWood,
        Bone,
        Leather,
        Saddle,
    }

    /// `union(enum) { block: Block, item: Item }`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    impl Default for Id {
        fn default() -> Id {
            Id::Block(Block::Air)
        }
    }
}

pub use block::{Block, FaceTextures, Id, Item, Side};

/// `world.Difficulty` from `src/world/World.zig`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Difficulty {
    #[default]
    Peaceful = 0,
    Easy = 1,
    Normal = 2,
    Hard = 3,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Peaceful,
        Difficulty::Easy,
        Difficulty::Normal,
        Difficulty::Hard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "Peaceful",
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }
}
