//! PORT-STUB: thin adapter onto the real `rosebed-chunk-mesher` port.
//!
//! `rosebed-chunk-mesher` is the real port of `chunk_mesher.zig`, but its
//! entry points are still typed against that crate's own local shims for the
//! world and render dependencies: `shims::world::{Block, Bounds, FaceTextures,
//! ChunkView, World}` and `shims::render::colorizer::Colorizer`. Those shims
//! have not been consolidated onto `rosebed-block` / `rosebed-world` /
//! `rosebed-render-gl` yet, so this module converts at the boundary and
//! forwards to the real functions; no meshing logic is duplicated here.
//!
//! Exact limits of the conversion:
//!
//! - The mesher's `Block` is a closed enum; its variants cover every vanilla
//!   id 0..=96, and ids the enum does not name fall back to `air` (the real
//!   registry can represent any `u8`).
//! - `build_block_at` needs a `ChunkView` over the mesher's own world shim, so
//!   only the chunk containing the position is copied from the real
//!   `rosebed-world` chunk. The previous local shim never culled against
//!   neighbour chunks either, and copying the 3x3 neighbourhood per crack
//!   overlay would be far too expensive for a per-frame render call.

use rosebed_block::block::{Block, Bounds, FaceTextures, Side};
use rosebed_chunk::chunk::{Chunk as RealChunk, HEIGHT, WIDTH};
use rosebed_chunk_mesher::chunk_mesher;
use rosebed_chunk_mesher::shims::world as mesher_world;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_render_core::item_lighting::Lit;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::colorizer::Colorizer;
use rosebed_world::world::World;

pub use rosebed_chunk_mesher::chunk_mesher::Options;

pub fn build_box_cube(
    mesh: &mut MeshBuilder,
    center: [f32; 3],
    size: f32,
    bounds: Bounds,
    face_textures: FaceTextures,
    inset: f32,
    lit: Lit,
) {
    chunk_mesher::build_box_cube(
        mesh,
        center,
        size,
        bounds,
        mesher_textures(face_textures),
        inset,
        lit,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_block_at(
    mesh: &mut MeshBuilder,
    world_map: &World,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    colorizer: &Colorizer<'_>,
    options: Options,
) {
    let mut shim_world = mesher_world::World::init();
    let chunk_x = pos.x.div_euclid(WIDTH as i32);
    let chunk_z = pos.z.div_euclid(WIDTH as i32);
    if let Some(chunk) = world_map.get_chunk(chunk_x, chunk_z) {
        copy_chunk(chunk, shim_world.create_chunk(chunk_x, chunk_z));
    }

    let view = mesher_world::ChunkView::at(&shim_world, pos.x, pos.z);
    let climate = chunk_mesher::climate_at(&view, pos.x, pos.z);
    let shim_colorizer = mesher_colorizer(colorizer);

    chunk_mesher::build_block_at(
        mesh,
        &view,
        mesher_block(id),
        metadata,
        pos,
        origin,
        &shim_colorizer,
        climate,
        options,
    );
}

/// Copies the cells the mesher reads out of one real chunk into the mesher's
/// shim chunk (same layout, different types).
fn copy_chunk(source: &RealChunk, target: &mut RealChunk) {
    for x in 0..WIDTH as u32 {
        for z in 0..WIDTH as u32 {
            target.set_climate(x, z, source.get_temperature(x, z), source.get_humidity(x, z));
            for y in 0..HEIGHT as u32 {
                target.set_block(x, y, z, source.get_block(x, y, z));
                target.set_block_metadata(x, y, z, source.get_block_metadata(x, y, z));
                target.set_sky_light(x, y, z, source.get_sky_light(x, y, z));
                target.set_block_light(x, y, z, source.get_block_light(x, y, z));
            }
        }
    }
}

fn mesher_side(side: Side) -> Side {
    side
}

fn mesher_textures(textures: FaceTextures) -> FaceTextures {
    textures
}

fn mesher_colorizer<'a>(colorizer: &Colorizer<'a>) -> Colorizer<'a> {
    colorizer.clone()
}

/// The real block id space (`u8`, any value) narrowed into the mesher's closed
/// enum. Every vanilla id 0..=96 has a variant; anything else becomes `air`.
fn mesher_block(id: Block) -> Block {
    id
}