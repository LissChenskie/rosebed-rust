// PORT-STUB: subsets of the entity kinds `explosion.zig` and `interact.zig`
// use: `Animal.zig`, `Pig.zig`, `Sheep.zig`, `Wolf.zig`, `Painting.zig`,
// `Minecart.zig`, `Boat.zig`, `Thrown.zig` and `Particle.zig`.
//!
//! Only the fields and methods the two ported files reach are extracted; the
//! full AI, physics and rendering of each mob stay in the unported originals.

use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::JavaRandom;

use crate::shim::entity::{Entity, EntityId, NO_ID};
use crate::shim::player::Player;
use crate::shim::world::{Block, Id, Item, MinecartKind, Side, Stack, World};

// ---------------------------------------------------------------------------
// Animal.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Animal {
    pub base: Entity,
    pub health: i32,
}

impl Animal {
    pub fn spawn(position: Vec3, width: f64, height: f64) -> Animal {
        Animal {
            base: Entity::init(position, width, height),
            health: 10,
        }
    }

    /// PORT-STUB: the full damage reaction (sounds, knockback, death drops) is
    /// in the unported Animal; this keeps the health effect and the bool.
    pub fn hurt(
        &mut self,
        _world_map: &World,
        amount: i32,
        _source: Option<Attacker>,
        _rand: &mut JavaRandom,
    ) -> bool {
        if self.health <= 0 {
            return false;
        }
        self.health -= amount;
        true
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: EntityId,
    pub mob: EntityId,
}

#[derive(Clone, Debug)]
pub struct PlayerView {
    pub id: EntityId,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<Item>,
    pub name: String,
}

// ---------------------------------------------------------------------------
// Pig.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Pig {
    pub animal: Animal,
    pub saddled: bool,
}

// ---------------------------------------------------------------------------
// Sheep.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Sheep {
    pub animal: Animal,
    pub fleece_color: u8,
    pub sheared: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drops {
    pub count: u8,
    pub color: u8,
}

impl Drops {
    pub fn stack(self) -> Stack {
        Stack {
            id: Id::Block(Block::wool),
            count: 1,
            meta: self.color as u16,
        }
    }
}

impl Sheep {
    pub fn shear(&mut self, rand: &mut JavaRandom) -> Option<Drops> {
        if self.sheared {
            return None;
        }
        self.sheared = true;
        Some(Drops {
            count: 2 + rand.next_int_bound(3) as u8,
            color: self.fleece_color,
        })
    }
}

// ---------------------------------------------------------------------------
// Wolf.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Wolf {
    pub animal: Animal,
    pub tamed: bool,
    pub sitting: bool,
    pub angry: bool,
    pub owner_id: EntityId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Tamed,
    Refused,
    Fed,
    Sat,
    Stood,
}

const TAME_ODDS: i32 = 3;
const TAMED_HEALTH: i32 = 20;
const PORK_HEAL: i32 = 3;

fn is_favourite_meat(item: Item) -> bool {
    matches!(item.0, 319 | 320) // pork_raw, pork_cooked
}

impl Wolf {
    pub fn interact_with(
        &mut self,
        player: PlayerView,
        held: Option<Item>,
        rand: &mut JavaRandom,
    ) -> Option<Use> {
        if !self.tamed {
            let item = held?;
            if item != Item::bone || self.angry {
                return None;
            }
            if rand.next_int_bound(TAME_ODDS) != 0 {
                return Some(Use::Refused);
            }
            self.tamed = true;
            self.owner_id = player.id;
            self.sitting = true;
            return Some(Use::Tamed);
        }

        if let Some(item) = held {
            if is_favourite_meat(item) && self.animal.health < TAMED_HEALTH {
                self.animal.health = (self.animal.health + PORK_HEAL).min(TAMED_HEALTH);
                return Some(Use::Fed);
            }
        }

        self.sitting = !self.sitting;
        Some(if self.sitting { Use::Sat } else { Use::Stood })
    }
}

// ---------------------------------------------------------------------------
// Painting.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Painting {
    pub id: EntityId,
    pub tile: [i32; 3],
    pub direction: u8,
    pub position: Vec3,
    pub r#box: Aabb,
}

impl Painting {
    pub fn direction_from_face(face: Side) -> Option<u8> {
        match face {
            Side::Down | Side::Up => None,
            Side::North => Some(0),
            Side::West => Some(1),
            Side::South => Some(2),
            Side::East => Some(3),
        }
    }

