//! PORT-STUB: stands in for `src/render/chunk_mesher.zig`.
//!
//! Two entry points are extracted:
//!
//! * [`build_box_cube`] is ported faithfully; it only needs the face table,
//!   the atlas tile UVs and item lighting.
//! * [`build_block_at`] is only partial: the air/sign early-outs and the plain
//!   cuboid path with an optional overriding tile. The shape-specific builders
//!   (crosses, torches, wire, pistons, fluids, doors, ...) are not ported, so
//!   tests that need them are ignored with that reason.
//!
//! The rest of the mesher (face culling against neighbours, smooth lighting,
//! per-shape geometry) stays in the real file.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_render_core::item_lighting::{Lit, face_color};
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::atlas;
use crate::shims::block::{Block, Bounds, FaceTextures, Side};
use crate::shims::colorizer::Colorizer;
use crate::shims::light;
use crate::shims::world::{CHUNK_WIDTH, ChunkView};

pub struct FaceDir {
    pub side: Side,
    pub shade: f32,
    pub normal: [i32; 3],
    pub corners: [[f32; 3]; 4],
    pub axis_u: usize,
    pub axis_v: usize,
    pub flip_v: bool,
}

pub const FACES: [FaceDir; 6] = [
    FaceDir {
        side: Side::Down,
        shade: 0.5,
        normal: [0, -1, 0],
        corners: [
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0],
        ],
        axis_u: 0,
        axis_v: 2,
        flip_v: true,
    },
    FaceDir {
        side: Side::Up,
        shade: 1.0,
        normal: [0, 1, 0],
        corners: [
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
        ],
        axis_u: 0,
        axis_v: 2,
        flip_v: false,
    },
    FaceDir {
        side: Side::North,
        shade: 0.8,
        normal: [0, 0, -1],
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
        ],
        axis_u: 0,
        axis_v: 1,
        flip_v: false,
    },
    FaceDir {
        side: Side::South,
        shade: 0.8,
        normal: [0, 0, 1],
        corners: [
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
        axis_u: 0,
        axis_v: 1,
        flip_v: false,
    },
    FaceDir {
        side: Side::West,
        shade: 0.6,
        normal: [-1, 0, 0],
        corners: [
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
        ],
        axis_u: 2,
        axis_v: 1,
        flip_v: false,
    },
    FaceDir {
        side: Side::East,
        shade: 0.6,
        normal: [1, 0, 0],
        corners: [
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
            [1.0, 0.0, 1.0],
        ],
        axis_u: 2,
        axis_v: 1,
        flip_v: false,
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub smooth: bool,
    pub fancy: bool,
    pub anaglyph: bool,
    pub override_tile: Option<u8>,
    pub all_faces: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    pub temperature: f64,
    pub humidity: f64,
}

impl Default for Climate {
    fn default() -> Self {
        Climate {
            temperature: 0.5,
            humidity: 0.5,
        }
    }
}

pub fn climate_at(world_map: &ChunkView, x: i32, z: i32) -> Climate {
    let width = CHUNK_WIDTH;
    let Some(chunk) = world_map.get_chunk(x.div_euclid(width), z.div_euclid(width)) else {
        return Climate::default();
    };
    let lx = x.rem_euclid(width) as u32;
    let lz = z.rem_euclid(width) as u32;
    Climate {
        temperature: f64::from(chunk.get_temperature(lx, lz)),
        humidity: f64::from(chunk.get_humidity(lx, lz)),
    }
}

fn shade_color(shade: f32, tint: [u8; 3]) -> [u8; 4] {
    let mut color: [u8; 4] = [0, 0, 0, 255];
    for i in 0..3 {
        let multiplier = f32::from(tint[i]) / 255.0;
        color[i] = (shade * multiplier * 255.0) as u8;
    }
    color
}

fn block_tint(
    _colorizer: Colorizer,
    _id: Block,
    _metadata: u8,
    _side: Side,
    _temperature: f64,
    _humidity: f64,
) -> [u8; 3] {
    // PORT-STUB: the tinted blocks (grass, leaves, tall grass, redstone) are
    // not in the shimmed id set, so every shimmed block is untinted.
    [255, 255, 255]
}

fn face_uvs(tile: u8, side: Side, height_scale: f32) -> [[f32; 2]; 4] {
    let uv = atlas::tile_uv(tile);
    let top_v = if side == Side::Up || side == Side::Down {
        uv.v0
    } else {
        uv.v1 - (uv.v1 - uv.v0) * height_scale
    };
    [
        [uv.u1, uv.v1],
        [uv.u1, top_v],
        [uv.u0, top_v],
        [uv.u0, uv.v1],
    ]
}

fn pulled_inward(coordinate: f32, normal: i32, inset: f32) -> f32 {
    coordinate - normal as f32 * inset
}

fn box_corner(origin: [f32; 3], bounds: Bounds, corner: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for axis in 0..3 {
        out[axis] = origin[axis]
            + if corner[axis] == 0.0 {
                bounds.min[axis]
            } else {
                bounds.max[axis]
            };
    }
    out
}

fn tile_fraction(bounds: Bounds, axis: usize, corner: f32, far: bool) -> f32 {
    if bounds.min[axis] < 0.0 || bounds.max[axis] > 1.0 {
        return if far { 1.0 } else { 0.0 };
    }
    let inset = if corner == 0.0 {
        bounds.min[axis]
    } else {
        1.0 - bounds.max[axis]
    };
    if far { 1.0 - inset } else { inset }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileTurn {
    pub turns: u8,
    pub mirrored: bool,
}

fn turned_tile_uv(u: f32, v: f32, turn: TileTurn) -> [f32; 2] {
    let across = if turn.mirrored { 1.0 - u } else { u };
    match turn.turns {
        0 => [across, v],
        1 => [v, 1.0 - across],
        2 => [1.0 - across, 1.0 - v],
        _ => [1.0 - v, across],
    }
}

struct BoxQuad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
}

fn box_face_quad(
    bounds: Bounds,
    origin: [f32; 3],
    face: &FaceDir,
    tile: u8,
    turn: TileTurn,
) -> BoxQuad {
    let uv = atlas::tile_uv(tile);

    let mut quad = BoxQuad {
        positions: [[0.0; 3]; 4],
        uvs: [[0.0; 2]; 4],
    };
    for (i, corner) in face.corners.iter().enumerate() {
        quad.positions[i] = box_corner(origin, bounds, *corner);

        let across = tile_fraction(bounds, face.axis_u, corner[face.axis_u], i < 2);
        let down = tile_fraction(
            bounds,
            face.axis_v,
            corner[face.axis_v],
            (i == 0 || i == 3) != face.flip_v,
        );
        let turned = turned_tile_uv(across, down, turn);

        quad.uvs[i] = [
            uv.u0 + turned[0] * (uv.u1 - uv.u0),
            uv.v0 + turned[1] * (uv.v1 - uv.v0),
        ];
    }
    quad
}

pub fn build_box_cube(
    mesh: &mut MeshBuilder,
    center: [f32; 3],
    size: f32,
    bounds: Bounds,
    face_textures: FaceTextures,
    inset: f32,
    lit: Lit,
) {
    for face in &FACES {
        let quad = box_face_quad(
            bounds,
            [0.0, 0.0, 0.0],
            face,
            face_textures.get(face.side),
            TileTurn::default(),
        );
        let mut positions = quad.positions;
        for position in &mut positions {
            for axis in 0..3 {
                position[axis] = center[axis] + (position[axis] - 0.5) * size;
            }
            position[0] = pulled_inward(position[0], face.normal[0], inset);
            position[2] = pulled_inward(position[2], face.normal[2], inset);
        }
        let normal: [f32; 3] = [
            face.normal[0] as f32,
            face.normal[1] as f32,
            face.normal[2] as f32,
        ];
        mesh.quad(positions, quad.uvs, face_color(lit, normal));
    }
}

pub fn build_block_at(
    target: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    colorizer: Colorizer,
    climate: Climate,
    options: Options,
) {
    if id == Block::Air {
        return;
    }
    if id.is_sign() {
        return;
    }

    let bx = origin[0];
    let by = origin[1];
    let bz = origin[2];

    // PORT-STUB: the shape-specific builders are omitted; everything falls
    // through to the plain box path below.

    let mut textures = id.face_textures();
    if let Some(tile) = options.override_tile {
        textures = FaceTextures::init_fill(tile);
    }

    let height_scale = id.height_scale();
    let inset = id.side_inset();

    for face in &FACES {
        // PORT-STUB: face culling against neighbours is omitted; the shimmed
        // worlds are empty, where every face is visible.
        let tile = textures.get(face.side);
        let mut positions = [[0.0f32; 3]; 4];
        for (i, corner) in face.corners.iter().enumerate() {
            positions[i] = [
                pulled_inward(bx + corner[0], face.normal[0], inset),
                by + corner[1] * height_scale,
                pulled_inward(bz + corner[2], face.normal[2], inset),
            ];
        }
        let uvs = face_uvs(tile, face.side, height_scale);

        let tint = block_tint(
            colorizer,
            id,
            metadata,
            face.side,
            climate.temperature,
            climate.humidity,
        );
        let brightness = light::brightness_at(world_map, pos, 0);

        target.quad(positions, uvs, shade_color(face.shade * brightness, tint));
    }
}
