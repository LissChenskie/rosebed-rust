// PORT-STUB: subsets of the entity kinds `explosion.zig` and `interact.zig`
// use: `Animal.zig`, `Pig.zig`, `Sheep.zig`, `Wolf.zig`, `Painting.zig`,
// `Minecart.zig`, `Boat.zig`, `Thrown.zig` and `Particle.zig`.
//!
//! Only the fields and methods the two ported files reach are extracted; the
//! full AI, physics and rendering of each mob stay in the real crates
//! (`rosebed-animal`, `rosebed-animals`, `rosebed-mobs`, ...), which are typed
//! over `rosebed-world` and cannot be built here while the
//! `rosebed-light` -> `rosebed-terrain` chain is broken.

use rosebed_core::math::{Aabb, Vec3, util};
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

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
    matches!(item, Item::pork_raw | Item::pork_cooked)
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Art {
    Kebab,
    Aztec,
    Alban,
    Aztec2,
    Bomb,
    Plant,
    Wasteland,
    Pool,
    Courbet,
    Sea,
    Sunset,
    Creebet,
    Wanderer,
    Graham,
    Match,
    Bust,
    Stage,
    Void,
    SkullAndRoses,
    Fighters,
    Pointer,
    Pigscene,
    BurningSkull,
    Skeleton,
    DonkeyKong,
}

#[derive(Clone, Copy, Debug)]
pub struct ArtInfo {
    pub size_x: u8,
    pub size_y: u8,
    pub offset_x: u16,
    pub offset_y: u16,
    pub title: &'static str,
}

impl Art {
    pub const ALL: [Art; 25] = [
        Art::Kebab,
        Art::Aztec,
        Art::Alban,
        Art::Aztec2,
        Art::Bomb,
        Art::Plant,
        Art::Wasteland,
        Art::Pool,
        Art::Courbet,
        Art::Sea,
        Art::Sunset,
        Art::Creebet,
        Art::Wanderer,
        Art::Graham,
        Art::Match,
        Art::Bust,
        Art::Stage,
        Art::Void,
        Art::SkullAndRoses,
        Art::Fighters,
        Art::Pointer,
        Art::Pigscene,
        Art::BurningSkull,
        Art::Skeleton,
        Art::DonkeyKong,
    ];

    pub fn info(self) -> ArtInfo {
        let (size_x, size_y, offset_x, offset_y, title) = match self {
            Art::Kebab => (16, 16, 0, 0, "Kebab"),
            Art::Aztec => (16, 16, 16, 0, "Aztec"),
            Art::Alban => (16, 16, 32, 0, "Alban"),
            Art::Aztec2 => (16, 16, 48, 0, "Aztec2"),
            Art::Bomb => (16, 16, 64, 0, "Bomb"),
            Art::Plant => (16, 16, 80, 0, "Plant"),
            Art::Wasteland => (16, 16, 96, 0, "Wasteland"),
            Art::Pool => (32, 16, 0, 32, "Pool"),
            Art::Courbet => (32, 16, 32, 32, "Courbet"),
            Art::Sea => (32, 16, 64, 32, "Sea"),
            Art::Sunset => (32, 16, 96, 32, "Sunset"),
            Art::Creebet => (32, 16, 128, 32, "Creebet"),
            Art::Wanderer => (16, 32, 0, 64, "Wanderer"),
            Art::Graham => (16, 32, 16, 64, "Graham"),
            Art::Match => (32, 32, 0, 128, "Match"),
            Art::Bust => (32, 32, 32, 128, "Bust"),
            Art::Stage => (32, 32, 64, 128, "Stage"),
            Art::Void => (32, 32, 96, 128, "Void"),
            Art::SkullAndRoses => (32, 32, 128, 128, "SkullAndRoses"),
            Art::Fighters => (64, 32, 0, 96, "Fighters"),
            Art::Pointer => (64, 64, 0, 192, "Pointer"),
            Art::Pigscene => (64, 64, 64, 192, "Pigscene"),
            Art::BurningSkull => (64, 64, 128, 192, "BurningSkull"),
            Art::Skeleton => (64, 48, 192, 64, "Skeleton"),
            Art::DonkeyKong => (64, 48, 192, 112, "DonkeyKong"),
        };
        ArtInfo {
            size_x,
            size_y,
            offset_x,
            offset_y,
            title,
        }
    }

