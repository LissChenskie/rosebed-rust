//! PORT-STUB: minimal stand-in for `src/world/entity_nbt.zig`.
//!
//! Covers the living record and the four monster variants, stored with the
//! same NBT keys as the Zig original. Only the pieces the monster files use
//! are here.

use rosebed_core::math::Vec3;
use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

pub const CREEPER_ID: &str = "Creeper";
pub const SKELETON_ID: &str = "Skeleton";
pub const SPIDER_ID: &str = "Spider";
pub const ZOMBIE_ID: &str = "Zombie";

pub const MAX_STORED_MOTION: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Living {
    pub position: Vec3,
    pub motion: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fall_distance: f32,
    pub fire: i16,
    pub air: i16,
    pub on_ground: bool,
    pub health: i16,
    pub hurt_time: i16,
    pub death_time: i16,
}

impl Living {
    pub fn at(position: Vec3) -> Living {
        Living {
            position,
            motion: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            fall_distance: 0.0,
            fire: 0,
            air: 300,
            on_ground: false,
            health: 10,
            hurt_time: 0,
            death_time: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Creeper {
    pub living: Living,
    pub powered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skeleton {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spider {
    pub living: Living,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zombie {
    pub living: Living,
}

fn double_list(vector: Vec3) -> Tag {
    Tag::List(List {
        element_type: TagId::Double,
        items: vec![
            Tag::Double(vector.x),
            Tag::Double(vector.y),
            Tag::Double(vector.z),
        ],
    })
}

fn float_list(values: [f32; 2]) -> Tag {
    Tag::List(List {
        element_type: TagId::Float,
        items: vec![Tag::Float(values[0]), Tag::Float(values[1])],
    })
}

fn store_living(compound: &mut Compound, id: &str, living: Living) {
    nbt::put_duped(compound, b"id", Tag::String(id.as_bytes().to_vec()));
    nbt::put_duped(compound, b"Pos", double_list(living.position));
    nbt::put_duped(compound, b"Motion", double_list(living.motion));
    nbt::put_duped(
        compound,
        b"Rotation",
        float_list([living.yaw, living.pitch]),
    );
    nbt::put_duped(compound, b"FallDistance", Tag::Float(living.fall_distance));
    nbt::put_duped(compound, b"Fire", Tag::Short(living.fire));
    nbt::put_duped(compound, b"Air", Tag::Short(living.air));
    nbt::put_duped(compound, b"OnGround", Tag::Byte(living.on_ground as i8));
    nbt::put_duped(compound, b"Health", Tag::Short(living.health));
    nbt::put_duped(compound, b"HurtTime", Tag::Short(living.hurt_time));
    nbt::put_duped(compound, b"DeathTime", Tag::Short(living.death_time));
    nbt::put_duped(compound, b"AttackTime", Tag::Short(0));
}

pub fn store_creeper(creeper: &Creeper) -> Tag {
    let mut compound = Compound::new();
    store_living(&mut compound, CREEPER_ID, creeper.living);
    if creeper.powered {
        nbt::put_duped(&mut compound, b"powered", Tag::Byte(1));
    }
    Tag::Compound(compound)
}

pub fn store_skeleton(skeleton: &Skeleton) -> Tag {
    let mut compound = Compound::new();
    store_living(&mut compound, SKELETON_ID, skeleton.living);
    Tag::Compound(compound)
}

pub fn store_spider(spider: &Spider) -> Tag {
    let mut compound = Compound::new();
    store_living(&mut compound, SPIDER_ID, spider.living);
    Tag::Compound(compound)
}

pub fn store_zombie(zombie: &Zombie) -> Tag {
    let mut compound = Compound::new();
    store_living(&mut compound, ZOMBIE_ID, zombie.living);
    Tag::Compound(compound)
}

fn doubles_field(compound: &Compound, key: &[u8], out: &mut Vec3) -> bool {
    let Some(Tag::List(list)) = compound.get(key) else {
        return false;
    };
    let mut values = [0.0f64; 3];
    let mut index = 0;
    for item in &list.items {
        if index == 3 {
            break;
        }
        let Tag::Double(value) = item else {
            return false;
        };
        values[index] = *value;
        index += 1;
    }
    if index != 3 {
        return false;
    }
    *out = Vec3::new(values[0], values[1], values[2]);
    true
}

fn floats_field(compound: &Compound, key: &[u8], out: &mut [f32; 2]) {
    let Some(Tag::List(list)) = compound.get(key) else {
        return;
    };
    for (slot, item) in out.iter_mut().zip(&list.items) {
        if let Tag::Float(value) = item {
            *slot = *value;
        }
    }
}

fn float_field(compound: &Compound, key: &[u8], fallback: f32) -> f32 {
    match compound.get(key) {
        Some(Tag::Float(value)) => *value,
        _ => fallback,
    }
}

fn bool_field(compound: &Compound, key: &[u8]) -> bool {
    match compound.get(key) {
        Some(Tag::Byte(value)) => *value != 0,
        _ => false,
    }
}

fn drop_wild_motion(motion: Vec3) -> Vec3 {
    Vec3::new(
        if motion.x.abs() > MAX_STORED_MOTION {
            0.0
        } else {
            motion.x
        },
        if motion.y.abs() > MAX_STORED_MOTION {
            0.0
        } else {
            motion.y
        },
        if motion.z.abs() > MAX_STORED_MOTION {
            0.0
        } else {
            motion.z
        },
    )
}

fn load_living(compound: &Compound) -> Option<Living> {
    let mut living = Living::at(Vec3::ZERO);
    if !doubles_field(compound, b"Pos", &mut living.position) {
        return None;
    }
    let _ = doubles_field(compound, b"Motion", &mut living.motion);
    living.motion = drop_wild_motion(living.motion);

    let mut rotation = [0.0f32; 2];
    floats_field(compound, b"Rotation", &mut rotation);
    living.yaw = rotation[0];
    living.pitch = rotation[1];

    living.fall_distance = float_field(compound, b"FallDistance", 0.0);
    living.fire = nbt::short_field(compound, b"Fire");
    living.air = match compound.get(b"Air".as_slice()) {
        Some(Tag::Short(value)) => *value,
        _ => 300,
    };
    living.on_ground = bool_field(compound, b"OnGround");
    living.health = match compound.get(b"Health".as_slice()) {
        Some(Tag::Short(value)) => *value,
        _ => 10,
    };
    living.hurt_time = nbt::short_field(compound, b"HurtTime");
    living.death_time = nbt::short_field(compound, b"DeathTime");
    Some(living)
}

fn entity_id(compound: &Compound) -> Option<&[u8]> {
    match compound.get(b"id".as_slice())? {
        Tag::String(id) => Some(id),
        _ => None,
    }
}

fn has_id(compound: &Compound, id: &str) -> bool {
    entity_id(compound) == Some(id.as_bytes())
}

pub fn load_creeper(compound: &Compound) -> Option<Creeper> {
    if !has_id(compound, CREEPER_ID) {
        return None;
    }
    let living = load_living(compound)?;
    Some(Creeper {
        living,
        powered: bool_field(compound, b"powered"),
    })
}

pub fn load_skeleton(compound: &Compound) -> Option<Skeleton> {
    if !has_id(compound, SKELETON_ID) {
        return None;
    }
    Some(Skeleton {
        living: load_living(compound)?,
    })
}

pub fn load_spider(compound: &Compound) -> Option<Spider> {
    if !has_id(compound, SPIDER_ID) {
        return None;
    }
    Some(Spider {
        living: load_living(compound)?,
    })
}

pub fn load_zombie(compound: &Compound) -> Option<Zombie> {
    if !has_id(compound, ZOMBIE_ID) {
        return None;
    }
    Some(Zombie {
        living: load_living(compound)?,
    })
}
