//! Port of `src/render/mob_model.zig`.
//!
//! Box models for every mob plus boats and minecarts, the pose functions that
//! orient their parts, and the mesh emitters that append posed parts to a
//! [`MeshBuilder`].
//!
//! The original builds the squid and ghast part tables at comptime. Rust
//! cannot run `f64::cos` or the Java RNG in a constant, so those two tables are
//! computed once at first use with [`LazyLock`] and handed out through
//! `squid()` / `ghast()`; every other model is a plain constant.

use std::sync::LazyLock;

use rosebed_core::math::util;
use rosebed_core::world::JavaRandom;
use rosebed_render_core::item_lighting::{self, Lit};
use rosebed_render_core::mesh_builder::MeshBuilder;

// PORT-STUB: `world.item.ArmorSlot` - `rosebed-item` is not a dependency of this
// standalone crate, so the four armour slots are mirrored here exactly as
// `src/world/item.zig` declares them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmorSlot {
    Helmet,
    Chestplate,
    Leggings,
    Boots,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Box {
    pub origin: [f32; 3],
    pub size: [f32; 3],
    pub tex_u: f32,
    pub tex_v: f32,
    pub inflate: f32,
    pub mirror: bool,
}

impl Box {
    pub const fn new(origin: [f32; 3], size: [f32; 3], tex_u: f32, tex_v: f32) -> Box {
        Box {
            origin,
            size,
            tex_u,
            tex_v,
            inflate: 0.0,
            mirror: false,
        }
    }

    pub const fn inflated(mut self, inflate: f32) -> Box {
        self.inflate = inflate;
        self
    }

    pub const fn mirrored(mut self) -> Box {
        self.mirror = true;
        self
    }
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
    pub box_: Box,
    pub pivot: [f32; 3],
    pub rotate_x: f32,
    pub rotate_y: f32,
    pub rotate_z: f32,
    pub role: Role,
}

impl Part {
    pub const fn new(box_: Box, pivot: [f32; 3]) -> Part {
        Part {
            box_,
            pivot,
            rotate_x: 0.0,
            rotate_y: 0.0,
            rotate_z: 0.0,
            role: Role::Still,
        }
    }

    pub const fn rotated_x(mut self, angle: f32) -> Part {
        self.rotate_x = angle;
        self
    }

    pub const fn rotated_y(mut self, angle: f32) -> Part {
        self.rotate_y = angle;
        self
    }

    pub const fn with_role(mut self, role: Role) -> Part {
        self.role = role;
        self
    }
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
            scale: [1.0; 3],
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

/// `for (&parts) |*part| part.box.inflate = inflate;` - the original's
/// comptime helper, shared by the saddle and the two armour layers.
const fn inflated_parts<const N: usize>(mut parts: [Part; N], inflate: f32) -> [Part; N] {
    let mut index = 0;
    while index < N {
        parts[index].box_.inflate = inflate;
        index += 1;
    }
    parts
}

const PIG_PARTS: [Part; 6] = [
    Part::new(Box::new([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -12.0, -6.0])
        .with_role(Role::Head),
    Part::new(
        Box::new([-5.0, -10.0, -7.0], [10.0, 16.0, 8.0], 28.0, 8.0),
        [0.0, -13.0, 2.0],
    )
    .rotated_x(std::f32::consts::PI * 0.5),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-3.0, -6.0, 7.0])
        .with_role(Role::LegAhead),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [3.0, -6.0, 7.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-3.0, -6.0, -5.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [3.0, -6.0, -5.0])
        .with_role(Role::LegAhead),
];

pub const PIG: Model = Model {
    parts: &PIG_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SADDLE_INFLATE: f32 = 0.5;

const PIG_SADDLE_PARTS: [Part; 6] = inflated_parts(PIG_PARTS, SADDLE_INFLATE);

pub const PIG_SADDLE: Model = Model {
    parts: &PIG_SADDLE_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SHEEP_PARTS: [Part; 6] = [
    Part::new(Box::new([-3.0, -4.0, -6.0], [6.0, 6.0, 8.0], 0.0, 0.0), [0.0, -18.0, -8.0])
        .with_role(Role::Head),
    Part::new(
        Box::new([-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], 28.0, 8.0),
        [0.0, -19.0, 2.0],
    )
    .rotated_x(std::f32::consts::PI * 0.5),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-3.0, -12.0, 7.0])
        .with_role(Role::LegAhead),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [3.0, -12.0, 7.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-3.0, -12.0, -5.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [3.0, -12.0, -5.0])
        .with_role(Role::LegAhead),
];

pub const SHEEP: Model = Model {
    parts: &SHEEP_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SHEEP_FUR_PARTS: [Part; 6] = [
    Part::new(
        Box::new([-3.0, -4.0, -4.0], [6.0, 6.0, 6.0], 0.0, 0.0).inflated(0.6),
        [0.0, -18.0, -8.0],
    )
    .with_role(Role::Head),
    Part::new(
        Box::new([-4.0, -10.0, -7.0], [8.0, 16.0, 6.0], 28.0, 8.0).inflated(1.75),
        [0.0, -19.0, 2.0],
    )
    .rotated_x(std::f32::consts::PI * 0.5),
    Part::new(
        Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0).inflated(0.5),
        [-3.0, -12.0, 7.0],
    )
    .with_role(Role::LegAhead),
    Part::new(
        Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0).inflated(0.5),
        [3.0, -12.0, 7.0],
    )
    .with_role(Role::LegBehind),
    Part::new(
        Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0).inflated(0.5),
        [-3.0, -12.0, -5.0],
    )
    .with_role(Role::LegBehind),
    Part::new(
        Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0).inflated(0.5),
        [3.0, -12.0, -5.0],
    )
    .with_role(Role::LegAhead),
];

