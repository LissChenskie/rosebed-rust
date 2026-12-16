//! PORT-STUB: stands in for `src/render/chunk_mesher.zig`.
//!
//! `rosebed-chunk-mesher` is the real port, but every entry point is
//! parameterised over that crate's own local shim world: its `Block` is a
//! closed enum, and its `ChunkView`, `FaceTextures` and `Bounds` are its own
//! structs. Converting `rosebed-world`/`rosebed-block` values into them is
//! lossy (the real block id space is 256 wide with no fallback variant), so
//! this crate keeps the small subset it uses. The face table, plain cube
//! meshing, item-box meshing and the piston head / shaft are ported because
//! the entity renderer uses them directly.

#![allow(dead_code)]
use rosebed_atlas::atlas;
use rosebed_render_core::item_lighting;
use rosebed_render_core::mesh_builder::MeshBuilder;

use rosebed_render_gl::colorizer::{self, Colorizer};
use super::world::block::{Bounds, FaceTextures, Side};
use super::world::{BlockPos, ChunkView};

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub smooth: bool,
    pub fancy: bool,
    pub anaglyph: bool,
    pub override_tile: Option<u8>,
    pub all_faces: bool,
}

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

fn shade_color(shade: f32, tint: [u8; 3]) -> [u8; 4] {
    let mut color: [u8; 4] = [0, 0, 0, 255];
    for i in 0..3 {
        let multiplier = tint[i] as f32 / 255.0;
        color[i] = (shade * multiplier * 255.0) as u8;
    }
    color
}

fn pulled_inward(coordinate: f32, normal: i32, inset: f32) -> f32 {
    coordinate - normal as f32 * inset
}

pub fn build_cube(
    mesh: &mut MeshBuilder,
    min: [f32; 3],
    max: [f32; 3],
    face_textures: FaceTextures,
    inset: f32,
) {
    for face in faces {
        let uv = atlas::tile_uv(face_textures.get(face.side));
        let mut positions = [[0.0f32; 3]; 4];
        for i in 0..4 {
            let corner = face.corners[i];
            positions[i] = [
                pulled_inward(if corner[0] == 0.0 { min[0] } else { max[0] }, face.normal[0], inset),
                if corner[1] == 0.0 { min[1] } else { max[1] },
                pulled_inward(if corner[2] == 0.0 { min[2] } else { max[2] }, face.normal[2], inset),
            ];
        }
        let v_far = if face.flip_v { uv.v0 } else { uv.v1 };
        let v_near = if face.flip_v { uv.v1 } else { uv.v0 };
        let uvs = [
            [uv.u1, v_far],
            [uv.u1, v_near],
            [uv.u0, v_near],
            [uv.u0, v_far],
        ];
        mesh.quad(positions, uvs, shade_color(face.shade, colorizer::WHITE));
    }
}

