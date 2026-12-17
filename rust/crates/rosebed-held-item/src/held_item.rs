//! Port of `src/render/held_item.zig`.

use std::f32::consts::PI;

use rosebed_core::math::Mat4;
use rosebed_core::math::util;
use rosebed_render_core::item_lighting::{Lit, face_color, material};
use rosebed_render_core::mesh_builder::MeshBuilder;

use rosebed_block::block::Block;
use rosebed_chunk_mesher::chunk_mesher;
use rosebed_inventory::inventory::{Id, ItemStack};
use rosebed_item::item::Item;
use rosebed_mob_model::mob_model;

const DEGREES: f32 = PI / 180.0;

pub const EQUIP_SPEED: f32 = 0.4;
pub const SWAP_THRESHOLD: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Equip {
    pub progress: f32,
    pub prev_progress: f32,
    pub shown: Option<ItemStack>,
}

impl Default for Equip {
    fn default() -> Self {
        Equip {
            progress: 1.0,
            prev_progress: 1.0,
            shown: None,
        }
    }
}

impl Equip {
    pub fn tick(&mut self, selected: Option<ItemStack>) {
        self.prev_progress = self.progress;

        let unchanged = same_stack(self.shown, selected);
        let target: f32 = if unchanged { 1.0 } else { 0.0 };
        self.progress += (target - self.progress).clamp(-EQUIP_SPEED, EQUIP_SPEED);
        if self.progress < SWAP_THRESHOLD {
            self.shown = selected;
        }
    }

    pub fn interpolated(&self, partial_ticks: f32) -> f32 {
        self.prev_progress + (self.progress - self.prev_progress) * partial_ticks
    }
}

/// `Stack.blockMeta` from `block.zig`: the low nibble of the damage field.
/// `rosebed-inventory`'s `Stack` mirrors only the fields `Inventory.zig` uses,
/// so the accessor lives here.
fn block_meta(stack: ItemStack) -> u8 {
    (stack.meta & 0xF) as u8
}

fn same_stack(a: Option<ItemStack>, b: Option<ItemStack>) -> bool {
    match (a, b) {
        (None, None) => true,
        (None, Some(_)) | (Some(_), None) => false,
        (Some(a), Some(b)) => a.id.eql(b.id) && a.meta == b.meta,
    }
}

