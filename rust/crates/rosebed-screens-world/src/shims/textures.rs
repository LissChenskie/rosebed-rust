//! PORT-STUB: minimal local stand-in for `src/render/Textures.zig`.
//!
//! Only the two atlases the ported screens draw with are kept; every other
//! texture field belongs to the unported asset pipeline.

use crate::shims::atlas::Atlas;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Textures {
    pub gui: Atlas,
    pub dirt: Atlas,
}