    pub fn from_title(title: &str) -> Option<Art> {
        Art::ALL.into_iter().find(|art| art.info().title == title)
    }
}

const HANG_DEPTH: f32 = 9.0 / 16.0;
const BOX_SHRINK: f64 = 0.1 / 16.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Painting {
    pub id: EntityId,
    pub tile: [i32; 3],
    pub direction: u8,
    pub art: Art,
    pub position: Vec3,
    pub r#box: Aabb,
}

fn centre_offset(size: u8) -> f32 {
    if size == 32 || size == 64 { 0.5 } else { 0.0 }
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

    pub fn place(tile: [i32; 3], direction: u8, art: Art) -> Painting {
        let size = art.info();

        let mut half_x: f32 = size.size_x as f32;
        let half_y: f32 = size.size_y as f32 / 32.0;
        let mut half_z: f32 = size.size_x as f32;
        if direction != 0 && direction != 2 {
            half_x = 0.5;
        } else {
            half_z = 0.5;
        }
        half_x /= 32.0;
        half_z /= 32.0;

        let mut x: f32 = tile[0] as f32 + 0.5;
        let mut y: f32 = tile[1] as f32 + 0.5;
        let mut z: f32 = tile[2] as f32 + 0.5;

        match direction {
            0 => z -= HANG_DEPTH,
            1 => x -= HANG_DEPTH,
            2 => z += HANG_DEPTH,
            _ => x += HANG_DEPTH,
        }
        match direction {
            0 => x -= centre_offset(size.size_x),
            1 => z += centre_offset(size.size_x),
            2 => x += centre_offset(size.size_x),
            _ => z -= centre_offset(size.size_x),
        }
        y += centre_offset(size.size_y);

        Painting {
            id: NO_ID,
            tile,
            direction,
            art,
            position: Vec3::new(x as f64, y as f64, z as f64),
            r#box: Aabb::new(
                (x - half_x) as f64 + BOX_SHRINK,
                (y - half_y) as f64 + BOX_SHRINK,
                (z - half_z) as f64 + BOX_SHRINK,
                (x + half_x) as f64 - BOX_SHRINK,
                (y + half_y) as f64 - BOX_SHRINK,
                (z + half_z) as f64 - BOX_SHRINK,
            ),
        }
    }

    pub fn fits(self, world_map: &World, others: &[Painting], skip: Option<usize>) -> bool {
        if is_box_obstructed(world_map, self.r#box) {
            return false;
        }

        let size = self.art.info();
        let across = size.size_x / 16;
        let down = size.size_y / 16;

        let mut origin_x = self.tile[0];
        let mut origin_z = self.tile[2];
        let half_across: f64 = size.size_x as f64 / 32.0;
        match self.direction {
            0 | 2 => origin_x = util::floor_double(self.position.x - half_across),
            1 | 3 => origin_z = util::floor_double(self.position.z - half_across),
            _ => {}
        }
        let origin_y = util::floor_double(self.position.y - size.size_y as f64 / 32.0);

        for column in 0..across as i32 {
            for row in 0..down as i32 {
                let material = match self.direction {
                    0 | 2 => world_map
                        .get_block(BlockPos::new(origin_x + column, origin_y + row, self.tile[2]))
                        .material(),
                    _ => world_map
                        .get_block(BlockPos::new(self.tile[0], origin_y + row, origin_z + column))
                        .material(),
                };
                if !material.is_solid() {
                    return false;
                }
            }
        }

        for (index, other) in others.iter().enumerate() {
            if skip == Some(index) {
                continue;
            }
            if self.r#box.intersects(other.r#box) {
                return false;
            }
        }
        true
    }

    pub fn pick_art(
        tile: [i32; 3],
        direction: u8,
        world_map: &World,
        others: &[Painting],
        rand: &mut JavaRandom,
    ) -> Option<Painting> {
        let mut fitting: Vec<Art> = Vec::new();
        for art in Art::ALL {
            if Painting::place(tile, direction, art).fits(world_map, others, None) {
                fitting.push(art);
            }
        }
        if fitting.is_empty() {
            return None;
        }

        let chosen = fitting[rand.next_int_bound(fitting.len() as i32) as usize];
        Some(Painting::place(tile, direction, chosen))
    }
}