pub const SHEEP_FUR: Model = Model {
    parts: &SHEEP_FUR_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const COW_PARTS: [Part; 9] = [
    Part::new(Box::new([-4.0, -4.0, -6.0], [8.0, 8.0, 6.0], 0.0, 0.0), [0.0, -20.0, -8.0])
        .with_role(Role::Head),
    Part::new(Box::new([-5.0, -5.0, -4.0], [1.0, 3.0, 1.0], 22.0, 0.0), [0.0, -20.0, -8.0])
        .with_role(Role::Head),
    Part::new(Box::new([4.0, -5.0, -4.0], [1.0, 3.0, 1.0], 22.0, 0.0), [0.0, -20.0, -8.0])
        .with_role(Role::Head),
    Part::new(
        Box::new([-6.0, -10.0, -7.0], [12.0, 18.0, 10.0], 18.0, 4.0),
        [0.0, -19.0, 2.0],
    )
    .rotated_x(std::f32::consts::PI * 0.5),
    Part::new(Box::new([-2.0, 2.0, -8.0], [4.0, 6.0, 1.0], 52.0, 0.0), [0.0, -19.0, 2.0])
        .rotated_x(std::f32::consts::PI * 0.5),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-4.0, -12.0, 7.0])
        .with_role(Role::LegAhead),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [4.0, -12.0, 7.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-4.0, -12.0, -6.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [4.0, -12.0, -6.0])
        .with_role(Role::LegAhead),
];

pub const COW: Model = Model {
    parts: &COW_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const CHICKEN_PARTS: [Part; 8] = [
    Part::new(Box::new([-2.0, -6.0, -2.0], [4.0, 6.0, 3.0], 0.0, 0.0), [0.0, -9.0, -4.0])
        .with_role(Role::Head),
    Part::new(Box::new([-2.0, -4.0, -4.0], [4.0, 2.0, 2.0], 14.0, 0.0), [0.0, -9.0, -4.0])
        .with_role(Role::Head),
    Part::new(Box::new([-1.0, -2.0, -3.0], [2.0, 2.0, 2.0], 14.0, 4.0), [0.0, -9.0, -4.0])
        .with_role(Role::Head),
    Part::new(Box::new([-3.0, -4.0, -3.0], [6.0, 8.0, 6.0], 0.0, 9.0), [0.0, -8.0, 0.0])
        .rotated_x(std::f32::consts::PI * 0.5),
    Part::new(Box::new([-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], 26.0, 0.0), [-2.0, -5.0, 1.0])
        .with_role(Role::LegAhead),
    Part::new(Box::new([-1.0, 0.0, -3.0], [3.0, 5.0, 3.0], 26.0, 0.0), [1.0, -5.0, 1.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([0.0, 0.0, -3.0], [1.0, 4.0, 6.0], 24.0, 13.0), [-4.0, -11.0, 0.0])
        .with_role(Role::WingRight),
    Part::new(Box::new([-1.0, 0.0, -3.0], [1.0, 4.0, 6.0], 24.0, 13.0), [4.0, -11.0, 0.0])
        .with_role(Role::WingLeft),
];

pub const CHICKEN: Model = Model {
    parts: &CHICKEN_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const CREEPER_PARTS: [Part; 6] = [
    Part::new(Box::new([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -20.0, 0.0])
        .with_role(Role::Head),
    Part::new(Box::new([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], 16.0, 16.0), [0.0, -20.0, 0.0]),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-2.0, -8.0, 4.0])
        .with_role(Role::LegAhead),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [2.0, -8.0, 4.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [-2.0, -8.0, -4.0])
        .with_role(Role::LegBehind),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 6.0, 4.0], 0.0, 16.0), [2.0, -8.0, -4.0])
        .with_role(Role::LegAhead),
];

