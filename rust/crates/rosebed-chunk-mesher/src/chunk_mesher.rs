//! Port of `src/render/chunk_mesher.zig`: turns a chunk into solid and
//! translucent vertex/index meshes, one block at a time, mirroring the
//! original's face culling, winding, UVs, light sampling and ambient
//! occlusion.
//!
//! The Zig code threads an explicit allocator (`gpa`) through every mesh call;
//! the Rust [`MeshBuilder`] owns its `Vec`s, so those parameters disappear.
//! Zig `!void` returns only ever carry allocation failures, so the ported
//! functions return `()`.

#![allow(non_upper_case_globals)]

use rosebed_atlas::atlas::{self, Uv};
use rosebed_block::block::{
    self, Block, Bounds, ChestRing, FaceTextures, Material, Side, TileTurn,
};
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_render_gl::colorizer::{self, Colorizer};
use rosebed_weather_render::anaglyph;
use rosebed_world::world::World;

use crate::shims::world::{self, BlockPos, CellLight, ChunkView, LightCache};

use rosebed_core::math::util as math_util;
use rosebed_render_core::item_lighting::{self, Lit};
use rosebed_render_core::mesh_builder::MeshBuilder;

#[derive(Clone, Copy)]
pub struct FaceDir {
    side: Side,
    shade: f32,
    normal: [i32; 3],
    corners: [[f32; 3]; 4],
    axis_u: usize,
    axis_v: usize,
    flip_v: bool,
}

pub const FACES: [FaceDir; 6] = [
    FaceDir {
        side: Side::Down,
        shade: 0.5,
        normal: [0, -1, 0],
        axis_u: 0,
        axis_v: 2,
        flip_v: true,
        corners: [
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 1.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, 0.0],
        ],
    },
    FaceDir {
        side: Side::Up,
        shade: 1.0,
        normal: [0, 1, 0],
        axis_u: 0,
        axis_v: 2,
        flip_v: false,
        corners: [
            [1.0, 1.0, 1.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 1.0, 1.0],
        ],
    },
    FaceDir {
        side: Side::North,
        shade: 0.8,
        normal: [0, 0, -1],
        axis_u: 0,
        axis_v: 1,
        flip_v: false,
        corners: [
            [0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
        ],
    },
    FaceDir {
        side: Side::South,
        shade: 0.8,
        normal: [0, 0, 1],
        axis_u: 0,
        axis_v: 1,
        flip_v: false,
        corners: [
            [1.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 0.0, 1.0],
        ],
    },
    FaceDir {
        side: Side::West,
        shade: 0.6,
        normal: [-1, 0, 0],
        axis_u: 2,
        axis_v: 1,
        flip_v: false,
        corners: [
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
        ],
    },
    FaceDir {
        side: Side::East,
        shade: 0.6,
        normal: [1, 0, 0],
        axis_u: 2,
        axis_v: 1,
        flip_v: false,
        corners: [
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [1.0, 1.0, 1.0],
            [1.0, 0.0, 1.0],
        ],
    },
];

fn shade_color(shade: f32, tint: [u8; 3]) -> [u8; 4] {
    let mut color: [u8; 4] = [0, 0, 0, 255];
    for i in 0..3 {
        let multiplier = f32::from(tint[i]) / 255.0;
        color[i] = (shade * multiplier * 255.0) as u8;
    }
    color
}

pub fn render_color(id: Block, metadata: u8) -> [u8; 3] {
    match id {
        Block::leaves => {
            if metadata & 1 == 1 {
                colorizer::PINE
            } else if metadata & 2 == 2 {
                colorizer::BIRCH
            } else {
                colorizer::FOLIAGE_DEFAULT
            }
        }
        _ => colorizer::WHITE,
    }
}

