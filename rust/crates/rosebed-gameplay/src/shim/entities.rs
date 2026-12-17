// PORT-STUB: subset of `src/game/Entities.zig`, covering the collections and
// operations `explosion.zig` and `interact.zig` reach.
//!
//! `rosebed-entities` is the full port, but it is typed over its own shim
//! family (`rosebed_entities::shim::*`) and `rosebed-world`, which cannot be
//! built in this workspace while the `rosebed-light` -> `rosebed-terrain`
//! chain is broken; this file keeps only the lists the two ported files touch.

use rosebed_core::math::{Aabb, Vec3, util};
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::entity::{Entity, EntityId};
use crate::shim::inventory::ItemStack;
use crate::shim::mobs::{
    Animal, Boat, Drops, Minecart, Painting, Particle, PlayerView, Sheep, Thrown, ThrownKind,
};
use crate::shim::player::Player;
use crate::shim::world::{Id, Item, MinecartKind, Stack, World};

/// PORT-STUB: the mob type id (`mob.Id`) is a registry key in the original.
pub type MobId = u8;

#[derive(Clone, Copy, Debug)]
pub struct Mob {
    pub type_id: MobId,
    pub animal: Animal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Mob(EntityId),
    Painting(EntityId),
    Boat(EntityId),
    Minecart(EntityId),
    Player(EntityId),
}

#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    pub base: Entity,
    pub owner: EntityId,
}

impl Arrow {
    pub const LAUNCH_SPEED: f32 = 1.5;
    pub const LAUNCH_SPREAD: f32 = 1.0;

    pub fn shot_by(player: &Player, rand: &mut JavaRandom) -> Arrow {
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
        let mut base = Entity::init(position, 0.5, 0.5);
        set_heading(
            &mut base,
            Vec3::new(look[0] as f64, look[1] as f64, look[2] as f64),
            Arrow::LAUNCH_SPEED,
            Arrow::LAUNCH_SPREAD,
            rand,
        );
        Arrow {
            base,
            owner: player.base.id,
        }
    }
}

/// `projectile.setHeading` from `src/game/entity/projectile.zig`: normalise
/// the direction, jitter it by a gaussian spread and scale it to the launch
/// speed.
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

#[derive(Clone, Copy, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: Stack,
}

