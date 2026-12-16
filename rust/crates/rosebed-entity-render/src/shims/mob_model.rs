//! PORT-STUB: stands in for `src/render/mob_model.zig`.
//!
//! The model data, the pose solvers and the box meshing are ported from the
//! original so the entity renderer's model tests can run. Only the parts of
//! the module the entity renderer reaches are kept.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use rosebed_core::math::util;
use rosebed_render_core::item_lighting;
use rosebed_render_core::mesh_builder::MeshBuilder;

use super::world;
use super::world::item;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Box {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub tex_u: f32,
    pub tex_v: f32,
    pub inflate: f32,
    pub mirror: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Still,
    Head,
    LegAhead,
    LegBehind,
    WingRight,
    WingLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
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
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            roll: 0.0,
            pitch: 0.0,
            spin: 0.0,
            lift: 0.0,
            scale: [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Model {
    pub parts: &'static [Part],
    pub head_index: usize,
    pub texture_width: f32,
    pub texture_height: f32,
}

const PI: f32 = std::f32::consts::PI;

const NO_PART: Part = Part {
    r#box: Box {
        origin: [0.0; 3],
        size: [0.0; 3],
        tex_u: 0.0,
        tex_v: 0.0,
        inflate: 0.0,
        mirror: false,
    },
    pivot: [0.0; 3],
    rotate_x: 0.0,
    rotate_y: 0.0,
    rotate_z: 0.0,
    role: Role::Still,
};

const fn b(origin: [f32; 3], size: [f32; 3], tex_u: f32, tex_v: f32) -> Box {
    Box {
        origin,
        size,
        tex_u,
        tex_v,
        inflate: 0.0,
        mirror: false,
    }
}

const fn p(r#box: Box, pivot: [f32; 3]) -> Part {
    Part {
        r#box,
        pivot,
        rotate_x: 0.0,
        rotate_y: 0.0,
        rotate_z: 0.0,
        role: Role::Still,
    }
}

impl Part {
    const fn head(mut self) -> Part {
        self.role = Role::Head;
        self
    }

    const fn leg_ahead(mut self) -> Part {
        self.role = Role::LegAhead;
        self
    }

    const fn leg_behind(mut self) -> Part {
        self.role = Role::LegBehind;
        self
    }

    const fn wing_right(mut self) -> Part {
        self.role = Role::WingRight;
        self
    }

    const fn wing_left(mut self) -> Part {
        self.role = Role::WingLeft;
        self
    }

    const fn rx(mut self, angle: f32) -> Part {
        self.rotate_x = angle;
        self
    }

    const fn ry(mut self, angle: f32) -> Part {
        self.rotate_y = angle;
        self
    }
}

// ---------------------------------------------------------------------------
// Models
// ---------------------------------------------------------------------------

const PIG_PARTS: [Part; 6] = [
    p(b([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -12.0, -6.0]).head(),
    p(b([-5.0, -10.0, -7.0], [10.0, 16.0, 8.0], 28.0, 8.0), [0.0, -13.0, 2.0]).rx(PI * 0.5),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-3.0, -6.0, 7.0]).leg_ahead(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [3.0, -6.0, 7.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-3.0, -6.0, -5.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [3.0, -6.0, -5.0]).leg_ahead(),
];

pub const pig: Model = Model {
    parts: &PIG_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const fn inflated(parts: [Part; 6], amount: f32) -> [Part; 6] {
    let mut out = parts;
    let mut i = 0;
    while i < out.len() {
        out[i].r#box.inflate = amount;
        i += 1;
    }
    out
}

const PIG_SADDLE_PARTS: [Part; 6] = inflated(PIG_PARTS, 0.5);

pub const pig_saddle: Model = Model {
    parts: &PIG_SADDLE_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SHEEP_PARTS: [Part; 6] = [
    p(b([-3.0, -4.0, -6.0], [6.0, 6.0, 8.0], 0.0, 0.0), [0.0, -18.0, -8.0]).head(),
    p(b([-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], 28.0, 8.0), [0.0, -19.0, 2.0]).rx(PI * 0.5),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-3.0, -12.0, 7.0]).leg_ahead(),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [3.0, -12.0, 7.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-3.0, -12.0, -5.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [3.0, -12.0, -5.0]).leg_ahead(),
];

pub const sheep: Model = Model {
    parts: &SHEEP_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SHEEP_FUR_PARTS: [Part; 6] = [
    p(b([-3.0, -4.0, -4.0], [6.0, 6.0, 6.0], 0.0, 0.0), [0.0, -18.0, -8.0]).head(),
    p(b([-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], 28.0, 8.0), [0.0, -19.0, 2.0]).rx(PI * 0.5),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-3.0, -12.0, 7.0]).leg_ahead(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [3.0, -12.0, 7.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-3.0, -12.0, -5.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [3.0, -12.0, -5.0]).leg_ahead(),
];

const fn fur_inflated(parts: [Part; 6], amounts: [f32; 6]) -> [Part; 6] {
    let mut out = parts;
    let mut i = 0;
    while i < out.len() {
        out[i].r#box.inflate = amounts[i];
        i += 1;
    }
    out
}

pub const sheep_fur: Model = Model {
    parts: &SHEEP_FUR_INFLATED,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SHEEP_FUR_INFLATED: [Part; 6] =
    fur_inflated(SHEEP_FUR_PARTS, [0.6, 1.75, 0.5, 0.5, 0.5, 0.5]);

const COW_PARTS: [Part; 9] = [
    p(b([-4.0, -4.0, -6.0], [8.0, 8.0, 6.0], 0.0, 0.0), [0.0, -20.0, -8.0]).head(),
    p(b([-5.0, -5.0, -4.0], [1.0, 3.0, 1.0], 22.0, 0.0), [0.0, -20.0, -8.0]).head(),
    p(b([4.0, -5.0, -4.0], [1.0, 3.0, 1.0], 22.0, 0.0), [0.0, -20.0, -8.0]).head(),
    p(b([-6.0, -10.0, -7.0], [12.0, 18.0, 10.0], 18.0, 4.0), [0.0, -19.0, 2.0]).rx(PI * 0.5),
    p(b([-2.0, 2.0, -8.0], [4.0, 6.0, 1.0], 52.0, 0.0), [0.0, -19.0, 2.0]).rx(PI * 0.5),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-4.0, -12.0, 7.0]).leg_ahead(),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [4.0, -12.0, 7.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-4.0, -12.0, -6.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [4.0, -12.0, -6.0]).leg_ahead(),
];