/// The block-overlap half of `game_physics.isBoxObstructed`: a block cell
/// obstructs when its cube strictly overlaps the box.
fn is_box_obstructed(world_map: &World, box_: Aabb) -> bool {
    let low = [
        util::floor_double(box_.min_x),
        util::floor_double(box_.min_y),
        util::floor_double(box_.min_z),
    ];
    let high = [
        util::floor_double(box_.max_x),
        util::floor_double(box_.max_y),
        util::floor_double(box_.max_z),
    ];
    let min = [box_.min_x, box_.min_y, box_.min_z];
    let max = [box_.max_x, box_.max_y, box_.max_z];

    for x in low[0]..=high[0] {
        for y in low[1]..=high[1] {
            for z in low[2]..=high[2] {
                let cell_low = [x as f64, y as f64, z as f64];
                let overlaps = (0..3).all(|axis| {
                    cell_low[axis] + 1.0 > min[axis] && cell_low[axis] < max[axis]
                });
                if !overlaps {
                    continue;
                }
                if world_map.get_block(BlockPos::new(x, y, z)).has_collision() {
                    return true;
                }
            }
        }
    }
    false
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
    pub const LAUNCH_SPEED: f32 = 1.5;
    pub const LAUNCH_SPREAD: f32 = 1.0;

    pub fn thrown_by(kind: ThrownKind, player: &Player, rand: &mut JavaRandom) -> Thrown {
        const HAND_OFFSET: f32 = 0.16;
        const EYE_OFFSET: f32 = 0.12;
        const HAND_DROP: f32 = 0.1;

        let eye = player.eye_position();
        let yaw_radians = player.yaw / 180.0 * std::f32::consts::PI;

        let position = Vec3::new(
            eye.x - (util::cos(yaw_radians) * HAND_OFFSET) as f64,
            eye.y + EYE_OFFSET as f64 - HAND_DROP as f64,
            eye.z - (util::sin(yaw_radians) * HAND_OFFSET) as f64,
        );

        let look = player.look_vector();
        let mut base = Entity::init(position, 0.25, 0.25);
        set_heading(
            &mut base,
            Vec3::new(look[0] as f64, look[1] as f64, look[2] as f64),
            Thrown::LAUNCH_SPEED,
            Thrown::LAUNCH_SPREAD,
            rand,
        );
        Thrown {
            kind,
            base,
            owner: player.base.id,
        }
    }
}

/// `projectile.setHeading` from `src/game/entity/projectile.zig`.
fn set_heading(base: &mut Entity, direction: Vec3, speed: f32, spread: f32, rand: &mut JavaRandom) {
    const SPREAD_SCALE: f32 = 0.0075;

    let length =
        (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z).sqrt();
    let mut x = direction.x / length;
    let mut y = direction.y / length;
    let mut z = direction.z / length;

    x += rand.next_gaussian() * SPREAD_SCALE as f64 * spread as f64;
    y += rand.next_gaussian() * SPREAD_SCALE as f64 * spread as f64;
    z += rand.next_gaussian() * SPREAD_SCALE as f64 * spread as f64;

    x *= speed as f64;
    y *= speed as f64;
    z *= speed as f64;

    base.motion = Vec3::new(x, y, z);
}