pub const CREEPER: Model = Model {
    parts: &CREEPER_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SPIDER_LEG_Z: f32 = std::f32::consts::PI * 0.25;
const SPIDER_LEG_Y: f32 = std::f32::consts::PI * 0.125;

const SPIDER_PARTS: [Part; 11] = [
    Part::new(Box::new([-4.0, -4.0, -8.0], [8.0, 8.0, 8.0], 32.0, 4.0), [0.0, -9.0, -3.0])
        .with_role(Role::Head),
    Part::new(Box::new([-3.0, -3.0, -3.0], [6.0, 6.0, 6.0], 0.0, 0.0), [0.0, -9.0, 0.0]),
    Part::new(Box::new([-5.0, -4.0, -6.0], [10.0, 8.0, 12.0], 0.0, 12.0), [0.0, -9.0, 9.0]),
    Part::new(Box::new([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, 2.0]),
    Part::new(Box::new([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, 2.0]),
    Part::new(Box::new([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, 1.0]),
    Part::new(Box::new([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, 1.0]),
    Part::new(Box::new([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, 0.0]),
    Part::new(Box::new([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, 0.0]),
    Part::new(Box::new([-15.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [-4.0, -9.0, -1.0]),
    Part::new(Box::new([-1.0, -1.0, -1.0], [16.0, 2.0, 2.0], 18.0, 0.0), [4.0, -9.0, -1.0]),
];

pub const SPIDER: Model = Model {
    parts: &SPIDER_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpiderPose {
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
}

pub fn spider_posed(pose: SpiderPose) -> [Part; SPIDER_PARTS.len()] {
    let degrees = std::f32::consts::PI / 180.0;
    let pi = std::f32::consts::PI;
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
        stride[index] =
            -(util::cos(pose.limb_swing * 0.6662 * 2.0 + phase) * 0.4) * pose.limb_swing_amount;
        lift[index] = (util::sin(pose.limb_swing * 0.6662 + phase) * 0.4).abs()
            * pose.limb_swing_amount;
    }

    for leg in 0..8 {
        let pair = leg / 2;
        let mirrored = leg % 2 == 1;
        parts[first_leg + leg].rotate_z = splay[leg] + if mirrored { -lift[pair] } else { lift[pair] };
        parts[first_leg + leg].rotate_y = sweep[leg] + if mirrored { -stride[pair] } else { stride[pair] };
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
    Part::new(Box::new([-3.0, -3.0, -2.0], [6.0, 6.0, 4.0], 0.0, 0.0), [-1.0, -10.5, -7.0]),
    Part::new(Box::new([-4.0, -2.0, -3.0], [6.0, 9.0, 6.0], 18.0, 14.0), [0.0, -10.0, 2.0]),
    Part::new(Box::new([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [-2.5, -8.0, 7.0]),
    Part::new(Box::new([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [0.5, -8.0, 7.0]),
    Part::new(Box::new([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [-2.5, -8.0, -4.0]),
    Part::new(Box::new([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 0.0, 18.0), [0.5, -8.0, -4.0]),
    Part::new(Box::new([-3.0, -5.0, 0.0], [2.0, 2.0, 1.0], 16.0, 14.0), [-1.0, -10.5, -7.0]),
    Part::new(Box::new([1.0, -5.0, 0.0], [2.0, 2.0, 1.0], 16.0, 14.0), [-1.0, -10.5, -7.0]),
    Part::new(Box::new([-2.0, 0.0, -5.0], [3.0, 3.0, 4.0], 0.0, 10.0), [-0.5, -10.5, -7.0]),
    Part::new(Box::new([-1.0, 0.0, -1.0], [2.0, 8.0, 2.0], 9.0, 18.0), [-1.0, -12.0, 8.0]),
    Part::new(Box::new([-4.0, -3.0, -3.0], [8.0, 6.0, 7.0], 21.0, 0.0), [-1.0, -10.0, -3.0]),
];

pub const WOLF: Model = Model {
    parts: &WOLF_PARTS,
    head_index: WOLF_HEAD_INDEX,
    texture_width: 64.0,
    texture_height: 32.0,
};

const BOAT_LENGTH: f32 = 24.0;
const BOAT_WALL: f32 = 6.0;
const BOAT_BEAM: f32 = 20.0;
const BOAT_LIFT: f32 = 4.0;

const BOAT_HULL: Box = Box::new(
    [-BOAT_LENGTH / 2.0, -BOAT_BEAM / 2.0 + 2.0, -3.0],
    [BOAT_LENGTH, BOAT_BEAM - 4.0, 4.0],
    0.0,
    8.0,
);

const BOAT_SIDE: Box = Box::new(
    [-BOAT_LENGTH / 2.0 + 2.0, -BOAT_WALL - 1.0, -1.0],
    [BOAT_LENGTH - 4.0, BOAT_WALL, 2.0],
    0.0,
    0.0,
);

const BOAT_PARTS: [Part; 5] = [
    Part::new(BOAT_HULL, [0.0, BOAT_LIFT, 0.0]).rotated_x(std::f32::consts::PI * 0.5),
    Part::new(BOAT_SIDE, [-BOAT_LENGTH / 2.0 + 1.0, BOAT_LIFT, 0.0])
        .rotated_y(std::f32::consts::PI * 1.5),
    Part::new(BOAT_SIDE, [BOAT_LENGTH / 2.0 - 1.0, BOAT_LIFT, 0.0])
        .rotated_y(std::f32::consts::PI * 0.5),
    Part::new(BOAT_SIDE, [0.0, BOAT_LIFT, -BOAT_BEAM / 2.0 + 1.0])
        .rotated_y(std::f32::consts::PI),
    Part::new(BOAT_SIDE, [0.0, BOAT_LIFT, BOAT_BEAM / 2.0 - 1.0]),
];

pub const BOAT: Model = Model {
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

const CART_FLOOR: Box = Box::new(
    [-CART_LENGTH / 2.0, -CART_BEAM / 2.0, -1.0],
    [CART_LENGTH, CART_BEAM, 2.0],
    0.0,
    10.0,
);

const CART_INNER: Box = Box::new(
    [-CART_LENGTH / 2.0 + 1.0, -CART_BEAM / 2.0 + 1.0, -1.0],
    [CART_LENGTH - 2.0, CART_BEAM - 2.0, 1.0],
    44.0,
    10.0,
);

const CART_SIDE: Box = Box::new(
    [-CART_LENGTH / 2.0 + 2.0, -CART_WALL - 1.0, -1.0],
    [CART_LENGTH - 4.0, CART_WALL, 2.0],
    0.0,
    0.0,
);

const MINECART_PARTS: [Part; 6] = [
    Part::new(CART_FLOOR, [0.0, CART_LIFT, 0.0]).rotated_x(std::f32::consts::PI * 0.5),
    Part::new(CART_SIDE, [-CART_LENGTH / 2.0 + 1.0, CART_LIFT, 0.0])
        .rotated_y(std::f32::consts::PI * 1.5),
    Part::new(CART_SIDE, [CART_LENGTH / 2.0 - 1.0, CART_LIFT, 0.0])
        .rotated_y(std::f32::consts::PI * 0.5),
    Part::new(CART_SIDE, [0.0, CART_LIFT, -CART_BEAM / 2.0 + 1.0])
        .rotated_y(std::f32::consts::PI),
    Part::new(CART_SIDE, [0.0, CART_LIFT, CART_BEAM / 2.0 - 1.0]),
    Part::new(CART_INNER, [0.0, CART_LIFT + CART_PLATE_DROP, 0.0])
        .rotated_x(std::f32::consts::PI * -0.5),
];

pub const MINECART: Model = Model {
    parts: &MINECART_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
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

pub fn wolf_posed(pose: WolfPose) -> [Part; WOLF_PARTS.len()] {
    let degrees = std::f32::consts::PI / 180.0;
    let pi = std::f32::consts::PI;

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
    Part::new(Box::new([-3.0, 17.0, -3.0], [6.0, 6.0, 6.0], 0.0, 16.0), [0.0, -24.0, 0.0]),
    Part::new(
        Box::new([-3.25, 18.0, -3.5], [2.0, 2.0, 2.0], 32.0, 0.0),
        [0.0, -24.0, 0.0],
    ),
    Part::new(
        Box::new([1.25, 18.0, -3.5], [2.0, 2.0, 2.0], 32.0, 4.0),
        [0.0, -24.0, 0.0],
    ),
    Part::new(
        Box::new([0.0, 21.0, -3.5], [1.0, 1.0, 1.0], 32.0, 8.0),
        [0.0, -24.0, 0.0],
    ),
];

pub const SLIME_BODY: Model = Model {
    parts: &SLIME_BODY_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SLIME_SHELL_PARTS: [Part; 1] = [Part::new(
    Box::new([-4.0, 16.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0),
    [0.0, -24.0, 0.0],
)];

pub const SLIME_SHELL: Model = Model {
    parts: &SLIME_SHELL_PARTS,
    head_index: 0,
    texture_width: 64.0,
    texture_height: 32.0,
};

const SQUID_TENTACLES: usize = 8;
const SQUID_BODY_LIFT: f32 = 24.0 - 16.0 - 24.0;
const SQUID_TENTACLE_LIFT: f32 = 31.0 - 16.0 - 24.0;
const SQUID_TENTACLE_REACH: f32 = 5.0;

static SQUID_PARTS: LazyLock<[Part; 1 + SQUID_TENTACLES]> = LazyLock::new(build_squid_parts);

fn build_squid_parts() -> [Part; 1 + SQUID_TENTACLES] {
    let mut parts = [Part::default(); 1 + SQUID_TENTACLES];
    parts[0] = Part::new(
        Box::new([-6.0, -8.0, -6.0], [12.0, 16.0, 12.0], 0.0, 0.0),
        [0.0, SQUID_BODY_LIFT, 0.0],
    );

    for index in 1..parts.len() {
        let around: f64 = (index - 1) as f64 * std::f64::consts::PI * 2.0 / SQUID_TENTACLES as f64;
        parts[index] = Part::new(
            Box::new([-1.0, 0.0, -1.0], [2.0, 18.0, 2.0], 48.0, 0.0),
            [
                (around.cos() as f32) * SQUID_TENTACLE_REACH,
                SQUID_TENTACLE_LIFT,
                (around.sin() as f32) * SQUID_TENTACLE_REACH,
            ],
        )
        .rotated_y((-around + std::f64::consts::PI * 0.5) as f32);
    }
    parts
}

/// The original's `pub const squid`; the part table is built on first use.
pub fn squid() -> Model {
    Model {
        parts: &SQUID_PARTS[..],
        head_index: 0,
        texture_width: 64.0,
        texture_height: 32.0,
    }
}

pub fn squid_posed(tentacle_angle: f32) -> [Part; 1 + SQUID_TENTACLES] {
    let mut parts = *SQUID_PARTS;
    for part in &mut parts[1..] {
        part.rotate_x = tentacle_angle;
    }
    parts
}

const GHAST_TENTACLES: usize = 9;
const GHAST_LIFT: f32 = -16.0;
const GHAST_TENTACLE_SPREAD: f32 = 5.0;

static GHAST_PARTS: LazyLock<[Part; 1 + GHAST_TENTACLES]> = LazyLock::new(build_ghast_parts);

fn build_ghast_parts() -> [Part; 1 + GHAST_TENTACLES] {
    let mut parts = [Part::default(); 1 + GHAST_TENTACLES];
    parts[0] = Part::new(
        Box::new([-8.0, -8.0, -8.0], [16.0, 16.0, 16.0], 0.0, 0.0),
        [0.0, GHAST_LIFT, 0.0],
    );

    let mut rand = JavaRandom::new(1660);
    for index in 0..GHAST_TENTACLES {
        let column = (index % 3) as f32;
        let row = (index / 3) as f32;
        let stagger = (index / 3 % 2) as f32;
        let length = (rand.next_int_bound(7) + 8) as f32;
        parts[1 + index] = Part::new(
            Box::new([-1.0, 0.0, -1.0], [2.0, length, 2.0], 0.0, 0.0),
            [
                (column - stagger * 0.5 + 0.25 - 1.0) * GHAST_TENTACLE_SPREAD,
                7.0 + GHAST_LIFT,
                (row - 1.0) * GHAST_TENTACLE_SPREAD,
            ],
        );
    }
    parts
}

/// The original's `pub const ghast`; the part table is built on first use.
pub fn ghast() -> Model {
    Model {
        parts: &GHAST_PARTS[..],
        head_index: 0,
        texture_width: 64.0,
        texture_height: 32.0,
    }
}

pub fn ghast_posed(age: f32) -> [Part; 1 + GHAST_TENTACLES] {
    let mut parts = *GHAST_PARTS;
    for (index, part) in parts[1..].iter_mut().enumerate() {
        part.rotate_x = 0.2 * util::sin(age * 0.3 + index as f32) + 0.4;
    }
    parts
}

const BIPED_PARTS: [Part; 6] = [
    Part::new(Box::new([-4.0, 0.0, -2.0], [8.0, 12.0, 4.0], 16.0, 16.0), [0.0, -24.0, 0.0]),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [-2.0, -12.0, 0.0]),
    Part::new(Box::new([-2.0, 0.0, -2.0], [4.0, 12.0, 4.0], 0.0, 16.0), [2.0, -12.0, 0.0]),
    Part::new(Box::new([-3.0, -2.0, -2.0], [4.0, 12.0, 4.0], 40.0, 16.0), [-5.0, -22.0, 0.0]),
    Part::new(Box::new([-1.0, -2.0, -2.0], [4.0, 12.0, 4.0], 40.0, 16.0), [5.0, -22.0, 0.0]),
    Part::new(Box::new([-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0), [0.0, -24.0, 0.0]),
];

pub const BIPED_PART_COUNT: usize = BIPED_PARTS.len();

pub const BIPED: Model = Model {
    parts: &BIPED_PARTS,
    head_index: 5,
    texture_width: 64.0,
    texture_height: 32.0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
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

impl BipedPose {
    /// The four required angles; the trailing fields keep the original's
    /// defaults.
    pub const fn new(
        limb_swing: f32,
        limb_swing_amount: f32,
        head_yaw: f32,
        head_pitch: f32,
    ) -> BipedPose {
        BipedPose {
            limb_swing,
            limb_swing_amount,
            head_yaw,
            head_pitch,
            swing_progress: 0.0,
            holding_item: false,
            sneaking: false,
            riding: false,
        }
    }
}

const BODY_INDEX: usize = 0;
const RIGHT_LEG_INDEX: usize = 1;
const LEFT_LEG_INDEX: usize = 2;
pub const RIGHT_ARM_INDEX: usize = 3;
const LEFT_ARM_INDEX: usize = 4;

pub fn biped_posed(model: Model, pose: BipedPose) -> [Part; BIPED_PART_COUNT] {
    let degrees = std::f32::consts::PI / 180.0;
    let pi = std::f32::consts::PI;

    let mut parts: [Part; BIPED_PART_COUNT] = model.parts[..BIPED_PART_COUNT]
        .try_into()
        .expect("model has fewer parts than the biped");
    let head_index = model.head_index;

    parts[head_index].rotate_y = pose.head_yaw * degrees;
    parts[head_index].rotate_x = pose.head_pitch * degrees;
    parts[RIGHT_ARM_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662 + pi) * 2.0 * pose.limb_swing_amount * 0.5;
    parts[LEFT_ARM_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662) * 2.0 * pose.limb_swing_amount * 0.5;
    parts[RIGHT_ARM_INDEX].rotate_z = 0.0;
    parts[LEFT_ARM_INDEX].rotate_z = 0.0;
    parts[RIGHT_LEG_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662) * 1.4 * pose.limb_swing_amount;
    parts[LEFT_LEG_INDEX].rotate_x =
        util::cos(pose.limb_swing * 0.6662 + pi) * 1.4 * pose.limb_swing_amount;
    parts[RIGHT_LEG_INDEX].rotate_y = 0.0;
    parts[LEFT_LEG_INDEX].rotate_y = 0.0;

    if pose.riding {
        parts[RIGHT_ARM_INDEX].rotate_x += pi * -0.2;
        parts[LEFT_ARM_INDEX].rotate_x += pi * -0.2;
        parts[RIGHT_LEG_INDEX].rotate_x = pi * -0.4;
        parts[LEFT_LEG_INDEX].rotate_x = pi * -0.4;
        parts[RIGHT_LEG_INDEX].rotate_y = pi * 0.1;
        parts[LEFT_LEG_INDEX].rotate_y = pi * -0.1;
    }

    if pose.holding_item {
        parts[RIGHT_ARM_INDEX].rotate_x = parts[RIGHT_ARM_INDEX].rotate_x * 0.5 - pi * 0.1;
    }

    parts[RIGHT_ARM_INDEX].rotate_y = 0.0;
    parts[LEFT_ARM_INDEX].rotate_y = 0.0;

    let swing = pose.swing_progress;
    parts[BODY_INDEX].rotate_y = util::sin(swing.sqrt() * pi * 2.0) * 0.2;
    parts[RIGHT_ARM_INDEX].pivot[2] = util::sin(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[RIGHT_ARM_INDEX].pivot[0] = -util::cos(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[LEFT_ARM_INDEX].pivot[2] = -util::sin(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[LEFT_ARM_INDEX].pivot[0] = util::cos(parts[BODY_INDEX].rotate_y) * 5.0;
    parts[RIGHT_ARM_INDEX].rotate_y += parts[BODY_INDEX].rotate_y;
    parts[LEFT_ARM_INDEX].rotate_y += parts[BODY_INDEX].rotate_y;
    parts[LEFT_ARM_INDEX].rotate_x += parts[BODY_INDEX].rotate_y;

    let mut eased = 1.0 - swing;
    eased *= eased;
    eased *= eased;
    eased = 1.0 - eased;
    let raise = util::sin(eased * pi);
    let reach = util::sin(swing * pi) * -(parts[head_index].rotate_x - 0.7) * (12.0 / 16.0);
    parts[RIGHT_ARM_INDEX].rotate_x -= raise * 1.2 + reach;
    parts[RIGHT_ARM_INDEX].rotate_y += parts[BODY_INDEX].rotate_y * 2.0;
    parts[RIGHT_ARM_INDEX].rotate_z = util::sin(swing * pi) * -0.4;

    if pose.sneaking {
        parts[BODY_INDEX].rotate_x = 0.5;
        parts[RIGHT_ARM_INDEX].rotate_x += 0.4;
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
    Part::new(Box::new([-1.0, 0.0, -1.0], [2.0, 12.0, 2.0], 0.0, 16.0), [-2.0, -12.0, 0.0]),
    Part::new(
        Box::new([-1.0, 0.0, -1.0], [2.0, 12.0, 2.0], 0.0, 16.0).mirrored(),
        [2.0, -12.0, 0.0],
    ),
    Part::new(
        Box::new([-1.0, -2.0, -1.0], [2.0, 12.0, 2.0], 40.0, 16.0),
        [-5.0, -22.0, 0.0],
    ),
    Part::new(
        Box::new([-1.0, -2.0, -1.0], [2.0, 12.0, 2.0], 40.0, 16.0).mirrored(),
        [5.0, -22.0, 0.0],
    ),
    BIPED_PARTS[5],
];

pub const SKELETON: Model = Model {
    parts: &SKELETON_PARTS,
    head_index: 5,
    texture_width: 64.0,
    texture_height: 32.0,
};

pub fn zombie_posed(model: Model, pose: BipedPose, age: f32) -> [Part; BIPED_PART_COUNT] {
    let pi = std::f32::consts::PI;

    let mut parts = biped_posed(model, pose);

    let raise = util::sin(pose.swing_progress * pi);
    let eased =
        util::sin((1.0 - (1.0 - pose.swing_progress) * (1.0 - pose.swing_progress)) * pi);

    parts[RIGHT_ARM_INDEX].rotate_z = 0.0;
    parts[LEFT_ARM_INDEX].rotate_z = 0.0;
    parts[RIGHT_ARM_INDEX].rotate_y = -(0.1 - raise * 0.6);
    parts[LEFT_ARM_INDEX].rotate_y = 0.1 - raise * 0.6;
    parts[RIGHT_ARM_INDEX].rotate_x = pi * -0.5;
    parts[LEFT_ARM_INDEX].rotate_x = pi * -0.5;
    parts[RIGHT_ARM_INDEX].rotate_x -= raise * 1.2 - eased * 0.4;
    parts[LEFT_ARM_INDEX].rotate_x -= raise * 1.2 - eased * 0.4;
    parts[RIGHT_ARM_INDEX].rotate_z += util::cos(age * 0.09) * 0.05 + 0.05;
    parts[LEFT_ARM_INDEX].rotate_z -= util::cos(age * 0.09) * 0.05 + 0.05;
    parts[RIGHT_ARM_INDEX].rotate_x += util::sin(age * 0.067) * 0.05;
    parts[LEFT_ARM_INDEX].rotate_x -= util::sin(age * 0.067) * 0.05;

    parts
}

const ARMOR_OUTER_INFLATE: f32 = 1.0;
const ARMOR_INNER_INFLATE: f32 = 0.5;

const fn biped_inflated(inflate: f32) -> [Part; BIPED_PART_COUNT] {
    inflated_parts(BIPED_PARTS, inflate)
}

const BIPED_ARMOR_OUTER_PARTS: [Part; BIPED_PART_COUNT] = biped_inflated(ARMOR_OUTER_INFLATE);
const BIPED_ARMOR_INNER_PARTS: [Part; BIPED_PART_COUNT] = biped_inflated(ARMOR_INNER_INFLATE);

const BIPED_ARMOR_OUTER: Model = Model {
    parts: &BIPED_ARMOR_OUTER_PARTS,
    head_index: BIPED.head_index,
    texture_width: 64.0,
    texture_height: 32.0,
};

const BIPED_ARMOR_INNER: Model = Model {
    parts: &BIPED_ARMOR_INNER_PARTS,
    head_index: BIPED.head_index,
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
            model: BIPED_ARMOR_OUTER,
            visible: [false, false, false, false, false, true],
            second_texture: false,
        },
        ArmorSlot::Chestplate => ArmorLayer {
            model: BIPED_ARMOR_OUTER,
            visible: [true, false, false, true, true, false],
            second_texture: false,
        },
        ArmorSlot::Leggings => ArmorLayer {
            model: BIPED_ARMOR_INNER,
            visible: [true, true, true, false, false, false],
            second_texture: true,
        },
        ArmorSlot::Boots => ArmorLayer {
            model: BIPED_ARMOR_OUTER,
            visible: [false, true, true, false, false, false],
            second_texture: false,
        },
    }
}

const PIXEL_SCALE: f32 = 1.0 / 16.0;

pub const LIVING_LIFT: f32 = 1.0 / 128.0;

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

fn face_specs(box_: Box) -> [FaceSpec; 6] {
    let w = box_.size[0];
    let h = box_.size[1];
    let d = box_.size[2];
    let mut x1 = box_.origin[0] - box_.inflate;
    let y1 = box_.origin[1] - box_.inflate;
    let z1 = box_.origin[2] - box_.inflate;
    let mut x2 = box_.origin[0] + w + box_.inflate;
    if box_.mirror {
        std::mem::swap(&mut x1, &mut x2);
    }
    let y2 = box_.origin[1] + h + box_.inflate;
    let z2 = box_.origin[2] + d + box_.inflate;
    let tu = box_.tex_u;
    let tv = box_.tex_v;
    let mx: f32 = if box_.mirror { -1.0 } else { 1.0 };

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

pub fn append_box(
    mesh: &mut MeshBuilder,
    box_: Box,
    pivot: [f32; 3],
    scale: f32,
    tex_width: f32,
    tex_height: f32,
    lit: Lit,
) {
    for face in face_specs(box_) {
        let mut positions: [[f32; 3]; 4] = [[0.0; 3]; 4];
        for (i, c) in face.corners.iter().enumerate() {
            positions[i] = [
                (c[0] + pivot[0]) * scale,
                (c[1] + pivot[1]) * scale,
                (c[2] + pivot[2]) * scale,
            ];
        }
        let mut uvs: [[f32; 2]; 4] = [
            [face.rect[2] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[3] / tex_height],
            [face.rect[2] / tex_width, face.rect[3] / tex_height],
        ];
        if box_.mirror {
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
    lit: Lit,
) {
    for face in face_specs(part.box_) {
        let mut positions: [[f32; 3]; 4] = [[0.0; 3]; 4];
        for (i, c) in face.corners.iter().enumerate() {
            positions[i] = posed_point(part, pose, *c);
        }
        let mut uvs: [[f32; 2]; 4] = [
            [face.rect[2] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[1] / tex_height],
            [face.rect[0] / tex_width, face.rect[3] / tex_height],
            [face.rect[2] / tex_width, face.rect[3] / tex_height],
        ];
        if part.box_.mirror {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f32, actual: f32, eps: f32) {
        assert!(
            (expected - actual).abs() <= eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn a_parts_faces_are_shaded_by_the_way_they_point_once_posed() {
        let mut mesh = MeshBuilder::default();

        let cube = Part::new(
            Box::new([-4.0, -4.0, -4.0], [8.0, 8.0, 8.0], 0.0, 0.0),
            [0.0, 0.0, 0.0],
        );
        append_part(&mut mesh, cube, 64.0, 32.0, Pose::default(), Lit::default());

        let mut top: Option<u8> = None;
        let mut bottom: Option<u8> = None;
        let mut face = 0;
        while face * 4 < mesh.vertices.len() {
            let corners = &mesh.vertices[face * 4..][..4];
            face += 1;
            if corners[1].y != corners[0].y
                || corners[2].y != corners[0].y
                || corners[3].y != corners[0].y
            {
                continue;
            }
            if corners[0].y > 0.0 {
                top = Some(corners[0].color[0]);
            } else {
                bottom = Some(corners[0].color[0]);
            }
        }

        assert_eq!(255, top.unwrap());
        assert_eq!((255.0 * item_lighting::AMBIENT) as u8, bottom.unwrap());
    }

    #[test]
    fn append_part_emits_6_quads_and_flips_the_box_into_world_space_at_yaw_0() {
        let mut mesh = MeshBuilder::default();

        let part = Part::new(
            Box::new([0.0, 0.0, 0.0], [16.0, 16.0, 16.0], 0.0, 0.0),
            [0.0, 0.0, 0.0],
        );
        append_part(&mut mesh, part, 64.0, 32.0, Pose::default(), Lit::default());

        assert_eq!(24, mesh.vertices.len());

        let mut min = [1000.0f32; 3];
        let mut max = [-1000.0f32; 3];
        for v in &mesh.vertices {
            min = [min[0].min(v.x), min[1].min(v.y), min[2].min(v.z)];
            max = [max[0].max(v.x), max[1].max(v.y), max[2].max(v.z)];
        }
        approx(0.0, min[0], 1.0e-5);
        approx(1.0, max[0], 1.0e-5);
        approx(-1.0, min[1], 1.0e-5);
        approx(0.0, max[1], 1.0e-5);
        approx(-1.0, min[2], 1.0e-5);
        approx(0.0, max[2], 1.0e-5);
    }

    #[test]
    fn each_armour_piece_shows_the_parts_set_armor_model_shows_for_its_slot() {
        let body = 0;
        let right_leg = 1;
        let left_leg = 2;
        let right_arm = 3;
        let left_arm = 4;
        let head = BIPED.head_index;

        let helmet = biped_armor(ArmorSlot::Helmet).visible;
        assert!(helmet[head]);
        assert!(!helmet[body]);

        let chestplate = biped_armor(ArmorSlot::Chestplate).visible;
        assert!(chestplate[body] && chestplate[right_arm] && chestplate[left_arm]);
        assert!(!chestplate[head] && !chestplate[right_leg] && !chestplate[left_leg]);

        let leggings = biped_armor(ArmorSlot::Leggings).visible;
        assert!(leggings[body] && leggings[right_leg] && leggings[left_leg]);
        assert!(!leggings[right_arm] && !leggings[left_arm]);

        let boots = biped_armor(ArmorSlot::Boots).visible;
        assert!(boots[right_leg] && boots[left_leg]);
        assert!(!boots[body]);
    }

    #[test]
    fn only_the_leggings_wear_the_thin_layer_and_only_they_read_the_second_texture() {
        for slot in [ArmorSlot::Helmet, ArmorSlot::Chestplate, ArmorSlot::Boots] {
            let layer = biped_armor(slot);
            assert_eq!(ARMOR_OUTER_INFLATE, layer.model.parts[0].box_.inflate);
            assert!(!layer.second_texture);
        }

        let leggings = biped_armor(ArmorSlot::Leggings);
        assert_eq!(ARMOR_INNER_INFLATE, leggings.model.parts[0].box_.inflate);
        assert!(leggings.second_texture);
    }

    #[test]
    fn an_armour_layer_keeps_the_base_bipeds_boxes_only_grown() {
        let layer = biped_armor(ArmorSlot::Chestplate);
        assert_eq!(BIPED.parts.len(), layer.model.parts.len());
        for (base, worn) in BIPED.parts.iter().zip(layer.model.parts.iter()) {
            assert_eq!(base.box_.origin, worn.box_.origin);
            assert_eq!(base.box_.size, worn.box_.size);
            assert_eq!(base.box_.tex_u, worn.box_.tex_u);
            assert_eq!(base.box_.tex_v, worn.box_.tex_v);
            assert_eq!(base.pivot, worn.pivot);
            assert!(worn.box_.inflate > base.box_.inflate);
        }
    }

    #[test]
    fn walking_swings_each_arm_against_the_leg_on_the_same_side() {
        let parts = biped_posed(BIPED, BipedPose::new(3.0, 1.0, 0.0, 0.0));

        assert!(parts[RIGHT_ARM_INDEX].rotate_x * parts[RIGHT_LEG_INDEX].rotate_x < 0.0);
        assert!(parts[LEFT_ARM_INDEX].rotate_x * parts[LEFT_LEG_INDEX].rotate_x < 0.0);
        assert!(parts[RIGHT_LEG_INDEX].rotate_x * parts[LEFT_LEG_INDEX].rotate_x < 0.0);
    }

    #[test]
    fn standing_still_leaves_the_limbs_hanging_straight() {
        let parts = biped_posed(BIPED, BipedPose::new(3.0, 0.0, 0.0, 0.0));

        for part in parts {
            approx(0.0, part.rotate_x, 1.0e-6);
            approx(0.0, part.rotate_y, 1.0e-6);
            approx(0.0, part.rotate_z, 1.0e-6);
        }
    }

    #[test]
    fn the_head_carries_the_look_angles_the_body_does_not() {
        let parts = biped_posed(BIPED, BipedPose::new(0.0, 0.0, 30.0, -20.0));

        let degrees = std::f32::consts::PI / 180.0;
        approx(30.0 * degrees, parts[BIPED.head_index].rotate_y, 1.0e-6);
        approx(-20.0 * degrees, parts[BIPED.head_index].rotate_x, 1.0e-6);
        approx(0.0, parts[BODY_INDEX].rotate_y, 1.0e-6);
    }

    #[test]
    fn an_armour_layer_poses_exactly_like_the_skin_under_it() {
        let pose = BipedPose::new(2.0, 0.8, 15.0, 5.0);
        let skin = biped_posed(BIPED, pose);
        let worn = biped_posed(biped_armor(ArmorSlot::Chestplate).model, pose);

        for (base, layer) in skin.iter().zip(worn.iter()) {
            assert_eq!(base.rotate_x, layer.rotate_x);
            assert_eq!(base.rotate_y, layer.rotate_y);
            assert_eq!(base.rotate_z, layer.rotate_z);
            assert_eq!(base.pivot, layer.pivot);
        }
    }

    fn measure_part_bounds(parts: &[Part], out: &mut [[[f32; 3]; 2]]) {
        for (part, bound) in parts.iter().zip(out.iter_mut()) {
            let mut mesh = MeshBuilder::default();
            append_part(&mut mesh, *part, 64.0, 32.0, Pose::default(), Lit::default());
            assert_eq!(24, mesh.vertices.len());

            bound[0] = [1000.0, 1000.0, 1000.0];
            bound[1] = [-1000.0, -1000.0, -1000.0];
            for v in &mesh.vertices {
                bound[0] = [
                    bound[0][0].min(v.x),
                    bound[0][1].min(v.y),
                    bound[0][2].min(v.z),
                ];
                bound[1] = [
                    bound[1][0].max(v.x),
                    bound[1][1].max(v.y),
                    bound[1][2].max(v.z),
                ];
            }
        }
    }

    #[test]
    fn model_boats_hull_and_four_walls_close_into_a_boat() {
        let mut bounds = [[[0.0f32; 3]; 2]; 5];
        measure_part_bounds(BOAT.parts, &mut bounds);

        let tol = 1.0e-5;
        let hull = bounds[0];
        approx(-0.75, hull[0][0], tol);
        approx(0.75, hull[1][0], tol);
        approx(-0.4375, hull[0][1], tol);
        approx(-0.1875, hull[1][1], tol);
        approx(-0.5, hull[0][2], tol);
        approx(0.5, hull[1][2], tol);

        for wall in &bounds[1..] {
            approx(hull[1][1], wall[0][1], tol);
            approx(0.1875, wall[1][1], tol);
        }

        approx(-0.75, bounds[1][0][0], tol);
        approx(-0.625, bounds[1][1][0], tol);
        approx(0.625, bounds[2][0][0], tol);
        approx(0.75, bounds[2][1][0], tol);
        approx(hull[1][2], bounds[3][0][2], tol);
        approx(0.625, bounds[3][1][2], tol);
        approx(-0.625, bounds[4][0][2], tol);
        approx(hull[0][2], bounds[4][1][2], tol);
    }

    #[test]
    fn model_minecarts_floor_four_walls_and_inner_plate_close_into_a_cart() {
        let mut bounds = [[[0.0f32; 3]; 2]; 6];
        measure_part_bounds(MINECART.parts, &mut bounds);

        let tol = 1.0e-5;
        let floor = bounds[0];
        approx(-0.625, floor[0][0], tol);
        approx(0.625, floor[1][0], tol);
        approx(-0.3125, floor[0][1], tol);
        approx(-0.1875, floor[1][1], tol);

        for wall in &bounds[1..5] {
            approx(floor[1][1], wall[0][1], tol);
            approx(0.3125, wall[1][1], tol);
        }

        // RenderMinecart passes -0.1 as ModelMinecart.render's third argument, which the model
        // folds into the inner plate's pivot. Without it the plate's top face lands exactly on
        // the floor's and the two z-fight.
        let inner = bounds[5];
        assert!(inner[1][1] < floor[1][1]);
        approx(-0.19375, inner[1][1], tol);
        approx(-0.25625, inner[0][1], tol);
    }

    #[test]
    fn the_ghasts_nine_tentacles_hang_from_a_three_by_three_grid_under_its_body_at_the_lengths_model_ghast_rolls_for_them()
    {
        let ghast = ghast();
        let body = ghast.parts[0];
        assert_eq!([0.0, -16.0, 0.0], body.pivot);
        assert_eq!([16.0, 16.0, 16.0], body.box_.size);

        let expected = [
            [-3.75, -5.0, 8.0],
            [1.25, -5.0, 13.0],
            [6.25, -5.0, 9.0],
            [-6.25, 0.0, 11.0],
            [-1.25, 0.0, 11.0],
            [3.75, 0.0, 10.0],
            [-3.75, 5.0, 12.0],
            [1.25, 5.0, 9.0],
            [6.25, 5.0, 12.0],
        ];

        assert_eq!(expected.len(), ghast.parts.len() - 1);
        for (part, want) in ghast.parts[1..].iter().zip(expected) {
            assert_eq!([want[0], -9.0, want[1]], part.pivot);
            assert_eq!([2.0, want[2], 2.0], part.box_.size);
        }
    }
}