impl ItemEntity {
    pub fn spawn(position: Vec3, stack: Stack, _rand: &mut JavaRandom) -> ItemEntity {
        ItemEntity {
            base: Entity::init(position, 0.25, 0.25),
            stack,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Blast {
    pub at: Vec3,
    pub size: f32,
    pub first: usize,
    pub count: usize,
}

/// PORT-STUB: one flat struct in place of Entities' many typed lists; only the
/// lists the two ported files touch are present.
pub struct Entities {
    pub mobs: Vec<Mob>,
    pub particles: Vec<Particle>,
    pub paintings: Vec<Painting>,
    pub arrows: Vec<Arrow>,
    pub thrown: Vec<Thrown>,
    pub boats: Vec<Boat>,
    pub minecarts: Vec<Minecart>,
    pub items: Vec<ItemEntity>,
    pub primed: Vec<BlockPos>,
    pub blast_blocks: Vec<[i8; 3]>,
    pub blasts: Vec<Blast>,
    pub next_entity_id: EntityId,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities::new()
    }
}

impl Entities {
    pub const ENTITY_REACH: f64 = 3.0;
    const COLLISION_BORDER: f64 = 0.1;

    pub fn new() -> Entities {
        Entities {
            mobs: Vec::new(),
            particles: Vec::new(),
            paintings: Vec::new(),
            arrows: Vec::new(),
            thrown: Vec::new(),
            boats: Vec::new(),
            minecarts: Vec::new(),
            items: Vec::new(),
            primed: Vec::new(),
            blast_blocks: Vec::new(),
            blasts: Vec::new(),
            next_entity_id: 1,
        }
    }

    pub fn deinit(&mut self) {}

    pub fn take_id(&mut self) -> EntityId {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    pub fn mob_by_id(&self, id: EntityId) -> Option<&Mob> {
        self.mobs.iter().find(|entry| entry.animal.base.id == id)
    }

    pub fn boat_by_id(&mut self, id: EntityId) -> Option<&mut Boat> {
        self.boats
            .iter_mut()
            .find(|boat| boat.base.id == id && !boat.dead)
    }

    pub fn minecart_by_id(&mut self, id: EntityId) -> Option<&mut Minecart> {
        self.minecarts
            .iter_mut()
            .find(|cart| cart.base.id == id && !cart.dead)
    }

    pub fn spawn_boat(&mut self, position: Vec3) -> EntityId {
        let mut boat = Boat::spawn(position);
        boat.base.id = self.take_id();
        let id = boat.base.id;
        self.boats.push(boat);
        id
    }

    pub fn spawn_minecart(&mut self, position: Vec3, kind: MinecartKind) -> EntityId {
        let mut cart = Minecart::spawn(
            Vec3::new(position.x, position.y - Minecart::Y_OFFSET, position.z),
            kind,
        );
        cart.base.id = self.take_id();
        let id = cart.base.id;
        self.minecarts.push(cart);
        id
    }

    pub fn spawn_painting(&mut self, painting: Painting) {
        let mut hung = painting;
        hung.id = self.take_id();
        self.paintings.push(hung);
    }

    pub fn remove_painting(&mut self, id: EntityId) -> Option<Painting> {
        let index = self.paintings.iter().position(|hung| hung.id == id)?;
        Some(self.paintings.remove(index))
    }

    pub fn drop_stack(&mut self, pos: BlockPos, stack: ItemStack, rand: &mut JavaRandom) {
        let position = Vec3::new(
            pos.x as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.y as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.z as f64 + rand.next_float() as f64 * 0.7 + 0.15,
        );
        self.items.push(ItemEntity::spawn(position, stack, rand));
    }

    pub fn drop_stack_at(&mut self, position: Vec3, stack: ItemStack, rand: &mut JavaRandom) {
        self.items.push(ItemEntity::spawn(position, stack, rand));
    }

    pub fn drop_sheared_wool(&mut self, sheep: &Sheep, drops: Drops, rand: &mut JavaRandom) {
        const SHEAR_DROP_LIFT: f64 = 1.0;
        let position = sheep
            .animal
            .base
            .position
            .add(Vec3::new(0.0, SHEAR_DROP_LIFT, 0.0));
        for _ in 0..drops.count {
            let mut wool = ItemEntity::spawn(position, drops.stack(), rand);
            wool.base.motion.y += rand.next_float() as f64 * 0.05;
            wool.base.motion.x += (rand.next_float() - rand.next_float()) as f64 * 0.1;
            wool.base.motion.z += (rand.next_float() - rand.next_float()) as f64 * 0.1;
            self.items.push(wool);
        }
    }

    pub fn eject_record(&mut self, pos: BlockPos, stack: ItemStack, rand: &mut JavaRandom) {
        let position = Vec3::new(
            pos.x as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.y as f64 + rand.next_float() as f64 * 0.7 + 0.66,
            pos.z as f64 + rand.next_float() as f64 * 0.7 + 0.15,
        );
        self.items.push(ItemEntity::spawn(position, stack, rand));
    }

    pub fn spawn_redstone_ore_particles(
        &mut self,
        world_map: &World,
        pos: BlockPos,
        rand: &mut JavaRandom,
    ) {
        const SAMPLES: usize = 6;
        const LIFT: f64 = 1.0 / 16.0;

        for sample in 0..SAMPLES {
            let mut px = pos.x as f64 + rand.next_float() as f64;
            let mut py = pos.y as f64 + rand.next_float() as f64;
            let mut pz = pos.z as f64 + rand.next_float() as f64;

            match sample {
                0 => {
                    if !world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube() {
                        py = (pos.y + 1) as f64 + LIFT;
                    }
                }
                1 => {
                    if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
                        py = pos.y as f64 - LIFT;
                    }
                }
                2 => {
                    if !world_map.get_block(pos.offset(0, 0, 1)).is_opaque_cube() {
                        pz = (pos.z + 1) as f64 + LIFT;
                    }
                }
                3 => {
                    if !world_map.get_block(pos.offset(0, 0, -1)).is_opaque_cube() {
                        pz = pos.z as f64 - LIFT;
                    }
                }
                4 => {
                    if !world_map.get_block(pos.offset(1, 0, 0)).is_opaque_cube() {
                        px = (pos.x + 1) as f64 + LIFT;
                    }
                }
                _ => {
                    if !world_map.get_block(pos.offset(-1, 0, 0)).is_opaque_cube() {
                        px = pos.x as f64 - LIFT;
                    }
                }
            }

            let inside = px >= pos.x as f64
                && px <= (pos.x + 1) as f64
                && py >= 0.0
                && py <= (pos.y + 1) as f64
                && pz >= pos.z as f64
                && pz <= (pos.z + 1) as f64;
            if inside {
                continue;
            }

            self.particles.push(Particle::spawn_reddust(
                Vec3::new(px, py, pz),
                [0.0, 0.0, 0.0],
                rand,
            ));
        }
    }

    pub fn throw_item(&mut self, kind: ThrownKind, player: &Player, rand: &mut JavaRandom) {
        self.thrown.push(Thrown::thrown_by(kind, player, rand));
    }

    pub fn shoot_arrow(&mut self, player: &Player, rand: &mut JavaRandom) {
        self.arrows.push(Arrow::shot_by(player, rand));
    }

    pub fn spawn_treat_reaction(&mut self, animal: Animal, pleased: bool, rand: &mut JavaRandom) {
        const TREAT_PARTICLES: usize = 7;

        for _ in 0..TREAT_PARTICLES {
            let drift = Vec3::new(
                rand.next_gaussian() * 0.02,
                rand.next_gaussian() * 0.02,
                rand.next_gaussian() * 0.02,
            );
            let at = Vec3::new(
                animal.base.position.x + rand.next_float() as f64 * animal.base.width * 2.0
                    - animal.base.width,
                animal.base.position.y + 0.5 + rand.next_float() as f64 * animal.base.height,
                animal.base.position.z + rand.next_float() as f64 * animal.base.width * 2.0
                    - animal.base.width,
            );
            self.particles.push(if pleased {
                Particle::spawn_heart(at, rand)
            } else {
                Particle::spawn_smoke(at, drift, rand)
            });
        }
    }

    pub fn spawn_evaporation_smoke(&mut self, pos: BlockPos, rand: &mut JavaRandom) {
        const EVAPORATION_PARTICLES: usize = 8;

        for _ in 0..EVAPORATION_PARTICLES {
            let at = Vec3::new(
                pos.x as f64 + rand.next_double(),
                pos.y as f64 + rand.next_double(),
                pos.z as f64 + rand.next_double(),
            );
            self.particles
                .push(Particle::spawn_large_smoke(at, Vec3::ZERO, rand));
        }
    }

    pub fn view_of(player: &Player) -> PlayerView {
        let held: Option<Item> =
            player
                .inventory
                .selected_stack()
                .and_then(|stack| match stack.id {
                    Id::Item(id) => Some(id),
                    Id::Block(_) => None,
                });

        PlayerView {
            id: player.base.id,
            position: player.base.position,
            eye_height: crate::shim::player::EYE_HEIGHT,
            alive: player.health > 0,
            height: crate::shim::player::HEIGHT,
            held,
            name: player.name.clone(),
        }
    }

    pub fn thrown_kind(item: Option<Item>) -> Option<ThrownKind> {
        match item? {
            Item::egg => Some(ThrownKind::Egg),
            Item::snowball => Some(ThrownKind::Snowball),
            _ => None,
        }
    }

    pub fn pick(
        &mut self,
        origin: Vec3,
        look: [f32; 3],
        reach: f64,
        roster: &[*mut Player],
    ) -> Option<Target> {
        let start = origin;
        let along = Vec3::new(look[0] as f64, look[1] as f64, look[2] as f64);

        let mut found: Option<Target> = None;
        let mut nearest: f64 = 0.0;

        for painting in &self.paintings {
            let target = Target::Painting(painting.id);
            if box_holds(painting.r#box, start) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(painting.r#box, start, along, reach) {
                if distance < nearest || nearest == 0.0 {
                    found = Some(target);
                    nearest = distance;
                }
            }
        }

        for cart in &self.minecarts {
            if cart.dead {
                continue;
            }
            let box_ = cart.base.bounding_box().expand(
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
            );
            let target = Target::Minecart(cart.base.id);
            if box_holds(box_, start) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(box_, start, along, reach) {
                if distance < nearest || nearest == 0.0 {
                    found = Some(target);
                    nearest = distance;
                }
            }
        }

        for boat in &self.boats {
            if boat.dead {
                continue;
            }
            let box_ = boat.base.bounding_box().expand(
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
            );
            let target = Target::Boat(boat.base.id);
            if box_holds(box_, start) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(box_, start, along, reach) {
                if distance < nearest || nearest == 0.0 {
                    found = Some(target);
                    nearest = distance;
                }
            }
        }

        for entry in &self.mobs {
            let box_ = entry.animal.base.bounding_box().expand(
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
            );
            let target = Target::Mob(entry.animal.base.id);
            if box_holds(box_, start) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(box_, start, along, reach) {
                if distance < nearest || nearest == 0.0 {
                    found = Some(target);
                    nearest = distance;
                }
            }
        }

        for other in roster {
            // SAFETY: the roster only holds players registered by
            // `Level::enter`, which keeps them alive for the level's lifetime.
            let other = unsafe { &**other };
            if other.health <= 0 {
                continue;
            }
            let box_ = other.base.bounding_box().expand(
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
                Self::COLLISION_BORDER,
            );
            let target = Target::Player(other.base.id);
            if box_holds(box_, start) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(box_, start, along, reach) {
                if distance < nearest || nearest == 0.0 {
                    found = Some(target);
                    nearest = distance;
                }
            }
        }

        found
    }

    pub fn record_blast(&mut self, at: Vec3, size: f32, broken: &[BlockPos]) {
        let origin = [at.x as i32, at.y as i32, at.z as i32];
        let start = self.blast_blocks.len();

        for pos in broken {
            let dx = pos.x - origin[0];
            let dy = pos.y - origin[1];
            let dz = pos.z - origin[2];
            if !(-128..=127).contains(&dx)
                || !(-128..=127).contains(&dy)
                || !(-128..=127).contains(&dz)
            {
                continue;
            }
            self.blast_blocks.push([dx as i8, dy as i8, dz as i8]);
        }

        self.blasts.push(Blast {
            at,
            size,
            first: start,
            count: self.blast_blocks.len() - start,
        });
    }

    pub fn clear_blasts(&mut self) {
        self.blasts.clear();
        self.blast_blocks.clear();
    }
}

fn box_ray_distance(box_: Aabb, from: Vec3, direction: Vec3, reach: f64) -> Option<f64> {
    let mut entry: f64 = 0.0;
    let mut exit = reach;

    let origin = [from.x, from.y, from.z];
    let along = [direction.x, direction.y, direction.z];

    let low = [box_.min_x, box_.min_y, box_.min_z];
    let high = [box_.max_x, box_.max_y, box_.max_z];

    for axis in 0..3 {
        if along[axis] == 0.0 {
            if origin[axis] < low[axis] || origin[axis] > high[axis] {
                return None;
            }
            continue;
        }
        let to_low = (low[axis] - origin[axis]) / along[axis];
        let to_high = (high[axis] - origin[axis]) / along[axis];
        entry = entry.max(to_low.min(to_high));
        exit = exit.min(to_low.max(to_high));
    }
    if entry > exit { None } else { Some(entry) }
}

fn box_holds(box_: Aabb, point: Vec3) -> bool {
    point.x >= box_.min_x
        && point.x <= box_.max_x
        && point.y >= box_.min_y
        && point.y <= box_.max_y
        && point.z >= box_.min_z
        && point.z <= box_.max_z
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_leaves_the_bow_at_the_launch_speed() {
        let player = Player::spawn(Vec3::new(0.0, 0.0, 0.0));
        let mut rand = JavaRandom::new(7);
        let arrow = Arrow::shot_by(&player, &mut rand);

        let m = arrow.base.motion;
        let speed = (m.x * m.x + m.y * m.y + m.z * m.z).sqrt();
        assert!((speed - 1.5).abs() < 0.02);
        assert!(m.z > 1.4);
    }
}
