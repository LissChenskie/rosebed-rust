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
use rosebed_chunk_mesher::shims::render::colorizer::Colorizer as MesherColorizer;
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
        mesher_world::Bounds {
            min: bounds.min,
            max: bounds.max,
        },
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
fn copy_chunk(source: &RealChunk, target: &mut mesher_world::Chunk) {
    for x in 0..WIDTH as u32 {
        for z in 0..WIDTH as u32 {
            target.set_climate(x, z, source.get_temperature(x, z), source.get_humidity(x, z));
            for y in 0..HEIGHT as u32 {
                target.set_block(x, y, z, mesher_block(source.get_block(x, y, z)));
                target.set_block_metadata(x, y, z, source.get_block_metadata(x, y, z));
                target.set_sky_light(x, y, z, source.get_sky_light(x, y, z));
                target.set_block_light(x, y, z, source.get_block_light(x, y, z));
            }
        }
    }
}

fn mesher_side(side: Side) -> mesher_world::Side {
    match side {
        Side::Down => mesher_world::Side::down,
        Side::Up => mesher_world::Side::up,
        Side::North => mesher_world::Side::north,
        Side::South => mesher_world::Side::south,
        Side::West => mesher_world::Side::west,
        Side::East => mesher_world::Side::east,
    }
}

fn mesher_textures(textures: FaceTextures) -> mesher_world::FaceTextures {
    let mut out = mesher_world::FaceTextures::init_fill(0);
    for side in Side::ALL {
        out.set(mesher_side(side), textures.get(side));
    }
    out
}

fn mesher_colorizer<'a>(colorizer: &'a Colorizer<'_>) -> MesherColorizer<'a> {
    MesherColorizer {
        grass: colorizer.grass.as_ref(),
        foliage: colorizer.foliage.as_ref(),
    }
}

/// The real block id space (`u8`, any value) narrowed into the mesher's closed
/// enum. Every vanilla id 0..=96 has a variant; anything else becomes `air`.
fn mesher_block(id: Block) -> mesher_world::Block {
    use mesher_world::Block::*;
    match id.id() {
        0 => air,
        1 => stone,
        2 => grass,
        3 => dirt,
        4 => cobblestone,
        5 => planks,
        6 => sapling,
        7 => bedrock,
        8 => flowing_water,
        9 => stationary_water,
        10 => flowing_lava,
        11 => stationary_lava,
        12 => sand,
        13 => gravel,
        14 => ore_gold,
        15 => ore_iron,
        16 => ore_coal,
        17 => log,
        18 => leaves,
        19 => sponge,
        20 => glass,
        21 => ore_lapis,
        22 => block_lapis,
        23 => dispenser,
        24 => sandstone,
        25 => note_block,
        26 => bed,
        27 => rail_powered,
        28 => rail_detector,
        29 => piston_sticky,
        30 => web,
        31 => tall_grass,
        32 => dead_bush,
        33 => piston,
        34 => piston_head,
        35 => wool,
        36 => piston_moving,
        37 => dandelion,
        38 => rose,
        39 => mushroom_brown,
        40 => mushroom_red,
        41 => block_gold,
        42 => block_iron,
        43 => slab_double,
        44 => slab,
        45 => brick,
        46 => tnt,
        47 => bookshelf,
        48 => cobblestone_mossy,
        49 => obsidian,
        50 => torch,
        51 => fire,
        52 => mob_spawner,
        53 => stairs_wood,
        54 => chest,
        55 => redstone_wire,
        56 => ore_diamond,
        57 => block_diamond,
        58 => workbench,
        59 => crops,
        60 => farmland,
        61 => furnace,
        62 => burning_furnace,
        63 => sign_post,
        64 => door_wood,
        65 => ladder,
        66 => rail,
        67 => stairs_cobblestone,
        68 => wall_sign,
        69 => lever,
        70 => pressure_plate_stone,
        71 => door_iron,
        72 => pressure_plate_planks,
        73 => ore_redstone,
        74 => ore_redstone_glowing,
        75 => torch_redstone_off,
        76 => torch_redstone_on,
        77 => button,
        78 => snow_layer,
        79 => ice,
        80 => snow_block,
        81 => cactus,
        82 => clay,
        83 => reed,
        84 => jukebox,
        85 => fence,
        86 => pumpkin,
        87 => netherrack,
        88 => soul_sand,
        89 => glowstone,
        90 => portal,
        91 => jack_o_lantern,
        92 => cake,
        93 => repeater_off,
        94 => repeater_on,
        95 => locked_chest,
        96 => trapdoor,
        _ => air,
    }
}