pub fn block_tint(
    colorizer: &Colorizer,
    id: Block,
    metadata: u8,
    side: Side,
    temperature: f64,
    humidity: f64,
) -> [u8; 3] {
    match id {
        Block::grass => {
            if side == Side::Up {
                colorizer.grass_color(temperature, humidity)
            } else {
                colorizer::WHITE
            }
        }
        Block::leaves => {
            if metadata & 1 == 1 {
                colorizer::PINE
            } else if metadata & 2 == 2 {
                colorizer::BIRCH
            } else {
                colorizer.foliage_color(temperature, humidity)
            }
        }
        Block::tall_grass => {
            if metadata == 0 {
                colorizer::WHITE
            } else {
                colorizer.grass_color(temperature, humidity)
            }
        }
        Block::redstone_wire => block::wire_particle_tint,
        _ => colorizer::WHITE,
    }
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

fn step_along(axis: usize, corner: [f32; 3]) -> [i32; 3] {
    let mut step: [i32; 3] = [0, 0, 0];
    step[axis] = if corner[axis] == 1.0 { 1 } else { -1 };
    step
}

fn offset_by(cell: [i32; 3], step: [i32; 3]) -> [i32; 3] {
    [cell[0] + step[0], cell[1] + step[1], cell[2] + step[2]]
}

fn cell_light(world_map: &ChunkView, cell: [i32; 3]) -> CellLight {
    world_map.cell_light(BlockPos::new(cell[0], cell[1], cell[2]))
}

fn brightness_of(world_map: &ChunkView, cell_light: CellLight, minimum: u8) -> f32 {
    world_map.brightness[cell_light.level.max(minimum) as usize]
}

fn smooth_brightness(world_map: &ChunkView, face: FaceDir, pos: BlockPos, minimum: u8) -> [f32; 4] {
    let cell = offset_by([pos.x, pos.y, pos.z], face.normal);
    let center = brightness_of(world_map, cell_light(world_map, cell), minimum);

    let mut result: [f32; 4] = [0.0; 4];
    for (i, corner) in face.corners.iter().enumerate() {
        let step_u = step_along(face.axis_u, *corner);
        let step_v = step_along(face.axis_v, *corner);
        let cell_u = offset_by(cell, step_u);
        let light_u = cell_light(world_map, cell_u);
        let light_v = cell_light(world_map, offset_by(cell, step_v));
        let edge_u = brightness_of(world_map, light_u, minimum);
        let edge_v = brightness_of(world_map, light_v, minimum);
        let diagonal = if light_u.is_opaque && light_v.is_opaque {
            edge_u
        } else {
            brightness_of(
                world_map,
                cell_light(world_map, offset_by(cell_u, step_v)),
                minimum,
            )
        };
        result[i] = (center + edge_u + edge_v + diagonal) / 4.0;
    }
    result
}

#[derive(Clone, Copy, Default)]
pub struct Options {
    pub smooth: bool,
    pub fancy: bool,
    pub anaglyph: bool,
    pub override_tile: Option<u8>,
    pub all_faces: bool,
}

fn tile_for(options: Options, tile: u8) -> u8 {
    options.override_tile.unwrap_or(tile)
}

fn textures_for(options: Options, textures: FaceTextures) -> FaceTextures {
    let Some(tile) = options.override_tile else {
        return textures;
    };
    FaceTextures::init_fill(tile)
}

fn shows_face(
    options: Options,
    world_map: &ChunkView,
    id: Block,
    pos: BlockPos,
    side: Side,
) -> bool {
    if options.all_faces {
        return true;
    }
    if id == Block::portal {
        return world::portal::faces_neighbour(world_map, BlockPos::new(pos.x, pos.y, pos.z), side);
    }
    id.should_render_face(world_map.get_block(pos), side, options.fancy)
}

fn chest_ring(world_map: &ChunkView, pos: BlockPos) -> ChestRing {
    ChestRing {
        north: world_map.get_block(pos.offset(0, 0, -1)),
        south: world_map.get_block(pos.offset(0, 0, 1)),
        west: world_map.get_block(pos.offset(-1, 0, 0)),
        east: world_map.get_block(pos.offset(1, 0, 0)),
        north_west: world_map.get_block(pos.offset(-1, 0, -1)),
        north_east: world_map.get_block(pos.offset(1, 0, -1)),
        south_west: world_map.get_block(pos.offset(-1, 0, 1)),
        south_east: world_map.get_block(pos.offset(1, 0, 1)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Climate {
    pub temperature: f64,
    pub humidity: f64,
}

impl Default for Climate {
    fn default() -> Climate {
        Climate {
            temperature: 0.5,
            humidity: 0.5,
        }
    }
}

pub fn climate_at(world_map: &ChunkView, x: i32, z: i32) -> Climate {
    let width = WIDTH as i32;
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

#[derive(Default)]
pub struct Mesh {
    pub solid: MeshBuilder,
    pub translucent: MeshBuilder,
}

impl Mesh {
    pub fn deinit(&mut self) {
        self.solid.deinit();
        self.translucent.deinit();
    }

    pub fn clear_retaining_capacity(&mut self) {
        self.solid.clear_retaining_capacity();
        self.translucent.clear_retaining_capacity();
    }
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
    for face in FACES {
        let uv = atlas::tile_uv(face_textures.get(face.side));
        let mut positions = [[0.0f32; 3]; 4];
        for (i, corner) in face.corners.iter().enumerate() {
            positions[i] = [
                pulled_inward(
                    if corner[0] == 0.0 { min[0] } else { max[0] },
                    face.normal[0],
                    inset,
                ),
                if corner[1] == 0.0 { min[1] } else { max[1] },
                pulled_inward(
                    if corner[2] == 0.0 { min[2] } else { max[2] },
                    face.normal[2],
                    inset,
                ),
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

const cross_inset: f32 = 0.45;

fn build_cross(
    mesh: &mut MeshBuilder,
    tile: u8,
    tint: [u8; 3],
    brightness: f32,
    bx: f32,
    by: f32,
    bz: f32,
) {
    let uv = atlas::tile_uv(tile);
    let color = shade_color(brightness, tint);

    let x0 = bx + 0.5 - cross_inset;
    let x1 = bx + 0.5 + cross_inset;
    let z0 = bz + 0.5 - cross_inset;
    let z1 = bz + 0.5 + cross_inset;
    let y0 = by;
    let y1 = by + 1.0;

    let uvs = [
        [uv.u0, uv.v0],
        [uv.u0, uv.v1],
        [uv.u1, uv.v1],
        [uv.u1, uv.v0],
    ];

    mesh.quad(
        [[x0, y1, z0], [x0, y0, z0], [x1, y0, z1], [x1, y1, z1]],
        uvs,
        color,
    );
    mesh.quad(
        [[x1, y1, z1], [x1, y0, z1], [x0, y0, z0], [x0, y1, z0]],
        uvs,
        color,
    );
    mesh.quad(
        [[x0, y1, z1], [x0, y0, z1], [x1, y0, z0], [x1, y1, z0]],
        uvs,
        color,
    );
    mesh.quad(
        [[x1, y1, z0], [x1, y0, z0], [x0, y0, z1], [x0, y1, z1]],
        uvs,
        color,
    );
}

const fire_height: f32 = 1.4;
const fire_lean: f32 = 0.2;
const fire_wall_inset: f32 = 0.2;
const fire_wall_lift: f32 = 1.0 / 16.0;
const fire_ceiling_drop: f32 = 0.2;

fn fire_uvs(uv: Uv) -> [[f32; 2]; 4] {
    [
        [uv.u1, uv.v0],
        [uv.u1, uv.v1],
        [uv.u0, uv.v1],
        [uv.u0, uv.v0],
    ]
}

fn fire_uvs_flipped(uv: Uv) -> [[f32; 2]; 4] {
    [
        [uv.u0, uv.v0],
        [uv.u0, uv.v1],
        [uv.u1, uv.v1],
        [uv.u1, uv.v0],
    ]
}

fn swapped_u(uv: Uv) -> Uv {
    Uv {
        u0: uv.u1,
        v0: uv.v0,
        u1: uv.u0,
        v1: uv.v1,
    }
}

fn fire_quad_both_sides(
    mesh: &mut MeshBuilder,
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    color: [u8; 4],
) {
    mesh.quad(positions, uvs, color);
    mesh.quad(
        [positions[3], positions[2], positions[1], positions[0]],
        [uvs[3], uvs[2], uvs[1], uvs[0]],
        color,
    );
}

#[allow(clippy::too_many_arguments)]
fn build_fire_standing(
    mesh: &mut MeshBuilder,
    near: Uv,
    far: Uv,
    color: [u8; 4],
    bx: f32,
    by: f32,
    bz: f32,
) {
    let top = by + fire_height;

    let mut foot_high = bx + 0.5 + fire_lean;
    let mut foot_low = bx + 0.5 - fire_lean;
    let mut tip_low = bx + 0.5 - 0.3;
    let mut tip_high = bx + 0.5 + 0.3;
    let mut foot_far = bz + 0.5 + fire_lean;
    let mut foot_near = bz + 0.5 - fire_lean;
    let mut tip_near = bz + 0.5 - 0.3;
    let mut tip_far = bz + 0.5 + 0.3;

    mesh.quad(
        [
            [tip_low, top, bz + 1.0],
            [foot_high, by, bz + 1.0],
            [foot_high, by, bz],
            [tip_low, top, bz],
        ],
        fire_uvs(near),
        color,
    );
    mesh.quad(
        [
            [tip_high, top, bz],
            [foot_low, by, bz],
            [foot_low, by, bz + 1.0],
            [tip_high, top, bz + 1.0],
        ],
        fire_uvs(near),
        color,
    );
    mesh.quad(
        [
            [bx + 1.0, top, tip_far],
            [bx + 1.0, by, foot_near],
            [bx, by, foot_near],
            [bx, top, tip_far],
        ],
        fire_uvs(far),
        color,
    );
    mesh.quad(
        [
            [bx, top, tip_near],
            [bx, by, foot_far],
            [bx + 1.0, by, foot_far],
            [bx + 1.0, top, tip_near],
        ],
        fire_uvs(far),
        color,
    );

    foot_high = bx;
    foot_low = bx + 1.0;
    tip_low = bx + 0.1;
    tip_high = bx + 0.9;
    foot_far = bz;
    foot_near = bz + 1.0;
    tip_near = bz + 0.1;
    tip_far = bz + 0.9;

    mesh.quad(
        [
            [tip_low, top, bz],
            [foot_high, by, bz],
            [foot_high, by, bz + 1.0],
            [tip_low, top, bz + 1.0],
        ],
        fire_uvs_flipped(far),
        color,
    );
    mesh.quad(
        [
            [tip_high, top, bz + 1.0],
            [foot_low, by, bz + 1.0],
            [foot_low, by, bz],
            [tip_high, top, bz],
        ],
        fire_uvs_flipped(far),
        color,
    );
    mesh.quad(
        [
            [bx, top, tip_far],
            [bx, by, foot_near],
            [bx + 1.0, by, foot_near],
            [bx + 1.0, top, tip_far],
        ],
        fire_uvs_flipped(near),
        color,
    );
    mesh.quad(
        [
            [bx + 1.0, top, tip_near],
            [bx + 1.0, by, foot_far],
            [bx, by, foot_far],
            [bx, top, tip_near],
        ],
        fire_uvs_flipped(near),
        color,
    );
}

#[allow(clippy::too_many_arguments)]
fn build_fire_on_neighbours(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    near: Uv,
    far: Uv,
    color: [u8; 4],
    pos: BlockPos,
    bx: f32,
    by: f32,
    bz: f32,
) {
    let row = if (pos.x.wrapping_add(pos.y).wrapping_add(pos.z)) & 1 == 1 {
        far
    } else {
        near
    };
    let uv = if ((pos.x / 2).wrapping_add(pos.y / 2).wrapping_add(pos.z / 2)) & 1 == 1 {
        swapped_u(row)
    } else {
        row
    };

    let foot = by + fire_wall_lift;
    let top = by + fire_height + fire_wall_lift;

    if world_map.get_block(pos.offset(-1, 0, 0)).is_flammable() {
        fire_quad_both_sides(
            mesh,
            [
                [bx + fire_wall_inset, top, bz + 1.0],
                [bx, foot, bz + 1.0],
                [bx, foot, bz],
                [bx + fire_wall_inset, top, bz],
            ],
            fire_uvs(uv),
            color,
        );
    }
    if world_map.get_block(pos.offset(1, 0, 0)).is_flammable() {
        fire_quad_both_sides(
            mesh,
            [
                [bx + 1.0 - fire_wall_inset, top, bz],
                [bx + 1.0, foot, bz],
                [bx + 1.0, foot, bz + 1.0],
                [bx + 1.0 - fire_wall_inset, top, bz + 1.0],
            ],
            fire_uvs_flipped(uv),
            color,
        );
    }
    if world_map.get_block(pos.offset(0, 0, -1)).is_flammable() {
        fire_quad_both_sides(
            mesh,
            [
                [bx, top, bz + fire_wall_inset],
                [bx, foot, bz],
                [bx + 1.0, foot, bz],
                [bx + 1.0, top, bz + fire_wall_inset],
            ],
            fire_uvs(uv),
            color,
        );
    }
    if world_map.get_block(pos.offset(0, 0, 1)).is_flammable() {
        fire_quad_both_sides(
            mesh,
            [
                [bx + 1.0, top, bz + 1.0 - fire_wall_inset],
                [bx + 1.0, foot, bz + 1.0],
                [bx, foot, bz + 1.0],
                [bx, top, bz + 1.0 - fire_wall_inset],
            ],
            fire_uvs_flipped(uv),
            color,
        );
    }
    if !world_map.get_block(pos.offset(0, 1, 0)).is_flammable() {
        return;
    }

    let ceiling = by + 1.0;
    let tip = ceiling - fire_ceiling_drop;
    if (pos.x.wrapping_add(pos.y + 1).wrapping_add(pos.z)) & 1 == 0 {
        mesh.quad(
            [
                [bx, tip, bz],
                [bx + 1.0, ceiling, bz],
                [bx + 1.0, ceiling, bz + 1.0],
                [bx, tip, bz + 1.0],
            ],
            fire_uvs(near),
            color,
        );
        mesh.quad(
            [
                [bx + 1.0, tip, bz + 1.0],
                [bx, ceiling, bz + 1.0],
                [bx, ceiling, bz],
                [bx + 1.0, tip, bz],
            ],
            fire_uvs(far),
            color,
        );
    } else {
        mesh.quad(
            [
                [bx, tip, bz + 1.0],
                [bx, ceiling, bz],
                [bx + 1.0, ceiling, bz],
                [bx + 1.0, tip, bz + 1.0],
            ],
            fire_uvs(near),
            color,
        );
        mesh.quad(
            [
                [bx + 1.0, tip, bz],
                [bx + 1.0, ceiling, bz + 1.0],
                [bx, ceiling, bz + 1.0],
                [bx, tip, bz],
            ],
            fire_uvs(far),
            color,
        );
    }
}

fn build_fire(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    tile: u8,
    brightness: f32,
    pos: BlockPos,
    origin: [f32; 3],
) {
    let color = shade_color(brightness, colorizer::WHITE);
    let near = atlas::tile_uv(tile);
    let far = atlas::tile_uv(tile.wrapping_add(atlas::TILES_PER_ROW as u8));

    let below = world_map.get_block(pos.offset(0, -1, 0));
    if !below.is_normal_cube() && !below.is_flammable() {
        build_fire_on_neighbours(
            mesh, world_map, near, far, color, pos, origin[0], origin[1], origin[2],
        );
        return;
    }
    build_fire_standing(mesh, near, far, color, origin[0], origin[1], origin[2]);
}

const torch_lean: f32 = 0.4;
const torch_half: f32 = 1.0 / 16.0;
const torch_tip: f32 = 0.625;

#[allow(clippy::too_many_arguments)]
fn build_torch(
    mesh: &mut MeshBuilder,
    tile: u8,
    metadata: u8,
    bx: f32,
    by: f32,
    bz: f32,
    color: [u8; 4],
) {
    let shift: f32 = 0.5 - torch_lean;
    let lift: f32 = 0.2;

    let mut origin = [bx, by, bz];
    let mut lean = [0.0f32, 0.0];
    match metadata {
        1 => {
            origin[0] -= shift;
            origin[1] += lift;
            lean[0] = -torch_lean;
        }
        2 => {
            origin[0] += shift;
            origin[1] += lift;
            lean[0] = torch_lean;
        }
        3 => {
            origin[2] -= shift;
            origin[1] += lift;
            lean[1] = -torch_lean;
        }
        4 => {
            origin[2] += shift;
            origin[1] += lift;
            lean[1] = torch_lean;
        }
        _ => {}
    }

    let uv = atlas::tile_uv(tile);
    let texel: f32 = 1.0 / 256.0;

    let center_x = origin[0] + 0.5;
    let center_z = origin[2] + 0.5;
    let bottom = origin[1];
    let top = origin[1] + 1.0;

    let tip_x = center_x + lean[0] * (1.0 - torch_tip);
    let tip_y = origin[1] + torch_tip;
    let tip_z = center_z + lean[1] * (1.0 - torch_tip);
    let tip_u0 = uv.u0 + 7.0 * texel;
    let tip_u1 = uv.u0 + 9.0 * texel;
    let tip_v0 = uv.v0 + 6.0 * texel;
    let tip_v1 = uv.v0 + 8.0 * texel;

    mesh.quad(
        [
            [tip_x - torch_half, tip_y, tip_z - torch_half],
            [tip_x - torch_half, tip_y, tip_z + torch_half],
            [tip_x + torch_half, tip_y, tip_z + torch_half],
            [tip_x + torch_half, tip_y, tip_z - torch_half],
        ],
        [
            [tip_u0, tip_v0],
            [tip_u0, tip_v1],
            [tip_u1, tip_v1],
            [tip_u1, tip_v0],
        ],
        color,
    );

    let near_x = center_x - 0.5;
    let far_x = center_x + 0.5;
    let near_z = center_z - 0.5;
    let far_z = center_z + 0.5;
    let uvs = [
        [uv.u0, uv.v0],
        [uv.u0, uv.v1],
        [uv.u1, uv.v1],
        [uv.u1, uv.v0],
    ];

    mesh.quad(
        [
            [center_x - torch_half, top, near_z],
            [center_x - torch_half + lean[0], bottom, near_z + lean[1]],
            [center_x - torch_half + lean[0], bottom, far_z + lean[1]],
            [center_x - torch_half, top, far_z],
        ],
        uvs,
        color,
    );

    mesh.quad(
        [
            [center_x + torch_half, top, far_z],
            [center_x + torch_half + lean[0], bottom, far_z + lean[1]],
            [center_x + torch_half + lean[0], bottom, near_z + lean[1]],
            [center_x + torch_half, top, near_z],
        ],
        uvs,
        color,
    );

    mesh.quad(
        [
            [near_x, top, center_z + torch_half],
            [near_x + lean[0], bottom, center_z + torch_half + lean[1]],
            [far_x + lean[0], bottom, center_z + torch_half + lean[1]],
            [far_x, top, center_z + torch_half],
        ],
        uvs,
        color,
    );

    mesh.quad(
        [
            [far_x, top, center_z - torch_half],
            [far_x + lean[0], bottom, center_z - torch_half + lean[1]],
            [near_x + lean[0], bottom, center_z - torch_half + lean[1]],
            [near_x, top, center_z - torch_half],
        ],
        uvs,
        color,
    );
}

const wire_lift: f32 = 1.0 / 64.0;
const wire_climb_top: f32 = 7.0 / 320.0;
const rail_lift: f32 = 1.0 / 16.0;
const wire_gap: f32 = 5.0 / 16.0;
const wire_crop: f32 = 5.0 / 256.0;

fn wire_color(metadata: u8, brightness: f32) -> [u8; 4] {
    let level = f32::from(metadata) / 15.0;
    let red = if metadata == 0 {
        0.3
    } else {
        level * 0.6 + 0.4
    };
    let green = (level * level * 0.7 - 0.5).max(0.0);
    let blue = (level * level * 0.6 - 0.7).max(0.0);
    [
        (brightness * red * 255.0) as u8,
        (brightness * green * 255.0) as u8,
        (brightness * blue * 255.0) as u8,
        255,
    ]
}

#[allow(clippy::too_many_arguments)]
fn build_rail(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let brightness = world::light::brightness_at(world_map, pos, 0);
    let color = shade_color(brightness, colorizer::WHITE);
    let uv = atlas::tile_uv(tile_for(options, block::rail_tile(id, metadata)));
    let shape = block::rail_shape(id, metadata);

    let west = origin[0];
    let east = origin[0] + 1.0;
    let north = origin[2];
    let south = origin[2] + 1.0;
    let flat = origin[1] + rail_lift;

    let mut px = [east, east, west, west];
    let mut pz = [north, south, south, north];
    let mut py = [flat, flat, flat, flat];

    match shape {
        1 | 2 | 3 | 7 => {
            px = [east, west, west, east];
            pz = [south, south, north, north];
        }
        8 => {
            px = [west, west, east, east];
            pz = [south, north, north, south];
        }
        9 => {
            px = [west, east, east, west];
            pz = [north, north, south, south];
        }
        _ => {}
    }

    match shape {
        2 | 4 => {
            py[0] += 1.0;
            py[3] += 1.0;
        }
        3 | 5 => {
            py[1] += 1.0;
            py[2] += 1.0;
        }
        _ => {}
    }

    let positions = [
        [px[0], py[0], pz[0]],
        [px[1], py[1], pz[1]],
        [px[2], py[2], pz[2]],
        [px[3], py[3], pz[3]],
    ];
    let uvs = [
        [uv.u1, uv.v0],
        [uv.u1, uv.v1],
        [uv.u0, uv.v1],
        [uv.u0, uv.v0],
    ];

    mesh.quad(positions, uvs, color);

    let mut back_positions = positions;
    let mut back_uvs = uvs;
    back_positions.reverse();
    back_uvs.reverse();
    mesh.quad(back_positions, back_uvs, color);
}

#[allow(clippy::too_many_arguments)]
fn build_wire(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let brightness = world::light::brightness_at(world_map, pos, 0);
    let color = wire_color(metadata, brightness);
    let links = rosebed_redstone::redstone::wire_connections(&world::View(world_map), pos);

    let along_x = (links.west || links.east) && !links.north && !links.south;
    let along_z = (links.north || links.south) && !links.west && !links.east;
    let straight = along_x || along_z;

    let uv = atlas::tile_uv(tile_for(
        options,
        if straight {
            block::wire_line_tile
        } else {
            block::wire_cross_tile
        },
    ));
    let mut x0 = origin[0];
    let mut x1 = origin[0] + 1.0;
    let mut z0 = origin[2];
    let mut z1 = origin[2] + 1.0;
    let mut tex_u0 = uv.u0;
    let mut tex_u1 = uv.u1;
    let mut tex_v0 = uv.v0;
    let mut tex_v1 = uv.v1;

    if !straight && (links.west || links.east || links.north || links.south) {
        if !links.west {
            x0 += wire_gap;
            tex_u0 += wire_crop;
        }
        if !links.east {
            x1 -= wire_gap;
            tex_u1 -= wire_crop;
        }
        if !links.north {
            z0 += wire_gap;
            tex_v0 += wire_crop;
        }
        if !links.south {
            z1 -= wire_gap;
            tex_v1 -= wire_crop;
        }
    }

    let flat = origin[1] + wire_lift;
    let positions = [
        [x1, flat, z1],
        [x1, flat, z0],
        [x0, flat, z0],
        [x0, flat, z1],
    ];
    let uvs: [[f32; 2]; 4] = if along_z {
        [
            [tex_u1, tex_v1],
            [tex_u0, tex_v1],
            [tex_u0, tex_v0],
            [tex_u1, tex_v0],
        ]
    } else {
        [
            [tex_u1, tex_v1],
            [tex_u1, tex_v0],
            [tex_u0, tex_v0],
            [tex_u0, tex_v1],
        ]
    };
    mesh.quad(positions, uvs, color);

    if world_map.get_block(pos.offset(0, 1, 0)).is_normal_cube() {
        return;
    }

    let line = atlas::tile_uv(tile_for(options, block::wire_line_tile));
    let top = origin[1] + 1.0 + wire_climb_top;
    let bottom = origin[1];
    let west = origin[0] + wire_lift;
    let east = origin[0] + 1.0 - wire_lift;
    let north = origin[2] + wire_lift;
    let south = origin[2] + 1.0 - wire_lift;
    let near_x = origin[0];
    let far_x = origin[0] + 1.0;
    let near_z = origin[2];
    let far_z = origin[2] + 1.0;

    if world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube()
        && world_map.get_block(pos.offset(-1, 1, 0)) == Block::redstone_wire
    {
        mesh.quad(
            [
                [west, top, far_z],
                [west, bottom, far_z],
                [west, bottom, near_z],
                [west, top, near_z],
            ],
            [
                [line.u1, line.v0],
                [line.u0, line.v0],
                [line.u0, line.v1],
                [line.u1, line.v1],
            ],
            color,
        );
    }

    if world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube()
        && world_map.get_block(pos.offset(1, 1, 0)) == Block::redstone_wire
    {
        mesh.quad(
            [
                [east, bottom, far_z],
                [east, top, far_z],
                [east, top, near_z],
                [east, bottom, near_z],
            ],
            [
                [line.u0, line.v1],
                [line.u1, line.v1],
                [line.u1, line.v0],
                [line.u0, line.v0],
            ],
            color,
        );
    }

    if world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube()
        && world_map.get_block(pos.offset(0, 1, -1)) == Block::redstone_wire
    {
        mesh.quad(
            [
                [far_x, bottom, north],
                [far_x, top, north],
                [near_x, top, north],
                [near_x, bottom, north],
            ],
            [
                [line.u0, line.v1],
                [line.u1, line.v1],
                [line.u1, line.v0],
                [line.u0, line.v0],
            ],
            color,
        );
    }

    if world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube()
        && world_map.get_block(pos.offset(0, 1, 1)) == Block::redstone_wire
    {
        mesh.quad(
            [
                [far_x, top, south],
                [far_x, bottom, south],
                [near_x, bottom, south],
                [near_x, top, south],
            ],
            [
                [line.u1, line.v0],
                [line.u0, line.v0],
                [line.u0, line.v1],
                [line.u1, line.v1],
            ],
            color,
        );
    }
}

const lever_stick_half: f32 = 1.0 / 16.0;
const lever_stick_length: f32 = 10.0 / 16.0;
const lever_tilt: f32 = std::f32::consts::PI * 2.0 / 9.0;

fn rotate_around_x(point: [f32; 3], angle: f32) -> [f32; 3] {
    let c = angle.cos();
    let s = angle.sin();
    [
        point[0],
        point[1] * c + point[2] * s,
        point[2] * c - point[1] * s,
    ]
}

fn rotate_around_y(point: [f32; 3], angle: f32) -> [f32; 3] {
    let c = angle.cos();
    let s = angle.sin();
    [
        point[0] * c + point[2] * s,
        point[1],
        point[2] * c - point[0] * s,
    ]
}

fn lever_stick_corners(metadata: u8, origin: [f32; 3]) -> [[f32; 3]; 8] {
    let facing = metadata & block::facing_mask;
    let powered = block::is_powered(metadata);
    let half = lever_stick_half;
    let length = lever_stick_length;

    let mut corners = [
        [-half, 0.0, -half],
        [half, 0.0, -half],
        [half, 0.0, half],
        [-half, 0.0, half],
        [-half, length, -half],
        [half, length, -half],
        [half, length, half],
        [-half, length, half],
    ];

    for corner in &mut corners {
        if powered {
            corner[2] -= 1.0 / 16.0;
            *corner = rotate_around_x(*corner, lever_tilt);
        } else {
            corner[2] += 1.0 / 16.0;
            *corner = rotate_around_x(*corner, -lever_tilt);
        }

        if facing == 6 {
            *corner = rotate_around_y(*corner, std::f32::consts::PI * 0.5);
        }

        if facing < 5 {
            corner[1] -= 0.375;
            *corner = rotate_around_x(*corner, std::f32::consts::PI * 0.5);
            match facing {
                3 => *corner = rotate_around_y(*corner, std::f32::consts::PI),
                2 => *corner = rotate_around_y(*corner, std::f32::consts::PI * 0.5),
                1 => *corner = rotate_around_y(*corner, std::f32::consts::PI * -0.5),
                _ => {}
            }
            corner[0] += origin[0] + 0.5;
            corner[1] += origin[1] + 0.5;
            corner[2] += origin[2] + 0.5;
        } else {
            corner[0] += origin[0] + 0.5;
            corner[1] += origin[1] + 2.0 / 16.0;
            corner[2] += origin[2] + 0.5;
        }
    }

    corners
}

const lever_stick_faces: [[usize; 4]; 6] = [
    [0, 1, 2, 3],
    [7, 6, 5, 4],
    [1, 0, 4, 5],
    [2, 1, 5, 6],
    [3, 2, 6, 7],
    [0, 3, 7, 4],
];

const crops_drop: f32 = 1.0 / 16.0;
const crops_offset: f32 = 0.25;

fn build_crops(mesh: &mut MeshBuilder, tile: u8, brightness: f32, bx: f32, by: f32, bz: f32) {
    let uv = atlas::tile_uv(tile);
    let color = shade_color(brightness, colorizer::WHITE);

    let bottom = by - crops_drop;
    let top = bottom + 1.0;

    let uvs = [
        [uv.u0, uv.v0],
        [uv.u0, uv.v1],
        [uv.u1, uv.v1],
        [uv.u1, uv.v0],
    ];

    for (index, plane_x) in [bx + 0.5 - crops_offset, bx + 0.5 + crops_offset]
        .into_iter()
        .enumerate()
    {
        let near = if index == 0 { bz } else { bz + 1.0 };
        let far = if index == 0 { bz + 1.0 } else { bz };
        mesh.quad(
            [
                [plane_x, top, near],
                [plane_x, bottom, near],
                [plane_x, bottom, far],
                [plane_x, top, far],
            ],
            uvs,
            color,
        );
        mesh.quad(
            [
                [plane_x, top, far],
                [plane_x, bottom, far],
                [plane_x, bottom, near],
                [plane_x, top, near],
            ],
            uvs,
            color,
        );
    }

    for (index, plane_z) in [bz + 0.5 - crops_offset, bz + 0.5 + crops_offset]
        .into_iter()
        .enumerate()
    {
        let near = if index == 0 { bx } else { bx + 1.0 };
        let far = if index == 0 { bx + 1.0 } else { bx };
        mesh.quad(
            [
                [near, top, plane_z],
                [near, bottom, plane_z],
                [far, bottom, plane_z],
                [far, top, plane_z],
            ],
            uvs,
            color,
        );
        mesh.quad(
            [
                [far, top, plane_z],
                [far, bottom, plane_z],
                [near, bottom, plane_z],
                [near, top, plane_z],
            ],
            uvs,
            color,
        );
    }
}

fn build_fence(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let textures = id.face_textures();
    build_bounded_box(
        mesh,
        world_map,
        id,
        block::fence_post_bounds,
        textures,
        pos,
        origin,
        options,
    );

    let west = world_map.get_block(pos.offset(-1, 0, 0)) == id;
    let east = world_map.get_block(pos.offset(1, 0, 0)) == id;
    let north = world_map.get_block(pos.offset(0, 0, -1)) == id;
    let south = world_map.get_block(pos.offset(0, 0, 1)) == id;

    let along_z = north || south;
    let along_x = west || east || !along_z;

    for upper in [true, false] {
        if along_x {
            let bounds = block::fence_rail_bounds(upper, true, west, east);
            build_bounded_box(mesh, world_map, id, bounds, textures, pos, origin, options);
        }
        if along_z {
            let bounds = block::fence_rail_bounds(upper, false, north, south);
            build_bounded_box(mesh, world_map, id, bounds, textures, pos, origin, options);
        }
    }
}

const ladder_offset: f32 = 0.05;

#[allow(clippy::too_many_arguments)]
fn build_ladder(
    mesh: &mut MeshBuilder,
    tile: u8,
    metadata: u8,
    brightness: f32,
    bx: f32,
    by: f32,
    bz: f32,
) {
    let uv = atlas::tile_uv(tile);
    let color = shade_color(brightness, colorizer::WHITE);

    let west = bx;
    let east = bx + 1.0;
    let bottom = by;
    let top = by + 1.0;
    let north = bz;
    let south = bz + 1.0;

    let positions: [[f32; 3]; 4] = match metadata {
        2 => [
            [east, top, south - ladder_offset],
            [east, bottom, south - ladder_offset],
            [west, bottom, south - ladder_offset],
            [west, top, south - ladder_offset],
        ],
        3 => [
            [east, bottom, north + ladder_offset],
            [east, top, north + ladder_offset],
            [west, top, north + ladder_offset],
            [west, bottom, north + ladder_offset],
        ],
        4 => [
            [east - ladder_offset, bottom, south],
            [east - ladder_offset, top, south],
            [east - ladder_offset, top, north],
            [east - ladder_offset, bottom, north],
        ],
        _ => [
            [west + ladder_offset, top, south],
            [west + ladder_offset, bottom, south],
            [west + ladder_offset, bottom, north],
            [west + ladder_offset, top, north],
        ],
    };

    let uvs: [[f32; 2]; 4] = match metadata {
        3 | 4 => [
            [uv.u1, uv.v1],
            [uv.u1, uv.v0],
            [uv.u0, uv.v0],
            [uv.u0, uv.v1],
        ],
        _ => [
            [uv.u0, uv.v0],
            [uv.u0, uv.v1],
            [uv.u1, uv.v1],
            [uv.u1, uv.v0],
        ],
    };

    mesh.quad(positions, uvs, color);
}

fn build_lever(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    build_bounded_box(
        mesh,
        world_map,
        Block::lever,
        block::lever_base_bounds(metadata),
        FaceTextures::init_fill(block::cobblestone_tile),
        pos,
        origin,
        options,
    );

    let corners = lever_stick_corners(metadata, origin);
    let color = shade_color(
        world::light::brightness_at(world_map, pos, 0),
        colorizer::WHITE,
    );
    let uv = atlas::tile_uv(tile_for(options, block::lever_tile));
    let texel: f32 = 1.0 / 256.0;

    for (index, face) in lever_stick_faces.iter().enumerate() {
        let u_low = uv.u0 + 7.0 * texel;
        let u_high = uv.u0 + 9.0 * texel;
        let v_low = uv.v0 + 6.0 * texel;
        let v_high = if index >= 2 {
            uv.v0 + 16.0 * texel
        } else {
            uv.v0 + 8.0 * texel
        };

        mesh.quad(
            [
                corners[face[0]],
                corners[face[1]],
                corners[face[2]],
                corners[face[3]],
            ],
            [
                [u_low, v_high],
                [u_high, v_high],
                [u_high, v_low],
                [u_low, v_low],
            ],
            color,
        );
    }
}

fn repeater_top_corners(origin: [f32; 3], facing: u8) -> [[f32; 3]; 4] {
    let height = origin[1] + block::repeater_height;
    let cycle = [[0.0f32, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    let start = (4 - facing as usize) % 4;

    let mut corners = [[0.0f32; 3]; 4];
    for (index, corner) in corners.iter_mut().enumerate() {
        let cell = cycle[(start + index) % 4];
        *corner = [origin[0] + cell[0], height, origin[2] + cell[1]];
    }
    corners
}

#[allow(clippy::too_many_arguments)]
fn build_repeater(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, block::repeater_height, 1.0],
    };
    let textures = textures_for(options, block::repeater_textures(id));
    let emitted = world::light::emission(id);

    for face in FACES {
        if face.side == Side::Up || face.side == Side::Down {
            continue;
        }
        let quad = box_face_quad(
            bounds,
            origin,
            face,
            textures.get(face.side),
            TileTurn::default(),
        );
        let brightness = world::light::brightness_at(
            world_map,
            pos.offset(face.normal[0], 0, face.normal[2]),
            emitted,
        );
        mesh.quad(
            quad.positions,
            quad.uvs,
            shade_color(face.shade * brightness, colorizer::WHITE),
        );
    }

    let facing = block::repeater_facing(metadata);
    let top_uv = atlas::tile_uv(textures.get(Side::Up));
    let top_brightness = world::light::brightness_at(world_map, pos.offset(0, 1, 0), emitted);
    mesh.quad(
        repeater_top_corners(origin, facing),
        [
            [top_uv.u0, top_uv.v0],
            [top_uv.u0, top_uv.v1],
            [top_uv.u1, top_uv.v1],
            [top_uv.u1, top_uv.v0],
        ],
        shade_color(top_brightness, colorizer::WHITE),
    );

    let offset = block::repeater_torch_offsets[block::repeater_delay(metadata) as usize];
    let lock: f32 = 0.3125;
    let mut moving: [f32; 2] = [0.0, 0.0];
    let mut fixed: [f32; 2] = [0.0, 0.0];
    match facing {
        0 => {
            fixed[1] = -lock;
            moving[1] = offset;
        }
        1 => {
            fixed[0] = lock;
            moving[0] = -offset;
        }
        2 => {
            fixed[1] = lock;
            moving[1] = -offset;
        }
        3 => {
            fixed[0] = -lock;
            moving[0] = offset;
        }
        _ => {}
    }

    let torch_tile = textures.get(Side::Down);
    let torch_brightness = (world::light::brightness_at(world_map, pos, emitted) + 1.0) * 0.5;
    let torch_color = shade_color(torch_brightness, colorizer::WHITE);
    let torch_drop: f32 = -0.1875;

    build_torch(
        mesh,
        torch_tile,
        5,
        origin[0] + moving[0],
        origin[1] + torch_drop,
        origin[2] + moving[1],
        torch_color,
    );
    build_torch(
        mesh,
        torch_tile,
        5,
        origin[0] + fixed[0],
        origin[1] + torch_drop,
        origin[2] + fixed[1],
        torch_color,
    );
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

pub fn cropped_uv(edge: f32, opposite: f32, bounds: Bounds, axis: usize, corner: f32) -> f32 {
    let inset = if corner == 0.0 {
        bounds.min[axis]
    } else {
        1.0 - bounds.max[axis]
    };
    edge + inset * (opposite - edge)
}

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

struct BoxQuad {
    positions: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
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

fn turned_tile_uv(u: f32, v: f32, turn: TileTurn) -> [f32; 2] {
    let across = if turn.mirrored { 1.0 - u } else { u };
    match turn.turns {
        0 => [across, v],
        1 => [v, 1.0 - across],
        2 => [1.0 - across, 1.0 - v],
        _ => [1.0 - v, across],
    }
}

fn box_face_quad(
    bounds: Bounds,
    origin: [f32; 3],
    face: FaceDir,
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

#[allow(clippy::too_many_arguments)]
pub fn build_box_cube(
    mesh: &mut MeshBuilder,
    center: [f32; 3],
    size: f32,
    bounds: Bounds,
    face_textures: FaceTextures,
    inset: f32,
    lit: Lit,
) {
    for face in FACES {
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
        mesh.quad(positions, quad.uvs, item_lighting::face_color(lit, normal));
    }
}

const bed_seam_side: [Side; 4] = [Side::South, Side::West, Side::North, Side::East];
const bed_opposite_direction: [u8; 4] = [2, 3, 0, 1];
const bed_flipped_side: [Side; 4] = [Side::East, Side::South, Side::West, Side::North];

const bed_top_uvs: [[[f32; 2]; 4]; 4] = [
    [[1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [1.0, 0.0]],
    [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]],
];

const bed_bottom_uvs: [[f32; 2]; 4] = [[1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.0, 0.0]];

fn tile_uvs(tile: u8, fractions: [[f32; 2]; 4]) -> [[f32; 2]; 4] {
    let uv = atlas::tile_uv(tile);
    let mut uvs = [[0.0f32; 2]; 4];
    for (i, fraction) in fractions.iter().enumerate() {
        uvs[i] = [
            uv.u0 + fraction[0] * (uv.u1 - uv.u0),
            uv.v0 + fraction[1] * (uv.v1 - uv.v0),
        ];
    }
    uvs
}

#[allow(clippy::too_many_arguments)]
fn build_bed(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, block::bed_height, 1.0],
    };
    let textures = textures_for(options, block::bed_textures(metadata));
    let facing = block::bed_facing(metadata);
    let seam = if block::bed_is_pillow(metadata) {
        bed_seam_side[bed_opposite_direction[facing as usize] as usize]
    } else {
        bed_seam_side[facing as usize]
    };

    let emitted = world::light::emission(id);
    let own_brightness = world::light::brightness_at(world_map, pos, emitted);

    for face in FACES {
        let tile = textures.get(face.side);

        if face.side == Side::Down {
            let mut legs = bounds;
            legs.min[1] = block::bed_leg_height;
            let quad = box_face_quad(legs, origin, face, tile, TileTurn::default());
            mesh.quad(
                quad.positions,
                tile_uvs(tile, bed_bottom_uvs),
                shade_color(face.shade * own_brightness, colorizer::WHITE),
            );
            continue;
        }

        if face.side == Side::Up {
            let quad = box_face_quad(bounds, origin, face, tile, TileTurn::default());
            let brightness = world::light::brightness_at(world_map, pos.offset(0, 1, 0), emitted);
            mesh.quad(
                quad.positions,
                tile_uvs(tile, bed_top_uvs[facing as usize]),
                shade_color(face.shade * brightness, colorizer::WHITE),
            );
            continue;
        }

        if face.side == seam {
            continue;
        }

        let nx = pos.x + face.normal[0];
        let ny = pos.y + face.normal[1];
        let nz = pos.z + face.normal[2];
        if !shows_face(options, world_map, id, BlockPos::new(nx, ny, nz), face.side) {
            continue;
        }

        let turn = TileTurn {
            turns: 0,
            mirrored: face.side == bed_flipped_side[facing as usize],
        };
        let quad = box_face_quad(bounds, origin, face, tile, turn);

        if options.smooth {
            let corner_brightness = smooth_brightness(world_map, face, pos, emitted);
            let mut colors = [[0u8; 4]; 4];
            for (i, brightness) in corner_brightness.iter().enumerate() {
                colors[i] = shade_color(face.shade * brightness, colorizer::WHITE);
            }
            mesh.quad_shaded(quad.positions, quad.uvs, colors);
            continue;
        }

        let brightness = world::light::brightness_at(world_map, BlockPos::new(nx, ny, nz), emitted);
        mesh.quad(
            quad.positions,
            quad.uvs,
            shade_color(face.shade * brightness, colorizer::WHITE),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn build_door(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let bounds = block::door_bounds(metadata);
    let emitted = world::light::emission(id);
    let own_brightness = world::light::brightness_at(world_map, pos, emitted);

    for face in FACES {
        let door_face = block::door_face_tile(id, face.side, metadata);
        let quad = box_face_quad(
            bounds,
            origin,
            face,
            tile_for(options, door_face.tile),
            TileTurn {
                turns: 0,
                mirrored: door_face.mirrored,
            },
        );

        let brightness = if reaches_face(bounds, face.side) {
            world::light::brightness_at(
                world_map,
                pos.offset(face.normal[0], face.normal[1], face.normal[2]),
                emitted,
            )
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

pub const piston_shaft_length: f32 = 1.0;
pub const piston_shaft_band: f32 = 4.0 / 16.0;

pub fn piston_shaft_box(metadata: u8, length: f32) -> Bounds {
    let low = 0.5 - block::piston_shaft_half;
    let high = 0.5 + block::piston_shaft_half;
    let plate = block::piston_head_depth;

    match block::piston_facing(metadata) {
        Side::Down => Bounds {
            min: [low, plate, low],
            max: [high, plate + length, high],
        },
        Side::Up => Bounds {
            min: [low, 1.0 - plate - length, low],
            max: [high, 1.0 - plate, high],
        },
        Side::North => Bounds {
            min: [low, low, plate],
            max: [high, high, plate + length],
        },
        Side::South => Bounds {
            min: [low, low, 1.0 - plate - length],
            max: [high, high, 1.0 - plate],
        },
        Side::West => Bounds {
            min: [plate, low, low],
            max: [plate + length, high, high],
        },
        Side::East => Bounds {
            min: [1.0 - plate - length, low, low],
            max: [1.0 - plate, high, high],
        },
    }
}

fn piston_shaft_axis(metadata: u8) -> usize {
    let step = block::piston_facing(metadata).step();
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
    let low = 0.5 - block::piston_shaft_half;
    let high = 0.5 + block::piston_shaft_half;

    match axis {
        1 => [
            ShaftQuad {
                from: [low, high],
                to: [high, high],
                shade: 0.8,
            },
            ShaftQuad {
                from: [high, low],
                to: [low, low],
                shade: 0.8,
            },
            ShaftQuad {
                from: [low, low],
                to: [low, high],
                shade: 0.6,
            },
            ShaftQuad {
                from: [high, high],
                to: [high, low],
                shade: 0.6,
            },
        ],
        2 => [
            ShaftQuad {
                from: [low, high],
                to: [low, low],
                shade: 0.6,
            },
            ShaftQuad {
                from: [high, low],
                to: [high, high],
                shade: 0.6,
            },
            ShaftQuad {
                from: [low, low],
                to: [high, low],
                shade: 0.5,
            },
            ShaftQuad {
                from: [high, high],
                to: [low, high],
                shade: 1.0,
            },
        ],
        _ => [
            ShaftQuad {
                from: [low, high],
                to: [low, low],
                shade: 0.5,
            },
            ShaftQuad {
                from: [high, low],
                to: [high, high],
                shade: 1.0,
            },
            ShaftQuad {
                from: [low, low],
                to: [high, low],
                shade: 0.6,
            },
            ShaftQuad {
                from: [high, high],
                to: [low, high],
                shade: 0.6,
            },
        ],
    }
}

fn shaft_corner(
    origin: [f32; 3],
    axis: usize,
    along: f32,
    cross: [usize; 2],
    at: [f32; 2],
) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    out[axis] = origin[axis] + along;
    out[cross[0]] = origin[cross[0]] + at[0];
    out[cross[1]] = origin[cross[1]] + at[1];
    out
}

pub fn build_piston_shaft(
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
        let color = match brightness {
            Some(lit) => shade_color(quad.shade * lit, colorizer::WHITE),
            None => [255, 255, 255, 255],
        };
        mesh.quad(positions, uvs, color);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_piston_head(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    shaft_length: f32,
    options: Options,
) {
    let facing = block::piston_facing(metadata);
    let textures = block::piston_head_textures(metadata);
    build_bounded_box_turned(
        mesh,
        world_map,
        id,
        block::piston_head_plate_bounds(metadata),
        textures,
        Some(facing),
        pos,
        origin,
        options,
    );

    let emitted = world::light::emission(id);
    let brightness = world::light::brightness_at(world_map, pos, emitted);
    build_piston_shaft(
        mesh,
        metadata,
        shaft_length,
        origin,
        tile_for(options, block::piston_side_tile),
        Some(brightness),
    );
}

#[allow(clippy::too_many_arguments)]
fn build_bounded_box(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    bounds: Bounds,
    textures: FaceTextures,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    build_bounded_box_turned(
        mesh, world_map, id, bounds, textures, None, pos, origin, options,
    );
}

#[allow(clippy::too_many_arguments)]
fn build_bounded_box_turned(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    bounds: Bounds,
    textures: FaceTextures,
    facing: Option<Side>,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let emitted = world::light::emission(id);
    let own_brightness = world::light::brightness_at(world_map, pos, emitted);

    for face in FACES {
        let nx = pos.x + face.normal[0];
        let ny = pos.y + face.normal[1];
        let nz = pos.z + face.normal[2];
        let reaches = reaches_face(bounds, face.side);
        if reaches && !shows_face(options, world_map, id, BlockPos::new(nx, ny, nz), face.side) {
            continue;
        }

        let turn = match facing {
            Some(along) => block::piston_side_turn(along, face.side),
            None => TileTurn::default(),
        };
        let quad = box_face_quad(
            bounds,
            origin,
            face,
            textures_for(options, textures).get(face.side),
            turn,
        );

        if options.smooth && reaches {
            let corner_brightness = smooth_brightness(world_map, face, pos, emitted);
            let mut colors = [[0u8; 4]; 4];
            for (i, brightness) in corner_brightness.iter().enumerate() {
                colors[i] = shade_color(face.shade * brightness, colorizer::WHITE);
            }
            mesh.quad_shaded(quad.positions, quad.uvs, colors);
            continue;
        }

        let brightness = if reaches {
            world::light::brightness_at(world_map, BlockPos::new(nx, ny, nz), emitted)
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

fn fluid_brightness(world_map: &ChunkView, pos: BlockPos, minimum: u8) -> f32 {
    world::light::brightness_at(world_map, pos, minimum).max(world::light::brightness_at(
        world_map,
        pos.offset(0, 1, 0),
        minimum,
    ))
}

fn fluid_corner_height(world_map: &ChunkView, pos: BlockPos, material: Material) -> f32 {
    let mut count: u32 = 0;
    let mut submerged: f32 = 0.0;

    for corner in 0..4 {
        let nx = pos.x - (corner & 1) as i32;
        let nz = pos.z - ((corner >> 1) & 1) as i32;
        if world_map
            .get_block(BlockPos::new(nx, pos.y + 1, nz))
            .material()
            == material
        {
            return 1.0;
        }

        let neighbor = world_map.get_block(BlockPos::new(nx, pos.y, nz)).material();
        if neighbor != material {
            if !neighbor.is_solid() {
                submerged += 1.0;
                count += 1;
            }
            continue;
        }

        let metadata = world_map.get_block_metadata(BlockPos::new(nx, pos.y, nz));
        if metadata >= 8 || metadata == 0 {
            submerged += rosebed_fluid::fluid::percent_air(metadata) * 10.0;
            count += 10;
        }
        submerged += rosebed_fluid::fluid::percent_air(metadata);
        count += 1;
    }

    1.0 - submerged / count as f32
}

struct FluidSide {
    side: Side,
    normal: [i32; 2],
    left: usize,
    right: usize,
    left_offset: [f32; 2],
    right_offset: [f32; 2],
}

const fluid_sides: [FluidSide; 4] = [
    FluidSide {
        side: Side::North,
        normal: [0, -1],
        left: 0,
        right: 3,
        left_offset: [0.0, 0.0],
        right_offset: [1.0, 0.0],
    },
    FluidSide {
        side: Side::South,
        normal: [0, 1],
        left: 2,
        right: 1,
        left_offset: [1.0, 1.0],
        right_offset: [0.0, 1.0],
    },
    FluidSide {
        side: Side::West,
        normal: [-1, 0],
        left: 1,
        right: 0,
        left_offset: [0.0, 1.0],
        right_offset: [0.0, 0.0],
    },
    FluidSide {
        side: Side::East,
        normal: [1, 0],
        left: 3,
        right: 2,
        left_offset: [1.0, 0.0],
        right_offset: [1.0, 1.0],
    },
];

fn build_fluid(
    mesh: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    pos: BlockPos,
    origin: [f32; 3],
    options: Options,
) {
    let material = id.material();
    let emitted = world::light::emission(id);
    let textures = id.face_textures();

    let heights = [
        fluid_corner_height(world_map, pos, material),
        fluid_corner_height(world_map, pos.offset(0, 0, 1), material),
        fluid_corner_height(world_map, pos.offset(1, 0, 1), material),
        fluid_corner_height(world_map, pos.offset(1, 0, 0), material),
    ];

    if id.should_render_face(
        world_map.get_block(pos.offset(0, 1, 0)),
        Side::Up,
        options.fancy,
    ) {
        let angle = rosebed_fluid::fluid::flow_angle(&world::View(world_map), pos);
        let tile = if angle.is_none() {
            textures.get(Side::Up)
        } else {
            textures.get(Side::North)
        };
        let uv = atlas::tile_uv(tile);
        let half: f32 = 8.0 / 256.0;
        let center_offset: f32 = if angle.is_none() { half } else { 2.0 * half };
        let center_u = uv.u0 + center_offset;
        let center_v = uv.v0 + center_offset;
        let rotation = angle.unwrap_or(0.0);
        let du = math_util::sin(rotation) * half;
        let dv = math_util::cos(rotation) * half;

        let brightness = fluid_brightness(world_map, pos, emitted);
        let color = shade_color(1.0 * brightness, colorizer::WHITE);
        mesh.quad(
            [
                [origin[0], origin[1] + heights[0], origin[2]],
                [origin[0], origin[1] + heights[1], origin[2] + 1.0],
                [origin[0] + 1.0, origin[1] + heights[2], origin[2] + 1.0],
                [origin[0] + 1.0, origin[1] + heights[3], origin[2]],
            ],
            [
                [center_u - dv - du, center_v - dv + du],
                [center_u - dv + du, center_v + dv + du],
                [center_u + dv + du, center_v + dv - du],
                [center_u + dv - du, center_v - dv - du],
            ],
            color,
        );
    }

    if id.should_render_face(
        world_map.get_block(pos.offset(0, -1, 0)),
        Side::Down,
        options.fancy,
    ) {
        let uv = atlas::tile_uv(textures.get(Side::Down));
        let brightness = fluid_brightness(world_map, pos.offset(0, -1, 0), emitted);
        let color = shade_color(0.5 * brightness, colorizer::WHITE);
        mesh.quad(
            [
                [origin[0] + 1.0, origin[1], origin[2]],
                [origin[0] + 1.0, origin[1], origin[2] + 1.0],
                [origin[0], origin[1], origin[2] + 1.0],
                [origin[0], origin[1], origin[2]],
            ],
            [
                [uv.u1, uv.v0],
                [uv.u1, uv.v1],
                [uv.u0, uv.v1],
                [uv.u0, uv.v0],
            ],
            color,
        );
    }

    for face in fluid_sides {
        let nx = pos.x + face.normal[0];
        let nz = pos.z + face.normal[1];
        if !id.should_render_face(
            world_map.get_block(BlockPos::new(nx, pos.y, nz)),
            face.side,
            options.fancy,
        ) {
            continue;
        }

        let left_height = heights[face.left];
        let right_height = heights[face.right];
        let tile = textures.get(face.side);
        let tile_u: f32 = ((u32::from(tile) & 15) * 16) as f32;
        let tile_v: f32 = (u32::from(tile) & 240) as f32;
        let u_left = tile_u / 256.0;
        let u_right = (tile_u + 16.0 - 0.01) / 256.0;
        let v_left = (tile_v + (1.0 - left_height) * 16.0) / 256.0;
        let v_right = (tile_v + (1.0 - right_height) * 16.0) / 256.0;
        let v_bottom = (tile_v + 16.0 - 0.01) / 256.0;

        let shade: f32 = if face.normal[1] != 0 { 0.8 } else { 0.6 };
        let brightness = fluid_brightness(world_map, BlockPos::new(nx, pos.y, nz), emitted);
        let color = shade_color(shade * brightness, colorizer::WHITE);

        let left_x = origin[0] + face.left_offset[0];
        let left_z = origin[2] + face.left_offset[1];
        let right_x = origin[0] + face.right_offset[0];
        let right_z = origin[2] + face.right_offset[1];

        mesh.quad(
            [
                [left_x, origin[1] + left_height, left_z],
                [right_x, origin[1] + right_height, right_z],
                [right_x, origin[1], right_z],
                [left_x, origin[1], left_z],
            ],
            [
                [u_left, v_left],
                [u_right, v_right],
                [u_right, v_bottom],
                [u_left, v_bottom],
            ],
            color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_block_at(
    target: &mut MeshBuilder,
    world_map: &ChunkView,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    origin: [f32; 3],
    colorizer: &Colorizer,
    climate: Climate,
    options: Options,
) {
    if id == Block::air {
        return;
    }
    if id.is_sign() {
        return;
    }

    let bx = origin[0];
    let by = origin[1];
    let bz = origin[2];

    let emitted = world::light::emission(id);

    if id.is_cross() {
        let own_brightness = world::light::brightness_at(world_map, pos, emitted);
        let tint = anaglyph::tint(
            options.anaglyph,
            block_tint(
                colorizer,
                id,
                metadata,
                Side::Up,
                climate.temperature,
                climate.humidity,
            ),
        );
        build_cross(
            target,
            tile_for(options, id.cross_tile(metadata)),
            tint,
            own_brightness,
            bx,
            by,
            bz,
        );
        return;
    }

    if id.shape() == world::block::Shape::Fire {
        let own_brightness = world::light::brightness_at(world_map, pos, emitted);
        build_fire(
            target,
            world_map,
            tile_for(options, id.face_textures().get(Side::Down)),
            own_brightness,
            pos,
            origin,
        );
        return;
    }

    if id.shape() == world::block::Shape::Torch {
        build_torch(
            target,
            tile_for(options, id.face_textures().get(Side::Down)),
            metadata,
            bx,
            by,
            bz,
            shade_color(1.0, colorizer::WHITE),
        );
        return;
    }

    if id.shape() == world::block::Shape::Portal {
        let bounds = world::portal::bounds(world_map, BlockPos::new(pos.x, pos.y, pos.z));
        build_bounded_box(
            target,
            world_map,
            id,
            bounds,
            id.face_textures(),
            pos,
            origin,
            options,
        );
        return;
    }

    if id.shape() == world::block::Shape::Wire {
        build_wire(target, world_map, metadata, pos, origin, options);
        return;
    }

    if id.shape() == world::block::Shape::Rail {
        build_rail(target, world_map, id, metadata, pos, origin, options);
        return;
    }

    if id.shape() == world::block::Shape::Crops {
        let own_brightness = world::light::brightness_at(world_map, pos, emitted);
        build_crops(
            target,
            tile_for(options, block::crops_tile(metadata)),
            own_brightness,
            bx,
            by,
            bz,
        );
        return;
    }

    if id.shape() == world::block::Shape::Fence {
        build_fence(target, world_map, id, pos, origin, options);
        return;
    }

    if id.shape() == world::block::Shape::Ladder {
        let own_brightness = world::light::brightness_at(world_map, pos, emitted);
        build_ladder(
            target,
            tile_for(options, id.face_textures().get(Side::Down)),
            metadata,
            own_brightness,
            bx,
            by,
            bz,
        );
        return;
    }

    if id.shape() == world::block::Shape::Lever {
        build_lever(target, world_map, metadata, pos, origin, options);
        return;
    }

    if id.shape() == world::block::Shape::Button {
        let bounds = block::button_bounds(metadata);
        build_bounded_box(
            target,
            world_map,
            id,
            bounds,
            id.face_textures(),
            pos,
            origin,
            options,
        );
        return;
    }

    if id.shape() == world::block::Shape::Plate {
        let bounds = block::plate_bounds(metadata);
        build_bounded_box(
            target,
            world_map,
            id,
            bounds,
            id.face_textures(),
            pos,
            origin,
            options,
        );
        return;
    }

    if id.shape() == world::block::Shape::Piston {
        build_bounded_box_turned(
            target,
            world_map,
            id,
            block::piston_base_bounds(metadata),
            block::piston_base_textures(id, metadata),
            Some(block::piston_facing(metadata)),
            pos,
            origin,
            options,
        );
        return;
    }

    if id.shape() == world::block::Shape::PistonHead {
        build_piston_head(
            target,
            world_map,
            id,
            metadata,
            pos,
            origin,
            piston_shaft_length,
            options,
        );
        return;
    }

    if id.shape() == world::block::Shape::PistonMoving {
        return;
    }

    if id.is_repeater() {
        build_repeater(target, world_map, id, metadata, pos, origin, options);
        return;
    }

    if id.is_door() {
        build_door(target, world_map, id, metadata, pos, origin, options);
        return;
    }

    if id.is_trapdoor() {
        let bounds = block::trapdoor_bounds(metadata);
        build_bounded_box(
            target,
            world_map,
            id,
            bounds,
            id.face_textures(),
            pos,
            origin,
            options,
        );
        return;
    }

    if id.is_stairs() {
        for bounds in block::stairs_boxes(metadata) {
            build_bounded_box(
                target,
                world_map,
                id,
                bounds,
                id.face_textures(),
                pos,
                origin,
                options,
            );
        }
        return;
    }

    if id.shape() == world::block::Shape::Bed {
        build_bed(target, world_map, id, metadata, pos, origin, options);
        return;
    }

    if id.is_cake() {
        let bounds = block::cake_bounds(metadata);
        let textures = block::cake_textures(metadata);
        build_bounded_box(
            target, world_map, id, bounds, textures, pos, origin, options,
        );
        return;
    }

    if id.is_liquid() {
        build_fluid(target, world_map, id, pos, origin, options);
        return;
    }

    let mut textures = id.face_textures();
    if id == Block::log {
        let side_tile = block::log_side_tile(metadata);
        textures.set(Side::North, side_tile);
        textures.set(Side::South, side_tile);
        textures.set(Side::West, side_tile);
        textures.set(Side::East, side_tile);
    } else if id == Block::leaves {
        textures = FaceTextures::init_fill(block::leaf_tile(metadata, options.fancy));
    } else if id == Block::wool {
        textures = FaceTextures::init_fill(block::wool_tile(metadata));
    } else if id == Block::slab || id == Block::slab_double {
        textures = block::slab_textures(metadata);
    } else if id == Block::furnace || id == Block::burning_furnace {
        textures = block::furnace_textures(id, metadata);
    } else if id == Block::dispenser {
        textures = block::dispenser_textures(metadata);
    } else if id == Block::pumpkin || id == Block::jack_o_lantern {
        textures = block::pumpkin_textures(id, metadata);
    } else if id == Block::chest {
        textures = block::chest_textures(chest_ring(world_map, pos));
    } else if id == Block::locked_chest {
        textures = block::locked_chest_textures(chest_ring(world_map, pos));
    } else if id == Block::farmland {
        textures = block::farmland_textures(metadata);
    } else if id == Block::grass {
        let above = world_map.get_block(pos.offset(0, 1, 0));
        let side_tile = block::grass_side_tile_for(above);
        textures.set(Side::North, side_tile);
        textures.set(Side::South, side_tile);
        textures.set(Side::West, side_tile);
        textures.set(Side::East, side_tile);
    }
    textures = textures_for(options, textures);

    let height_scale = id.height_scale();
    let inset = id.side_inset();

    for face in FACES {
        let nx = pos.x + face.normal[0];
        let ny = pos.y + face.normal[1];
        let nz = pos.z + face.normal[2];
        if !shows_face(options, world_map, id, BlockPos::new(nx, ny, nz), face.side) {
            continue;
        }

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

        let tint = anaglyph::tint(
            options.anaglyph,
            block_tint(
                colorizer,
                id,
                metadata,
                face.side,
                climate.temperature,
                climate.humidity,
            ),
        );
        let overlaid = options.fancy && id == Block::grass && tile == block::grass_side_tile;

        if options.smooth {
            let corner_brightness = smooth_brightness(world_map, face, pos, emitted);
            let mut colors = [[0u8; 4]; 4];
            for (i, brightness) in corner_brightness.iter().enumerate() {
                colors[i] = shade_color(face.shade * brightness, tint);
            }
            target.quad_shaded(positions, uvs, colors);

            if overlaid {
                let overlay_uvs = face_uvs(block::grass_side_overlay_tile, face.side, height_scale);
                let overlay_tint = anaglyph::tint(
                    options.anaglyph,
                    colorizer.grass_color(climate.temperature, climate.humidity),
                );
                let mut overlay_colors = [[0u8; 4]; 4];
                for (i, brightness) in corner_brightness.iter().enumerate() {
                    overlay_colors[i] = shade_color(face.shade * brightness, overlay_tint);
                }
                target.quad_shaded(positions, overlay_uvs, overlay_colors);
            }
            continue;
        }

        let partial_top = face.side == Side::Up && height_scale != 1.0 && !id.is_liquid();
        let brightness = if partial_top {
            world::light::brightness_at(world_map, pos, emitted)
        } else {
            world::light::brightness_at(world_map, BlockPos::new(nx, ny, nz), emitted)
        };

        target.quad(positions, uvs, shade_color(face.shade * brightness, tint));

        if overlaid {
            let overlay_uvs = face_uvs(block::grass_side_overlay_tile, face.side, height_scale);
            let overlay_tint = anaglyph::tint(
                options.anaglyph,
                colorizer.grass_color(climate.temperature, climate.humidity),
            );
            target.quad(
                positions,
                overlay_uvs,
                shade_color(face.shade * brightness, overlay_tint),
            );
        }
    }
}

pub fn build(world_map: &World, chunk: &Chunk, colorizer: &Colorizer, options: Options) -> Mesh {
    let mut mesh = Mesh::default();
    build_into(&mut mesh, world_map, chunk, colorizer, options);
    mesh
}

fn buried_cube(
    view: &ChunkView,
    chunk: &Chunk,
    id: Block,
    lx: usize,
    ly: usize,
    lz: usize,
) -> bool {
    if !id.is_opaque_cube() || id.shape() != world::block::Shape::Cube || id == Block::slab_double {
        return false;
    }
    if ly == 0 || ly + 1 >= HEIGHT {
        return false;
    }
    let x = lx as u32;
    let y = ly as u32;
    let z = lz as u32;
    if !chunk.get_block(x, y + 1, z).is_opaque_cube()
        || !chunk.get_block(x, y - 1, z).is_opaque_cube()
    {
        return false;
    }
    if lx > 0 && lx + 1 < WIDTH && lz > 0 && lz + 1 < WIDTH {
        return chunk.get_block(x + 1, y, z).is_opaque_cube()
            && chunk.get_block(x - 1, y, z).is_opaque_cube()
            && chunk.get_block(x, y, z + 1).is_opaque_cube()
            && chunk.get_block(x, y, z - 1).is_opaque_cube();
    }
    let wx = chunk.x * WIDTH as i32 + lx as i32;
    let wz = chunk.z * WIDTH as i32 + lz as i32;
    let wy = ly as i32;
    view.get_block(BlockPos::new(wx + 1, wy, wz))
        .is_opaque_cube()
        && view
            .get_block(BlockPos::new(wx - 1, wy, wz))
            .is_opaque_cube()
        && view
            .get_block(BlockPos::new(wx, wy, wz + 1))
            .is_opaque_cube()
        && view
            .get_block(BlockPos::new(wx, wy, wz - 1))
            .is_opaque_cube()
}

pub fn build_into(
    mesh: &mut Mesh,
    world_map: &World,
    chunk: &Chunk,
    colorizer: &Colorizer,
    options: Options,
) {
    mesh.clear_retaining_capacity();

    // The view holds a raw pointer to the cache, so keep it at a stable
    // address for as long as the view lives.
    let mut light_cache = if options.smooth {
        Some(Box::new(LightCache::default()))
    } else {
        None
    };
    let mut view = ChunkView::around(world_map, chunk.x, chunk.z);
    if let Some(cache) = light_cache.as_mut() {
        cache.reset();
        view.light_cache = Some(&mut **cache as *mut LightCache);
    }

    let base_x = chunk.x * WIDTH as i32;
    let base_z = chunk.z * WIDTH as i32;

    for lx in 0..WIDTH {
        for lz in 0..WIDTH {
            let climate = Climate {
                temperature: f64::from(chunk.get_temperature(lx as u32, lz as u32)),
                humidity: f64::from(chunk.get_humidity(lx as u32, lz as u32)),
            };
            for ly in 0..HEIGHT {
                let id = chunk.get_block(lx as u32, ly as u32, lz as u32);
                if id == Block::air {
                    continue;
                }
                if !options.all_faces && buried_cube(&view, chunk, id, lx, ly, lz) {
                    continue;
                }

                let bx = lx as f32;
                let by = ly as f32;
                let bz = lz as f32;

                let metadata = chunk.get_block_metadata(lx as u32, ly as u32, lz as u32);
                let target = if id.is_translucent() {
                    &mut mesh.translucent
                } else {
                    &mut mesh.solid
                };

                build_block_at(
                    target,
                    &view,
                    id,
                    metadata,
                    BlockPos::new(base_x + lx as i32, ly as i32, base_z + lz as i32),
                    [bx, by, bz],
                    colorizer,
                    climate,
                    options,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::world::block::Bounds;
    use rosebed_render_core::mesh_builder::Vertex;

    // Skipped: "a nether chunk meshes into lit geometry rather than a black
    // wall". It needs `world.NetherGenerator`, the density field and cave
    // carving from `src/world/gen/`, which are separate modules being ported
    // by other crates; nothing of that is mesher logic.

    fn approx(expected: f32, actual: f32, eps: f32) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn span_of(mesh: &Mesh, axis: usize) -> [f32; 2] {
        let mut lowest = f32::MAX;
        let mut highest = -f32::MAX;
        for v in &mesh.solid.vertices {
            let value = match axis {
                0 => v.x,
                1 => v.y,
                _ => v.z,
            };
            lowest = lowest.min(value);
            highest = highest.max(value);
        }
        [lowest, highest]
    }

    fn mesh_extent(mesh: &MeshBuilder, axis: usize) -> [f32; 2] {
        let mut low = f32::MAX;
        let mut high = -f32::MAX;
        for vertex in &mesh.vertices {
            let value = match axis {
                0 => vertex.x,
                1 => vertex.y,
                _ => vertex.z,
            };
            low = low.min(value);
            high = high.max(value);
        }
        [low, high]
    }

    fn uniform_quads(mesh: &MeshBuilder) -> bool {
        let mut i = 0;
        while i < mesh.vertices.len() {
            let first = mesh.vertices[i].color;
            for vertex in &mesh.vertices[i..i + 4] {
                if first != vertex.color {
                    return false;
                }
            }
            i += 4;
        }
        true
    }

    fn top_faces(mesh: &Mesh, height: f32) -> usize {
        let mut count = 0;
        let mut quad = 0;
        while quad * 4 < mesh.solid.vertices.len() {
            let corners = &mesh.solid.vertices[quad * 4..][0..4];
            let mut flat = true;
            for corner in corners {
                flat = flat && corner.y == height;
            }
            if flat {
                count += 1;
            }
            quad += 1;
        }
        count
    }

    fn corner_at(mesh: &MeshBuilder, quad: usize, at: [f32; 3]) -> Vertex {
        for corner in &mesh.vertices[quad * 4..][0..4] {
            if (corner.x - at[0]).abs() < 1.0e-5
                && (corner.y - at[1]).abs() < 1.0e-5
                && (corner.z - at[2]).abs() < 1.0e-5
            {
                return *corner;
            }
        }
        panic!("NoSuchCorner");
    }

    fn uv_at_lowest_x(quad: &[Vertex]) -> f32 {
        let mut lowest = quad[0];
        for vertex in quad {
            if vertex.x < lowest.x {
                lowest = *vertex;
            }
        }
        lowest.u
    }

    fn torch_mesh(world_map: &mut World, metadata: u8) -> Mesh {
        let chunk = world_map.get_chunk_mut(0, 0).unwrap();
        chunk.set_block(8, 1, 8, Block::torch);
        chunk.set_block_metadata(8, 1, 8, metadata);
        world::light::relight_chunk(world_map, 0, 0);
        build(
            world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        )
    }

    fn fire_mesh(world_map: &mut World, ground: Block) -> Mesh {
        let chunk = world_map.get_chunk_mut(0, 0).unwrap();
        chunk.set_block(8, 1, 8, ground);
        chunk.set_block(8, 2, 8, Block::fire);
        world::light::relight_chunk(world_map, 0, 0);
        build(
            world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        )
    }

    fn door_mesh(world_map: &mut World, metadata: u8) -> Mesh {
        let chunk = world_map.get_chunk_mut(0, 0).unwrap();
        chunk.set_block(8, 1, 8, Block::door_wood);
        chunk.set_block_metadata(8, 1, 8, metadata);
        world::light::relight_chunk(world_map, 0, 0);
        build(
            world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        )
    }

    fn trapdoor_mesh(world_map: &mut World, metadata: u8, options: Options) -> Mesh {
        let chunk = world_map.get_chunk_mut(0, 0).unwrap();
        chunk.set_block(8, 1, 8, Block::trapdoor);
        chunk.set_block_metadata(8, 1, 8, metadata);
        world::light::relight_chunk(world_map, 0, 0);
        build(
            world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            options,
        )
    }

    fn stairs_mesh(world_map: &mut World, metadata: u8, options: Options) -> Mesh {
        let chunk = world_map.get_chunk_mut(0, 0).unwrap();
        chunk.set_block(8, 1, 8, Block::stairs_cobblestone);
        chunk.set_block_metadata(8, 1, 8, metadata);
        world::light::relight_chunk(world_map, 0, 0);
        build(
            world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            options,
        )
    }

    fn piston_head_mesh(world_map: &World, metadata: u8, mesh: &mut MeshBuilder) {
        let view = ChunkView::around(world_map, 0, 0);
        build_piston_head(
            mesh,
            &view,
            Block::piston_head,
            metadata,
            BlockPos::new(0, 0, 0),
            [0.0, 0.0, 0.0],
            piston_shaft_length,
            Options::default(),
        );
    }

    fn build_piston_base(mesh: &mut MeshBuilder, world_map: &World, metadata: u8, facing: Side) {
        let view = ChunkView::around(world_map, 0, 0);
        build_bounded_box_turned(
            mesh,
            &view,
            Block::piston,
            block::piston_base_bounds(metadata),
            block::piston_base_textures(Block::piston, metadata),
            Some(facing),
            BlockPos::new(0, 0, 0),
            [0.0, 0.0, 0.0],
            Options::default(),
        );
    }

    fn wire_world_map() -> World {
        let mut world_map = World::init();

        let chunk = world_map.create_chunk(0, 0);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                chunk.set_block(x as u32, 0, z as u32, Block::stone);
            }
        }
        chunk.set_block(8, 1, 8, Block::redstone_wire);
        world_map
    }

    fn wire_mesh(world_map: &mut World, metadata: u8) -> Mesh {
        world::light::relight_chunk(world_map, 0, 0);
        world_map
            .get_chunk_mut(0, 0)
            .unwrap()
            .set_block_metadata(8, 1, 8, metadata);
        build(
            world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        )
    }

    fn dust_vertices(mesh: &Mesh) -> Vec<Vertex> {
        let mut found = Vec::new();
        for v in &mesh.solid.vertices {
            if v.y == 1.0 + wire_lift {
                found.push(*v);
            }
        }
        found
    }

    fn dust_reaches_tile_edge(mesh: &Mesh, edge: f32) -> bool {
        dust_vertices(mesh).iter().any(|v| v.u == edge)
    }

    fn bed_mesh(facing: u8, pillow: bool) -> MeshBuilder {
        let mut world_map = rosebed_chunk_view::testing::flat_world(64);

        let metadata: u8 = facing | if pillow { block::bed_pillow_bit } else { 0 };
        let step = block::bed_step(facing);
        world_map.set_block(BlockPos::new(8, 64, 8), Block::bed);
        world_map.set_block_metadata(BlockPos::new(8, 64, 8), metadata);
        world_map.set_block(BlockPos::new(8 + step[0], 64, 8 + step[1]), Block::bed);
        world_map.set_block_metadata(
            BlockPos::new(8 + step[0], 64, 8 + step[1]),
            facing | block::bed_pillow_bit,
        );
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mut mesh = MeshBuilder::default();
        let view = ChunkView::around(&world_map, 0, 0);
        build_bed(
            &mut mesh,
            &view,
            Block::bed,
            metadata,
            BlockPos::new(8, 64, 8),
            [8.0, 64.0, 8.0],
            Options::default(),
        );
        mesh
    }

    #[test]
    fn each_cross_plane_repeats_its_texture_on_the_reversed_back_face() {
        let mut mesh = MeshBuilder::default();

        build_cross(&mut mesh, 12, colorizer::WHITE, 1.0, 0.0, 0.0, 0.0);
        assert_eq!(16, mesh.vertices.len());

        for plane in [0usize, 8] {
            let front = &mesh.vertices[plane..plane + 4];
            let back = &mesh.vertices[plane + 4..plane + 8];
            for i in 0..4 {
                let opposite = front[3 - i];
                approx(opposite.x, back[i].x, 1.0e-6);
                approx(opposite.y, back[i].y, 1.0e-6);
                approx(opposite.z, back[i].z, 1.0e-6);

                approx(front[i].u, back[i].u, 1.0e-6);
                approx(front[i].v, back[i].v, 1.0e-6);
            }
        }
    }

    #[test]
    fn a_chunk_far_from_the_origin_keeps_full_precision_block_geometry() {
        let mut world_map = World::init();

        let far = 59999999i32.div_euclid(WIDTH as i32);
        world_map
            .create_chunk(far, far)
            .set_block(1, 1, 1, Block::stone);

        world::light::relight_chunk(&mut world_map, far, far);
        let mesh = build(
            &world_map,
            world_map.get_chunk(far, far).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let mut low = f32::MAX;
        let mut high = -f32::MAX;
        for vertex in &mesh.solid.vertices {
            low = low.min(vertex.x);
            high = high.max(vertex.x);
        }

        assert_eq!(6 * 4, mesh.solid.vertices.len());
        assert_eq!(1.0, low);
        assert_eq!(2.0, high);
    }

    #[test]
    fn a_block_enclosed_far_from_the_origin_still_culls_every_face() {
        let mut world_map = World::init();

        let far = 59999999i32.div_euclid(WIDTH as i32);
        let chunk = world_map.create_chunk(far, far);
        for x in 1..4 {
            for y in 1..4 {
                for z in 1..4 {
                    chunk.set_block(x, y, z, Block::stone);
                }
            }
        }

        world::light::relight_chunk(&mut world_map, far, far);
        let mesh = build(
            &world_map,
            world_map.get_chunk(far, far).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(6 * 9 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn a_cross_shaped_plant_emits_both_faces_of_both_diagonals_so_culling_keeps_it_visible() {
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(0, 0, 0, Block::tall_grass);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(4 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn a_solid_neighbor_does_not_cull_a_cross_shaped_plant() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(0, 0, 0, Block::stone);
        chunk.set_block(1, 0, 0, Block::tall_grass);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(6 * 4 + 4 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn a_snow_layer_renders_as_a_thin_partial_height_cube() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(0, 1, 0, Block::stone);
        chunk.set_block(0, 2, 0, Block::snow_layer);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let mut max_y: f32 = 0.0;
        for v in &mesh.solid.vertices {
            if v.y > 2.0 && v.y < 3.0 {
                max_y = max_y.max(v.y);
            }
        }
        approx(2.125, max_y, 1.0e-5);
    }

    #[test]
    fn a_cactus_pulls_its_four_sides_in_by_a_sixteenth_and_keeps_its_top_and_bottom_full() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::cactus);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let near: f32 = 8.0 + 1.0 / 16.0;
        let far: f32 = 9.0 - 1.0 / 16.0;

        for v in &mesh.solid.vertices[0..8] {
            assert!(v.x == 8.0 || v.x == 9.0);
            assert!(v.z == 8.0 || v.z == 9.0);
        }
        for v in &mesh.solid.vertices[2 * 4..][0..4] {
            approx(near, v.z, 1.0e-6);
            assert!(v.x == 8.0 || v.x == 9.0);
            assert!(v.y == 0.0 || v.y == 1.0);
        }
        for v in &mesh.solid.vertices[3 * 4..][0..4] {
            approx(far, v.z, 1.0e-6);
        }
        for v in &mesh.solid.vertices[4 * 4..][0..4] {
            approx(near, v.x, 1.0e-6);
        }
        for v in &mesh.solid.vertices[5 * 4..][0..4] {
            approx(far, v.x, 1.0e-6);
        }
    }

    #[test]
    fn a_cactus_leaves_the_top_face_of_the_sand_under_it_visible() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::sand);
        chunk.set_block(8, 1, 8, Block::cactus);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!((6 + 5) * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn a_lone_block_emits_all_6_faces() {
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(0, 0, 0, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(6 * 4, mesh.solid.vertices.len());
        assert_eq!(6 * 6, mesh.solid.indices.len());
    }

    #[test]
    fn each_cube_face_carries_its_own_directional_shade() {
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(8, 0, 8, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let expected = [6u8, 255, 204, 204, 153, 153];
        for (face, level) in expected.iter().enumerate() {
            for v in &mesh.solid.vertices[face * 4..][0..4] {
                assert_eq!([*level, *level, *level, 255], v.color);
            }
        }
    }

    #[test]
    fn a_cross_shaped_plant_is_not_directionally_shaded() {
        let mut world_map = World::init();
        world_map.create_chunk(0, 0).set_block(0, 0, 0, Block::rose);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        for v in &mesh.solid.vertices {
            assert_eq!([255, 255, 255, 255], v.color);
        }
    }

    #[test]
    fn adjacent_blocks_cull_their_shared_face() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(0, 0, 0, Block::stone);
        chunk.set_block(1, 0, 0, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(10 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn an_all_air_chunk_produces_an_empty_mesh() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(0, mesh.solid.vertices.len());
    }

    #[test]
    fn a_block_at_a_chunk_boundary_culls_its_face_against_a_loaded_neighbor_chunk() {
        let mut world_map = World::init();
        let a = world_map.create_chunk(0, 0);
        a.set_block(15, 0, 0, Block::stone);
        let b = world_map.create_chunk(1, 0);
        b.set_block(0, 0, 0, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(5 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn only_the_grass_blocks_top_face_takes_the_biome_tint() {
        let table = vec![[100u8, 200, 50]; 256 * 256];
        let colorizer = Colorizer {
            grass: std::borrow::Cow::Borrowed(&table),
            foliage: std::borrow::Cow::Borrowed(&table),
        };

        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(8, 0, 8, Block::grass);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer,
            Options::default(),
        );

        assert_eq!([100, 200, 50, 255], mesh.solid.vertices[1 * 4].color);
        assert_eq!([204, 204, 204, 255], mesh.solid.vertices[2 * 4].color);
    }

    #[test]
    fn birch_leaves_take_the_fixed_foliage_color_instead_of_the_biome_lookup() {
        let table = vec![[100u8, 200, 50]; 256 * 256];
        let colorizer = Colorizer {
            grass: std::borrow::Cow::Borrowed(&table),
            foliage: std::borrow::Cow::Borrowed(&table),
        };

        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::leaves);
        chunk.set_block_metadata(8, 0, 8, 2);
        chunk.set_block(11, 0, 11, Block::leaves);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer,
            Options::default(),
        );

        let birch_top = mesh.solid.vertices[1 * 4].color;
        let oak_top = mesh.solid.vertices[(6 + 1) * 4].color;
        assert_eq!(
            [
                colorizer::BIRCH[0],
                colorizer::BIRCH[1],
                colorizer::BIRCH[2],
                255
            ],
            birch_top
        );
        assert_eq!([100, 200, 50, 255], oak_top);
    }

    #[test]
    fn water_builds_into_the_translucent_pass_not_the_solid_one() {
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(8, 0, 8, Block::stationary_water);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(0, mesh.solid.vertices.len());
        assert_eq!(6 * 4, mesh.translucent.vertices.len());
    }

    #[test]
    fn touching_water_faces_are_culled_but_the_surface_between_water_and_air_is_not() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stationary_water);
        chunk.set_block(8, 1, 8, Block::stationary_water);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(10 * 4, mesh.translucent.vertices.len());
    }

    #[test]
    fn a_solid_block_keeps_the_face_it_shares_with_water() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(8, 1, 8, Block::stationary_water);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(6 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn fancy_leaves_keep_the_face_two_leaf_blocks_share_fast_leaves_cull_it() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::leaves);
        chunk.set_block(9, 0, 8, Block::leaves);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let fast = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );
        let fancy = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options {
                fancy: true,
                ..Options::default()
            },
        );

        assert_eq!(10 * 4, fast.solid.vertices.len());
        assert_eq!(12 * 4, fancy.solid.vertices.len());
    }

    #[test]
    fn leaves_never_cull_a_neighbouring_blocks_face() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(9, 0, 8, Block::leaves);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options {
                fancy: true,
                ..Options::default()
            },
        );

        assert_eq!(11 * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn an_unobstructed_face_lights_all_four_corners_the_same() {
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(8, 0, 8, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let view = ChunkView::around(&world_map, 0, 0);
        let corners = smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(8, 0, 8), 0);
        for corner in corners {
            approx(1.0, corner, 1.0e-6);
        }
    }

    #[test]
    fn a_block_beside_the_face_darkens_the_two_corners_nearest_it() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(9, 1, 8, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let view = ChunkView::around(&world_map, 0, 0);
        let corners = smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(8, 0, 8), 0);

        approx(1.0, corners[3], 1.0e-6);
        approx(1.0, corners[2], 1.0e-6);
        assert!(corners[1] < 1.0);
        assert!(corners[0] < 1.0);
        approx(corners[1], corners[0], 1.0e-6);
    }

    #[test]
    fn a_diagonal_block_darkens_only_the_corner_it_touches() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(9, 1, 9, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let view = ChunkView::around(&world_map, 0, 0);
        let corners = smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(8, 0, 8), 0);

        let dark = world::light::brightness_at(&world_map, BlockPos::new(9, 1, 9), 0);
        approx((3.0 + dark) / 4.0, corners[0], 1.0e-6);
        approx(1.0, corners[3], 1.0e-6);
        approx(1.0, corners[2], 1.0e-6);
        approx(1.0, corners[1], 1.0e-6);
    }

    #[test]
    fn two_solid_edges_hide_whatever_is_diagonally_behind_them() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(9, 1, 8, Block::stone);
        chunk.set_block(8, 1, 9, Block::stone);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let view = ChunkView::around(&world_map, 0, 0);
        let corners = smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(8, 0, 8), 0);

        let dark = world::light::brightness_at(&world_map, BlockPos::new(9, 1, 8), 0);
        assert!(world::light::brightness_at(&world_map, BlockPos::new(9, 1, 9), 0) > dark);
        approx((1.0 + 3.0 * dark) / 4.0, corners[0], 1.0e-6);
    }

    #[test]
    fn a_seam_face_needs_its_neighbour_lit_before_it_shades_correctly() {
        let mut world_map = World::init();

        let near = world_map.create_chunk(0, 0);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                near.set_block(x as u32, 0, z as u32, Block::stone);
            }
        }
        let far = world_map.create_chunk(1, 0);
        for x in 0..WIDTH {
            for z in 0..WIDTH {
                far.set_block(x as u32, 0, z as u32, Block::stone);
            }
        }

        world::light::relight_chunk(&mut world_map, 0, 0);
        let unlit_neighbour = {
            let view = ChunkView::around(&world_map, 0, 0);
            smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(15, 0, 8), 0)
        };
        assert!(unlit_neighbour[1] < 1.0);
        assert!(unlit_neighbour[0] < 1.0);

        world::light::relight_chunk(&mut world_map, 1, 0);
        let lit_neighbour = {
            let view = ChunkView::around(&world_map, 0, 0);
            smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(15, 0, 8), 0)
        };
        let interior = {
            let view = ChunkView::around(&world_map, 0, 0);
            smooth_brightness(&view, FACES[Side::Up as usize], BlockPos::new(8, 0, 8), 0)
        };
        for (seam, inside) in lit_neighbour.into_iter().zip(interior) {
            approx(1.0, seam, 1.0e-6);
            approx(inside, seam, 1.0e-6);
        }
    }

    #[test]
    fn smooth_lighting_varies_a_faces_vertex_colors_flat_lighting_does_not() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(9, 1, 8, Block::stone);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let flat = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );
        let smooth = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options {
                smooth: true,
                ..Options::default()
            },
        );

        assert_eq!(flat.solid.vertices.len(), smooth.solid.vertices.len());
        assert!(!uniform_quads(&smooth.solid));
        assert!(uniform_quads(&flat.solid));
    }

    #[test]
    fn a_water_surface_surrounded_by_sources_sits_one_ninth_below_the_block_top() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 7..10 {
            for z in 7..10 {
                chunk.set_block(x, 0, z, Block::stationary_water);
            }
        }

        let view = ChunkView::around(&world_map, 0, 0);
        let height = fluid_corner_height(&view, BlockPos::new(8, 0, 8), Material::Water);
        approx(8.0 / 9.0, height, 1.0e-6);
    }

    #[test]
    fn water_under_more_water_fills_its_block_completely() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stationary_water);
        chunk.set_block(8, 1, 8, Block::stationary_water);

        let view = ChunkView::around(&world_map, 0, 0);
        assert_eq!(
            1.0,
            fluid_corner_height(&view, BlockPos::new(8, 0, 8), Material::Water)
        );
    }

    #[test]
    fn a_shallower_flowing_block_pulls_the_surface_corner_it_shares_down() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 7..10 {
            for z in 7..10 {
                chunk.set_block(x, 0, z, Block::stationary_water);
            }
        }
        chunk.set_block_metadata(9, 0, 9, 6);

        let view = ChunkView::around(&world_map, 0, 0);
        let shared = fluid_corner_height(&view, BlockPos::new(9, 0, 9), Material::Water);
        let away = fluid_corner_height(&view, BlockPos::new(8, 0, 8), Material::Water);
        assert!(shared < away);
    }

    #[test]
    fn a_flowing_surface_slopes_across_the_block_a_level_one_does_not() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(7, 1, 8, Block::stone);
        for x in 8..12 {
            chunk.set_block(x, 0, 8, Block::stone);
            chunk.set_block(x, 1, 8, Block::stationary_water);
            chunk.set_block_metadata(x, 1, 8, (x - 8) as u8);
        }

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let mut lowest: f32 = 100.0;
        let mut highest: f32 = -100.0;
        for vertex in &mesh.translucent.vertices {
            if vertex.y <= 1.0 {
                continue;
            }
            lowest = lowest.min(vertex.y);
            highest = highest.max(vertex.y);
        }
        assert!(highest - lowest > 0.05);
        assert!(highest < 2.0);
    }

    #[test]
    fn a_torch_is_a_tip_quad_plus_four_sides_and_burns_at_full_brightness() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = torch_mesh(&mut world_map, 5);

        assert_eq!(5 * 4, mesh.solid.vertices.len());
        for v in &mesh.solid.vertices {
            assert_eq!([255, 255, 255, 255], v.color);
        }
    }

    #[test]
    fn a_standing_torch_is_centred_in_its_block_and_reaches_its_tip_at_ten_sixteenths() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = torch_mesh(&mut world_map, 5);

        let across = span_of(&mesh, 0);
        approx(8.0, across[0], 1.0e-5);
        approx(9.0, across[1], 1.0e-5);
        assert_eq!(across, span_of(&mesh, 2));

        let upright = span_of(&mesh, 1);
        approx(1.0, upright[0], 1.0e-5);
        approx(2.0, upright[1], 1.0e-5);

        for v in &mesh.solid.vertices[0..4] {
            approx(1.0 + torch_tip, v.y, 1.0e-5);
        }
    }

    #[test]
    fn a_wall_torch_shifts_toward_its_wall_and_leans_its_foot_further_into_it() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let west = torch_mesh(&mut world_map, 1);
        let along_west = span_of(&west, 0);
        approx(7.5, along_west[0], 1.0e-5);
        approx(8.9, along_west[1], 1.0e-5);

        let east = torch_mesh(&mut world_map, 2);
        let along_east = span_of(&east, 0);
        approx(8.1, along_east[0], 1.0e-5);
        approx(9.5, along_east[1], 1.0e-5);

        let north = torch_mesh(&mut world_map, 3);
        assert_eq!(along_west, span_of(&north, 2));

        let south = torch_mesh(&mut world_map, 4);
        assert_eq!(along_east, span_of(&south, 2));
    }

    #[test]
    fn a_wall_torch_is_lifted_so_its_foot_meets_the_wall_above_the_floor() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = torch_mesh(&mut world_map, 1);

        let upright = span_of(&mesh, 1);
        approx(1.2, upright[0], 1.0e-5);
        approx(2.2, upright[1], 1.0e-5);
    }

    #[test]
    fn a_torch_samples_only_its_own_tile_with_the_tip_taking_the_flame_end_of_it() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = torch_mesh(&mut world_map, 5);

        let uv = atlas::tile_uv(Block::torch.face_textures().get(Side::Down));
        for v in &mesh.solid.vertices {
            assert!(v.u >= uv.u0 - 1.0e-6 && v.u <= uv.u1 + 1.0e-6);
            assert!(v.v >= uv.v0 - 1.0e-6 && v.v <= uv.v1 + 1.0e-6);
        }
        for v in &mesh.solid.vertices[0..4] {
            assert!(v.u >= uv.u0 + 7.0 / 256.0 - 1.0e-6);
            assert!(v.u <= uv.u0 + 9.0 / 256.0 + 1.0e-6);
        }
    }

    #[test]
    fn fancy_graphics_lays_a_biome_tinted_overlay_over_each_grass_side() {
        let table = vec![[100u8, 200, 50]; 256 * 256];
        let colorizer = Colorizer {
            grass: std::borrow::Cow::Borrowed(&table),
            foliage: std::borrow::Cow::Borrowed(&table),
        };

        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(8, 0, 8, Block::grass);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let plain = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer,
            Options::default(),
        );
        let fancy = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer,
            Options {
                fancy: true,
                ..Options::default()
            },
        );

        assert_eq!(6 * 4, plain.solid.vertices.len());
        assert_eq!(10 * 4, fancy.solid.vertices.len());

        let overlay = atlas::tile_uv(block::grass_side_overlay_tile);
        let first_overlay = fancy.solid.vertices[3 * 4];
        approx(overlay.u1, first_overlay.u, 1.0e-6);
        assert_eq!(shade_color(0.8, [100, 200, 50]), first_overlay.color);
        assert_eq!(
            shade_color(0.8, colorizer::WHITE),
            fancy.solid.vertices[2 * 4].color
        );
    }

    #[test]
    fn snow_on_top_swaps_the_grass_sides_for_the_snow_side_overlay_and_all() {
        let table = vec![[100u8, 200, 50]; 256 * 256];
        let colorizer = Colorizer {
            grass: std::borrow::Cow::Borrowed(&table),
            foliage: std::borrow::Cow::Borrowed(&table),
        };

        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::grass);
        chunk.set_block(8, 1, 8, Block::snow_layer);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer,
            Options {
                fancy: true,
                ..Options::default()
            },
        );

        let snow_side = atlas::tile_uv(block::grass_side_tile_for(Block::snow_layer));
        let mut sides: usize = 0;
        for vertex in &mesh.solid.vertices {
            if vertex.v >= snow_side.v0 - 1.0e-6
                && vertex.v <= snow_side.v1 + 1.0e-6
                && vertex.u >= snow_side.u0 - 1.0e-6
                && vertex.u <= snow_side.u1 + 1.0e-6
            {
                sides += 1;
            }
        }
        assert!(sides >= 4 * 4);

        let overlay = atlas::tile_uv(block::grass_side_overlay_tile);
        for vertex in &mesh.solid.vertices {
            let on_overlay = vertex.u >= overlay.u0 - 1.0e-6
                && vertex.u <= overlay.u1 + 1.0e-6
                && vertex.v >= overlay.v0 - 1.0e-6
                && vertex.v <= overlay.v1 + 1.0e-6;
            assert!(!on_overlay);
        }
    }

    #[test]
    fn a_snow_layers_sides_show_only_the_bottom_slice_of_its_texture() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(0, 1, 0, Block::stone);
        chunk.set_block(0, 2, 0, Block::snow_layer);

        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let uv = atlas::tile_uv(Block::snow_layer.face_textures().get(Side::North));
        let slice = uv.v1 - (uv.v1 - uv.v0) * Block::snow_layer.height_scale();

        let mut sides: usize = 0;
        let mut quad: usize = 0;
        while quad * 4 < mesh.solid.vertices.len() {
            let corners = &mesh.solid.vertices[quad * 4..][0..4];

            let mut spans_snow = false;
            for corner in corners {
                spans_snow = spans_snow || corner.y == 2.125;
            }
            if !spans_snow {
                quad += 1;
                continue;
            }

            let mut upright = false;
            for corner in corners {
                upright = upright || corner.y == 2.0;
            }
            if !upright {
                quad += 1;
                continue;
            }

            sides += 1;
            for corner in corners {
                let want = if corner.y == 2.0 { uv.v1 } else { slice };
                approx(want, corner.v, 1.0e-6);
            }
            quad += 1;
        }
        assert_eq!(4, sides);
    }

    #[test]
    fn a_door_keeps_all_six_faces_thin_across_the_way_it_hangs() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = door_mesh(&mut world_map, 1);

        assert_eq!(6 * 4, mesh.solid.vertices.len());

        let across = span_of(&mesh, 2);
        approx(8.0, across[0], 1.0e-5);
        approx(8.0 + block::door_thickness, across[1], 1.0e-5);

        let along = span_of(&mesh, 0);
        approx(8.0, along[0], 1.0e-5);
        approx(9.0, along[1], 1.0e-5);

        let upright = span_of(&mesh, 1);
        approx(1.0, upright[0], 1.0e-5);
        approx(2.0, upright[1], 1.0e-5);
    }

    #[test]
    fn opening_a_door_swings_its_mesh_onto_the_other_axis() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = door_mesh(&mut world_map, 1 | block::door_open_bit);

        let across = span_of(&mesh, 0);
        approx(9.0 - block::door_thickness, across[0], 1.0e-5);
        approx(9.0, across[1], 1.0e-5);
        approx(1.0, span_of(&mesh, 2)[1] - span_of(&mesh, 2)[0], 1.0e-5);
    }

    #[test]
    fn a_doors_narrow_sides_sample_only_the_slice_of_the_tile_they_cover() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = door_mesh(&mut world_map, 1);

        let uv = atlas::tile_uv(Block::door_wood.face_textures().get(Side::North));
        let slice = (uv.u1 - uv.u0) * block::door_thickness;

        let west = &mesh.solid.vertices[4 * 4..][0..4];
        let mut lowest = f32::MAX;
        let mut highest = -f32::MAX;
        for vertex in west {
            assert!(vertex.u >= uv.u0 - 1.0e-6 && vertex.u <= uv.u1 + 1.0e-6);
            lowest = lowest.min(vertex.u);
            highest = highest.max(vertex.u);
        }
        approx(slice, highest - lowest, 1.0e-6);
    }

    #[test]
    fn a_doors_two_faces_keep_the_same_side_of_the_tile_facing_the_same_way() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = door_mesh(&mut world_map, 1);

        let uv = atlas::tile_uv(Block::door_wood.face_textures().get(Side::North));
        let north = uv_at_lowest_x(&mesh.solid.vertices[2 * 4..][0..4]);
        let south = uv_at_lowest_x(&mesh.solid.vertices[3 * 4..][0..4]);

        approx(uv.u1, north, 1.0e-6);
        approx(uv.u1, south, 1.0e-6);
    }

    #[test]
    fn a_shut_trapdoor_is_a_slab_across_the_floor_of_its_block() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = trapdoor_mesh(&mut world_map, 0, Options::default());

        assert_eq!(6 * 4, mesh.solid.vertices.len());

        let upright = span_of(&mesh, 1);
        approx(1.0, upright[0], 1.0e-5);
        approx(1.0 + block::trapdoor_thickness, upright[1], 1.0e-5);

        for axis in [0usize, 2] {
            let across = span_of(&mesh, axis);
            approx(8.0, across[0], 1.0e-5);
            approx(9.0, across[1], 1.0e-5);
        }
    }

    #[test]
    fn an_open_trapdoor_stands_upright_against_its_wall() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = trapdoor_mesh(&mut world_map, block::trapdoor_open_bit, Options::default());

        let upright = span_of(&mesh, 1);
        approx(1.0, upright[0], 1.0e-5);
        approx(2.0, upright[1], 1.0e-5);

        let across = span_of(&mesh, 2);
        approx(9.0 - block::trapdoor_thickness, across[0], 1.0e-5);
        approx(9.0, across[1], 1.0e-5);
    }

    #[test]
    fn a_trapdoor_keeps_the_faces_that_stop_short_of_the_block_and_culls_the_rest() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 0, 8, Block::stone);
        chunk.set_block(8, 2, 8, Block::stone);

        let mesh = trapdoor_mesh(&mut world_map, 0, Options::default());

        assert_eq!((6 + 6 + 5) * 4, mesh.solid.vertices.len());

        let mut lowest = f32::MAX;
        for vertex in &mesh.solid.vertices {
            if vertex.y > 1.0 && vertex.y < 2.0 {
                lowest = lowest.min(vertex.y);
            }
        }
        approx(1.0 + block::trapdoor_thickness, lowest, 1.0e-5);
    }

    #[test]
    fn a_trapdoors_sides_show_only_the_slice_of_the_tile_they_cover() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = trapdoor_mesh(&mut world_map, 0, Options::default());

        let uv = atlas::tile_uv(Block::trapdoor.face_textures().get(Side::North));
        let slice = (uv.v1 - uv.v0) * block::trapdoor_thickness;

        let north = &mesh.solid.vertices[2 * 4..][0..4];
        let mut lowest = f32::MAX;
        let mut highest = -f32::MAX;
        for vertex in north {
            lowest = lowest.min(vertex.v);
            highest = highest.max(vertex.v);
        }
        approx(uv.v1, highest, 1.0e-6);
        approx(slice, highest - lowest, 1.0e-6);
    }

    #[test]
    fn a_slab_stands_half_a_block_tall_and_keeps_its_top_face_when_buried() {
        let mut world_map = World::init();
        world_map.create_chunk(0, 0).set_block(8, 1, 8, Block::slab);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let open = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );
        assert_eq!(6 * 4, open.solid.vertices.len());

        let mut highest = -f32::MAX;
        for vertex in &open.solid.vertices {
            highest = highest.max(vertex.y);
        }
        approx(1.5, highest, 1.0e-5);

        world_map
            .get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 2, 8, Block::stone);
        world::light::relight_chunk(&mut world_map, 0, 0);
        let buried = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(1, top_faces(&buried, 1.5));
        assert_eq!(1, top_faces(&open, 1.5));
    }

    #[test]
    fn slabs_of_one_id_hide_the_sides_they_share_unlike_a_slab_beside_a_double_slab() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 1, 8, Block::slab);
        chunk.set_block(9, 1, 8, Block::slab);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let paired = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );
        assert_eq!(10 * 4, paired.solid.vertices.len());

        world_map
            .get_chunk_mut(0, 0)
            .unwrap()
            .set_block(9, 1, 8, Block::slab_double);
        world::light::relight_chunk(&mut world_map, 0, 0);
        let mixed = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );
        assert_eq!(11 * 4, mixed.solid.vertices.len());
    }

    #[test]
    fn a_slabs_sides_show_the_bottom_half_of_the_tile_as_the_double_slabs_seam_requires() {
        let mut world_map = World::init();
        world_map.create_chunk(0, 0).set_block(8, 1, 8, Block::slab);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let uv = atlas::tile_uv(block::slab_textures(block::slab_stone).get(Side::North));
        let middle = uv.v1 - (uv.v1 - uv.v0) * 0.5;

        let mut sides: usize = 0;
        let mut quad: usize = 0;
        while quad * 4 < mesh.solid.vertices.len() {
            let corners = &mesh.solid.vertices[quad * 4..][0..4];
            let mut upright = false;
            for corner in corners {
                upright = upright || corner.y == 1.5;
            }
            let mut grounded = false;
            for corner in corners {
                grounded = grounded || corner.y == 1.0;
            }
            if !upright || !grounded {
                quad += 1;
                continue;
            }

            sides += 1;
            for corner in corners {
                let want = if corner.y == 1.0 { uv.v1 } else { middle };
                approx(want, corner.v, 1.0e-6);
            }
            quad += 1;
        }
        assert_eq!(4, sides);
    }

    #[test]
    fn a_slab_in_hand_is_the_bottom_half_of_its_block_not_a_whole_cube() {
        let boxes = Block::slab.item_render_boxes();
        assert_eq!(1, boxes.len());
        assert_eq!([0.0, 0.0, 0.0], boxes[0].min);
        assert_eq!([1.0, 0.5, 1.0], boxes[0].max);

        let whole = Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };
        assert_eq!(&[whole], Block::slab_double.item_render_boxes());

        let mut mesh = MeshBuilder::default();
        build_box_cube(
            &mut mesh,
            [0.0, 0.0, 0.0],
            1.0,
            boxes[0],
            Block::slab.face_textures(),
            0.0,
            Lit::default(),
        );

        let mut lowest = f32::MAX;
        let mut highest = -f32::MAX;
        for vertex in &mesh.vertices {
            lowest = lowest.min(vertex.y);
            highest = highest.max(vertex.y);
        }
        approx(-0.5, lowest, 1.0e-6);
        approx(0.0, highest, 1.0e-6);
    }

    #[test]
    fn a_slabs_metadata_reaches_the_mesh_as_the_texture_it_was_cut_from() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 1, 8, Block::slab);
        chunk.set_block_metadata(8, 1, 8, block::slab_wood);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let uv = atlas::tile_uv(block::slab_textures(block::slab_wood).get(Side::Up));
        let mut matched = false;
        for vertex in &mesh.solid.vertices {
            if vertex.y == 1.5 && (vertex.u - uv.u0).abs() < 1.0e-6 {
                matched = true;
            }
        }
        assert!(matched);
    }

    #[test]
    fn a_stairs_inner_faces_are_lit_like_the_air_around_it_not_black() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for x in 0..16 {
            for z in 0..16 {
                chunk.set_block(x, 0, z, Block::stone);
            }
        }

        let mesh = stairs_mesh(&mut world_map, 3, Options::default());

        let mut inner_riser: Option<[u8; 4]> = None;
        let mut outer_wall: Option<[u8; 4]> = None;

        let mut quad: usize = 0;
        while quad * 4 < mesh.solid.vertices.len() {
            let corners = &mesh.solid.vertices[quad * 4..][0..4];

            let mut above_floor = false;
            for corner in corners {
                above_floor = above_floor || corner.y > 1.0;
            }
            if !above_floor {
                quad += 1;
                continue;
            }

            for corner in corners {
                assert!(corner.color[0] > 0);
            }

            let mut flat_z: Option<f32> = Some(corners[0].z);
            for corner in corners {
                if corner.z != corners[0].z {
                    flat_z = None;
                }
            }
            let Some(plane) = flat_z else {
                quad += 1;
                continue;
            };
            if plane == 8.5 {
                inner_riser = Some(corners[0].color);
            }
            if plane == 8.0 {
                outer_wall = Some(corners[0].color);
            }
            quad += 1;
        }

        assert!(inner_riser.is_some());
        assert!(outer_wall.is_some());
        assert_eq!(outer_wall.unwrap(), inner_riser.unwrap());
    }

    #[test]
    fn a_stair_in_the_open_draws_both_of_its_halves() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = stairs_mesh(&mut world_map, 3, Options::default());

        assert_eq!(12 * 4, mesh.solid.vertices.len());

        let mut tread = f32::MAX;
        let mut highest = -f32::MAX;
        for vertex in &mesh.solid.vertices {
            if vertex.y > 1.0 {
                tread = tread.min(vertex.y);
            }
            highest = highest.max(vertex.y);
        }
        approx(1.5, tread, 1.0e-5);
        approx(2.0, highest, 1.0e-5);
    }

    #[test]
    fn a_stair_turns_its_tall_half_to_the_side_its_metadata_names() {
        for (metadata, axis, near) in [
            (0u8, 0usize, false),
            (1, 0, true),
            (2, 2, false),
            (3, 2, true),
        ] {
            let mut world_map = World::init();
            let _ = world_map.create_chunk(0, 0);

            let mesh = stairs_mesh(&mut world_map, metadata, Options::default());

            let mut lowest = f32::MAX;
            let mut highest = -f32::MAX;
            for vertex in &mesh.solid.vertices {
                if vertex.y != 2.0 {
                    continue;
                }
                let along = if axis == 0 { vertex.x } else { vertex.z };
                lowest = lowest.min(along);
                highest = highest.max(along);
            }
            let base: f32 = if near { 8.0 } else { 8.5 };
            approx(base, lowest, 1.0e-5);
            approx(base + 0.5, highest, 1.0e-5);
        }
    }

    #[test]
    fn a_stair_buried_on_every_side_still_draws_the_faces_that_stop_short_of_the_block() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);
        for cell in [
            [8u32, 0u32, 8u32],
            [8, 2, 8],
            [7, 1, 8],
            [9, 1, 8],
            [8, 1, 7],
            [8, 1, 9],
        ] {
            chunk.set_block(cell[0], cell[1], cell[2], Block::stone);
        }

        world::light::relight_chunk(&mut world_map, 0, 0);
        let walled = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let mesh = stairs_mesh(&mut world_map, 3, Options::default());

        let stair_vertices = mesh.solid.vertices.len() - walled.solid.vertices.len();
        assert_eq!(3 * 4, stair_vertices);

        let mut interior: usize = 0;
        for vertex in &mesh.solid.vertices {
            if vertex.z == 8.5 || vertex.y == 1.5 {
                interior += 1;
            }
        }
        assert_eq!(stair_vertices, interior);
    }

    #[test]
    fn smooth_lighting_reaches_a_trapdoor_unlike_a_door() {
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(9, 2, 8, Block::stone);

        let mesh = trapdoor_mesh(
            &mut world_map,
            0,
            Options {
                smooth: true,
                ..Options::default()
            },
        );

        assert!(!uniform_quads(&mesh.solid));
    }

    #[test]
    fn a_box_with_full_bounds_sits_where_the_whole_cube_does_lit_as_an_item_rather_than_as_terrain()
    {
        for id in [Block::workbench, Block::cactus] {
            let mut cube = MeshBuilder::default();
            let mut boxed = MeshBuilder::default();

            let textures = id.face_textures();
            let inset = id.side_inset();
            build_cube(
                &mut cube,
                [-0.5, -0.5, -0.5],
                [0.5, 0.5, 0.5],
                textures,
                inset,
            );
            build_box_cube(
                &mut boxed,
                [0.0, 0.0, 0.0],
                1.0,
                id.item_render_boxes()[0],
                textures,
                inset,
                Lit::default(),
            );

            assert_eq!(cube.vertices.len(), boxed.vertices.len());
            for (a, b) in cube.vertices.iter().zip(&boxed.vertices) {
                approx(a.x, b.x, 1.0e-6);
                approx(a.y, b.y, 1.0e-6);
                approx(a.z, b.z, 1.0e-6);
                approx(a.u, b.u, 1.0e-6);
                approx(a.v, b.v, 1.0e-6);
            }

            for (index, face) in FACES.iter().enumerate() {
                let normal: [f32; 3] = [
                    face.normal[0] as f32,
                    face.normal[1] as f32,
                    face.normal[2] as f32,
                ];
                let want = item_lighting::face_color(Lit::default(), normal);
                assert_eq!(want, boxed.vertices[index * 4].color);
            }
        }
    }

    #[test]
    fn a_trapdoor_in_hand_is_a_plate_through_the_middle_of_its_block() {
        let mut mesh = MeshBuilder::default();

        let id = Block::trapdoor;
        build_box_cube(
            &mut mesh,
            [0.0, 0.0, 0.0],
            1.0,
            id.item_render_boxes()[0],
            id.face_textures(),
            0.0,
            Lit::default(),
        );

        let mut lowest = f32::MAX;
        let mut highest = -f32::MAX;
        let mut widest: f32 = 0.0;
        for vertex in &mesh.vertices {
            lowest = lowest.min(vertex.y);
            highest = highest.max(vertex.y);
            widest = widest.max(vertex.x.abs());
        }
        approx(-block::trapdoor_thickness / 2.0, lowest, 1.0e-6);
        approx(block::trapdoor_thickness / 2.0, highest, 1.0e-6);
        approx(0.5, widest, 1.0e-6);

        let uv = atlas::tile_uv(id.face_textures().get(Side::North));
        let north = &mesh.vertices[2 * 4..][0..4];
        let mut v_low = f32::MAX;
        let mut v_high = -f32::MAX;
        for vertex in north {
            v_low = v_low.min(vertex.v);
            v_high = v_high.max(vertex.v);
        }
        approx(
            (uv.v1 - uv.v0) * block::trapdoor_thickness,
            v_high - v_low,
            1.0e-6,
        );
    }

    #[test]
    fn the_piston_head_is_a_plate_with_a_shaft_reaching_back_into_the_base() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mut mesh = MeshBuilder::default();
        piston_head_mesh(&world_map, block::piston_facing_value(Side::Up), &mut mesh);

        let height = mesh_extent(&mesh, 1);
        approx(1.0, height[1], 1.0e-6);
        approx(12.0 / 16.0 - 1.0, height[0], 1.0e-6);

        let across = mesh_extent(&mesh, 0);
        approx(0.0, across[0], 1.0e-6);
        approx(1.0, across[1], 1.0e-6);
    }

    #[test]
    fn the_head_shaft_is_four_pixels_square_whichever_way_it_points() {
        for facing in Side::ALL {
            let metadata = block::piston_facing_value(facing);
            let shaft = piston_shaft_box(metadata, piston_shaft_length);

            let along = facing.step();
            for axis in 0..3 {
                let span = shaft.max[axis] - shaft.min[axis];
                if along[axis] != 0 {
                    approx(piston_shaft_length, span, 1.0e-6);
                } else {
                    approx(4.0 / 16.0, span, 1.0e-6);
                    approx(0.5, (shaft.min[axis] + shaft.max[axis]) / 2.0, 1.0e-6);
                }
            }
        }
    }

    #[test]
    fn an_extended_east_facing_piston_lands_its_side_tile_exactly_where_render_blocks_does() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let metadata = block::piston_facing_value(Side::East) | block::piston_flag;
        let mut mesh = MeshBuilder::default();
        let view = ChunkView::around(&world_map, 0, 0);
        build_bounded_box_turned(
            &mut mesh,
            &view,
            Block::piston,
            block::piston_base_bounds(metadata),
            block::piston_base_textures(Block::piston, metadata),
            Some(Side::East),
            BlockPos::new(0, 0, 0),
            [0.0, 0.0, 0.0],
            Options::default(),
        );

        let uv = atlas::tile_uv(block::piston_side_tile);
        let expected = [
            ([0.0f32, 1.0, 0.0], [0.0f32, 16.0]),
            ([0.75, 1.0, 0.0], [0.0, 4.0]),
            ([0.75, 0.0, 0.0], [16.0, 4.0]),
            ([0.0, 0.0, 0.0], [16.0, 16.0]),
        ];

        for (at, pixel) in expected {
            let corner = corner_at(&mesh, 2, at);
            approx(uv.u0 + (uv.u1 - uv.u0) * pixel[0] / 16.0, corner.u, 1.0e-5);
            approx(uv.v0 + (uv.v1 - uv.v0) * pixel[1] / 16.0, corner.v, 1.0e-5);
        }
    }

    #[test]
    fn a_sideways_shaft_keeps_the_flat_0_6_the_original_gives_both_its_z_faces() {
        let mut mesh = MeshBuilder::default();
        build_piston_shaft(
            &mut mesh,
            block::piston_facing_value(Side::East),
            piston_shaft_length,
            [0.0, 0.0, 0.0],
            block::piston_side_tile,
            Some(1.0),
        );

        let mut flat: usize = 0;
        let mut quad: usize = 0;
        while quad * 4 < mesh.vertices.len() {
            let corners = &mesh.vertices[quad * 4..][0..4];
            let mut constant_z = true;
            for corner in corners {
                if (corner.z - corners[0].z).abs() > 1.0e-5 {
                    constant_z = false;
                }
            }
            quad += 1;
            if !constant_z {
                continue;
            }

            assert_eq!(shade_color(0.6, colorizer::WHITE), corners[0].color);
            flat += 1;
        }

        assert_eq!(2, flat);
    }

    #[test]
    fn the_shaft_is_a_bare_rod_of_four_quads_capped_by_neither_end() {
        for facing in Side::ALL {
            let mut mesh = MeshBuilder::default();
            build_piston_shaft(
                &mut mesh,
                block::piston_facing_value(facing),
                piston_shaft_length,
                [0.0, 0.0, 0.0],
                block::piston_side_tile,
                Some(1.0),
            );

            assert_eq!(4 * 4, mesh.vertices.len());
        }
    }

    #[test]
    fn the_shaft_wears_the_wooden_band_off_the_top_of_the_side_tile_stretched_down_its_length() {
        let uv = atlas::tile_uv(block::piston_side_tile);
        let band = (uv.v1 - uv.v0) * piston_shaft_band;

        let mut mesh = MeshBuilder::default();
        build_piston_shaft(
            &mut mesh,
            block::piston_facing_value(Side::Up),
            piston_shaft_length,
            [0.0, 0.0, 0.0],
            block::piston_side_tile,
            Some(1.0),
        );

        for vertex in &mesh.vertices {
            assert!(vertex.u >= uv.u0 - 1.0e-6 && vertex.u <= uv.u1 + 1.0e-6);
            assert!(vertex.v >= uv.v0 - 1.0e-6 && vertex.v <= uv.v0 + band + 1.0e-6);

            let along = if vertex.y < (12.0 / 16.0 - 1.0 + 12.0 / 16.0) / 2.0 {
                uv.u0
            } else {
                uv.u1
            };
            approx(along, vertex.u, 1.0e-6);
        }
    }

    #[test]
    fn half_a_shaft_takes_half_the_tile_so_the_rod_keeps_its_pixel_scale_as_it_slides() {
        let uv = atlas::tile_uv(block::piston_side_tile);

        let mut mesh = MeshBuilder::default();
        build_piston_shaft(
            &mut mesh,
            block::piston_facing_value(Side::Up),
            0.5,
            [0.0, 0.0, 0.0],
            block::piston_side_tile,
            Some(1.0),
        );

        let mut u_high = -f32::MAX;
        for vertex in &mesh.vertices {
            u_high = u_high.max(vertex.u);
        }
        approx(uv.u0 + (uv.u1 - uv.u0) * 0.5, u_high, 1.0e-6);
    }

    #[test]
    fn a_retracted_piston_fills_its_block_an_extended_one_comes_up_short() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mut retracted = MeshBuilder::default();
        let view = ChunkView::around(&world_map, 0, 0);
        build_bounded_box(
            &mut retracted,
            &view,
            Block::piston,
            block::piston_base_bounds(block::piston_facing_value(Side::Up)),
            block::piston_base_textures(Block::piston, block::piston_facing_value(Side::Up)),
            BlockPos::new(0, 0, 0),
            [0.0, 0.0, 0.0],
            Options::default(),
        );

        let mut extended = MeshBuilder::default();
        let meta = block::piston_facing_value(Side::Up) | block::piston_flag;
        build_bounded_box(
            &mut extended,
            &view,
            Block::piston,
            block::piston_base_bounds(meta),
            block::piston_base_textures(Block::piston, meta),
            BlockPos::new(0, 0, 0),
            [0.0, 0.0, 0.0],
            Options::default(),
        );

        approx(1.0, mesh_extent(&retracted, 1)[1], 1.0e-6);
        approx(12.0 / 16.0, mesh_extent(&extended, 1)[1], 1.0e-6);
    }

    #[test]
    fn an_extended_piston_loses_the_collar_off_its_sides_the_head_having_taken_it() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let uv = atlas::tile_uv(block::piston_side_tile);
        let collar = (uv.v1 - uv.v0) * block::piston_head_depth;

        for facing in Side::ALL {
            let metadata = block::piston_facing_value(facing) | block::piston_flag;

            let mut mesh = MeshBuilder::default();
            build_piston_base(&mut mesh, &world_map, metadata, facing);

            let along = facing.step();
            let axis: usize = if along[0] != 0 {
                0
            } else if along[1] != 0 {
                1
            } else {
                2
            };

            let mut sides: usize = 0;
            for (quad, face) in FACES.iter().enumerate() {
                if quad * 4 >= mesh.vertices.len() {
                    break;
                }
                if face.normal[axis] != 0 {
                    continue;
                }

                let mut v_low = f32::MAX;
                let mut v_high = -f32::MAX;
                for corner in &mesh.vertices[quad * 4..][0..4] {
                    v_low = v_low.min(corner.v);
                    v_high = v_high.max(corner.v);
                }

                approx(uv.v0 + collar, v_low, 1.0e-5);
                approx(uv.v1, v_high, 1.0e-5);
                sides += 1;
            }

            assert_eq!(4, sides);
        }
    }

    #[test]
    fn the_collar_on_a_pistons_sides_always_points_the_way_the_piston_faces() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let uv = atlas::tile_uv(block::piston_side_tile);

        for facing in Side::ALL {
            let metadata = block::piston_facing_value(facing);

            let mut mesh = MeshBuilder::default();
            build_piston_base(&mut mesh, &world_map, metadata, facing);

            let along = facing.step();
            let axis: usize = if along[0] != 0 {
                0
            } else if along[1] != 0 {
                1
            } else {
                2
            };
            let toward_high = along[axis] > 0;

            let mut checked: usize = 0;
            let mut quad: usize = 0;
            while quad * 4 < mesh.vertices.len() {
                let corners = &mesh.vertices[quad * 4..][0..4];

                if (corners[0].u - uv.u0).abs() > 1.0e-5 && (corners[0].u - uv.u1).abs() > 1.0e-5 {
                    quad += 1;
                    continue;
                }
                let mut on_side_tile = true;
                for corner in corners {
                    if corner.v < uv.v0 - 1.0e-5 || corner.v > uv.v1 + 1.0e-5 {
                        on_side_tile = false;
                    }
                    if corner.u < uv.u0 - 1.0e-5 || corner.u > uv.u1 + 1.0e-5 {
                        on_side_tile = false;
                    }
                }
                if !on_side_tile {
                    quad += 1;
                    continue;
                }

                let mut collar_low = f32::MAX;
                let mut collar_high = -f32::MAX;
                let mut seen_collar = false;
                for corner in corners {
                    if (corner.v - uv.v0).abs() > 1.0e-5 {
                        continue;
                    }
                    seen_collar = true;
                    let value = match axis {
                        0 => corner.x,
                        1 => corner.y,
                        _ => corner.z,
                    };
                    collar_low = collar_low.min(value);
                    collar_high = collar_high.max(value);
                }
                if !seen_collar {
                    quad += 1;
                    continue;
                }

                approx(collar_low, collar_high, 1.0e-5);
                approx(if toward_high { 1.0 } else { 0.0 }, collar_low, 1.0e-5);
                checked += 1;
                quad += 1;
            }

            assert_eq!(4, checked);
        }
    }

    #[test]
    fn a_lone_scrap_of_dust_is_a_single_flat_quad_lifted_off_the_floor() {
        let mut world_map = wire_world_map();

        let mesh = wire_mesh(&mut world_map, 0);

        let dust = dust_vertices(&mesh);
        assert_eq!(4, dust.len());
    }

    #[test]
    fn unpowered_dust_is_dim_and_full_strength_dust_is_bright_red() {
        let mut world_map = wire_world_map();

        let dark_mesh = wire_mesh(&mut world_map, 0);
        let dark = dust_vertices(&dark_mesh);

        let lit_mesh = wire_mesh(&mut world_map, 15);
        let lit = dust_vertices(&lit_mesh);

        assert!(lit[0].color[0] > dark[0].color[0]);
        assert_eq!(0, dark[0].color[1]);
        assert_eq!(0, dark[0].color[2]);
    }

    #[test]
    fn dust_running_east_to_west_uses_the_line_tile_not_the_crossing() {
        let mut world_map = wire_world_map();

        let line_edge = atlas::tile_uv(block::wire_line_tile).u1;

        let alone = wire_mesh(&mut world_map, 0);
        assert!(!dust_reaches_tile_edge(&alone, line_edge));

        let chunk = world_map.get_chunk_mut(0, 0).unwrap();
        chunk.set_block(7, 1, 8, Block::redstone_wire);
        chunk.set_block(9, 1, 8, Block::redstone_wire);

        let run = wire_mesh(&mut world_map, 0);
        assert!(dust_reaches_tile_edge(&run, line_edge));
    }

    #[test]
    fn a_lit_portal_meshes_as_one_seamless_sheet_not_a_stack_of_boxes() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mut across: i32 = -1;
        while across <= 2 {
            let mut up: i32 = -1;
            while up <= 3 {
                let on_frame = across == -1 || across == 2 || up == -1 || up == 3;
                let corner = (across == -1 || across == 2) && (up == -1 || up == 3);
                if !on_frame || corner {
                    up += 1;
                    continue;
                }
                world_map.set_block(BlockPos::new(8 + across, 64 + up, 8), Block::obsidian);
                up += 1;
            }
            across += 1;
        }
        assert!(world::portal::try_create(
            &mut world_map,
            BlockPos::new(8, 64, 8)
        ));
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let mut portal_quads: usize = 0;
        for vertex in &mesh.translucent.vertices {
            if vertex.z > 8.0 && vertex.z < 9.0 {
                portal_quads += 1;
            }
        }

        let portal_blocks = 6;
        let faces_per_block = 2;
        assert_eq!(portal_blocks * faces_per_block * 4, portal_quads);
    }

    #[test]
    fn the_bed_skips_the_face_it_shares_with_its_other_half() {
        for facing in 0u8..4 {
            let head = bed_mesh(facing, false);
            assert_eq!(5 * 4, head.vertices.len());

            let foot = bed_mesh(facing, true);
            assert_eq!(5 * 4, foot.vertices.len());
        }
    }

    #[test]
    fn the_beds_sides_run_the_full_block_height_and_only_its_underside_sits_on_the_legs() {
        let mesh = bed_mesh(0, false);

        let mut lowest: f32 = 1.0;
        let mut highest: f32 = 0.0;
        let mut underside: usize = 0;
        for vertex in &mesh.vertices {
            let height = vertex.y - 64.0;
            lowest = lowest.min(height);
            highest = highest.max(height);
            if (height - block::bed_leg_height).abs() < 1.0e-5 {
                underside += 1;
            }
        }

        approx(0.0, lowest, 1.0e-5);
        approx(block::bed_height, highest, 1.0e-5);
        assert_eq!(4, underside);
    }

    #[test]
    fn the_beds_top_texture_turns_a_quarter_for_every_step_of_its_facing() {
        let mut seen = [[[0.0f32; 2]; 4]; 4];
        for facing in 0u8..4 {
            let mesh = bed_mesh(facing, false);

            let mut found = false;
            for (at, vertex) in mesh.vertices.iter().enumerate() {
                if (vertex.y - 64.0 - block::bed_height).abs() > 1.0e-5 {
                    continue;
                }
                for corner in 0..4 {
                    seen[facing as usize][corner] =
                        [mesh.vertices[at + corner].u, mesh.vertices[at + corner].v];
                }
                found = true;
                break;
            }
            assert!(found);
        }

        for first in 0..4 {
            for second in first + 1..4 {
                assert!(seen[first] != seen[second]);
            }
        }
    }

    #[test]
    fn fire_standing_on_solid_ground_is_eight_leaning_quads_not_a_crossed_sprite() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = fire_mesh(&mut world_map, Block::stone);

        let ground_quads = 6;
        let fire_quads = 8;
        assert_eq!((fire_quads + ground_quads) * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn fire_reaches_the_originals_one_and_two_fifths_blocks_above_its_floor() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = fire_mesh(&mut world_map, Block::stone);

        let upright = span_of(&mesh, 1);
        approx(2.0 + fire_height, upright[1], 1.0e-5);
    }

    #[test]
    fn fire_alternates_between_its_tile_and_the_row_beneath_it() {
        let mut world_map = World::init();
        let _ = world_map.create_chunk(0, 0);

        let mesh = fire_mesh(&mut world_map, Block::stone);

        let near = atlas::tile_uv(Block::fire.face_textures().get(Side::Down));
        let far =
            atlas::tile_uv(Block::fire.face_textures().get(Side::Down) + atlas::TILES_PER_ROW as u8);

        let mut near_rows: usize = 0;
        let mut far_rows: usize = 0;
        for v in &mesh.solid.vertices {
            if v.y < 2.0 {
                continue;
            }
            if (v.v - near.v0).abs() < 1.0e-5 {
                near_rows += 1;
            }
            if (v.v - far.v0).abs() < 1.0e-5 {
                far_rows += 1;
            }
        }
        assert!(near_rows > 0);
        assert!(far_rows > 0);
    }

    #[test]
    fn fire_with_nothing_to_stand_on_clings_to_the_flammable_blocks_beside_it() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);

        chunk.set_block(8, 2, 8, Block::fire);
        chunk.set_block(7, 2, 8, Block::planks);
        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        let planks_quads = 6;
        let wall_quads = 2;
        assert_eq!((planks_quads + wall_quads) * 4, mesh.solid.vertices.len());
    }

    #[test]
    fn fire_floating_with_no_flammable_neighbour_draws_nothing_at_all() {
        let mut world_map = World::init();
        let chunk = world_map.create_chunk(0, 0);

        chunk.set_block(8, 2, 8, Block::fire);
        world::light::relight_chunk(&mut world_map, 0, 0);
        let mesh = build(
            &world_map,
            world_map.get_chunk(0, 0).unwrap(),
            &colorizer::UNTINTED,
            Options::default(),
        );

        assert_eq!(0, mesh.solid.vertices.len());
    }
}