// ---------------------------------------------------------------------------
// Particle.zig
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ParticleKind {
    Digging,
    Smoke,
    Reddust,
    Heart,
    Explode,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: Vec3,
    pub motion: Vec3,
    pub kind: ParticleKind,
    pub max_age: i32,
    pub scale: f32,
    pub color: [f32; 3],
}

impl Particle {
    /// `Particle.spawnBase` from `src/game/entity/Particle.zig`.
    fn spawn_base(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        let mut motion = Vec3::new(
            drift.x + (rand.next_float() as f64 * 2.0 - 1.0) * 0.4,
            drift.y + (rand.next_float() as f64 * 2.0 - 1.0) * 0.4,
            drift.z + (rand.next_float() as f64 * 2.0 - 1.0) * 0.4,
        );
        let speed = (rand.next_double() + rand.next_double() + 1.0) * 0.15;
        let length = (motion.x * motion.x + motion.y * motion.y + motion.z * motion.z).sqrt();
        if length > 0.0 {
            motion.x = motion.x / length * speed * 0.4;
            motion.y = motion.y / length * speed * 0.4 + 0.1;
            motion.z = motion.z / length * speed * 0.4;
        }

        let _jitter_u = rand.next_float() * 3.0;
        let _jitter_v = rand.next_float() * 3.0;
        let spread = rand.next_float();

        Particle {
            position,
            motion,
            kind: ParticleKind::Digging,
            max_age: (4.0 / (rand.next_float() * 0.9 + 0.1)) as i32,
            scale: (spread * 0.5 + 0.5) * 2.0,
            color: [1.0, 1.0, 1.0],
        }
    }

    pub fn spawn_explode(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        const JITTER: f64 = 0.05;

        let mut particle = Particle::spawn_base(position, Vec3::ZERO, rand);
        particle.kind = ParticleKind::Explode;
        particle.motion = Vec3::new(
            drift.x + (rand.next_double() * 2.0 - 1.0) * JITTER,
            drift.y + (rand.next_double() * 2.0 - 1.0) * JITTER,
            drift.z + (rand.next_double() * 2.0 - 1.0) * JITTER,
        );

        let shade = rand.next_float() * 0.3 + 0.7;
        particle.color = [shade, shade, shade];
        particle.scale = rand.next_float() * rand.next_float() * 6.0 + 1.0;
        particle.max_age = (16.0 / (rand.next_float() as f64 * 0.8 + 0.2)) as i32 + 2;
        particle
    }