fn box_corner(origin: [f32; 3], bounds: Bounds, corner: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for axis in 0..3 {
        out[axis] = origin[axis] + if corner[axis] == 0.0 {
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

struct BoxQuad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
}

fn box_face_quad(bounds: Bounds, origin: [f32; 3], face: FaceDir, tile: u8) -> BoxQuad {
    let uv = atlas::tile_uv(tile);

    let mut quad = BoxQuad {
        positions: [[0.0; 3]; 4],
        uvs: [[0.0; 2]; 4],
    };
    for i in 0..4 {
        let corner = face.corners[i];
        quad.positions[i] = box_corner(origin, bounds, corner);

        let across = tile_fraction(bounds, face.axis_u, corner[face.axis_u], i < 2);
        let down = tile_fraction(
            bounds,
            face.axis_v,
            corner[face.axis_v],
            (i == 0 || i == 3) != face.flip_v,
        );

        quad.uvs[i] = [
            uv.u0 + across * (uv.u1 - uv.u0),
            uv.v0 + down * (uv.v1 - uv.v0),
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
    lit: item_lighting::Lit,
) {
    for face in faces {
        let quad = box_face_quad(bounds, [0.0, 0.0, 0.0], face, face_textures.get(face.side));
        let mut positions = quad.positions;
        for position in &mut positions {
            for axis in 0..3 {
                position[axis] = center[axis] + (position[axis] - 0.5) * size;
            }
            position[0] = pulled_inward(position[0], face.normal[0], inset);
            position[2] = pulled_inward(position[2], face.normal[2], inset);
        }
        let normal = [
            face.normal[0] as f32,
            face.normal[1] as f32,
            face.normal[2] as f32,
        ];
        mesh.quad(positions, quad.uvs, item_lighting::face_color(lit, normal));
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Climate {
    pub temperature: f32,
    pub humidity: f32,
}

pub fn climate_at(world_map: &ChunkView, x: i32, z: i32) -> Climate {
    let width = super::world::CHUNK_WIDTH as i32;
    let chunk = match world_map.get_chunk(x.div_euclid(width), z.div_euclid(width)) {
        Some(chunk) => chunk,
        None => return Climate::default(),
    };
    let lx = x.rem_euclid(width) as u32;
    let lz = z.rem_euclid(width) as u32;
    Climate {
        temperature: chunk.get_temperature(lx, lz),
        humidity: chunk.get_humidity(lx, lz),
    }
}

pub const piston_shaft_length: f32 = 1.0;
pub const piston_shaft_band: f32 = 4.0 / 16.0;

fn reaches_face(bounds: Bounds, side: Side) -> bool {
    match side {
        Side::Down => bounds.min[1] == 0.0,
        Side::Up => bounds.max[1] == 1.0,
        Side::North => bounds.min[2] == 0.0,
        Side::South => bounds.max[2] == 1.0,
        Side::West => bounds.min[0] == 0.0,
        Side::East => bounds.max[0] == 1.0,
    }
}

fn shows_face(options: Options, world_map: &ChunkView, id: super::world::Block, pos: BlockPos, side: Side) -> bool {
    if options.all_faces {
        return true;
    }
    // PORT-STUB: `Block.shouldRenderFace` is not ported; any non-air
    // neighbour counts as showing the face.
    let _ = (id, side);
    world_map.get_block(pos) != super::world::Block::air
}

#[allow(clippy::too_many_arguments)]
fn build_bounded_box_turned(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: super::world::Block,
    bounds: Bounds,
    textures: FaceTextures,
    facing: Option<Side>,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let _ = facing;
    // PORT-STUB: block light emission is not ported.
    let emitted: u8 = 0;
    let own_brightness = super::world::light::brightness_at(world_map, pos, emitted);

    for face in faces {
        let neighbor = BlockPos::new(
            pos.x + face.normal[0],
            pos.y + face.normal[1],
            pos.z + face.normal[2],
        );
        let reaches = reaches_face(bounds, face.side);
        if reaches && !shows_face(options, world_map, id, neighbor, face.side) {
            continue;
        }

        // PORT-STUB: `TileTurn` (mirrored faces, piston side turns) is not ported.
        let quad = box_face_quad(bounds, origin, face, textures.get(face.side));

        // PORT-STUB: the smooth-lighting path is not ported.
        let brightness = if reaches {
            super::world::light::brightness_at(world_map, neighbor, emitted)
        } else {
            own_brightness
        };
        mesh.quad(
            quad.positions,
            quad.uvs,
            shade_color(face.shade * brightness, colorizer::WHITE),
        );
    }
}

fn piston_shaft_axis(metadata: u8) -> usize {
    let step = super::world::block::piston_facing(metadata).step();
    if step[0] != 0 {
        0
    } else if step[1] != 0 {
        1
    } else {
        2
    }
}

fn piston_shaft_cross_axes(axis: usize) -> [usize; 2] {
    match axis {
        0 => [1, 2],
        1 => [0, 2],
        _ => [0, 1],
    }
}

struct ShaftQuad {
    from: [f32; 2],
    to: [f32; 2],
    shade: f32,
}

fn piston_shaft_quads(axis: usize) -> [ShaftQuad; 4] {
    let low = 0.5 - super::world::block::piston_shaft_half;
    let high = 0.5 + super::world::block::piston_shaft_half;

    match axis {
        1 => [
            ShaftQuad { from: [low, high], to: [high, high], shade: 0.8 },
            ShaftQuad { from: [high, low], to: [low, low], shade: 0.8 },
            ShaftQuad { from: [low, low], to: [low, high], shade: 0.6 },
            ShaftQuad { from: [high, high], to: [high, low], shade: 0.6 },
        ],
        2 => [
            ShaftQuad { from: [low, high], to: [low, low], shade: 0.6 },
            ShaftQuad { from: [high, low], to: [high, high], shade: 0.6 },
            ShaftQuad { from: [low, low], to: [high, low], shade: 0.5 },
            ShaftQuad { from: [high, high], to: [low, high], shade: 1.0 },
        ],
        _ => [
            ShaftQuad { from: [low, high], to: [low, low], shade: 0.5 },
            ShaftQuad { from: [high, low], to: [high, high], shade: 1.0 },
            ShaftQuad { from: [low, low], to: [high, low], shade: 0.6 },
            ShaftQuad { from: [high, high], to: [low, high], shade: 0.6 },
        ],
    }
}

fn piston_shaft_box(metadata: u8, length: f32) -> Bounds {
    let low = 0.5 - super::world::block::piston_shaft_half;
    let high = 0.5 + super::world::block::piston_shaft_half;
    let plate = super::world::block::piston_head_depth;

    match super::world::block::piston_facing(metadata) {
        Side::Down => Bounds { min: [low, plate, low], max: [high, plate + length, high] },
        Side::Up => Bounds { min: [low, 1.0 - plate - length, low], max: [high, 1.0 - plate, high] },
        Side::North => Bounds { min: [low, low, plate], max: [high, high, plate + length] },
        Side::South => Bounds { min: [low, low, 1.0 - plate - length], max: [high, high, 1.0 - plate] },
        Side::West => Bounds { min: [plate, low, low], max: [plate + length, high, high] },
        Side::East => Bounds { min: [1.0 - plate - length, low, low], max: [1.0 - plate, high, high] },
    }
}

fn shaft_corner(origin: [f32; 3], axis: usize, along: f32, cross: [usize; 2], at: [f32; 2]) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    out[axis] = origin[axis] + along;
    out[cross[0]] = origin[cross[0]] + at[0];
    out[cross[1]] = origin[cross[1]] + at[1];
    out
}

#[allow(clippy::too_many_arguments)]
fn build_piston_shaft(
    mesh: &mut MeshBuilder,
    metadata: u8,
    length: f32,
    origin: [f32; 3],
    tile: u8,
    brightness: Option<f32>,
) {
    if length <= 0.0 {
        return;
    }

    let axis = piston_shaft_axis(metadata);
    let cross = piston_shaft_cross_axes(axis);
    let bounds = piston_shaft_box(metadata, length);
    let low = bounds.min[axis];
    let high = bounds.max[axis];

    let uv = atlas::tile_uv(tile);
    let u_high = uv.u0 + (uv.u1 - uv.u0) * length;
    let v_high = uv.v0 + (uv.v1 - uv.v0) * piston_shaft_band;

    for quad in piston_shaft_quads(axis) {
        let positions = [
            shaft_corner(origin, axis, high, cross, quad.from),
            shaft_corner(origin, axis, low, cross, quad.from),
            shaft_corner(origin, axis, low, cross, quad.to),
            shaft_corner(origin, axis, high, cross, quad.to),
        ];
        let uvs = [
            [u_high, uv.v0],
            [uv.u0, uv.v0],
            [uv.u0, v_high],
            [u_high, v_high],
        ];
        let color = if let Some(lit) = brightness {
            shade_color(quad.shade * lit, colorizer::WHITE)
        } else {
            [255, 255, 255, 255]
        };
        mesh.quad(positions, uvs, color);
    }
}

/// Piston head plate plus shaft. Ported from the original; the mirrored tile
/// turns and smooth lighting are omitted.
#[allow(clippy::too_many_arguments)]
pub fn build_piston_head(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: super::world::Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    shaft_length: f32,
    options: Options,
) {
    let facing = super::world::block::piston_facing(metadata);
    let textures = super::world::block::piston_head_textures(metadata);
    build_bounded_box_turned(
        mesh,
        world_map,
        id,
        super::world::block::piston_head_plate_bounds(metadata),
        textures,
        Some(facing),
        pos,
        origin,
        options,
    );

    // PORT-STUB: block light emission is not ported.
    let emitted: u8 = 0;
    let brightness = super::world::light::brightness_at(world_map, pos, emitted);
    build_piston_shaft(
        mesh,
        metadata,
        shaft_length,
        origin,
        options.override_tile.unwrap_or(super::world::block::piston_side_tile),
        Some(brightness),
    );
}

/// PORT-STUB: only the plain cube path is ported; special block shapes
/// (crosses, torches, fluids, ...) are omitted.
#[allow(clippy::too_many_arguments)]
pub fn build_block_at(
    target: &mut MeshBuilder,
    world_map: &ChunkView,
    id: super::world::Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    colorizer: Colorizer<'_>,
    climate: Climate,
    options: Options,
) {
    let _ = (metadata, colorizer, climate);
    if id == super::world::Block::air {
        return;
    }
    build_bounded_box_turned(
        target,
        world_map,
        id,
        Bounds::new([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
        id.face_textures(),
        None,
        pos,
        origin,
        options,
    );
}