pub fn hand_matrix(swing: f32, equipped: f32) -> Mat4 {
    let scale: f32 = 0.8;
    let bob = util::sin(swing.sqrt() * PI);
    let dip = util::sin(swing * PI);

    let mut transform = Mat4::translation(
        -bob * 0.4,
        util::sin(swing.sqrt() * PI * 2.0) * 0.2,
        -dip * 0.2,
    );
    transform = transform.mul(Mat4::translation(
        0.7 * scale,
        -0.65 * scale - (1.0 - equipped) * 0.6,
        -0.9 * scale,
    ));
    transform = transform.mul(Mat4::rotation_y(45.0 * DEGREES));

    let twist = util::sin(swing * swing * PI);
    transform = transform.mul(Mat4::rotation_y(-twist * 20.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_z(-bob * 20.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_x(-bob * 80.0 * DEGREES));

    transform.mul(Mat4::scale(0.4, 0.4, 0.4))
}

pub fn append_block(mesh: &mut MeshBuilder, id: Block, lit: Lit) {
    for bounds in id.item_render_boxes() {
        chunk_mesher::build_box_cube(
            mesh,
            [0.0, 0.0, 0.0],
            1.0,
            *bounds,
            id.face_textures(),
            id.side_inset(),
            lit,
        );
    }
}

pub const SPRITE_THICKNESS: f32 = 1.0 / 16.0;
pub const SPRITE_SLICES: u32 = 16;
const ATLAS_SIZE: f32 = 256.0;
const TEXEL_BIAS: f32 = 0.001953125;

pub fn sprite_matrix() -> Mat4 {
    Mat4::translation(0.0, -0.3, 0.0)
        .mul(Mat4::scale(1.5, 1.5, 1.5))
        .mul(Mat4::rotation_y(50.0 * DEGREES))
        .mul(Mat4::rotation_z(335.0 * DEGREES))
        .mul(Mat4::translation(-15.0 / 16.0, -1.0 / 16.0, 0.0))
}

pub fn append_sprite(mesh: &mut MeshBuilder, tile: u8, lit: Lit) {
    let front_color = face_color(lit, [0.0, 0.0, 1.0]);
    let back_color = face_color(lit, [0.0, 0.0, -1.0]);
    let left_color = face_color(lit, [-1.0, 0.0, 0.0]);
    let right_color = face_color(lit, [1.0, 0.0, 0.0]);
    let top_color = face_color(lit, [0.0, 1.0, 0.0]);
    let bottom_color = face_color(lit, [0.0, -1.0, 0.0]);
    let back = -SPRITE_THICKNESS;

    let column: f32 = (u32::from(tile % 16) * 16) as f32;
    let row: f32 = (u32::from(tile / 16) * 16) as f32;
    let left = column / ATLAS_SIZE;
    let right = (column + 15.99) / ATLAS_SIZE;
    let top = row / ATLAS_SIZE;
    let bottom = (row + 15.99) / ATLAS_SIZE;

    mesh.quad(
        [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        [[right, bottom], [left, bottom], [left, top], [right, top]],
        front_color,
    );

    mesh.quad(
        [
            [0.0, 1.0, back],
            [1.0, 1.0, back],
            [1.0, 0.0, back],
            [0.0, 0.0, back],
        ],
        [[right, top], [left, top], [left, bottom], [right, bottom]],
        back_color,
    );

    for slice in 0..SPRITE_SLICES {
        let along: f32 = slice as f32 / 16.0;
        let u = right + (left - right) * along - TEXEL_BIAS;
        let v = bottom + (top - bottom) * along - TEXEL_BIAS;
        let near = along;
        let far = along + 1.0 / 16.0;

        mesh.quad(
            [
                [near, 0.0, back],
                [near, 0.0, 0.0],
                [near, 1.0, 0.0],
                [near, 1.0, back],
            ],
            [[u, bottom], [u, bottom], [u, top], [u, top]],
            left_color,
        );

        mesh.quad(
            [
                [far, 1.0, back],
                [far, 1.0, 0.0],
                [far, 0.0, 0.0],
                [far, 0.0, back],
            ],
            [[u, top], [u, top], [u, bottom], [u, bottom]],
            right_color,
        );

        mesh.quad(
            [
                [0.0, far, 0.0],
                [1.0, far, 0.0],
                [1.0, far, back],
                [0.0, far, back],
            ],
            [[right, v], [left, v], [left, v], [right, v]],
            top_color,
        );

        mesh.quad(
            [
                [1.0, near, 0.0],
                [0.0, near, 0.0],
                [0.0, near, back],
                [1.0, near, back],
            ],
            [[left, v], [right, v], [right, v], [left, v]],
            bottom_color,
        );
    }
}

pub const FIRE_QUADS: usize = 2;

pub fn fire_matrix(quad: usize) -> Mat4 {
    let side: f32 = (quad as i32 * 2 - 1) as f32;
    Mat4::translation(-side * 0.24, -0.3, 0.0).mul(Mat4::rotation_y(side * 10.0 * DEGREES))
}

pub fn append_fire(mesh: &mut MeshBuilder, tile: u8) {
    let colour: [u8; 4] = [255, 255, 255, 230];

    let column: f32 = (u32::from(tile % 16) * 16) as f32;
    let row: f32 = (u32::from(tile / 16) * 16) as f32;
    let left = column / ATLAS_SIZE;
    let right = (column + 15.99) / ATLAS_SIZE;
    let top = row / ATLAS_SIZE;
    let bottom = (row + 15.99) / ATLAS_SIZE;

    let near: f32 = -0.5;
    let min: f32 = -0.5;
    let max: f32 = 0.5;

    mesh.quad(
        [
            [min, min, near],
            [max, min, near],
            [max, max, near],
            [min, max, near],
        ],
        [[right, bottom], [left, bottom], [left, top], [right, top]],
        colour,
    );
}

pub const ARM_BOX: mob_model::Box = mob_model::Box {
    origin: [-3.0, -2.0, -2.0],
    size: [4.0, 12.0, 4.0],
    tex_u: 40.0,
    tex_v: 16.0,
    inflate: 0.0,
    mirror: false,
};
pub const ARM_PIVOT: [f32; 3] = [-5.0, 2.0, 0.0];
pub const ARM_SCALE: f32 = 1.0 / 16.0;

pub fn arm_matrix(swing: f32, equipped: f32) -> Mat4 {
    let scale: f32 = 0.8;
    let bob = util::sin(swing.sqrt() * PI);
    let dip = util::sin(swing * PI);

    let mut transform = Mat4::translation(
        -bob * 0.3,
        util::sin(swing.sqrt() * PI * 2.0) * 0.4,
        -dip * 0.4,
    );
    transform = transform.mul(Mat4::translation(
        0.8 * scale,
        -(12.0 / 16.0) * scale - (1.0 - equipped) * 0.6,
        -0.9 * scale,
    ));
    transform = transform.mul(Mat4::rotation_y(45.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_y(bob * 70.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_z(
        -util::sin(swing * swing * PI) * 20.0 * DEGREES,
    ));

    transform = transform.mul(Mat4::translation(-1.0, 3.6, 3.5));
    transform = transform.mul(Mat4::rotation_z(120.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_x(200.0 * DEGREES));
    transform = transform.mul(Mat4::rotation_y(-135.0 * DEGREES));
    transform.mul(Mat4::translation(5.6, 0.0, 0.0))
}

pub fn append_arm(mesh: &mut MeshBuilder, brightness: f32, orient: [[f32; 3]; 3]) {
    mob_model::append_box(
        mesh,
        ARM_BOX,
        ARM_PIVOT,
        ARM_SCALE,
        mob_model::BIPED.texture_width,
        mob_model::BIPED.texture_height,
        Lit {
            orient,
            material: material(brightness, [1.0, 1.0, 1.0]),
        },
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Held {
    Cube(Block),
    Sprite { tile: u8, atlas: Atlas },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Atlas {
    Terrain,
    Items,
}

pub fn turns_around_in_hand(stack: Option<ItemStack>) -> bool {
    let Some(held) = stack else {
        return false;
    };
    match held.id {
        Id::Item(id) => id == Item::fishing_rod,
        Id::Block(_) => false,
    }
}

pub fn held_shape(stack: Option<ItemStack>) -> Option<Held> {
    let held = stack?;
    let id = match held.id {
        Id::Block(b) => b,
        Id::Item(i) => {
            let tile = i.icon_tile(held.meta)?;
            return Some(Held::Sprite {
                tile,
                atlas: Atlas::Items,
            });
        }
    };
    if id == Block::air {
        return None;
    }
    if let Some(tile) = id.flat_item_tile(block_meta(held)) {
        return Some(Held::Sprite {
            tile,
            atlas: Atlas::Terrain,
        });
    }
    Some(Held::Cube(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: Id) -> ItemStack {
        ItemStack {
            id,
            count: 1,
            meta: 0,
        }
    }

    #[test]
    fn the_equip_animation_dips_to_zero_when_the_held_stack_changes_then_climbs_back() {
        let mut equip = Equip {
            shown: Some(stack(Id::Block(Block::stone))),
            ..Equip::default()
        };

        equip.tick(Some(stack(Id::Block(Block::dirt))));
        assert!((equip.progress - 0.6).abs() < 1.0e-5);

        equip.tick(Some(stack(Id::Block(Block::dirt))));
        assert!((equip.progress - 0.2).abs() < 1.0e-5);

        equip.tick(Some(stack(Id::Block(Block::dirt))));
        assert_eq!(Id::Block(Block::dirt), equip.shown.unwrap().id);

        equip.tick(Some(stack(Id::Block(Block::dirt))));
        assert!(equip.progress > 0.0);
    }

    #[test]
    fn the_extruded_sprite_carries_item_renderers_six_normal_groups() {
        let mut mesh = MeshBuilder::default();

        append_sprite(&mut mesh, 7, Lit::default());

        assert_eq!(
            face_color(Lit::default(), [0.0, 0.0, 1.0]),
            mesh.vertices[0].color
        );
        assert_eq!(
            face_color(Lit::default(), [0.0, 0.0, -1.0]),
            mesh.vertices[4].color
        );

        let slice = &mesh.vertices[8..];
        assert_eq!(face_color(Lit::default(), [-1.0, 0.0, 0.0]), slice[0].color);
        assert_eq!(face_color(Lit::default(), [1.0, 0.0, 0.0]), slice[4].color);
        assert_eq!(face_color(Lit::default(), [0.0, 1.0, 0.0]), slice[8].color);
        assert_eq!(
            face_color(Lit::default(), [0.0, -1.0, 0.0]),
            slice[12].color
        );
    }

    #[test]
    fn the_sprite_has_depth_and_stays_inside_a_unit_square() {
        let mut mesh = MeshBuilder::default();

        append_sprite(&mut mesh, 7, Lit::default());

        let mut nearest: f32 = f32::MAX;
        let mut furthest: f32 = -f32::MAX;
        for v in &mesh.vertices {
            nearest = nearest.min(v.z);
            furthest = furthest.max(v.z);
            assert!(v.x >= 0.0 && v.x <= 1.0);
            assert!(v.y >= 0.0 && v.y <= 1.0);
        }
        assert!((nearest - -SPRITE_THICKNESS).abs() < 1.0e-6);
        assert!(furthest.abs() < 1.0e-6);
    }

    #[test]
    fn the_sprite_samples_only_its_own_tile() {
        let mut mesh = MeshBuilder::default();

        let tile: u8 = 3 * 16 + 5;
        append_sprite(&mut mesh, tile, Lit::default());

        let column: f32 = (u32::from(tile % 16) * 16) as f32;
        let row: f32 = (u32::from(tile / 16) * 16) as f32;
        for v in &mesh.vertices {
            assert!(v.u >= column / 256.0 - TEXEL_BIAS - 1.0e-6);
            assert!(v.u <= (column + 16.0) / 256.0 + 1.0e-6);
            assert!(v.v >= row / 256.0 - TEXEL_BIAS - 1.0e-6);
            assert!(v.v <= (row + 16.0) / 256.0 + 1.0e-6);
        }
    }

    #[test]
    fn a_held_fence_samples_only_its_own_tile_overhanging_rails_included() {
        let mut mesh = MeshBuilder::default();

        append_block(&mut mesh, Block::fence, Lit::default());

        let tile = Block::fence
            .face_textures()
            .get(rosebed_block::block::Side::Down);
        let column: f32 = (u32::from(tile % 16) * 16) as f32;
        let row: f32 = (u32::from(tile / 16) * 16) as f32;
        for v in &mesh.vertices {
            assert!(v.u >= column / 256.0 - 1.0e-6);
            assert!(v.u <= (column + 16.0) / 256.0 + 1.0e-6);
            assert!(v.v >= row / 256.0 - 1.0e-6);
            assert!(v.v <= (row + 16.0) / 256.0 + 1.0e-6);
        }
    }

    #[test]
    fn each_held_stack_picks_the_shape_and_atlas_the_original_gives_it() {
        let stone = held_shape(Some(stack(Id::Block(Block::stone)))).unwrap();
        match stone {
            Held::Cube(id) => assert_eq!(Block::stone, id),
            other => panic!("expected a cube, got {other:?}"),
        }

        let rose = held_shape(Some(stack(Id::Block(Block::rose)))).unwrap();
        match rose {
            Held::Sprite { tile, atlas } => {
                assert_eq!(Block::rose.cross_tile(0), tile);
                assert_eq!(Atlas::Terrain, atlas);
            }
            other => panic!("expected a sprite, got {other:?}"),
        }

        let coal = held_shape(Some(stack(Id::Item(Item::coal)))).unwrap();
        match coal {
            Held::Sprite { tile, atlas } => {
                assert_eq!(Item::coal.icon_tile(0).unwrap(), tile);
                assert_eq!(Atlas::Items, atlas);
            }
            other => panic!("expected a sprite, got {other:?}"),
        }

        assert!(held_shape(None).is_none());
    }

    #[test]
    fn the_arm_is_one_box_of_model_bipeds_right_arm_dimensions() {
        let mut mesh = MeshBuilder::default();

        append_arm(
            &mut mesh,
            1.0,
            rosebed_render_core::item_lighting::UNROTATED,
        );
        assert_eq!(6 * 4, mesh.vertices.len());

        let mut lowest: [f32; 3] = [f32::MAX; 3];
        let mut highest: [f32; 3] = [-f32::MAX; 3];
        for v in &mesh.vertices {
            let p = [v.x, v.y, v.z];
            for axis in 0..3 {
                lowest[axis] = lowest[axis].min(p[axis]);
                highest[axis] = highest[axis].max(p[axis]);
            }
        }
        for axis in 0..3 {
            let span = (highest[axis] - lowest[axis]) * 16.0;
            assert!((span - ARM_BOX.size[axis]).abs() < 1.0e-4);
        }
        assert!(((ARM_BOX.origin[0] + ARM_PIVOT[0]) / 16.0 - lowest[0]).abs() < 1.0e-6);
    }
}