    pub fn spawn_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        Particle::spawn_smoke_scaled(position, drift, rand, 1.0)
    }

    pub fn spawn_large_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        Particle::spawn_smoke_scaled(position, drift, rand, 2.5)
    }

    fn spawn_smoke_scaled(
        position: Vec3,
        drift: Vec3,
        rand: &mut JavaRandom,
        scale: f32,
    ) -> Particle {
        let mut particle = Particle::spawn_base(position, Vec3::ZERO, rand);
        particle.kind = ParticleKind::Smoke;
        particle.motion = Vec3::new(
            particle.motion.x * 0.1 + drift.x,
            particle.motion.y * 0.1 + drift.y,
            particle.motion.z * 0.1 + drift.z,
        );

        let shade = rand.next_float() * 0.3;
        particle.color = [shade, shade, shade];
        particle.scale *= 12.0 / 16.0;
        particle.scale *= scale;

        let base_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
        particle.max_age = (base_age as f32 * scale) as i32;
        particle
    }

    pub fn spawn_reddust(position: Vec3, color: [f32; 3], rand: &mut JavaRandom) -> Particle {
        const REDDUST_LAUNCH: f64 = 0.1;

        let mut particle = Particle::spawn_base(position, Vec3::ZERO, rand);
        particle.kind = ParticleKind::Reddust;
        particle.motion.x *= REDDUST_LAUNCH;
        particle.motion.y *= REDDUST_LAUNCH;
        particle.motion.z *= REDDUST_LAUNCH;

        let red = if color[0] == 0.0 { 1.0 } else { color[0] };
        let shade = rand.next_float() * 0.4 + 0.6;
        particle.color = [
            (rand.next_float() * 0.2 + 0.8) * red * shade,
            (rand.next_float() * 0.2 + 0.8) * color[1] * shade,
            (rand.next_float() * 0.2 + 0.8) * color[2] * shade,
        ];
        particle.scale *= 12.0 / 16.0;
        particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
        particle
    }

    pub fn spawn_heart(position: Vec3, rand: &mut JavaRandom) -> Particle {
        const HEART_LIFT: f64 = 0.1;
        const HEART_SCALE: f32 = 2.0;
        const HEART_AGE: i32 = 16;

        let mut particle = Particle::spawn_base(position, Vec3::ZERO, rand);
        particle.kind = ParticleKind::Heart;
        particle.motion = Vec3::new(
            particle.motion.x * 0.01,
            particle.motion.y * 0.01 + HEART_LIFT,
            particle.motion.z * 0.01,
        );
        particle.scale *= 12.0 / 16.0 * HEART_SCALE;
        particle.max_age = HEART_AGE;
        particle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::world::World;

    fn speed(motion: Vec3) -> f64 {
        (motion.x * motion.x + motion.y * motion.y + motion.z * motion.z).sqrt()
    }

    #[test]
    fn a_thrown_item_leaves_the_hand_at_the_launch_speed() {
        let player = Player::spawn(Vec3::new(0.0, 0.0, 0.0));
        let mut rand = JavaRandom::new(7);
        let thrown = Thrown::thrown_by(ThrownKind::Egg, &player, &mut rand);

        assert!((speed(thrown.base.motion) - 1.5).abs() < 0.02);
        assert!(thrown.base.motion.z > 1.4);
    }

    #[test]
    fn the_art_table_matches_the_enum_art_entries() {
        assert_eq!(25, Art::ALL.len());
        assert_eq!("Kebab", Art::ALL[0].info().title);
        assert_eq!("DonkeyKong", Art::ALL[24].info().title);
        assert_eq!("SkullAndRoses", Art::SkullAndRoses.info().title);

        let donkey = Art::DonkeyKong.info();
        assert_eq!(64, donkey.size_x);
        assert_eq!(48, donkey.size_y);
        assert_eq!(192, donkey.offset_x);
        assert_eq!(112, donkey.offset_y);
    }

    #[test]
    fn a_painting_hangs_just_clear_of_the_block_behind_it() {
        let north = Painting::place([8, 4, 8], 0, Art::Kebab);
        assert!((north.position.z - (8.5 - 9.0 / 16.0)).abs() < 1.0e-6);
        assert!((north.position.x - 8.5).abs() < 1.0e-6);

        let west = Painting::place([8, 4, 8], 1, Art::Kebab);
        assert!((west.position.x - (8.5 - 9.0 / 16.0)).abs() < 1.0e-6);
    }

    #[test]
    fn an_even_sized_painting_is_nudged_half_a_block_onto_the_grid() {
        let small = Painting::place([8, 4, 8], 0, Art::Kebab);
        assert!((small.position.x - 8.5).abs() < 1.0e-6);
        assert!((small.position.y - 4.5).abs() < 1.0e-6);

        let wide = Painting::place([8, 4, 8], 0, Art::Pool);
        assert!((wide.position.x - 8.0).abs() < 1.0e-6);

        let tall = Painting::place([8, 4, 8], 0, Art::Wanderer);
        assert!((tall.position.y - 5.0).abs() < 1.0e-6);
    }

    #[test]
    fn the_art_is_chosen_only_from_the_ones_that_fit_the_space() {
        let mut world = World::new();
        world.create_chunk(0, 0);
        world.set_block(BlockPos::new(8, 2, 8), Block::stone);

        let mut rand = JavaRandom::new(1);
        for _ in 0..40 {
            let hung = Painting::pick_art([8, 2, 8], 0, &world, &[], &mut rand).unwrap();
            let size = hung.art.info();
            assert_eq!(16, size.size_x);
            assert_eq!(16, size.size_y);
        }
    }
}