pub const cow: Model = Model {
    parts: &COW_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const CHICKEN_PARTS: [Part; 8] = [
    p(b([-2.0, -6.0, -2.0], [4.0, 6.0, 3.0], 0.0, 0.0), [0.0, -9.0, -4.0]).head(),
    p(b([-2.0, -4.0, -4.0], [4.0, 2.0, 2.0], 14.0, 0.0), [0.0, -9.0, -4.0]).head(),
    p(b([-1.0, -2.0, -3.0], [2.0, 2.0, 2.0], 14.0, 4.0), [0.0, -9.0, -4.0]).head(),
    p(b([-3.0, -4.0, -3.0], [6.0, 8.0, 6.0], 0.0, 9.0), [0.0, -8.0, 0.0]).rx(PI * 0.5),
    p(b([-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], 26.0, 0.0), [-2.0, -5.0, 1.0]).leg_ahead(),
    p(b([-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], 26.0, 0.0), [1.0, -5.0, 1.0]).leg_behind(),
    p(b([0.0, 0.0, -3.0], [1.0, 4.0, 6.0], 24.0, 13.0), [-4.0, -11.0, 0.0]).wing_right(),
    p(b([-1.0, 0.0, -3.0], [1.0, 4.0, 6.0], 24.0, 13.0), [4.0, -11.0, 0.0]).wing_left(),
];

pub const chicken: Model = Model {
    parts: &CHICKEN_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const CREEPER_PARTS: [Part; 6] = [
    p(b([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -20.0, 0.0]).head(),
    p(b([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], 16.0, 16.0), [0.0, -20.0, 0.0]),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-2.0, -8.0, 4.0]).leg_ahead(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [2.0, -8.0, 4.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-2.0, -8.0, -4.0]).leg_behind(),
    p(b([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [2.0, -8.0, -4.0]).leg_ahead(),
];

pub const creeper: Model = Model {
    parts: &CREEPER_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SPIDER_LEG_Z: f32 = PI * 0.25;
const SPIDER_LEG_Y: f32 = PI * 0.125;

const SPIDER_PARTS: [Part; 11] = [
    p(b([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], 32.0, 4.0), [0.0, -9.0, -3.0]).head(),
    p(b([-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], 0.0, 0.0), [0.0, -9.0, 0.0]),
    p(b([-5.0, -4.0, -6.0], [10.0, 8.0, 12.0], 0.0, 12.0), [0.0, -9.0, 9.0]),
    p(b([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, 2.0]),
    p(b([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, 2.0]),
    p(b([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, 1.0]),
    p(b([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, 1.0]),
    p(b([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, 0.0]),
    p(b([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, 0.0]),
    p(b([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, -1.0]),
    p(b([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, -1.0]),
];

pub const spider: Model = Model {
    parts: &SPIDER_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct SpiderPose {
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
}

pub fn spider_posed(pose: SpiderPose) -> [Part; 11] {
    let degrees = PI / 180.0;
    let pi = PI;
    let first_leg = 3;

    let mut parts = SPIDER_PARTS;
    parts[0].rotate_y = pose.head_yaw * degrees;
    parts[0].rotate_x = pose.head_pitch * degrees;

    let splay = [
        -SPIDER_LEG_Z,
        SPIDER_LEG_Z,
        -SPIDER_LEG_Z * 0.74,
        SPIDER_LEG_Z * 0.74,
        -SPIDER_LEG_Z * 0.74,
        SPIDER_LEG_Z * 0.74,
        -SPIDER_LEG_Z,
        SPIDER_LEG_Z,
    ];
    let sweep = [
        SPIDER_LEG_Y * 2.0,
        -SPIDER_LEG_Y * 2.0,
        SPIDER_LEG_Y,
        -SPIDER_LEG_Y,
        -SPIDER_LEG_Y,
        SPIDER_LEG_Y,
        -SPIDER_LEG_Y * 2.0,
        SPIDER_LEG_Y * 2.0,
    ];

    let phases = [0.0, pi, pi * 0.5, pi * 3.0 / 2.0];
    let mut stride = [0.0f32; 4];
    let mut lift = [0.0f32; 4];
    for (index, phase) in phases.iter().enumerate() {
        stride[index] = -(util::cos(pose.limb_swing * 0.6662 * 2.0 + phase) * 0.4)
            * pose.limb_swing_amount;
        lift[index] =
            (util::sin(pose.limb_swing * 0.6662 + phase) * 0.4).abs() * pose.limb_swing_amount;
    }

    for leg in 0..8 {
        let pair = leg / 2;
        let mirrored = leg % 2 == 1;
        parts[first_leg + leg].rotate_z =
            splay[leg] + if mirrored { -lift[pair] } else { lift[pair] };
        parts[first_leg + leg].rotate_y =
            sweep[leg] + if mirrored { -stride[pair] } else { stride[pair] };
    }

    parts
}

const WOLF_HEAD_INDEX: usize = 0;
const WOLF_BODY_INDEX: usize = 1;
const WOLF_LEG_BACK_RIGHT: usize = 2;
const WOLF_LEG_BACK_LEFT: usize = 3;
const WOLF_LEG_FRONT_RIGHT: usize = 4;
const WOLF_LEG_FRONT_LEFT: usize = 5;
const WOLF_EAR_RIGHT: usize = 6;
const WOLF_EAR_LEFT: usize = 7;
const WOLF_SNOUT_INDEX: usize = 8;
const WOLF_TAIL_INDEX: usize = 9;
const WOLF_MANE_INDEX: usize = 10;

const WOLF_PARTS: [Part; 11] = [
    p(b([-3.0, -3.0, -2.0], [6.0, 6.0, 4.0], 0.0, 0.0), [-1.0, -10.5, -7.0]),
    p(b([-4.0, -2.0, -3.0], [6.0, 9.0, 6.0], 18.0, 14.0), [0.0, -10.0, 2.0]),
    p(b([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [-2.5, -8.0, 7.0]),
    p(b([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [0.5, -8.0, 7.0]),
    p(b([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [-2.5, -8.0, -4.0]),
    p(b([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [0.5, -8.0, -4.0]),
    p(b([-3.0, -5.0, 0.0], [2.0, 2.0, 1.0], 16.0, 14.0), [-1.0, -10.5, -7.0]),
    p(b([1.0, -5.0, 0.0], [2.0, 2.0, 1.0], 16.0, 14.0), [-1.0, -10.5, -7.0]),
    p(b([-2.0, 0.0, -5.0], [3.0, 3.0, 4.0], 0.0, 10.0), [-0.5, -10.5, -7.0]),
    p(b([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 9.0, 18.0), [-1.0, -12.0, 8.0]),
    p(b([-4.0, -3.0, -3.0], [8.0, 6.0, 7.0], 21.0, 0.0), [-1.0, -10.0, -3.0]),
];

pub const wolf: Model = Model {
    parts: &WOLF_PARTS,
    head_index: WOLF_HEAD_INDEX,
    texture_width: 64.0,
    texture_height: 32.0,
};

const BOAT_LENGTH: f32 = 24.0;
const BOAT_WALL: f32 = 6.0;
const BOAT_BEAM: f32 = 20.0;
const BOAT_LIFT: f32 = 4.0;

const BOAT_HULL: Box = b(
    [-BOAT_LENGTH / 2.0, -BOAT_BEAM / 2.0 + 2.0, -3.0],
    [BOAT_LENGTH, BOAT_BEAM - 4.0, 4.0],
    0.0,
    8.0,
);

const BOAT_SIDE: Box = b(
    [-BOAT_LENGTH / 2.0 + 2.0, -BOAT_WALL - 1.0, -1.0],
    [BOAT_LENGTH - 4.0, BOAT_WALL, 2.0],
    0.0,
    0.0,
);

const BOAT_PARTS: [Part; 5] = [
    p(BOAT_HULL, [0.0, BOAT_LIFT, 0.0]).rx(PI * 0.5),
    p(BOAT_SIDE, [-BOAT_LENGTH / 2.0 + 1.0, BOAT_LIFT, 0.0]).ry(PI * 1.5),
    p(BOAT_SIDE, [BOAT_LENGTH / 2.0 - 1.0, BOAT_LIFT, 0.0]).ry(PI * 0.5),
    p(BOAT_SIDE, [0.0, BOAT_LIFT, -BOAT_BEAM / 2.0 + 1.0]).ry(PI),
    p(BOAT_SIDE, [0.0, BOAT_LIFT, BOAT_BEAM / 2.0 - 1.0]),
];

pub const boat: Model = Model {
    parts: &BOAT_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const CART_LENGTH: f32 = 20.0;
const CART_WALL: f32 = 8.0;
const CART_BEAM: f32 = 16.0;
const CART_LIFT: f32 = 4.0;
const CART_PLATE_DROP: f32 = 0.1;

const CART_FLOOR: Box = b(
    [-CART_LENGTH / 2.0, -CART_BEAM / 2.0, -1.0],
    [CART_LENGTH, CART_BEAM, 2.0],
    0.0,
    10.0,
);

const CART_INNER: Box = b(
    [-CART_LENGTH / 2.0 + 1.0, -CART_BEAM / 2.0 + 1.0, -1.0],
    [CART_LENGTH - 2.0, CART_BEAM - 2.0, 1.0],
    44.0,
    10.0,
);

const CART_SIDE: Box = b(
    [-CART_LENGTH / 2.0 + 2.0, -CART_WALL - 1.0, -1.0],
    [CART_LENGTH - 4.0, CART_WALL, 2.0],
    0.0,
    0.0,
);

const MINECART_PARTS: [Part; 6] = [
    p(CART_FLOOR, [0.0, CART_LIFT, 0.0]).rx(PI * 0.5),
    p(CART_SIDE, [-CART_LENGTH / 2.0 + 1.0, CART_LIFT, 0.0]).ry(PI * 1.5),
    p(CART_SIDE, [CART_LENGTH / 2.0 - 1.0, CART_LIFT, 0.0]).ry(PI * 0.5),
    p(CART_SIDE, [0.0, CART_LIFT, -CART_BEAM / 2.0 + 1.0]).ry(PI),
    p(CART_SIDE, [0.0, CART_LIFT, CART_BEAM / 2.0 - 1.0]),
    p(CART_INNER, [0.0, CART_LIFT + CART_PLATE_DROP, 0.0]).rx(PI * -0.5),
];

pub const minecart: Model = Model {
    parts: &MINECART_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct WolfPose {
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub tail_rotation: f32,
    pub interested_angle: f32,
    pub sitting: bool,
    pub angry: bool,
    pub head_shake: f32,
    pub mane_shake: f32,
    pub body_shake: f32,
    pub tail_shake: f32,
}

pub fn wolf_posed(pose: WolfPose) -> [Part; 11] {
    let degrees = PI / 180.0;
    let pi = PI;

    let mut parts = WOLF_PARTS;
    let stride = util::cos(pose.limb_swing * 0.6662) * 1.4 * pose.limb_swing_amount;

    parts[WOLF_TAIL_INDEX].rotate_y = if pose.angry { 0.0 } else { stride };

    if pose.sitting {
        parts[WOLF_MANE_INDEX].pivot = [-1.0, -8.0, -3.0];
        parts[WOLF_MANE_INDEX].rotate_x = pi * 0.4;
        parts[WOLF_MANE_INDEX].rotate_y = 0.0;
        parts[WOLF_BODY_INDEX].pivot = [0.0, -6.0, 0.0];
        parts[WOLF_BODY_INDEX].rotate_x = pi * 0.25;
        parts[WOLF_TAIL_INDEX].pivot = [-1.0, -3.0, 6.0];
        parts[WOLF_LEG_BACK_RIGHT].pivot = [-2.5, -2.0, 2.0];
        parts[WOLF_LEG_BACK_RIGHT].rotate_x = pi * 3.0 / 2.0;
        parts[WOLF_LEG_BACK_LEFT].pivot = [0.5, -2.0, 2.0];
        parts[WOLF_LEG_BACK_LEFT].rotate_x = pi * 3.0 / 2.0;
        parts[WOLF_LEG_FRONT_RIGHT].rotate_x = pi * 1.85;
        parts[WOLF_LEG_FRONT_RIGHT].pivot = [-2.49, -7.0, -4.0];
        parts[WOLF_LEG_FRONT_LEFT].rotate_x = pi * 1.85;
        parts[WOLF_LEG_FRONT_LEFT].pivot = [0.51, -7.0, -4.0];
    } else {
        parts[WOLF_BODY_INDEX].rotate_x = pi * 0.5;
        parts[WOLF_MANE_INDEX].rotate_x = parts[WOLF_BODY_INDEX].rotate_x;
        parts[WOLF_LEG_BACK_RIGHT].rotate_x = stride;
        parts[WOLF_LEG_BACK_LEFT].rotate_x = -stride;
        parts[WOLF_LEG_FRONT_RIGHT].rotate_x = -stride;
        parts[WOLF_LEG_FRONT_LEFT].rotate_x = stride;
    }

    let tilt = pose.interested_angle + pose.head_shake;
    parts[WOLF_HEAD_INDEX].rotate_z = tilt;
    parts[WOLF_EAR_RIGHT].rotate_z = tilt;
    parts[WOLF_EAR_LEFT].rotate_z = tilt;
    parts[WOLF_SNOUT_INDEX].rotate_z = tilt;
    parts[WOLF_MANE_INDEX].rotate_z = pose.mane_shake;
    parts[WOLF_BODY_INDEX].rotate_z = pose.body_shake;
    parts[WOLF_TAIL_INDEX].rotate_z = pose.tail_shake;

    parts[WOLF_HEAD_INDEX].rotate_x = pose.head_pitch * degrees;
    parts[WOLF_HEAD_INDEX].rotate_y = pose.head_yaw * degrees;
    parts[WOLF_EAR_RIGHT].rotate_x = parts[WOLF_HEAD_INDEX].rotate_x;
    parts[WOLF_EAR_RIGHT].rotate_y = parts[WOLF_HEAD_INDEX].rotate_y;
    parts[WOLF_EAR_LEFT].rotate_x = parts[WOLF_HEAD_INDEX].rotate_x;
    parts[WOLF_EAR_LEFT].rotate_y = parts[WOLF_HEAD_INDEX].rotate_y;
    parts[WOLF_SNOUT_INDEX].rotate_x = parts[WOLF_HEAD_INDEX].rotate_x;
    parts[WOLF_SNOUT_INDEX].rotate_y = parts[WOLF_HEAD_INDEX].rotate_y;
    parts[WOLF_TAIL_INDEX].rotate_x = pose.tail_rotation;

    parts
}

const SLIME_BODY_PARTS: [Part; 4] = [
    p(b([-3.0, 17.0, -3.0], [6.0, 6.0, 6.0], 0.0, 16.0), [0.0, -24.0, 0.0]),
    p(b([-3.25, 18.0, -3.5], [2.0, 2.0, 2.0], 32.0, 0.0), [0.0, -24.0, 0.0]),
    p(b([1.25, 18.0, -3.5], [2.0, 2.0, 2.0], 32.0, 4.0), [0.0, -24.0, 0.0]),
    p(b([0.0, 21.0, -3.5], [1.0, 1.0, 1.0], 32.0, 8.0), [0.0, -24.0, 0.0]),
];

pub const slime_body: Model = Model {
    parts: &SLIME_BODY_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SLIME_SHELL_PARTS: [Part; 1] =
    [p(b([-4.0, 16.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -24.0, 0.0])];

pub const slime_shell: Model = Model {
    parts: &SLIME_SHELL_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SQUID_TENTACLES: usize = 8;
const SQUID_BODY_LIFT: f32 = 24.0 - 16.0 - 24.0;
const SQUID_TENTACLE_LIFT: f32 = 31.0 - 16.0 - 24.0;
const SQUID_TENTACLE_REACH: f32 = 5.0;

/// cos/sin of `k * pi / 4`, as the original's comptime `@cos`/`@sin` produce
/// them after narrowing to f32.
const UNIT_CIRCLE: [(f32, f32); 8] = [
    (1.0, 0.0),
    (std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
    (0.0, 1.0),
    (-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2),
    (-1.0, 0.0),
    (-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2),
    (0.0, -1.0),
    (std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2),
];

const SQUID_PARTS: [Part; 9] = build_squid_parts();

const fn build_squid_parts() -> [Part; 9] {
    let mut parts = [NO_PART; 9];
    parts[0] = p(b([-6.0, -8.0, -6.0], [12.0, 16.0, 12.0], 0.0, 0.0), [0.0, SQUID_BODY_LIFT, 0.0]);

    let mut index = 1;
    while index < parts.len() {
        let circle = UNIT_CIRCLE[index - 1];
        parts[index] = p(b([-1.0, 0.0, -1.0], [2.0, 18.0, 2.0], 48.0, 0.0), [
            circle.0 * SQUID_TENTACLE_REACH,
            SQUID_TENTACLE_LIFT,
            circle.1 * SQUID_TENTACLE_REACH,
        ])
        .ry(-((index - 1) as f32 * PI / 4.0) + PI * 0.5);
        index += 1;
    }
    parts
}

pub const squid: Model = Model {
    parts: &SQUID_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

pub fn squid_posed(tentacle_angle: f32) -> [Part; 9] {
    let mut parts = SQUID_PARTS;
    for part in &mut parts[1..] {
        part.rotate_x = tentacle_angle;
    }
    parts
}

const GHAST_TENTACLES: usize = 9;
const GHAST_LIFT: f32 = -16.0;
const GHAST_TENTACLE_SPREAD: f32 = 5.0;

/// `world.JavaRandom.init(1660)`'s first nine `nextIntBound(7) + 8` draws, as
/// the original's comptime build evaluates them.
const GHAST_LENGTHS: [f32; 9] = [8.0, 13.0, 9.0, 11.0, 11.0, 10.0, 12.0, 9.0, 12.0];

const GHAST_PARTS: [Part; 10] = build_ghast_parts();

const fn build_ghast_parts() -> [Part; 10] {
    let mut parts = [NO_PART; 10];
    parts[0] = p(b([-8.0, -8.0, -8.0], [16.0, 16.0, 16.0], 0.0, 0.0), [0.0, GHAST_LIFT, 0.0]);

    let mut index = 0;
    while index < GHAST_TENTACLES {
        let column = (index % 3) as f32;
        let row = (index / 3) as f32;
        let stagger = (index / 3 % 2) as f32;
        let length = GHAST_LENGTHS[index];
        parts[index + 1] = p(b([-1.0, 0.0, -1.0], [2.0, length, 2.0], 0.0, 0.0), [
            (column - stagger * 0.5 + 0.25 - 1.0) * GHAST_TENTACLE_SPREAD,
            7.0 + GHAST_LIFT,
            (row - 1.0) * GHAST_TENTACLE_SPREAD,
        ]);
        index += 1;
    }
    parts
}

pub const ghast: Model = Model {
    parts: &GHAST_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

pub fn ghast_posed(age: f32) -> [Part; 10] {
    let mut parts = GHAST_PARTS;
    for (index, part) in parts[1..].iter_mut().enumerate() {
        part.rotate_x =
            0.2 * util::sin(age * 0.3 + index as f32) + 0.4;
    }
    parts
}

// ---------------------------------------------------------------------------
// Biped
// ---------------------------------------------------------------------------

const BIPED_PARTS: [Part; 6] = [
    p(b([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], 16.0, 16.0), [0.0, -24.0, 0.0]),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-2.0, -12.0, 0.0]),
    p(b([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [2.0, -12.0, 0.0]),
    p(b([-3.0, -2.0, -2.0], [4.0, 12.0, 4.0], 40.0, 16.0), [-5.0, -22.0, 0.0]),
    p(b([-1.0, -2.0, -2.0], [4.0, 12.0, 4.0], 40.0, 16.0), [5.0, -22.0, 0.0]),
    p(b([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -24.0, 0.0]),
];

pub const biped_part_count: usize = 6;

pub const biped: Model = Model {
    parts: &BIPED_PARTS,
    head_index: 5,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct BipedPose {
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub swing_progress: f32,
    pub holding_item: bool,
    pub sneaking: bool,
    pub riding: bool,
}

const BODY_INDEX: usize = 0;
const RIGHT_LEG_INDEX: usize = 1;
const LEFT_LEG_INDEX: usize = 2;
pub const right_arm_index: usize = 3;
const LEFT_ARM_INDEX: usize = 4;

pub fn biped_posed(model: Model, pose: BipedPose) -> [Part; 6] {
    let degrees = PI / 180.0;
    let pi = PI;

    let mut parts = [NO_PART; 6];
    for (slot, source) in parts.iter_mut().zip(model.parts.iter()) {
        *slot = *source;
    }

    let head_index = model.head_index;

    parts[head_index].rotate_y = pose.head_yaw * degrees;
    parts[head_index].rotate_x = pose.head_pitch * degrees;
    parts[right_arm_index].rotate_x =
        util::cos(pose.limb_swing * 0.6662 + pi) * 2.0 * pose.limb_swing_amount * 0.5;
    parts[LEFT_ARM_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662) * 2.0 * pose.limb_swing_amount * 0.5;
    parts[right_arm_index].rotate_z = 0.0;
    parts[LEFT_ARM_INDEX].rotate_z = 0.0;
    parts[RIGHT_LEG_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662) * 1.4 * pose.limb_swing_amount;
    parts[LEFT_LEG_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662 + pi) * 1.4 * pose.limb_swing_amount;
    parts[RIGHT_LEG_INDEX].rotate_y = 0.0;
    parts[LEFT_LEG_INDEX].rotate_y = 0.0;

    if pose.riding {
        parts[right_arm_index].rotate_x += pi * -0.2;
        parts[LEFT_ARM_INDEX].rotate_x += pi * -0.2;
        parts[RIGHT_LEG_INDEX].rotate_x = pi * -0.4;
        parts[LEFT_LEG_INDEX].rotate_x = pi * -0.4;
        parts[RIGHT_LEG_INDEX].rotate_y = pi * 0.1;
        parts[LEFT_LEG_INDEX].rotate_y = pi * -0.1;
    }

    if pose.holding_item {
        parts[right_arm_index].rotate_x = parts[right_arm_index].rotate_x * 0.5 - pi * 0.1;
    }

    parts[right_arm_index].rotate_y = 0.0;
    parts[LEFT_ARM_INDEX].rotate_y = 0.0;

    let swing = pose.swing_progress;
    parts[BODY_INDEX].rotate_y = util::sin(swing.sqrt() * pi * 2.0) * 0.2;
    parts[right_arm_index].pivot[2] = util::sin(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[right_arm_index].pivot[0] = -util::cos(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[LEFT_ARM_INDEX].pivot[2] = -util::sin(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[LEFT_ARM_INDEX].pivot[0] = util::cos(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[right_arm_index].rotate_y += parts[BODY_INDEX].rotate_y;
    parts[LEFT_ARM_INDEX].rotate_y += parts[BODY_INDEX].rotate_y;
    parts[LEFT_ARM_INDEX].rotate_x += parts[BODY_INDEX].rotate_y;

    let mut eased = 1.0 - swing;
    eased *= eased;
    eased *= eased;
    eased = 1.0 - eased;
    let raise = util::sin(eased * pi);
    let reach =
        util::sin(swing * pi) * -(parts[head_index].rotate_x - 0.7) * (12.0 / 16.0);
    parts[right_arm_index].rotate_x -= raise * 1.2 + reach;
    parts[right_arm_index].rotate_y += parts[BODY_INDEX].rotate_y * 2.0;
    parts[right_arm_index].rotate_z = util::sin(swing * pi) * -0.4;

    if pose.sneaking {
        parts[BODY_INDEX].rotate_x = 0.5;
        parts[right_arm_index].rotate_x += 0.4;
        parts[LEFT_ARM_INDEX].rotate_x += 0.4;
        parts[RIGHT_LEG_INDEX].pivot[2] = 4.0;
        parts[LEFT_LEG_INDEX].pivot[2] = 4.0;
        parts[RIGHT_LEG_INDEX].pivot[1] = 9.0 - 24.0;
        parts[LEFT_LEG_INDEX].pivot[1] = 9.0 - 24.0;
        parts[head_index].pivot[1] = 1.0 - 24.0;
    } else {
        parts[BODY_INDEX].rotate_x = 0.0;
        parts[RIGHT_LEG_INDEX].pivot[2] = 0.0;
        parts[LEFT_LEG_INDEX].pivot[2] = 0.0;
        parts[RIGHT_LEG_INDEX].pivot[1] = -12.0;
        parts[LEFT_LEG_INDEX].pivot[1] = -12.0;
        parts[head_index].pivot[1] = -24.0;
    }

    parts
}

const SKELETON_PARTS: [Part; 6] = [
    BIPED_PARTS[BODY_INDEX],
    p(b([-1.0, 0.0, -1.0], [2.0, 12.0, 2.0], 0.0, 16.0), [-2.0, -12.0, 0.0]),
    p(b([-1.0, 0.0, -1.0], [2.0, 12.0, 2.0], 0.0, 16.0), [2.0, -12.0, 0.0]),
    p(b([-1.0, -2.0, -1.0], [2.0, 12.0, 2.0], 40.0, 16.0), [-5.0, -22.0, 0.0]),
    p(b([-1.0, -2.0, -1.0], [2.0, 12.0, 2.0], 40.0, 16.0), [5.0, -22.0, 0.0]),
    BIPED_PARTS[5],
];

pub const skeleton: Model = Model {
    parts: &SKELETON_PARTS,
    head_index: 5,
    texture_width: 64.0,
    texture_height: 32.0,
};

pub fn zombie_posed(model: Model, pose: BipedPose, age: f32) -> [Part; 6] {
    let pi = PI;

    let mut parts = biped_posed(model, pose);
    let raise = util::sin(pose.swing_progress * pi);
    let eased = util::sin(
        (1.0 - (1.0 - pose.swing_progress) * (1.0 - pose.swing_progress)) * pi,
    );

    parts[right_arm_index].rotate_z = 0.0;
    parts[LEFT_ARM_INDEX].rotate_z = 0.0;
    parts[right_arm_index].rotate_y = -(0.1 - raise * 0.6);
    parts[LEFT_ARM_INDEX].rotate_y = 0.1 - raise * 0.6;
    parts[right_arm_index].rotate_x = pi * -0.5;
    parts[LEFT_ARM_INDEX].rotate_x = pi * -0.5;
    parts[right_arm_index].rotate_x -= raise * 1.2 - eased * 0.4;
    parts[LEFT_ARM_INDEX].rotate_x -= raise * 1.2 - eased * 0.4;
    parts[right_arm_index].rotate_z += util::cos(age * 0.09) * 0.05 + 0.05;
    parts[LEFT_ARM_INDEX].rotate_z -= util::cos(age * 0.09) * 0.05 + 0.05;
    parts[right_arm_index].rotate_x += util::sin(age * 0.067) * 0.05;
    parts[LEFT_ARM_INDEX].rotate_x -= util::sin(age * 0.067) * 0.05;

    parts
}

const ARMOR_OUTER_INFLATE: f32 = 1.0;
const ARMOR_INNER_INFLATE: f32 = 0.5;

const fn biped_inflated(inflate: f32) -> [Part; 6] {
    let mut parts = BIPED_PARTS;
    let mut i = 0;
    while i < parts.len() {
        parts[i].r#box.inflate = inflate;
        i += 1;
    }
    parts
}

const BIPED_ARMOR_OUTER_PARTS: [Part; 6] = biped_inflated(ARMOR_OUTER_INFLATE);
const BIPED_ARMOR_INNER_PARTS: [Part; 6] = biped_inflated(ARMOR_INNER_INFLATE);

const BIPED_ARMOR_OUTER: Model = Model {
    parts: &BIPED_ARMOR_OUTER_PARTS,
    head_index: biped.head_index,
    texture_width: 64.0,
    texture_height: 32.0,
};

const BIPED_ARMOR_INNER: Model = Model {
    parts: &BIPED_ARMOR_INNER_PARTS,
    head_index: biped.head_index,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug)]
pub struct ArmorLayer {
    pub model: Model,
    pub visible: [bool; 6],
    pub second_texture: bool,
}

pub fn biped_armor(slot: item::ArmorSlot) -> ArmorLayer {
    match slot {
        item::ArmorSlot::Helmet => ArmorLayer {
            model: BIPED_ARMOR_OUTER,
            visible: [false, false, false, false, false, true],
            second_texture: false,
        },
        item::ArmorSlot::Chestplate => ArmorLayer {
            model: BIPED_ARMOR_OUTER,
            visible: [true, false, false, true, true, false],
            second_texture: false,
        },
        item::ArmorSlot::Leggings => ArmorLayer {
            model: BIPED_ARMOR_INNER,
            visible: [true, true, true, false, false, false],
            second_texture: true,
        },
        item::ArmorSlot::Boots => ArmorLayer {
            model: BIPED_ARMOR_OUTER,
            visible: [false, true, true, false, false, false],
            second_texture: false,
        },
    }
}

// ---------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------

const PIXEL_SCALE: f32 = 1.0 / 16.0;

pub const living_lift: f32 = 1.0 / 128.0;

fn rotate_x(p: [f32; 3], angle: f32) -> [f32; 3] {
    if angle == 0.0 {
        return p;
    }
    let c = angle.cos();
    let s = angle.sin();
    [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c]
}

fn rotate_y(p: [f32; 3], angle: f32) -> [f32; 3] {
    if angle == 0.0 {
        return p;
    }
    let c = angle.cos();
    let s = angle.sin();
    [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s]
}

fn rotate_z_axis(p: [f32; 3], angle: f32) -> [f32; 3] {
    if angle == 0.0 {
        return p;
    }
    let c = angle.cos();
    let s = angle.sin();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
}

fn rotate_z(x: f32, y: f32, angle: f32) -> [f32; 2] {
    if angle == 0.0 {
        return [x, y];
    }
    let c = angle.cos();
    let s = angle.sin();
    [x * c - y * s, x * s + y * c]
}

fn rotate_yaw(x: f32, z: f32, yaw: f32) -> [f32; 2] {
    let c = yaw.cos();
    let s = yaw.sin();
    [x * c + z * s, x * s - z * c]
}

struct FaceSpec {
    corners: [[f32; 3]; 4],
    rect: [f32; 4],
    normal: [f32; 3],
}

fn face_specs(r#box: Box) -> [FaceSpec; 6] {
    let w = r#box.size[0];
    let h = r#box.size[1];
    let d = r#box.size[2];
    let mut x1 = r#box.origin[0] - r#box.inflate;
    let y1 = r#box.origin[1] - r#box.inflate;
    let z1 = r#box.origin[2] - r#box.inflate;
    let mut x2 = r#box.origin[0] + w + r#box.inflate;
    if r#box.mirror {
        std::mem::swap(&mut x1, &mut x2);
    }
    let y2 = r#box.origin[1] + h + r#box.inflate;
    let z2 = r#box.origin[2] + d + r#box.inflate;
    let tu = r#box.tex_u;
    let tv = r#box.tex_v;
    let mx: f32 = if r#box.mirror { -1.0 } else { 1.0 };

    [
        FaceSpec {
            corners: [[x2, y1, z2], [x2, y1, z1], [x2, y2, z1], [x2, y2, z2]],
            rect: [tu + d + w, tv + d, tu + 2.0 * d + w, tv + d + h],
            normal: [mx, 0.0, 0.0],
        },
        FaceSpec {
            corners: [[x1, y1, z1], [x1, y1, z2], [x1, y2, z2], [x1, y2, z1]],
            rect: [tu, tv + d, tu + d, tv + d + h],
            normal: [-mx, 0.0, 0.0],
        },
        FaceSpec {
            corners: [[x2, y1, z2], [x1, y1, z2], [x1, y1, z1], [x2, y1, z1]],
            rect: [tu + d, tv, tu + d + w, tv + d],
            normal: [0.0, -1.0, 0.0],
        },
        FaceSpec {
            corners: [[x2, y2, z1], [x1, y2, z1], [x1, y2, z2], [x2, y2, z2]],
            rect: [tu + d + w, tv, tu + 2.0 * w + d, tv + d],
            normal: [0.0, 1.0, 0.0],
        },
        FaceSpec {
            corners: [[x2, y1, z1], [x1, y1, z1], [x1, y2, z1], [x2, y2, z1]],
            rect: [tu + d, tv + d, tu + d + w, tv + d + h],
            normal: [0.0, 0.0, -1.0],
        },
        FaceSpec {
            corners: [[x1, y1, z2], [x2, y1, z2], [x2, y2, z2], [x1, y2, z2]],
            rect: [tu + 2.0 * d + w, tv + d, tu + 2.0 * d + 2.0 * w, tv + d + h],
            normal: [0.0, 0.0, 1.0],
        },
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn append_box(
    mesh: &mut MeshBuilder,
    r#box: Box,
    pivot: [f32; 3],
    scale: f32,
    tex_width: f32,
    tex_height: f32,
    lit: item_lighting::Lit,
) {
    for face in face_specs(r#box) {
        let mut positions = [[0.0f32; 3]; 4];
        for i in 0..4 {
            let c = face.corners[i];
            positions[i] = [
                (c[0] + pivot[0]) * scale,
                (c[1] + pivot[1]) * scale,
                (c[2] + pivot[2]) * scale,
            ];
        }
        let mut uvs = [
            [face.rect[2] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[3] / tex_height],
            [face.rect[2] / tex_width, face.rect[3] / tex_height],
        ];
        if r#box.mirror {
            positions.reverse();
            uvs.reverse();
        }
        mesh.quad(positions, uvs, item_lighting::face_color(lit, face.normal));
    }
}

pub fn posed_point(part: Part, pose: Pose, corner: [f32; 3]) -> [f32; 3] {
    let mut p = rotate_z_axis(
        rotate_y(rotate_x(corner, part.rotate_x), part.rotate_y),
        part.rotate_z,
    );
    p = [
        p[0] + part.pivot[0],
        p[1] + part.pivot[1],
        p[2] + part.pivot[2],
    ];
    let world_scale: [f32; 3] = [
        p[0] * PIXEL_SCALE * pose.scale[0],
        -p[1] * PIXEL_SCALE * pose.scale[1] + pose.lift,
        p[2] * PIXEL_SCALE * pose.scale[2],
    ];
    posed_offset(pose, world_scale)
}

pub fn posed_offset(pose: Pose, offset: [f32; 3]) -> [f32; 3] {
    let swum = rotate_x(rotate_y(offset, -pose.spin), pose.pitch);
    let rolled = rotate_z(swum[0], swum[1], pose.roll);
    let xz = rotate_yaw(rolled[0], swum[2], pose.yaw);
    [
        xz[0] + pose.position[0],
        rolled[1] + pose.position[1],
        xz[1] + pose.position[2],
    ]
}

pub fn posed_normal(part: Part, pose: Pose, normal: [f32; 3]) -> [f32; 3] {
    let spun = rotate_z_axis(
        rotate_y(rotate_x(normal, part.rotate_x), part.rotate_y),
        part.rotate_z,
    );
    let flipped: [f32; 3] = [
        spun[0] / pose.scale[0],
        -spun[1] / pose.scale[1],
        spun[2] / pose.scale[2],
    ];
    let swum = rotate_x(rotate_y(flipped, -pose.spin), pose.pitch);
    let rolled = rotate_z(swum[0], swum[1], pose.roll);
    let xz = rotate_yaw(rolled[0], swum[2], pose.yaw);
    item_lighting::normalized([xz[0], rolled[1], xz[1]])
}

pub fn append_part(
    mesh: &mut MeshBuilder,
    part: Part,
    tex_width: f32,
    tex_height: f32,
    pose: Pose,
    lit: item_lighting::Lit,
) {
    for face in face_specs(part.r#box) {
        let mut positions = [[0.0f32; 3]; 4];
        for i in 0..4 {
            positions[i] = posed_point(part, pose, face.corners[i]);
        }
        let mut uvs = [
            [face.rect[2] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[3] / tex_height],
            [face.rect[2] / tex_width, face.rect[3] / tex_height],
        ];
        if part.r#box.mirror {
            positions.reverse();
            uvs.reverse();
        }
        mesh.quad(
            positions,
            uvs,
            item_lighting::face_color(lit, posed_normal(part, pose, face.normal)),
        );
    }
}

pub fn _unused(_world: &world::World) {}