    /// PORT-STUB: the art table is not extracted; the shim hangs one
    /// fixed-size painting when the spot is free.
    pub fn pick_art(
        tile: [i32; 3],
        direction: u8,
        _world_map: &World,
        others: &[Painting],
        _rand: &mut JavaRandom,
    ) -> Option<Painting> {
        let painting = Painting::place(tile, direction);
        if !painting.fits(others) {
            return None;
        }
        Some(painting)
    }

    fn place(tile: [i32; 3], direction: u8) -> Painting {
        let clearance = 9.0 / 16.0;
        let centre = Vec3::new(
            tile[0] as f64 + 0.5,
            tile[1] as f64 + 0.5,
            tile[2] as f64 + 0.5,
        );
        let position = match direction {
            0 => Vec3::new(centre.x, centre.y, centre.z - clearance),
            1 => Vec3::new(centre.x - clearance, centre.y, centre.z),
            2 => Vec3::new(centre.x, centre.y, centre.z + clearance),
            _ => Vec3::new(centre.x + clearance, centre.y, centre.z),
        };
        let half = 0.5;
        let depth = 1.0 / 16.0;
        let box_ = Aabb::new(
            position.x - half,
            position.y - half,
            position.z - depth,
            position.x + half,
            position.y + half,
            position.z + depth,
        );
        Painting {
            id: NO_ID,
            tile,
            direction,
            position,
            r#box: box_,
        }
    }

    fn fits(self, others: &[Painting]) -> bool {
        others
            .iter()
            .all(|other| !self.r#box.intersects(other.r#box))
    }
}

// ---------------------------------------------------------------------------
// Minecart.zig / Boat.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Minecart {
    pub base: Entity,
    pub kind: MinecartKind,
    pub rider: EntityId,
    pub dead: bool,
}

impl Minecart {
    pub const WIDTH: f64 = 0.98;
    pub const HEIGHT: f64 = 0.7;
    pub const Y_OFFSET: f64 = Minecart::HEIGHT / 2.0;

    pub fn spawn(position: Vec3, kind: MinecartKind) -> Minecart {
        Minecart {
            base: Entity::init(position, Minecart::WIDTH, Minecart::HEIGHT),
            kind,
            rider: NO_ID,
            dead: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Boat {
    pub base: Entity,
    pub dead: bool,
}

impl Boat {
    pub const WIDTH: f64 = 1.5;
    pub const HEIGHT: f64 = 0.6;

    pub fn spawn(position: Vec3) -> Boat {
        Boat {
            base: Entity::init(position, Boat::WIDTH, Boat::HEIGHT),
            dead: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Thrown.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThrownKind {
    Egg,
    Snowball,
}

impl ThrownKind {
    pub fn item(self) -> Item {
        match self {
            ThrownKind::Egg => Item::egg,
            ThrownKind::Snowball => Item::snowball,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Thrown {
    pub kind: ThrownKind,
    pub base: Entity,
    pub owner: EntityId,
}

impl Thrown {
    pub fn thrown_by(kind: ThrownKind, player: &Player, _rand: &mut JavaRandom) -> Thrown {
        Thrown {
            kind,
            base: Entity::init(player.eye_position(), 0.25, 0.25),
            owner: player.base.id,
        }
    }
}

// ---------------------------------------------------------------------------
// Particle.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub motion: Vec3,
}

impl Particle {
    /// PORT-STUB: the full particle spawn (tile, colour, age) is not extracted;
    /// the RNG draws approximate the original so callers keep advancing `rand`.
    pub fn spawn_explode(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        const JITTER: f64 = 0.1;
        let _shade = rand.next_float();
        let _scale = rand.next_float() * rand.next_float();
        let _age = rand.next_float();
        Particle {
            position,
            motion: Vec3::new(
                drift.x + (rand.next_double() * 2.0 - 1.0) * JITTER,
                drift.y + (rand.next_double() * 2.0 - 1.0) * JITTER,
                drift.z + (rand.next_double() * 2.0 - 1.0) * JITTER,
            ),
        }
    }

    /// PORT-STUB: as above, reduced to the motion the original derives.
    pub fn spawn_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        let _shade = rand.next_float();
        let _age = rand.next_double();
        Particle {
            position,
            motion: drift,
        }
    }
}
