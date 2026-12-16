//! PORT-STUB: stands in for the two `world` pieces the ported files use:
//! `world.item.ArmorMaterial` (`src/world/item.zig`) and
//! `world.Block.faceTextures` (`src/world/block.zig`).
//!
//! Only the variants, sides and tile numbers those files name are declared.
//! `world.JavaRandom` and `world.deflate` come from `rosebed-core`.

pub mod item {
    /// `world.item.ArmorMaterial`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ArmorMaterial {
        Leather,
        Chain,
        Iron,
        Diamond,
        Gold,
    }
}

pub mod block {
    /// `world.Block.Side`, in the original declaration order.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Side {
        Down,
        Up,
        North,
        South,
        West,
        East,
    }

    /// `world.Block.FaceTextures` (`std.EnumArray(Side, u8)`), indexed by
    /// [`Side`].
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct FaceTextures(pub [u8; 6]);

    impl FaceTextures {
        pub fn get(&self, side: Side) -> u8 {
            self.0[side as usize]
        }
    }

    /// The two blocks `TextureFx.zig` asks for face textures.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Block {
        StationaryWater,
        StationaryLava,
    }

    impl Block {
        pub fn face_textures(self) -> FaceTextures {
            match self {
                Block::StationaryWater => top_and_side(205, 205, 206),
                Block::StationaryLava => top_and_side(237, 237, 238),
            }
        }
    }

    fn top_and_side(top: u8, bottom: u8, side: u8) -> FaceTextures {
        FaceTextures([
            bottom, // down
            top,    // up
            side,   // north
            side,   // south
            side,   // west
            side,   // east
        ])
    }
}
