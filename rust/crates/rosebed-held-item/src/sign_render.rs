//! Port of `src/render/sign_render.zig`.

use std::f32::consts::PI;

use rosebed_core::world::block_pos::BlockPos;
use rosebed_render_core::item_lighting::{Lit, material};
use rosebed_render_core::mesh_builder::MeshBuilder;

use rosebed_block::block::Block;
use rosebed_font::font::Font;
use rosebed_mob_model::mob_model;
use rosebed_tiles::sign as world_sign;
use rosebed_world::world::World;

use crate::shims::light;

pub const TEXTURE_WIDTH: f32 = 64.0;
pub const TEXTURE_HEIGHT: f32 = 32.0;
pub const MODEL_SCALE: f32 = 2.0 / 3.0;
pub const BOARD_HEIGHT: f32 = 12.0 / 16.0 * MODEL_SCALE;
pub const TEXT_SCALE: f32 = 1.0 / 60.0 * MODEL_SCALE;
pub const TEXT_LIFT: f32 = 0.5 * MODEL_SCALE;
pub const TEXT_STAND_OFF: f32 = 0.07 * MODEL_SCALE;
pub const LINE_SPACING: f32 = 10.0;
pub const WALL_DROP: f32 = -5.0 / 16.0;
pub const WALL_BACK: f32 = -7.0 / 16.0;
pub const TEXT_COLOR: [u8; 4] = [0, 0, 0, 255];

const BOARD: mob_model::Box = mob_model::Box {
    origin: [-12.0, -14.0, -1.0],
    size: [24.0, 12.0, 2.0],
    tex_u: 0.0,
    tex_v: 0.0,
    inflate: 0.0,
    mirror: false,
};
const STICK: mob_model::Box = mob_model::Box {
    origin: [-1.0, -2.0, -1.0],
    size: [2.0, 14.0, 2.0],
    tex_u: 0.0,
    tex_v: 14.0,
    inflate: 0.0,
    mirror: false,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub origin: [f32; 3],
    pub turn: f32,
    pub offset: [f32; 3],
}

impl Pose {
    fn place(self, point: [f32; 3]) -> [f32; 3] {
        let x = point[0] + self.offset[0];
        let y = point[1] + self.offset[1];
        let z = point[2] + self.offset[2];
        let cos = self.turn.cos();
        let sin = self.turn.sin();
        [
            self.origin[0] + x * cos + z * sin,
            self.origin[1] + y,
            self.origin[2] - x * sin + z * cos,
        ]
    }
}

pub fn block_angle(id: Block, metadata: u8) -> f32 {
    if id == Block::sign_post {
        return ((u32::from(metadata) * 360) as f32) / 16.0;
    }
    match metadata {
        2 => 180.0,
        4 => 90.0,
        5 => -90.0,
        _ => 0.0,
    }
}

pub fn pose_at(id: Block, metadata: u8, x: f32, y: f32, z: f32) -> Pose {
    let origin: [f32; 3] = [x + 0.5, y + BOARD_HEIGHT, z + 0.5];
    let turn = -block_angle(id, metadata) * PI / 180.0;
    if id == Block::sign_post {
        return Pose {
            origin,
            turn,
            offset: [0.0, 0.0, 0.0],
        };
    }
    Pose {
        origin,
        turn,
        offset: [0.0, WALL_DROP, WALL_BACK],
    }
}

pub fn pose_for(id: Block, metadata: u8, pos: BlockPos) -> Pose {
    pose_at(id, metadata, pos.x as f32, pos.y as f32, pos.z as f32)
}

fn place_since(mesh: &mut MeshBuilder, first_vertex: usize, pose: Pose) {
    for vertex in &mut mesh.vertices[first_vertex..] {
        let placed = pose.place([vertex.x, vertex.y, vertex.z]);
        vertex.x = placed[0];
        vertex.y = placed[1];
        vertex.z = placed[2];
    }
}

fn orient_of(pose: Pose) -> [[f32; 3]; 3] {
    let cos = pose.turn.cos();
    let sin = pose.turn.sin();
    [[cos, 0.0, -sin], [0.0, -1.0, 0.0], [-sin, 0.0, -cos]]
}

fn flip_model_since(mesh: &mut MeshBuilder, first_vertex: usize) {
    for vertex in &mut mesh.vertices[first_vertex..] {
        vertex.x *= MODEL_SCALE;
        vertex.y *= -MODEL_SCALE;
        vertex.z *= -MODEL_SCALE;
    }
}

pub fn append_board_at(
    mesh: &mut MeshBuilder,
    brightness: f32,
    id: Block,
    metadata: u8,
    x: f32,
    y: f32,
    z: f32,
) {
    let first_vertex = mesh.vertices.len();
    let pose = pose_at(id, metadata, x, y, z);
    let lit: Lit = Lit {
        orient: orient_of(pose),
        material: material(brightness, [1.0, 1.0, 1.0]),
    };

    mob_model::append_box(
        mesh,
        BOARD,
        [0.0, 0.0, 0.0],
        1.0 / 16.0,
        TEXTURE_WIDTH,
        TEXTURE_HEIGHT,
        lit,
    );
    if id == Block::sign_post {
        mob_model::append_box(
            mesh,
            STICK,
            [0.0, 0.0, 0.0],
            1.0 / 16.0,
            TEXTURE_WIDTH,
            TEXTURE_HEIGHT,
            lit,
        );
    }

    flip_model_since(mesh, first_vertex);
    place_since(mesh, first_vertex, pose);
}

