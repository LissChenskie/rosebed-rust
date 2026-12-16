//! PORT-STUB: stands in for `src/render/mob_model.zig`.
//!
//! The inventory screen only needs the shape of a model (parts, head index,
//! texture size), the biped's part count and the armor layer visibility
//! masks. `appendPart` - the box geometry emitter - is not ported here, so it
//! appends nothing.

use crate::shim::item_lighting;
use crate::shim::mesh_builder::MeshBuilder;
use crate::shim::world::item::ArmorSlot;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Box {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub tex_u: f32,
    pub tex_v: f32,
    pub inflate: f32,
    pub mirror: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    #[default]
    Still,
    Head,
    LegAhead,
    LegBehind,
    WingRight,
    WingLeft,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Part {
    pub r#box: Box,
    pub pivot: [f32; 3],
    pub rotate_x: f32,
    pub rotate_y: f32,
    pub rotate_z: f32,
    pub role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: [f32; 3],
    pub yaw: f32,
    pub roll: f32,
    pub pitch: f32,
    pub spin: f32,
    pub lift: f32,
    pub scale: [f32; 3],
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            position: [0.0; 3],
            yaw: 0.0,
            roll: 0.0,
            pitch: 0.0,
            spin: 0.0,
            lift: 0.0,
            scale: [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    pub parts: &'static [Part],
    pub head_index: usize,
    pub texture_width: f32,
    pub texture_height: f32,
}

/// PORT-STUB: the real biped's six boxes (body, legs, arms, head). Only the
/// count and head index matter to the inventory screen.
pub const BIPED_PARTS: [Part; 6] = [
    Part {
        r#box: Box {
            origin: [-4.0, -12.0, -2.0],
            size: [8.0, 12.0, 4.0],
            tex_u: 16.0,
            tex_v: 16.0,
            inflate: 0.0,
            mirror: false,
        },
        pivot: [0.0, -12.0, 0.0],
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Still,
    },
    Part {
        r#box: Box {
            origin: [-2.0, 0.0, -2.0],
            size: [4.0, 12.0, 4.0],
            tex_u: 0.0,
            tex_v: 16.0,
            inflate: 0.0,
            mirror: false,
        },
        pivot: [-2.0, -12.0, 0.0],
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Still,
    },
    Part {
        r#box: Box {
            origin: [-2.0, 0.0, -2.0],
            size: [4.0, 12.0, 4.0],
            tex_u: 0.0,
            tex_v: 16.0,
            inflate: 0.0,
            mirror: false,
        },
        pivot: [2.0, -12.0, 0.0],
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Still,
    },
    Part {
        r#box: Box {
            origin: [-3.0, -2.0, -2.0],
            size: [4.0, 12.0, 4.0],
            tex_u: 40.0,
            tex_v: 16.0,
            inflate: 0.0,
            mirror: false,
        },
        pivot: [-5.0, -22.0, 0.0],
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Still,
    },
    Part {
        r#box: Box {
            origin: [-1.0, -2.0, -2.0],
            size: [4.0, 12.0, 4.0],
            tex_u: 40.0,
            tex_v: 16.0,
            inflate: 0.0,
            mirror: false,
        },
        pivot: [5.0, -22.0, 0.0],
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Still,
    },
    Part {
        r#box: Box {
            origin: [-4.0, -8.0, -4.0],
            size: [8.0, 8.0, 8.0],
            tex_u: 0.0,
            tex_v: 0.0,
            inflate: 0.0,
            mirror: false,
        },
        pivot: [0.0, -24.0, 0.0],
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Head,
    },
];

pub const BIPED_PART_COUNT: usize = BIPED_PARTS.len();

pub const BIPED: Model = Model {
    parts: &BIPED_PARTS,
    head_index: 5,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmorLayer {
    pub model: Model,
    pub visible: [bool; BIPED_PART_COUNT],
    pub second_texture: bool,
}

pub fn biped_armor(slot: ArmorSlot) -> ArmorLayer {
    match slot {
        ArmorSlot::Helmet => ArmorLayer {
            model: BIPED,
            visible: [false, false, false, false, false, true],
            second_texture: false,
        },
        ArmorSlot::Chestplate => ArmorLayer {
            model: BIPED,
            visible: [true, false, false, true, true, false],
            second_texture: false,
        },
        ArmorSlot::Leggings => ArmorLayer {
            model: BIPED,
            visible: [true, true, true, false, false, false],
            second_texture: true,
        },
        ArmorSlot::Boots => ArmorLayer {
            model: BIPED,
            visible: [false, true, true, false, false, false],
            second_texture: false,
        },
    }
}

pub const LIVING_LIFT: f32 = 1.0 / 128.0;

pub fn append_part(
    _mesh: &mut MeshBuilder,
    _part: Part,
    _tex_width: f32,
    _tex_height: f32,
    _pose: Pose,
    _lit: item_lighting::Lit,
) {
    // PORT-STUB: box face geometry lives in the not-yet-ported mob_model.zig.
}
