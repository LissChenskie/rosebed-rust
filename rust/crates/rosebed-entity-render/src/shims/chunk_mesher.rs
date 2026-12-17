//! Adapter onto the real `rosebed-chunk-mesher` port.
//!
//! `rosebed-chunk-mesher` is the real port of `chunk_mesher.zig` and is backed
//! by the real `rosebed-block` / `rosebed-world` types: its `Block`,
//! `FaceTextures` and `Bounds` are the `rosebed-block` ones, and its
//! `ChunkView` is a thin view over `rosebed_world::world::World`. The entry
//! points the entity renderer uses are therefore re-exported or forwarded
//! straight to it: face culling (`Block::should_render_face`), block light
//! emission, `TileTurn`, smooth lighting and the special block shapes all run
//! through the real implementation.
//!
//! Only the face table stays local: `rosebed-chunk-mesher`'s `FaceDir` fields
//! are private, and the minecart cargo renderer reads `side`, `corners` and
//! `flip_v` directly.

#![allow(dead_code)]

use rosebed_chunk_mesher::{chunk_mesher as mesher, shims::world as mesher_world};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::colorizer::Colorizer;

use super::world::{Block, BlockPos, ChunkView, Side};

pub use rosebed_chunk_mesher::chunk_mesher::{
    build_box_cube, build_cube, piston_shaft_length, Climate, Options,
};

#[derive(Clone, Copy, Debug)]
pub struct FaceDir {
    pub side: Side,
    pub shade: f32,
    pub normal: [i32; 3],
    pub corners: [[f32; 3]; 4],
    pub axis_u: usize,
    pub axis_v: usize,
    pub flip_v: bool,
}

pub const faces: [FaceDir; 6] = [
    FaceDir {
        side: Side::Down,
        shade: 0.5,
        normal: [0, -1, 0],
        corners: [[1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 0.0]],
        axis_u: 0,
        axis_v: 2,
        flip_v: true,
    },
    FaceDir {
        side: Side::Up,
        shade: 1.0,
        normal: [0, 1, 0],
        corners: [[1.0, 1.0, 1.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0]],
        axis_u: 0,
        axis_v: 2,
        flip_v: false,
    },
    FaceDir {
        side: Side::North,
        shade: 0.8,
        normal: [0, 0, -1],
        corners: [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
        axis_u: 0,
        axis_v: 1,
        flip_v: false,
    },
    FaceDir {
        side: Side::South,
        shade: 0.8,
        normal: [0, 0, 1],
        corners: [[1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0], [0.0, 0.0, 1.0]],
        axis_u: 0,
        axis_v: 1,
        flip_v: false,
    },
    FaceDir {
        side: Side::West,
        shade: 0.6,
        normal: [-1, 0, 0],
        corners: [[0.0, 0.0, 1.0], [0.0, 1.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]],
        axis_u: 2,
        axis_v: 1,
        flip_v: false,
    },
    FaceDir {
        side: Side::East,
        shade: 0.6,
        normal: [1, 0, 0],
        corners: [[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
        axis_u: 2,
        axis_v: 1,
        flip_v: false,
    },
];

/// The mesher's view over the same real world.
///
/// `rosebed-chunk-view`'s `ChunkView` keeps the chunk window as `base_x` /
/// `base_z` (the corner chunk, one before the centre), which is exactly what
/// the mesher's own view constructor takes.
fn mesher_view<'a>(view: &ChunkView<'a>) -> mesher_world::ChunkView<'a> {
    mesher_world::ChunkView::around(view.world_map, view.base_x + 1, view.base_z + 1)
}

pub fn climate_at(view: &ChunkView<'_>, x: i32, z: i32) -> Climate {
    mesher::climate_at(&mesher_view(view), x, z)
}

#[allow(clippy::too_many_arguments)]
pub fn build_piston_head(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView<'_>,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    shaft_length: f32,
    options: Options,
) {
    mesher::build_piston_head(
        mesh,
        &mesher_view(world_map),
        id,
        metadata,
        pos,
        origin,
        shaft_length,
        options,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_block_at(
    target: &mut MeshBuilder,
    world_map: &ChunkView<'_>,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    colorizer: Colorizer<'_>,
    climate: Climate,
    options: Options,
) {
    mesher::build_block_at(
        target,
        &mesher_view(world_map),
        id,
        metadata,
        pos,
        origin,
        &colorizer,
        climate,
        options,
    );
}