pub fn append_board(
    mesh: &mut MeshBuilder,
    world_map: &World,
    id: Block,
    metadata: u8,
    pos: BlockPos,
) {
    let at = mesh.local(f64::from(pos.x), f64::from(pos.y), f64::from(pos.z));
    append_board_at(
        mesh,
        light::brightness_at(world_map, pos, 0),
        id,
        metadata,
        at[0],
        at[1],
        at[2],
    );
}

pub fn line_offset_y(index: usize) -> f32 {
    index as f32 * LINE_SPACING - world_sign::line_count as f32 * LINE_SPACING / 2.0
}

/// `std.mem.print(&buffer, "> {s} <", .{line})` followed by the `catch` that
/// falls back to the unadorned line when it does not fit.
fn write_highlight(
    buffer: &mut [u8; world_sign::max_line_length + 4],
    line: &[u8],
) -> Option<usize> {
    let mut at = 0;
    for part in [&b"> "[..], line, &b" <"[..]] {
        if at + part.len() > buffer.len() {
            return None;
        }
        buffer[at..at + part.len()].copy_from_slice(part);
        at += part.len();
    }
    Some(at)
}

pub fn append_text(
    mesh: &mut MeshBuilder,
    font: Font,
    id: Block,
    metadata: u8,
    pos: BlockPos,
    state: world_sign::Sign,
    highlighted_line: Option<usize>,
) {
    let at = mesh.local(f64::from(pos.x), f64::from(pos.y), f64::from(pos.z));
    append_text_at(
        mesh,
        font,
        id,
        metadata,
        at[0],
        at[1],
        at[2],
        state,
        highlighted_line,
    );
}

pub fn append_text_at(
    mesh: &mut MeshBuilder,
    font: Font,
    id: Block,
    metadata: u8,
    x: f32,
    y: f32,
    z: f32,
    state: world_sign::Sign,
    highlighted_line: Option<usize>,
) {
    let pose = pose_at(id, metadata, x, y, z);

    for index in 0..world_sign::line_count {
        let mut buffer = [0u8; world_sign::max_line_length + 4];
        let text: &[u8] = if highlighted_line == Some(index) {
            match write_highlight(&mut buffer, state.line(index)) {
                Some(len) => &buffer[..len],
                None => state.line(index),
            }
        } else {
            state.line(index)
        };
        if text.is_empty() {
            continue;
        }

        let width: f32 = font.string_width(text) as f32;
        let mut cursor = -width / 2.0;
        let top = line_offset_y(index);

        for &c in text {
            let uv = Font::glyph_uv(c);
            let g = Font::GLYPH_DRAW_SIZE;
            let corners = [
                [cursor, top],
                [cursor + g, top],
                [cursor + g, top + g],
                [cursor, top + g],
            ];

            let mut positions = [[0.0f32; 3]; 4];
            for (i, corner) in corners.iter().enumerate() {
                positions[i] = pose.place([
                    corner[0] * TEXT_SCALE,
                    corner[1] * -TEXT_SCALE + TEXT_LIFT,
                    TEXT_STAND_OFF,
                ]);
            }

            mesh.quad(
                positions,
                [
                    [uv.u0, uv.v0],
                    [uv.u1, uv.v0],
                    [uv.u1, uv.v1],
                    [uv.u0, uv.v1],
                ],
                TEXT_COLOR,
            );

            cursor += f32::from(font.char_width[c as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_render_core::item_lighting;
    use rosebed_render_core::mesh_testing;

    #[test]
    fn the_boards_faces_are_shaded_by_the_way_they_point_once_the_sign_is_placed() {
        let mut mesh = MeshBuilder::default();

        append_board_at(&mut mesh, 1.0, Block::sign_post, 0, 0.0, 0.0, 0.0);

        let shading = mesh_testing::horizontal_face_shading(&mesh);

        assert_eq!(Some(255), shading.top);
        assert_eq!(Some((255.0 * item_lighting::AMBIENT) as u8), shading.bottom);
    }

    #[test]
    fn a_sign_post_turns_with_its_metadata_a_wall_sign_with_the_face_it_hangs_on() {
        let post = pose_for(Block::sign_post, 4, BlockPos::new(8, 64, 8));
        assert!((post.turn - -PI / 2.0).abs() < 1.0e-6);
        assert_eq!([0.0, 0.0, 0.0], post.offset);

        let facing_south = pose_for(Block::wall_sign, 3, BlockPos::new(8, 64, 8));
        assert!(facing_south.turn.abs() < 1.0e-6);

        let facing_north = pose_for(Block::wall_sign, 2, BlockPos::new(8, 64, 8));
        assert!((facing_north.turn - -PI).abs() < 1.0e-6);

        let facing_west = pose_for(Block::wall_sign, 5, BlockPos::new(8, 64, 8));
        assert!((facing_west.turn - PI / 2.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_post_carries_its_stick_a_wall_sign_does_not() {
        let mut world_map = World::init();
        world_map.create_chunk(0, 0);

        let mut post = MeshBuilder::default();
        append_board(
            &mut post,
            &world_map,
            Block::sign_post,
            0,
            BlockPos::new(8, 5, 8),
        );

        let mut wall = MeshBuilder::default();
        append_board(
            &mut wall,
            &world_map,
            Block::wall_sign,
            3,
            BlockPos::new(8, 5, 8),
        );

        assert_eq!(48, post.vertices.len());
        assert_eq!(24, wall.vertices.len());

        world_map.deinit();
    }
}
