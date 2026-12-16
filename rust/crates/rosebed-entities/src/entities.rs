//! Rust port of rosebed's `src/game/Entities.zig`: the entity manager that
//! owns every dropped item, projectile, particle, mob, painting, boat, minecart
//! and fishing hook in a world, plus the save/restore hooks the chunk format
//! calls into.
//!
//! Porting conventions (shared with the other crates in this tree):
//! - Zig allocators disappear. Lists are `Vec`s and heap-pinned bodies are
//!   `Box`es, so `gpa` parameters and `!void` allocation error unions become
//!   plain `()`.
//! - Zig pointers into a list stay raw pointers (`*mut Animal`, `*mut Player`)
//!   exactly as in the original, because the code removes entries from the
//!   very lists it is iterating.
//! - `[]const *Player` rosters become `&[*mut Player]`.
//!
//! `rosebed-core` is the only ported dependency, so the modules `Entities.zig`
//! imports (`Entity`, every entity kind, `mob`, `Player`, `Inventory`, `World`,
//! `block`, `item`, `Particle`, `explosion`, `physics`, ...) are stood in for by
//! the local [`shim`] module at the bottom of this file. Every stand-in is
//! marked `// PORT-STUB:` with the Zig source it was extracted from.

use rosebed_core::math::util::{abs_max, floor_double};
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use shim::animal::{Animal, PlayerView, Players};
use shim::block;
use shim::entity::{self, Entity};
use shim::item::{self, Stack};
use shim::world::World;

pub const LIGHTNING_PIG_ZOMBIE: shim::mob::Id = shim::mob::PIG_ZOMBIE;

pub struct Entities {
    pub items: Vec<shim::item_entity::ItemEntity>,
    pub arrows: Vec<shim::arrow::Arrow>,
    pub fireballs: Vec<shim::fireball::Fireball>,
    pub thrown: Vec<shim::thrown::Thrown>,
    pub falling_blocks: Vec<shim::falling_block::FallingBlock>,
    pub primed: Vec<shim::primed_tnt::PrimedTnt>,
    pub mobs: Vec<Mob>,
    pub particles: Vec<shim::particle::Particle>,
    pub pickups: Vec<shim::pickup_fx::PickupFx>,
    pub paintings: Vec<shim::painting::Painting>,
    pub boats: Vec<shim::boat::Boat>,
    pub minecarts: Vec<shim::minecart::Minecart>,
    pub hooks: Vec<shim::fish_hook::FishHook>,
    pub bolts: Vec<shim::lightning::Lightning>,
    pub struck: Vec<Struck>,
    pub collected: Vec<Collected>,
    pub blasts: Vec<Blast>,
    pub blast_blocks: Vec<[i8; 3]>,
    pub next_entity_id: entity::Id,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities::new()
    }
}

impl Entities {
    pub fn new() -> Entities {
        Entities {
            items: Vec::new(),
            arrows: Vec::new(),
            fireballs: Vec::new(),
            thrown: Vec::new(),
            falling_blocks: Vec::new(),
            primed: Vec::new(),
            mobs: Vec::new(),
            particles: Vec::new(),
            pickups: Vec::new(),
            paintings: Vec::new(),
            boats: Vec::new(),
            minecarts: Vec::new(),
            hooks: Vec::new(),
            bolts: Vec::new(),
            struck: Vec::new(),
            collected: Vec::new(),
            blasts: Vec::new(),
            blast_blocks: Vec::new(),
            next_entity_id: 1,
        }
    }
}

impl Drop for Entities {
    fn drop(&mut self) {
        self.deinit();
    }
}

pub const WIRE_KINDS: [(&str, &str); 9] = [
    ("items", "item"),
    ("arrows", "arrow"),
    ("fireballs", "fireball"),
    ("thrown", "thrown"),
    ("falling_blocks", "falling_block"),
    ("primed", "primed_tnt"),
    ("boats", "boat"),
    ("minecarts", "minecart"),
    ("hooks", "hook"),
];

pub struct Collected {
    pub item: entity::Id,
    pub by: entity::Id,
}

pub struct Struck {
    pub id: entity::Id,
    pub at: Vec3,
}

pub struct Blast {
    pub at: Vec3,
    pub size: f32,
    pub first: usize,
    pub count: usize,
}

impl Entities {
    pub fn record_blast(&mut self, at: Vec3, size: f32, broken: &[BlockPos]) {
        let origin: [i32; 3] = [at.x as i32, at.y as i32, at.z as i32];
        let start = self.blast_blocks.len();

        for pos in broken {
            let dx = pos.x - origin[0];
            let dy = pos.y - origin[1];
            let dz = pos.z - origin[2];
            if dx < -128 || dx > 127 || dy < -128 || dy > 127 || dz < -128 || dz > 127 {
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

/// One mob entry: its registered type and the heap-pinned body. The body is
/// owned by the entry (`mob.destroy` frees it), exactly like Zig's `*Animal`.
#[derive(Clone, Copy, Debug)]
pub struct Mob {
    pub type_id: shim::mob::Id,
    pub animal: *mut Animal,
}

pub enum Target {
    Mob(entity::Id),
    Painting(entity::Id),
    Boat(entity::Id),
    Minecart(entity::Id),
    Player(entity::Id),
}

impl Target {
    pub fn mob_id(&self) -> Option<entity::Id> {
        match self {
            Target::Mob(id) => Some(*id),
            _ => None,
        }
    }
}

impl PartialEq for Target {
    fn eq(&self, other: &Target) -> bool {
        match (self, other) {
            (Target::Mob(a), Target::Mob(b))
            | (Target::Painting(a), Target::Painting(b))
            | (Target::Boat(a), Target::Boat(b))
            | (Target::Minecart(a), Target::Minecart(b))
            | (Target::Player(a), Target::Player(b)) => a == b,
            _ => false,
        }
    }
}

impl std::fmt::Debug for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Target::Mob(id) => f.debug_tuple("mob").field(id).finish(),
            Target::Painting(id) => f.debug_tuple("painting").field(id).finish(),
            Target::Boat(id) => f.debug_tuple("boat").field(id).finish(),
            Target::Minecart(id) => f.debug_tuple("minecart").field(id).finish(),
            Target::Player(id) => f.debug_tuple("player").field(id).finish(),
        }
    }
}

/// Cursor over the mob list that yields only the entries of one type, in
/// insertion order. Zig recovers the concrete body with `@fieldParentPtr`; the
/// Rust port keeps the shared [`Animal`] shim instead, so an entry is returned
/// as the [`Mob`] handle (type id plus body pointer), the Rust analogue of
/// Zig's `*T`.
pub struct MobIterator<'a> {
    mobs: &'a [Mob],
    type_id: shim::mob::Id,
    index: usize,
}

impl MobIterator<'_> {
    pub fn next(&mut self) -> Option<Mob> {
        while self.index < self.mobs.len() {
            let entry = self.mobs[self.index];
            self.index += 1;
            if entry.type_id != self.type_id {
                continue;
            }
            return Some(entry);
        }
        None
    }
}

impl Entities {
    pub fn of(&self, type_id: shim::mob::Id) -> MobIterator<'_> {
        MobIterator {
            mobs: &self.mobs,
            type_id,
            index: 0,
        }
    }

    pub fn take_id(&mut self) -> entity::Id {
        let id = self.next_entity_id;
        self.next_entity_id += 1;
        id
    }

    pub fn stamp_ids(&mut self) {
        macro_rules! stamp {
            ($list:expr) => {
                for entity in $list.iter_mut() {
                    if entity.base.id == Entity::NO_ID {
                        entity.base.id = self.next_entity_id;
                        self.next_entity_id += 1;
                    }
                }
            };
        }
        stamp!(self.items);
        stamp!(self.arrows);
        stamp!(self.fireballs);
        stamp!(self.thrown);
        stamp!(self.falling_blocks);
        stamp!(self.primed);
        stamp!(self.boats);
        stamp!(self.minecarts);
        stamp!(self.hooks);
        for hung in self.paintings.iter_mut() {
            if hung.id == Entity::NO_ID {
                hung.id = self.next_entity_id;
                self.next_entity_id += 1;
            }
        }
    }

    pub fn mob_by_id(&self, id: entity::Id) -> Option<Mob> {
        self.mobs
            .iter()
            .copied()
            .find(|entry| unsafe { (*entry.animal).base.id } == id)
    }

    pub fn mob_at(&self, target: &Target) -> Option<Mob> {
        match target {
            Target::Mob(id) => self.mob_by_id(*id),
            _ => None,
        }
    }
}

impl Entities {
    pub fn boat_by_id(&mut self, id: entity::Id) -> Option<&mut shim::boat::Boat> {
        self.boats
            .iter_mut()
            .find(|boat| boat.base.id == id && !boat.dead)
    }

    pub fn hook_of(&mut self, angler: entity::Id) -> Option<&mut shim::fish_hook::FishHook> {
        self.hooks
            .iter_mut()
            .find(|hook| hook.angler == angler && !hook.dead)
    }

    pub fn cast_hook(&mut self, player: &shim::player::Player, rand: &mut JavaRandom) {
        let mut hook = shim::fish_hook::FishHook::cast_by(player, rand);
        hook.base.id = self.take_id();
        self.hooks.push(hook);
    }

    pub fn tick_hooks(
        &mut self,
        world_map: &World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.hooks.len() {
            let drop_hook = {
                let hook = &self.hooks[index];
                let angler = player_by_id(roster, hook.angler);
                hook.base.remote.is_none()
                    && match angler {
                        None => true,
                        Some(player) => {
                            player.health <= 0 || hook.out_of_range(player.base.position)
                        }
                    }
            };

            if drop_hook {
                self.hooks.swap_remove(index);
                continue;
            }

            let step = self.hooks[index].tick(world_map, rand);
            if step.bit {
                let (position, motion) = {
                    let hook = &self.hooks[index];
                    (hook.base.position, hook.base.motion)
                };
                for _ in 0..BITE_SPLASHES {
                    self.particles.push(shim::particle::Particle::spawn_splash(
                        position, motion, rand,
                    ));
                }
            }

            if self.hooks[index].dead {
                self.hooks.swap_remove(index);
                continue;
            }
            index += 1;
        }
    }

    pub fn reel_hook(
        &mut self,
        angler: &shim::player::Player,
        rand: &mut JavaRandom,
    ) -> Option<shim::fish_hook::Catch> {
        let (at, toss, caught) = {
            let hook = self
                .hooks
                .iter_mut()
                .find(|hook| hook.angler == angler.base.id && !hook.dead)?;
            let at = hook.base.position;
            let toss = hook.pull_toward(angler.base.position);
            let caught = hook.reel_in();
            (at, toss, caught)
        };

        if caught == shim::fish_hook::Catch::Fish {
            let mut fish = shim::item_entity::ItemEntity::spawn(
                at,
                Stack {
                    id: item::Id::Item(item::Item::FishRaw),
                    count: 1,
                    meta: 0,
                },
                rand,
            );
            fish.base.motion = toss;
            fish.pickup_delay = 0;
            self.items.push(fish);
        }

        let mut index: usize = 0;
        while index < self.hooks.len() {
            if self.hooks[index].dead {
                self.hooks.swap_remove(index);
                break;
            }
            index += 1;
        }
        Some(caught)
    }

    pub fn minecart_by_id(&mut self, id: entity::Id) -> Option<&mut shim::minecart::Minecart> {
        self.minecarts
            .iter_mut()
            .find(|cart| cart.base.id == id && !cart.dead)
    }

    pub fn spawn_minecart(&mut self, position: Vec3, kind: shim::minecart::Kind) -> entity::Id {
        let mut cart = shim::minecart::Minecart::spawn(
            Vec3::new(
                position.x,
                position.y - shim::minecart::Minecart::Y_OFFSET,
                position.z,
            ),
            kind,
        );
        cart.base.id = self.take_id();
        let id = cart.base.id;
        self.minecarts.push(cart);
        id
    }

    pub fn spawn_boat(&mut self, position: Vec3) -> entity::Id {
        let mut boat = shim::boat::Boat::spawn(position);
        boat.base.id = self.take_id();
        let id = boat.base.id;
        self.boats.push(boat);
        id
    }

    pub fn remove_painting(&mut self, id: entity::Id) -> Option<shim::painting::Painting> {
        let index = self
            .paintings
            .iter()
            .position(|painting| painting.id == id)?;
        Some(self.paintings.remove(index))
    }

    pub fn first(&mut self, type_id: shim::mob::Id) -> Option<Mob> {
        let mut iterator = self.of(type_id);
        iterator.next()
    }

    pub fn count_of(&self, type_id: shim::mob::Id) -> usize {
        self.mobs
            .iter()
            .filter(|entry| entry.type_id == type_id)
            .count()
    }

    pub fn count_of_in_box(&self, type_id: shim::mob::Id, box_: Aabb) -> usize {
        let mut total: usize = 0;
        for entry in &self.mobs {
            if entry.type_id != type_id {
                continue;
            }
            if !entry.animal().base.bounding_box().intersects(box_) {
                continue;
            }
            total += 1;
        }
        total
    }

    pub fn spawn_mob(
        &mut self,
        type_id: shim::mob::Id,
        position: Vec3,
        rand: &mut JavaRandom,
    ) -> *mut Animal {
        let kind = shim::mob::get(type_id);
        let animal = kind.spawn(position, rand);
        // SAFETY: `spawn` hands back a fresh heap allocation owned by the entry.
        unsafe {
            (*animal).base.id = self.take_id();
        }
        self.mobs.push(Mob { type_id, animal });
        animal
    }

    pub fn adopt_mob(&mut self, type_id: shim::mob::Id, animal: *mut Animal) {
        let id = self.take_id();
        self.adopt_mob_as(type_id, animal, id);
    }

    pub fn adopt_mob_as(&mut self, type_id: shim::mob::Id, animal: *mut Animal, id: entity::Id) {
        // SAFETY: the caller transfers ownership of a live heap allocation.
        unsafe {
            (*animal).base.id = id;
        }
        self.mobs.push(Mob { type_id, animal });
    }

    pub fn remove_mob(&mut self, id: entity::Id) -> bool {
        for index in 0..self.mobs.len() {
            if self.mobs[index].animal().base.id != id {
                continue;
            }
            let entry = self.mobs.remove(index);
            shim::mob::get(entry.type_id).destroy(entry.animal);
            return true;
        }
        false
    }

    pub fn remove_by_id(&mut self, id: entity::Id) -> bool {
        if self.remove_mob(id) {
            return true;
        }

        macro_rules! remove_from {
            ($list:expr) => {
                if let Some(index) = $list.iter().position(|entity| entity.base.id == id) {
                    $list.remove(index);
                    return true;
                }
            };
        }
        remove_from!(self.items);
        remove_from!(self.arrows);
        remove_from!(self.fireballs);
        remove_from!(self.thrown);
        remove_from!(self.falling_blocks);
        remove_from!(self.primed);
        remove_from!(self.boats);
        remove_from!(self.minecarts);
        remove_from!(self.hooks);

        if let Some(index) = self.paintings.iter().position(|hung| hung.id == id) {
            self.paintings.remove(index);
            return true;
        }
        false
    }

    /// Zig's `adopt` heap-allocates the concrete body and recovers `&held.animal`
    /// with `@fieldParentPtr`. The concrete kinds are not ported here, so the
    /// shared [`Animal`] body is adopted directly.
    pub fn adopt(&mut self, type_id: shim::mob::Id, animal: *mut Animal) {
        self.adopt_mob(type_id, animal);
    }

    pub fn adopt_as(&mut self, type_id: shim::mob::Id, animal: *mut Animal, id: entity::Id) {
        self.adopt_mob_as(type_id, animal, id);
    }
}

pub const ENTITY_REACH: f64 = 3.0;
const COLLISION_BORDER: f64 = 0.1;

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

    if entry > exit {
        return None;
    }
    Some(entry)
}

fn box_holds(box_: Aabb, point: Vec3) -> bool {
    point.x >= box_.min_x
        && point.x <= box_.max_x
        && point.y >= box_.min_y
        && point.y <= box_.max_y
        && point.z >= box_.min_z
        && point.z <= box_.max_z
}

impl Entities {
    pub fn pick(
        &self,
        origin: Vec3,
        look: [f32; 3],
        reach: f64,
        roster: &[*mut shim::player::Player],
    ) -> Option<Target> {
        let start = origin;
        let along = Vec3::new(look[0] as f64, look[1] as f64, look[2] as f64);

        let mut found: Option<Target> = None;
        let mut nearest: f64 = 0.0;

        for painting in &self.paintings {
            let target = Target::Painting(painting.id);
            if box_holds(painting.box_, start) {
                found = Some(target);
                nearest = 0.0;
            } else if let Some(distance) = box_ray_distance(painting.box_, start, along, reach) {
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
                COLLISION_BORDER,
                COLLISION_BORDER,
                COLLISION_BORDER,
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
                COLLISION_BORDER,
                COLLISION_BORDER,
                COLLISION_BORDER,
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
            let animal = entry.animal();
            if !animal.is_alive() {
                continue;
            }
            let box_ = animal.base.bounding_box().expand(
                COLLISION_BORDER,
                COLLISION_BORDER,
                COLLISION_BORDER,
            );
            let target = Target::Mob(animal.base.id);

            // getMouseOver keeps a nearest of zero as its unset marker, so a later entity still
            // wins against one the eye stands inside. Kept as vanilla has it.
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
            // SAFETY: the roster owns live players for the duration of the call.
            let other = unsafe { &mut **other };
            if other.health <= 0 {
                continue;
            }
            let box_ = other.base.bounding_box().expand(
                COLLISION_BORDER,
                COLLISION_BORDER,
                COLLISION_BORDER,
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

    pub fn hurt_target(
        &mut self,
        world_map: &World,
        target: &Target,
        amount: i32,
        source: Option<shim::animal::Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        match target {
            Target::Mob(id) => {
                let entry = match self.mob_by_id(*id) {
                    Some(entry) => entry,
                    None => return false,
                };
                let hit = shim::mob::get(entry.type_id).hurt(
                    entry.animal,
                    world_map,
                    amount,
                    source,
                    rand,
                );
                if hit && entry.animal().is_alive() {
                    if let Some(from) = source {
                        shim::wolf::Wolf::alert_owned(
                            self,
                            from,
                            shim::wolf::Quarry::Mob {
                                type_id: entry.type_id,
                                animal: entry.animal,
                            },
                            world_map.pvp,
                            true,
                        );
                    }
                }
                hit
            }
            Target::Painting(_) | Target::Player(_) => false,
            Target::Boat(id) => match self.boat_by_id(*id) {
                Some(boat) => boat.hurt(amount),
                None => false,
            },
            Target::Minecart(id) => match self.minecart_by_id(*id) {
                Some(cart) => cart.hurt(amount),
                None => false,
            },
        }
    }
}

pub fn player_by_id<'a>(
    roster: &'a [*mut shim::player::Player],
    id: entity::Id,
) -> Option<&'a mut shim::player::Player> {
    for player in roster {
        // SAFETY: the roster owns live players for the duration of the call.
        if unsafe { (**player).base.id } == id {
            return Some(unsafe { &mut **player });
        }
    }
    None
}

pub fn view_of(player: &shim::player::Player) -> PlayerView {
    let held: Option<item::Item> = match player.inventory.selected_stack() {
        Some(stack) => match stack.id {
            item::Id::Item(id) => Some(id),
            item::Id::Block(_) => None,
        },
        None => None,
    };

    PlayerView {
        id: player.base.id,
        position: player.base.position,
        eye_height: shim::player::Player::EYE_HEIGHT,
        alive: player.health > 0,
        height: shim::player::Player::HEIGHT,
        held,
        name: player.name.text().to_string(),
    }
}

impl Entities {
    pub fn deinit(&mut self) {
        self.items.clear();
        self.arrows.clear();
        self.fireballs.clear();
        self.thrown.clear();
        self.falling_blocks.clear();
        self.primed.clear();
        self.particles.clear();
        self.pickups.clear();
        self.paintings.clear();
        self.boats.clear();
        self.minecarts.clear();
        self.hooks.clear();
        self.bolts.clear();
        self.struck.clear();
        self.collected.clear();
        self.blasts.clear();
        self.blast_blocks.clear();
        for entry in self.mobs.drain(..) {
            shim::mob::get(entry.type_id).destroy(entry.animal);
        }
    }

    pub fn animal_count(&self) -> usize {
        self.count_of(shim::mob::PIG)
            + self.count_of(shim::mob::SHEEP)
            + self.count_of(shim::mob::COW)
            + self.count_of(shim::mob::CHICKEN)
            + self.count_of(shim::mob::WOLF)
    }

    pub fn count(&self) -> usize {
        self.items.len()
            + self.arrows.len()
            + self.fireballs.len()
            + self.thrown.len()
            + self.falling_blocks.len()
            + self.paintings.len()
            + self.boats.len()
            + self.minecarts.len()
            + self.mobs.len()
    }

    pub fn drop_stack_at(&mut self, position: Vec3, stack: Stack, rand: &mut JavaRandom) {
        self.items
            .push(shim::item_entity::ItemEntity::spawn(position, stack, rand));
    }
}

const SHEAR_DROP_LIFT: f64 = 1.0;

impl Entities {
    pub fn drop_sheared_wool(
        &mut self,
        sheep: Mob,
        drops: shim::sheep::Drops,
        rand: &mut JavaRandom,
    ) {
        let position = sheep
            .animal()
            .base
            .position
            .add(Vec3::new(0.0, SHEAR_DROP_LIFT, 0.0));
        for _ in 0..drops.count {
            let mut wool = shim::item_entity::ItemEntity::spawn(position, drops.stack(), rand);
            wool.base.motion.y += rand.next_float() as f64 * 0.05;
            wool.base.motion.x += (rand.next_float() - rand.next_float()) as f64 * 0.1;
            wool.base.motion.z += (rand.next_float() - rand.next_float()) as f64 * 0.1;
            self.items.push(wool);
        }
    }

    pub fn tick_paintings(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let mut index = self.paintings.len();
        while index > 0 {
            index -= 1;
            if !self.paintings[index].due_for_recheck() {
                continue;
            }
            if self.paintings[index].fits(world_map, &self.paintings, Some(index)) {
                continue;
            }

            let fallen = self.paintings.remove(index);
            self.drop_stack_at(
                fallen.position,
                Stack {
                    id: item::Id::Item(item::Item::Painting),
                    count: 1,
                    meta: 0,
                },
                rand,
            );
        }
    }

    pub fn drop_stack(&mut self, pos: BlockPos, stack: Stack, rand: &mut JavaRandom) {
        let position = Vec3::new(
            pos.x as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.y as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.z as f64 + rand.next_float() as f64 * 0.7 + 0.15,
        );
        self.items
            .push(shim::item_entity::ItemEntity::spawn(position, stack, rand));
    }
}

const BITE_SPLASHES: usize = 6;

impl Mob {
    pub fn animal(&self) -> &Animal {
        // SAFETY: the entry owns a live allocation for as long as it is listed.
        unsafe { &*self.animal }
    }

    pub fn animal_mut(&mut self) -> &mut Animal {
        // SAFETY: the entry owns a live allocation for as long as it is listed.
        unsafe { &mut *self.animal }
    }
}

const DISPENSE_REACH: f64 = 0.6;
const DISPENSE_DROP: f64 = 0.3;
const DISPENSE_LIFT: f64 = 0.2;
const DISPENSE_SPREAD: f64 = 0.0075 * 6.0;
const DISPENSE_SHOT_SPEED: f32 = 1.1;
const DISPENSE_SHOT_SPREAD: f32 = 6.0;
const DISPENSE_SHOT_LIFT: f64 = 0.1;
const DISPENSE_PUFFS: usize = 10;
const DISPENSE_PUFF_SINK: f64 = -0.03;

pub fn thrown_kind(item: Option<item::Item>) -> Option<shim::thrown::Kind> {
    match item? {
        item::Item::Egg => Some(shim::thrown::Kind::Egg),
        item::Item::Snowball => Some(shim::thrown::Kind::Snowball),
        _ => None,
    }
}

impl Entities {
    pub fn dispense(&mut self, shot: shim::world::Dispensed, rand: &mut JavaRandom) {
        let dx: f64 = shot.step[0] as f64;
        let dz: f64 = shot.step[1] as f64;
        let muzzle = Vec3::new(
            shot.pos.x as f64 + dx * DISPENSE_REACH + 0.5,
            shot.pos.y as f64 + 0.5,
            shot.pos.z as f64 + dz * DISPENSE_REACH + 0.5,
        );

        let shot_item: Option<item::Item> = match shot.stack.id {
            item::Id::Item(id) => match id {
                item::Item::Arrow | item::Item::Egg | item::Item::Snowball => Some(id),
                _ => None,
            },
            item::Id::Block(_) => None,
        };
        let heading = Vec3::new(dx, DISPENSE_SHOT_LIFT, dz);

        if shot_item == Some(item::Item::Arrow) {
            let mut arrow = shim::arrow::Arrow::loosed_by(
                Entity::NO_ID,
                muzzle,
                heading,
                DISPENSE_SHOT_SPEED,
                DISPENSE_SHOT_SPREAD,
                rand,
            );
            arrow.from_player = true;
            self.arrows.push(arrow);
        } else if let Some(kind) = thrown_kind(shot_item) {
            self.thrown.push(shim::thrown::Thrown::dispensed_from(
                kind,
                muzzle,
                heading,
                DISPENSE_SHOT_SPEED,
                DISPENSE_SHOT_SPREAD,
                rand,
            ));
        } else {
            let launched = Vec3::new(muzzle.x, muzzle.y - DISPENSE_DROP, muzzle.z);
            let mut it = shim::item_entity::ItemEntity::spawn(
                launched,
                Stack {
                    id: shot.stack.id,
                    count: shot.stack.count,
                    meta: shot.stack.meta,
                },
                rand,
            );

            it.pickup_delay = 0;
            let speed = rand.next_double() * 0.1 + 0.2;
            it.base.motion = Vec3::new(
                dx * speed + rand.next_gaussian() * DISPENSE_SPREAD,
                DISPENSE_LIFT + rand.next_gaussian() * DISPENSE_SPREAD,
                dz * speed + rand.next_gaussian() * DISPENSE_SPREAD,
            );
            self.items.push(it);
        }

        self.puff_dispenser_smoke(muzzle, dx, dz, rand);
    }

    pub fn puff_dispenser_smoke(&mut self, muzzle: Vec3, dx: f64, dz: f64, rand: &mut JavaRandom) {
        for _ in 0..DISPENSE_PUFFS {
            let speed = rand.next_double() * 0.2 + 0.01;
            let at = Vec3::new(
                muzzle.x + dx * 0.01 + (rand.next_double() - 0.5) * dz * 0.5,
                muzzle.y + (rand.next_double() - 0.5) * 0.5,
                muzzle.z + dz * 0.01 + (rand.next_double() - 0.5) * dx * 0.5,
            );
            let drift = Vec3::new(
                dx * speed + rand.next_gaussian() * 0.01,
                DISPENSE_PUFF_SINK + rand.next_gaussian() * 0.01,
                dz * speed + rand.next_gaussian() * 0.01,
            );
            self.particles
                .push(shim::particle::Particle::spawn_smoke(at, drift, rand));
        }
    }

    pub fn eject_record(&mut self, pos: BlockPos, stack: Stack, rand: &mut JavaRandom) {
        let position = Vec3::new(
            pos.x as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            pos.y as f64 + rand.next_float() as f64 * 0.7 + 0.66,
            pos.z as f64 + rand.next_float() as f64 * 0.7 + 0.15,
        );
        self.items
            .push(shim::item_entity::ItemEntity::spawn(position, stack, rand));
    }
}

const THROW_SPEED: f64 = 0.3;
const THROW_LIFT: f64 = 0.1;
const THROW_PICKUP_DELAY: u16 = 40;
const PLAYER_HAND_DROP: f64 = 0.3 - 0.12;
const SCATTER_SPEED: f64 = 0.5;
const SCATTER_LIFT: f64 = 0.2;

fn dropped_from_hand(
    player: &shim::player::Player,
    stack: Stack,
    rand: &mut JavaRandom,
) -> shim::item_entity::ItemEntity {
    let position = Vec3::new(
        player.base.position.x,
        player.base.position.y + shim::player::Player::EYE_HEIGHT - PLAYER_HAND_DROP,
        player.base.position.z,
    );
    let mut it = shim::item_entity::ItemEntity::spawn(position, stack, rand);
    it.pickup_delay = THROW_PICKUP_DELAY;
    it
}

impl Entities {
    pub fn throw_from_player(
        &mut self,
        player: &shim::player::Player,
        stack: Stack,
        rand: &mut JavaRandom,
    ) {
        let mut it = dropped_from_hand(player, stack, rand);

        let look = player.look_vector();
        let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
        let jitter = 0.02 * rand.next_float() as f64;
        it.base.motion = Vec3::new(
            look[0] as f64 * THROW_SPEED + angle.cos() * jitter,
            look[1] as f64 * THROW_SPEED
                + THROW_LIFT
                + (rand.next_float() - rand.next_float()) as f64 * 0.1,
            look[2] as f64 * THROW_SPEED + angle.sin() * jitter,
        );

        self.items.push(it);
    }

    pub fn scatter_from_player(
        &mut self,
        player: &shim::player::Player,
        stack: Stack,
        rand: &mut JavaRandom,
    ) {
        let mut it = dropped_from_hand(player, stack, rand);

        let speed = rand.next_float() as f64 * SCATTER_SPEED;
        let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
        it.base.motion = Vec3::new(-angle.sin() * speed, SCATTER_LIFT, angle.cos() * speed);

        self.items.push(it);
    }

    pub fn spawn_painting(&mut self, painting: shim::painting::Painting) {
        let mut hung = painting;
        hung.id = self.take_id();
        self.paintings.push(hung);
    }

    pub fn prime_tnt(&mut self, lit: shim::world::PrimedTnt, rand: &mut JavaRandom) {
        self.primed
            .push(shim::primed_tnt::PrimedTnt::spawn_in_block(
                lit.pos, lit.fuse, rand,
            ));
    }

    pub fn tick_primed(
        &mut self,
        world_map: &mut World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.primed.len() {
            let outcome = self.primed[index].tick(world_map);

            if outcome == shim::primed_tnt::Outcome::Burning {
                let smoke = self.primed[index].smoke_position();
                self.particles.push(shim::particle::Particle::spawn_smoke(
                    smoke,
                    Vec3::ZERO,
                    rand,
                ));
                index += 1;
                continue;
            }

            let at = self.primed[index].blast_position();
            let owned_here = self.primed[index].base.remote.is_none();
            self.primed.swap_remove(index);
            if !owned_here {
                continue;
            }

            shim::explosion::detonate(
                self,
                world_map,
                roster,
                at,
                shim::primed_tnt::PrimedTnt::EXPLOSION_SIZE,
                shim::primed_tnt::PrimedTnt::EXPLOSION_IS_FLAMING,
                rand,
            );
        }
    }

    pub fn spawn_falling_block(&mut self, pos: BlockPos, block_id: block::Block) {
        let position = Vec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5);
        self.falling_blocks
            .push(shim::falling_block::FallingBlock::spawn(position, block_id));
    }
}

pub const DESTROY_GRID: i32 = 4;

impl Entities {
    pub fn spawn_block_destroy_particles(
        &mut self,
        pos: BlockPos,
        tile: u8,
        tint: [u8; 3],
        rand: &mut JavaRandom,
    ) {
        let step = 1.0 / DESTROY_GRID as f64;
        let mut ix: i32 = 0;
        while ix < DESTROY_GRID {
            let mut iy: i32 = 0;
            while iy < DESTROY_GRID {
                let mut iz: i32 = 0;
                while iz < DESTROY_GRID {
                    let px = pos.x as f64 + (ix as f64 + 0.5) * step;
                    let py = pos.y as f64 + (iy as f64 + 0.5) * step;
                    let pz = pos.z as f64 + (iz as f64 + 0.5) * step;
                    let mut shard = shim::particle::Particle::spawn(
                        Vec3::new(px, py, pz),
                        Vec3::new(
                            px - pos.x as f64 - 0.5,
                            py - pos.y as f64 - 0.5,
                            pz - pos.z as f64 - 0.5,
                        ),
                        tile,
                        rand,
                    );
                    shard.tint = tint;
                    self.particles.push(shard);
                    iz += 1;
                }
                iy += 1;
            }
            ix += 1;
        }
    }
}

pub const HIT_INSET: f64 = 0.1;
pub const FULL_CUBE: block::Bounds = block::Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.0, 1.0],
};
pub const HIT_SLOWDOWN: f32 = 0.2;
pub const HIT_SHRINK: f32 = 0.6;

impl Entities {
    pub fn spawn_block_hit_particle(
        &mut self,
        pos: BlockPos,
        side: block::Side,
        bounds: block::Bounds,
        tile: u8,
        tint: [u8; 3],
        rand: &mut JavaRandom,
    ) {
        let low = [
            bounds.min[0] as f64,
            bounds.min[1] as f64,
            bounds.min[2] as f64,
        ];
        let high = [
            bounds.max[0] as f64,
            bounds.max[1] as f64,
            bounds.max[2] as f64,
        ];

        let mut spread: [f64; 3] = [0.0; 3];
        for axis in 0..3 {
            spread[axis] = rand.next_double() * (high[axis] - low[axis] - HIT_INSET * 2.0)
                + HIT_INSET
                + low[axis];
        }

        let mut px = pos.x as f64 + spread[0];
        let mut py = pos.y as f64 + spread[1];
        let mut pz = pos.z as f64 + spread[2];

        match side {
            block::Side::Down => py = pos.y as f64 + low[1] - HIT_INSET,
            block::Side::Up => py = pos.y as f64 + high[1] + HIT_INSET,
            block::Side::North => pz = pos.z as f64 + low[2] - HIT_INSET,
            block::Side::South => pz = pos.z as f64 + high[2] + HIT_INSET,
            block::Side::West => px = pos.x as f64 + low[0] - HIT_INSET,
            block::Side::East => px = pos.x as f64 + high[0] + HIT_INSET,
        }

        let mut shard =
            shim::particle::Particle::spawn(Vec3::new(px, py, pz), Vec3::ZERO, tile, rand);
        shard.tint = tint;
        self.particles
            .push(shard.slowed_by(HIT_SLOWDOWN).scaled_by(HIT_SHRINK));
    }
}

pub const TORCH_FLAME_HEIGHT: f64 = 0.7;
pub const TORCH_WALL_LIFT: f64 = 0.22;
pub const TORCH_WALL_REACH: f64 = 0.27;

pub fn torch_flame_position(pos: BlockPos, metadata: u8) -> Vec3 {
    let cx = pos.x as f64 + 0.5;
    let cy = pos.y as f64 + TORCH_FLAME_HEIGHT;
    let cz = pos.z as f64 + 0.5;
    match metadata {
        1 => Vec3::new(cx - TORCH_WALL_REACH, cy + TORCH_WALL_LIFT, cz),
        2 => Vec3::new(cx + TORCH_WALL_REACH, cy + TORCH_WALL_LIFT, cz),
        3 => Vec3::new(cx, cy + TORCH_WALL_LIFT, cz - TORCH_WALL_REACH),
        4 => Vec3::new(cx, cy + TORCH_WALL_LIFT, cz + TORCH_WALL_REACH),
        _ => Vec3::new(cx, cy, cz),
    }
}

impl Entities {
    pub fn spawn_torch_particles(&mut self, pos: BlockPos, metadata: u8, rand: &mut JavaRandom) {
        let position = torch_flame_position(pos, metadata);
        let still = Vec3::ZERO;
        self.particles
            .push(shim::particle::Particle::spawn_smoke(position, still, rand));
        self.particles
            .push(shim::particle::Particle::spawn_flame(position, still, rand));
    }
}

pub const TORCH_BURNOUT_PARTICLES: usize = 5;
const TORCH_BURNOUT_SPREAD: f64 = 0.6;
const TORCH_BURNOUT_INSET: f64 = 0.2;

impl Entities {
    pub fn spawn_torch_burnout_smoke(&mut self, pos: BlockPos, rand: &mut JavaRandom) {
        for _ in 0..TORCH_BURNOUT_PARTICLES {
            let px = pos.x as f64 + rand.next_double() * TORCH_BURNOUT_SPREAD + TORCH_BURNOUT_INSET;
            let py = pos.y as f64 + rand.next_double() * TORCH_BURNOUT_SPREAD + TORCH_BURNOUT_INSET;
            let pz = pos.z as f64 + rand.next_double() * TORCH_BURNOUT_SPREAD + TORCH_BURNOUT_INSET;
            self.particles.push(shim::particle::Particle::spawn_smoke(
                Vec3::new(px, py, pz),
                Vec3::ZERO,
                rand,
            ));
        }
    }
}

pub const EVAPORATION_PARTICLES: usize = 8;

impl Entities {
    pub fn spawn_evaporation_smoke(&mut self, pos: BlockPos, rand: &mut JavaRandom) {
        for _ in 0..EVAPORATION_PARTICLES {
            let px = pos.x as f64 + rand.next_double();
            let py = pos.y as f64 + rand.next_double();
            let pz = pos.z as f64 + rand.next_double();
            self.particles
                .push(shim::particle::Particle::spawn_large_smoke(
                    Vec3::new(px, py, pz),
                    Vec3::ZERO,
                    rand,
                ));
        }
    }
}

pub const FIRE_STANDING_PARTICLES: usize = 3;
pub const FIRE_EDGE_PARTICLES: usize = 2;
const FIRE_EDGE_INSET: f64 = 0.1;

impl Entities {
    pub fn spawn_fire_particles(
        &mut self,
        world_map: &World,
        pos: BlockPos,
        rand: &mut JavaRandom,
    ) {
        let fx: f64 = pos.x as f64;
        let fy: f64 = pos.y as f64;
        let fz: f64 = pos.z as f64;
        let still = Vec3::ZERO;

        let below = world_map.get_block(pos.offset(0, -1, 0));
        if !below.is_normal_cube() && !below.is_flammable() {
            if world_map.get_block(pos.offset(-1, 0, 0)).is_flammable() {
                for _ in 0..FIRE_EDGE_PARTICLES {
                    self.particles
                        .push(shim::particle::Particle::spawn_large_smoke(
                            Vec3::new(
                                fx + rand.next_float() as f64 * FIRE_EDGE_INSET,
                                fy + rand.next_float() as f64,
                                fz + rand.next_float() as f64,
                            ),
                            still,
                            rand,
                        ));
                }
            }
            if world_map.get_block(pos.offset(1, 0, 0)).is_flammable() {
                for _ in 0..FIRE_EDGE_PARTICLES {
                    self.particles
                        .push(shim::particle::Particle::spawn_large_smoke(
                            Vec3::new(
                                fx + 1.0 - rand.next_float() as f64 * FIRE_EDGE_INSET,
                                fy + rand.next_float() as f64,
                                fz + rand.next_float() as f64,
                            ),
                            still,
                            rand,
                        ));
                }
            }
            if world_map.get_block(pos.offset(0, 0, -1)).is_flammable() {
                for _ in 0..FIRE_EDGE_PARTICLES {
                    self.particles
                        .push(shim::particle::Particle::spawn_large_smoke(
                            Vec3::new(
                                fx + rand.next_float() as f64,
                                fy + rand.next_float() as f64,
                                fz + rand.next_float() as f64 * FIRE_EDGE_INSET,
                            ),
                            still,
                            rand,
                        ));
                }
            }
            if world_map.get_block(pos.offset(0, 0, 1)).is_flammable() {
                for _ in 0..FIRE_EDGE_PARTICLES {
                    self.particles
                        .push(shim::particle::Particle::spawn_large_smoke(
                            Vec3::new(
                                fx + rand.next_float() as f64,
                                fy + rand.next_float() as f64,
                                fz + 1.0 - rand.next_float() as f64 * FIRE_EDGE_INSET,
                            ),
                            still,
                            rand,
                        ));
                }
            }
            if world_map.get_block(pos.offset(0, 1, 0)).is_flammable() {
                for _ in 0..FIRE_EDGE_PARTICLES {
                    self.particles
                        .push(shim::particle::Particle::spawn_large_smoke(
                            Vec3::new(
                                fx + rand.next_float() as f64,
                                fy + 1.0 - rand.next_float() as f64 * FIRE_EDGE_INSET,
                                fz + rand.next_float() as f64,
                            ),
                            still,
                            rand,
                        ));
                }
            }
            return;
        }

        for _ in 0..FIRE_STANDING_PARTICLES {
            self.particles
                .push(shim::particle::Particle::spawn_large_smoke(
                    Vec3::new(
                        fx + rand.next_float() as f64,
                        fy + rand.next_float() as f64 * 0.5 + 0.5,
                        fz + rand.next_float() as f64,
                    ),
                    still,
                    rand,
                ));
        }
    }
}

pub const PORTAL_PARTICLES_PER_TICK: usize = 4;
const PORTAL_DRIFT_SPREAD: f64 = 0.5;
const PORTAL_MOUTH_INSET: f64 = 0.25;
const PORTAL_EJECTION_SPEED: f64 = 2.0;

impl Entities {
    pub fn spawn_portal_particles(&mut self, pos: BlockPos, spans_x: bool, rand: &mut JavaRandom) {
        for _ in 0..PORTAL_PARTICLES_PER_TICK {
            let mut px = pos.x as f64 + rand.next_float() as f64;
            let py = pos.y as f64 + rand.next_float() as f64;
            let mut pz = pos.z as f64 + rand.next_float() as f64;

            let side: f64 = (rand.next_int_bound(2) * 2 - 1) as f64;
            let mut dx = (rand.next_float() as f64 - 0.5) * PORTAL_DRIFT_SPREAD;
            let dy = (rand.next_float() as f64 - 0.5) * PORTAL_DRIFT_SPREAD;
            let mut dz = (rand.next_float() as f64 - 0.5) * PORTAL_DRIFT_SPREAD;

            if spans_x {
                pz = pos.z as f64 + 0.5 + PORTAL_MOUTH_INSET * side;
                dz = rand.next_float() as f64 * PORTAL_EJECTION_SPEED * side;
            } else {
                px = pos.x as f64 + 0.5 + PORTAL_MOUTH_INSET * side;
                dx = rand.next_float() as f64 * PORTAL_EJECTION_SPEED * side;
            }

            self.particles.push(shim::particle::Particle::spawn_portal(
                Vec3::new(px, py, pz),
                Vec3::new(dx, dy, dz),
                rand,
            ));
        }
    }
}

pub const REDDUST_JITTER: f64 = 0.2;
pub const REDSTONE_TORCH_HEIGHT: f64 = 0.7;
pub const REPEATER_DUST_HEIGHT: f64 = 0.4;
pub const REPEATER_LOCK_REACH: f64 = 0.3125;
pub const ORE_DUST_SAMPLES: usize = 6;
pub const ORE_DUST_LIFT: f64 = 1.0 / 16.0;

fn jittered(value: f64, rand: &mut JavaRandom) -> f64 {
    value + (rand.next_float() as f64 - 0.5) * REDDUST_JITTER
}

impl Entities {
    pub fn spawn_wire_particles(&mut self, pos: BlockPos, metadata: u8, rand: &mut JavaRandom) {
        if metadata == 0 {
            return;
        }

        let position = Vec3::new(
            jittered(pos.x as f64 + 0.5, rand),
            pos.y as f64 + 1.0 / 16.0,
            jittered(pos.z as f64 + 0.5, rand),
        );

        let level = metadata as f32 / 15.0;
        let color: [f32; 3] = [
            level * 0.6 + 0.4,
            (level * level * 0.7 - 0.5).max(0.0),
            (level * level * 0.6 - 0.7).max(0.0),
        ];
        self.particles.push(shim::particle::Particle::spawn_reddust(
            position, color, rand,
        ));
    }

    pub fn spawn_redstone_torch_particles(
        &mut self,
        pos: BlockPos,
        metadata: u8,
        rand: &mut JavaRandom,
    ) {
        let centre_x = jittered(pos.x as f64 + 0.5, rand);
        let centre_y = jittered(pos.y as f64 + REDSTONE_TORCH_HEIGHT, rand);
        let centre_z = jittered(pos.z as f64 + 0.5, rand);

        let position = match metadata {
            1 => Vec3::new(
                centre_x - TORCH_WALL_REACH,
                centre_y + TORCH_WALL_LIFT,
                centre_z,
            ),
            2 => Vec3::new(
                centre_x + TORCH_WALL_REACH,
                centre_y + TORCH_WALL_LIFT,
                centre_z,
            ),
            3 => Vec3::new(
                centre_x,
                centre_y + TORCH_WALL_LIFT,
                centre_z - TORCH_WALL_REACH,
            ),
            4 => Vec3::new(
                centre_x,
                centre_y + TORCH_WALL_LIFT,
                centre_z + TORCH_WALL_REACH,
            ),
            _ => Vec3::new(centre_x, centre_y, centre_z),
        };
        self.particles.push(shim::particle::Particle::spawn_reddust(
            position,
            [0.0, 0.0, 0.0],
            rand,
        ));
    }

    pub fn spawn_repeater_particles(&mut self, pos: BlockPos, metadata: u8, rand: &mut JavaRandom) {
        let centre_x = jittered(pos.x as f64 + 0.5, rand);
        let centre_y = jittered(pos.y as f64 + REPEATER_DUST_HEIGHT, rand);
        let centre_z = jittered(pos.z as f64 + 0.5, rand);

        let mut along: f64 = 0.0;
        let mut across: f64 = 0.0;
        if rand.next_int_bound(2) == 0 {
            match block::repeater_facing(metadata) {
                0 => across = -REPEATER_LOCK_REACH,
                1 => along = REPEATER_LOCK_REACH,
                2 => across = REPEATER_LOCK_REACH,
                3 => along = -REPEATER_LOCK_REACH,
                _ => {}
            }
        } else {
            let offset: f64 =
                block::REPEATER_TORCH_OFFSETS[block::repeater_delay(metadata) as usize] as f64;
            match block::repeater_facing(metadata) {
                0 => across = offset,
                1 => along = -offset,
                2 => across = -offset,
                3 => along = offset,
                _ => {}
            }
        }

        let position = Vec3::new(centre_x + along, centre_y, centre_z + across);
        self.particles.push(shim::particle::Particle::spawn_reddust(
            position,
            [0.0, 0.0, 0.0],
            rand,
        ));
    }

    pub fn spawn_redstone_ore_particles(
        &mut self,
        world_map: &World,
        pos: BlockPos,
        rand: &mut JavaRandom,
    ) {
        for sample in 0..ORE_DUST_SAMPLES {
            let mut px = pos.x as f64 + rand.next_float() as f64;
            let mut py = pos.y as f64 + rand.next_float() as f64;
            let mut pz = pos.z as f64 + rand.next_float() as f64;

            match sample {
                0 => {
                    if !world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube() {
                        py = (pos.y + 1) as f64 + ORE_DUST_LIFT;
                    }
                }
                1 => {
                    if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
                        py = pos.y as f64 - ORE_DUST_LIFT;
                    }
                }
                2 => {
                    if !world_map.get_block(pos.offset(0, 0, 1)).is_opaque_cube() {
                        pz = (pos.z + 1) as f64 + ORE_DUST_LIFT;
                    }
                }
                3 => {
                    if !world_map.get_block(pos.offset(0, 0, -1)).is_opaque_cube() {
                        pz = pos.z as f64 - ORE_DUST_LIFT;
                    }
                }
                4 => {
                    if !world_map.get_block(pos.offset(1, 0, 0)).is_opaque_cube() {
                        px = (pos.x + 1) as f64 + ORE_DUST_LIFT;
                    }
                }
                _ => {
                    if !world_map.get_block(pos.offset(-1, 0, 0)).is_opaque_cube() {
                        px = pos.x as f64 - ORE_DUST_LIFT;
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

            self.particles.push(shim::particle::Particle::spawn_reddust(
                Vec3::new(px, py, pz),
                [0.0, 0.0, 0.0],
                rand,
            ));
        }
    }
}

pub const FURNACE_MOUTH_REACH: f64 = 0.52;
pub const FURNACE_MOUTH_HEIGHT: f64 = 6.0 / 16.0;

pub fn furnace_mouth_position(pos: BlockPos, metadata: u8, rand: &mut JavaRandom) -> Vec3 {
    let cx = pos.x as f64 + 0.5;
    let cy = pos.y as f64 + rand.next_float() as f64 * FURNACE_MOUTH_HEIGHT;
    let cz = pos.z as f64 + 0.5;
    let along = rand.next_float() as f64 * 0.6 - 0.3;

    match block::furnace_facing(metadata) {
        block::Side::West => Vec3::new(cx - FURNACE_MOUTH_REACH, cy, cz + along),
        block::Side::East => Vec3::new(cx + FURNACE_MOUTH_REACH, cy, cz + along),
        block::Side::North => Vec3::new(cx + along, cy, cz - FURNACE_MOUTH_REACH),
        _ => Vec3::new(cx + along, cy, cz + FURNACE_MOUTH_REACH),
    }
}

impl Entities {
    pub fn spawn_furnace_particles(&mut self, pos: BlockPos, metadata: u8, rand: &mut JavaRandom) {
        let position = furnace_mouth_position(pos, metadata, rand);
        let still = Vec3::ZERO;
        self.particles
            .push(shim::particle::Particle::spawn_smoke(position, still, rand));
        self.particles
            .push(shim::particle::Particle::spawn_flame(position, still, rand));
    }

    pub fn tick_particles(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let mut i: usize = 0;
        while i < self.particles.len() {
            self.particles[i].tick(world_map, rand);
            let particle = self.particles[i];
            if particle.is_expired() {
                self.particles.swap_remove(i);
                continue;
            }
            i += 1;
            if particle.kind == shim::particle::Kind::Lava {
                let progress = particle.age as f32 / particle.max_age as f32;
                if rand.next_float() > progress {
                    self.particles.push(shim::particle::Particle::spawn_smoke(
                        particle.base.position,
                        particle.base.motion,
                        rand,
                    ));
                }
            }
        }
    }

    pub fn spawn_water_splash(&mut self, world_map: &World, base: Entity, rand: &mut JavaRandom) {
        let impact: f32 = (base.motion.x * base.motion.x * 0.2
            + base.motion.y * base.motion.y
            + base.motion.z * base.motion.z * 0.2)
            .sqrt() as f32;
        world_map.play_sound_effect(
            base.position,
            shim::assets::sounds::random::SPLASH,
            (impact * 0.2).min(1.0),
            1.0 + (rand.next_float() - rand.next_float()) * 0.4,
        );

        let surface: f64 = (floor_double(base.bounding_box().min_y) + 1) as f64;

        let mut bubbled: f64 = 0.0;
        while bubbled < 1.0 + base.width * 20.0 {
            let dx = (rand.next_float() as f64 * 2.0 - 1.0) * base.width;
            let dz = (rand.next_float() as f64 * 2.0 - 1.0) * base.width;
            let sinking = Vec3::new(
                base.motion.x,
                base.motion.y - rand.next_float() as f64 * 0.2,
                base.motion.z,
            );
            self.particles.push(shim::particle::Particle::spawn_bubble(
                Vec3::new(base.position.x + dx, surface, base.position.z + dz),
                sinking,
                rand,
            ));
            bubbled += 1.0;
        }

        let mut spawned: f64 = 0.0;
        while spawned < 1.0 + base.width * 20.0 {
            let dx = (rand.next_float() as f64 * 2.0 - 1.0) * base.width;
            let dz = (rand.next_float() as f64 * 2.0 - 1.0) * base.width;
            self.particles.push(shim::particle::Particle::spawn_splash(
                Vec3::new(base.position.x + dx, surface, base.position.z + dz),
                base.motion,
                rand,
            ));
            spawned += 1.0;
        }
    }
}

const DROWNING_BUBBLES: usize = 8;

impl Entities {
    pub fn spawn_drowning_bubbles(&mut self, position: Vec3, motion: Vec3, rand: &mut JavaRandom) {
        for _ in 0..DROWNING_BUBBLES {
            let dx: f64 = (rand.next_float() - rand.next_float()) as f64;
            let dy: f64 = (rand.next_float() - rand.next_float()) as f64;
            let dz: f64 = (rand.next_float() - rand.next_float()) as f64;
            self.particles.push(shim::particle::Particle::spawn_bubble(
                Vec3::new(position.x + dx, position.y + dy, position.z + dz),
                motion,
                rand,
            ));
        }
    }
}

impl Entities {
    pub fn loose(&mut self, shot: shim::skeleton::Shot, rand: &mut JavaRandom) {
        self.arrows.push(shim::arrow::Arrow::loosed_by(
            shot.owner,
            shot.from,
            shot.toward,
            shim::skeleton::ARROW_SPEED,
            shim::skeleton::ARROW_SPREAD,
            rand,
        ));
    }

    pub fn shoot_arrow(&mut self, player: &shim::player::Player, rand: &mut JavaRandom) {
        self.arrows.push(shim::arrow::Arrow::shot_by(player, rand));
    }
}

enum ArrowStrike {
    Mob(Target),
    Player(entity::Id),
}

impl Entities {
    fn arrow_strike(
        &mut self,
        arrow: shim::arrow::Arrow,
        roster: &[*mut shim::player::Player],
        limit: f64,
    ) -> Option<ArrowStrike> {
        let start = arrow.base.position;
        let along = arrow.base.motion;
        let swept = arrow
            .base
            .bounding_box()
            .add_coord(along.x, along.y, along.z)
            .expand(1.0, 1.0, 1.0);

        let mut found: Option<ArrowStrike> = None;
        let mut nearest: f64 = 0.0;

        fn consider(
            box_: Aabb,
            candidate: ArrowStrike,
            origin: Vec3,
            direction: Vec3,
            reach: f64,
            best: &mut Option<ArrowStrike>,
            best_distance: &mut f64,
        ) {
            let grown = box_.expand(
                shim::arrow::Arrow::HIT_BORDER,
                shim::arrow::Arrow::HIT_BORDER,
                shim::arrow::Arrow::HIT_BORDER,
            );
            let distance = match box_ray_distance(grown, origin, direction, reach) {
                Some(distance) => distance,
                None => return,
            };
            if best.is_none() || distance < *best_distance {
                *best = Some(candidate);
                *best_distance = distance;
            }
        }

        let shielded = arrow.ticks_in_air < shim::arrow::Arrow::OWNER_GRACE_TICKS;

        for entry in &self.mobs {
            let animal = entry.animal();
            if shielded && !arrow.from_player && animal.base.id == arrow.owner {
                continue;
            }
            let box_ = animal.base.bounding_box();
            if box_.intersects(swept) {
                consider(
                    box_,
                    ArrowStrike::Mob(Target::Mob(animal.base.id)),
                    start,
                    along,
                    limit,
                    &mut found,
                    &mut nearest,
                );
            }
        }

        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            let player = unsafe { &mut **player };
            if shielded && arrow.from_player && player.base.id == arrow.owner {
                continue;
            }
            let box_ = player.base.bounding_box();
            if box_.intersects(swept) {
                consider(
                    box_,
                    ArrowStrike::Player(player.base.id),
                    start,
                    along,
                    limit,
                    &mut found,
                    &mut nearest,
                );
            }
        }

        found
    }

    pub fn quarry_of(&self, source: Option<shim::animal::Attacker>) -> Option<shim::wolf::Quarry> {
        let from = source?;
        if from.player != Entity::NO_ID {
            return Some(shim::wolf::Quarry::Player(from.player));
        }
        let entry = self.mob_by_id(from.mob)?;
        Some(shim::wolf::Quarry::Mob {
            type_id: entry.type_id,
            animal: entry.animal,
        })
    }

    fn arrow_shooter(
        &self,
        arrow: shim::arrow::Arrow,
        roster: &[*mut shim::player::Player],
    ) -> Option<shim::animal::Attacker> {
        if arrow.from_player {
            let shooter = player_by_id(roster, arrow.owner)?;
            return Some(shim::animal::Attacker {
                position: shooter.base.position,
                player: shooter.base.id,
                ..shim::animal::Attacker::default()
            });
        }

        let entry = self.mob_by_id(arrow.owner)?;
        let animal = entry.animal();
        Some(shim::animal::Attacker {
            position: animal.base.position,
            mob: animal.base.id,
            mob_type: Some(entry.type_id),
            ..shim::animal::Attacker::default()
        })
    }
}

const CACTUS_DAMAGE: i32 = 1;

const CART_OBSTACLE_REACH: f64 = 0.25;

impl Entities {
    fn gather_obstacles(
        &self,
        out: &mut Vec<Aabb>,
        roster: &[*mut shim::player::Player],
        query: Aabb,
        skip: entity::Id,
    ) {
        out.clear();

        macro_rules! gather {
            ($list:expr) => {
                for entry in $list.iter() {
                    if entry.base.id == skip {
                        continue;
                    }
                    let box_ = entry.base.bounding_box();
                    if box_.intersects(query) {
                        out.push(box_);
                    }
                }
            };
        }
        gather!(self.items);
        gather!(self.arrows);
        gather!(self.fireballs);
        gather!(self.thrown);
        gather!(self.falling_blocks);
        gather!(self.primed);
        gather!(self.boats);
        gather!(self.minecarts);
        gather!(self.hooks);

        for entry in &self.mobs {
            let box_ = entry.animal().base.bounding_box();
            if box_.intersects(query) {
                out.push(box_);
            }
        }

        for painting in &self.paintings {
            if painting.box_.intersects(query) {
                out.push(painting.box_);
            }
        }

        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            let player = unsafe { &mut **player };
            let box_ = player.base.bounding_box();
            if box_.intersects(query) {
                out.push(box_);
            }
        }
    }

    pub fn tick_minecarts(
        &mut self,
        world_map: &mut World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut obstacles: Vec<Aabb> = Vec::new();

        let mut index: usize = 0;
        while index < self.minecarts.len() {
            self.jostle_bystanders(index, roster);

            let reach = shim::minecart::Minecart::SPEED_CAP + CART_OBSTACLE_REACH;
            let rolling = self.minecarts[index].base;
            let swept = rolling
                .bounding_box()
                .add_coord(rolling.motion.x, rolling.motion.y, rolling.motion.z)
                .expand(reach, CART_OBSTACLE_REACH, reach);
            self.gather_obstacles(&mut obstacles, roster, swept, rolling.id);

            let step = {
                let cart = &mut self.minecarts[index];
                cart.tick(world_map, &obstacles, cart.rider != Entity::NO_ID)
            };
            if self.minecarts[index].base.remote.is_none()
                && shim::physics::touches_block(
                    world_map,
                    self.minecarts[index].base.bounding_box(),
                    block::Block::Cactus,
                )
            {
                let _ = self.minecarts[index].hurt(CACTUS_DAMAGE);
            }

            if step.smoking && rand.next_int_bound(4) == 0 {
                let cart = &mut self.minecarts[index];
                cart.fuel -= 1;
                if cart.fuel < 0 {
                    cart.push = Vec3::ZERO;
                }
                let smoke = Vec3::new(
                    cart.base.position.x,
                    cart.base.position.y + shim::minecart::Minecart::Y_OFFSET + 0.8,
                    cart.base.position.z,
                );
                self.particles
                    .push(shim::particle::Particle::spawn_large_smoke(
                        smoke,
                        Vec3::ZERO,
                        rand,
                    ));
            }

            shim::world::redstone::on_minecart_over_rail(
                world_map,
                self.minecarts[index].base.bounding_box(),
            );
            self.shove_minecarts(index);

            if self.minecarts[index].dead {
                let wreck = self.minecarts[index].clone();
                self.release_rider(wreck.rider, wreck.base);
                self.minecarts.remove(index);
                self.break_up_minecart(wreck, rand);
                continue;
            }
            index += 1;
        }
    }

    fn jostle_bystanders(&mut self, index: usize, roster: &[*mut shim::player::Player]) {
        let reach = shim::minecart::Minecart::COLLISION_REACH;
        let box_ = self.minecarts[index]
            .base
            .bounding_box()
            .expand(reach, 0.0, reach);

        for mob_index in 0..self.mobs.len() {
            let entry = self.mobs[mob_index];
            // SAFETY: the entry owns a live allocation while it stays listed.
            let animal = unsafe { &mut *entry.animal };
            if !animal.is_alive() {
                continue;
            }
            if animal.base.id == self.minecarts[index].rider {
                continue;
            }
            if !animal.base.bounding_box().intersects(box_) {
                continue;
            }

            let cart = &mut self.minecarts[index];
            if animal.riding == Entity::NO_ID && cart.would_scoop() {
                animal.riding = cart.base.id;
                cart.rider = animal.base.id;
            }
            cart.shove_off(&mut animal.base);
        }

        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            let player = unsafe { &mut **player };
            if player.health <= 0 {
                continue;
            }
            if player.base.id == self.minecarts[index].rider {
                continue;
            }
            if !player.base.bounding_box().intersects(box_) {
                continue;
            }
            self.minecarts[index].shove_off(&mut player.base);
        }
    }

    fn shove_minecarts(&mut self, index: usize) {
        let reach = shim::minecart::Minecart::COLLISION_REACH;
        let box_ = self.minecarts[index]
            .base
            .bounding_box()
            .expand(reach, 0.0, reach);

        for other in 0..self.minecarts.len() {
            if other == index {
                continue;
            }
            if self.minecarts[other].dead {
                continue;
            }
            if !self.minecarts[other].base.bounding_box().intersects(box_) {
                continue;
            }
            // SAFETY: `other` and `index` are distinct indices of the same vec.
            unsafe {
                let base = self.minecarts.as_mut_ptr();
                (*base.add(other)).collide_with(&mut *base.add(index));
            }
        }
    }

    /// Rust ownership adaptation: Zig hands this a `*Minecart` borrowed from
    /// the list, which cannot coexist with `&mut self`; the port names the cart
    /// by id instead.
    pub fn board_minecart(&mut self, cart_id: entity::Id, passenger: entity::Id) -> bool {
        let cart_index = match self
            .minecarts
            .iter()
            .position(|cart| cart.base.id == cart_id)
        {
            Some(index) => index,
            None => return false,
        };
        let rider = self.minecarts[cart_index].rider;
        if rider != Entity::NO_ID && rider != passenger {
            let mut seated = match self.mob_by_id(rider) {
                Some(seated) => seated,
                None => return false,
            };
            seated.animal_mut().riding = Entity::NO_ID;
        }
        for other in &mut self.minecarts {
            if other.rider == passenger {
                other.rider = Entity::NO_ID;
            }
        }
        self.minecarts[cart_index].rider = passenger;
        true
    }

    pub fn release_rider(&mut self, id: entity::Id, mount: Entity) {
        if id == Entity::NO_ID {
            return;
        }
        for mob_index in 0..self.mobs.len() {
            // SAFETY: the entry owns a live allocation while it stays listed.
            let animal = unsafe { &mut *self.mobs[mob_index].animal };
            if animal.base.id != id {
                continue;
            }
            animal.riding = Entity::NO_ID;
            animal.base.position = Entity::dismount_position(&mount);
            animal.base.prev_position = animal.base.position;
        }
    }

    fn break_up_minecart(&mut self, cart: shim::minecart::Minecart, rand: &mut JavaRandom) {
        let x = floor_double(cart.base.position.x);
        let y = floor_double(cart.base.position.y);
        let z = floor_double(cart.base.position.z);

        self.drop_stack(
            BlockPos::new(x, y, z),
            Stack {
                id: item::Id::Item(item::Item::Minecart),
                count: 1,
                meta: 0,
            },
            rand,
        );

        for maybe in cart.items.iter() {
            let stack = match maybe {
                Some(stack) => *stack,
                None => continue,
            };
            self.drop_stack(
                BlockPos::new(x, y, z),
                Stack {
                    id: stack.id,
                    count: stack.count,
                    meta: stack.meta,
                },
                rand,
            );
        }

        if cart.kind == shim::minecart::Kind::Empty {
            return;
        }
        let extra = shim::minecart::Minecart::dropped_item(cart.kind);
        self.drop_stack(
            BlockPos::new(x, y, z),
            Stack {
                id: extra,
                count: 1,
                meta: 0,
            },
            rand,
        );
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BoatRider {
    pub id: entity::Id,
    pub motion: Vec3,
}

impl Entities {
    fn shove_boats(&mut self, index: usize) {
        let reach = shim::boat::Boat::COLLISION_REACH;
        let box_ = self.boats[index]
            .base
            .bounding_box()
            .expand(reach, 0.0, reach);

        for other in 0..self.boats.len() {
            if other == index {
                continue;
            }
            if self.boats[other].dead {
                continue;
            }
            if !self.boats[other].base.bounding_box().intersects(box_) {
                continue;
            }
            // SAFETY: `other` and `index` are distinct indices of the same vec.
            unsafe {
                let base = self.boats.as_mut_ptr();
                (*base.add(other)).collide_with(&mut *base.add(index));
            }
        }
    }

    fn break_up_boat(&mut self, boat: shim::boat::Boat, rand: &mut JavaRandom) {
        let x = floor_double(boat.base.position.x);
        let y = floor_double(boat.base.position.y);
        let z = floor_double(boat.base.position.z);

        for _ in 0..shim::boat::Boat::PLANK_DROPS {
            self.drop_stack(
                BlockPos::new(x, y, z),
                Stack {
                    id: item::Id::Block(block::Block::Planks),
                    count: 1,
                    meta: 0,
                },
                rand,
            );
        }
        for _ in 0..shim::boat::Boat::STICK_DROPS {
            self.drop_stack(
                BlockPos::new(x, y, z),
                Stack {
                    id: item::Id::Item(item::Item::Stick),
                    count: 1,
                    meta: 0,
                },
                rand,
            );
        }
    }

    pub fn tick_boats(
        &mut self,
        world_map: &mut World,
        rider: Option<BoatRider>,
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.boats.len() {
            let push: Option<Vec3> = match rider {
                Some(on_board) => {
                    if on_board.id == self.boats[index].base.id {
                        Some(on_board.motion)
                    } else {
                        None
                    }
                }
                None => None,
            };

            let step = self.boats[index].tick(world_map, push);
            if self.boats[index].base.remote.is_none()
                && shim::physics::touches_block(
                    world_map,
                    self.boats[index].base.bounding_box(),
                    block::Block::Cactus,
                )
            {
                let _ = self.boats[index].hurt(CACTUS_DAMAGE);
            }

            for _ in 0..shim::boat::Boat::wake_count(step.speed) {
                let wake = self.boats[index].wake_at(rand);
                self.particles.push(shim::particle::Particle::spawn_splash(
                    wake.position,
                    wake.motion,
                    rand,
                ));
            }

            self.shove_boats(index);

            for corner in 0..4 {
                let cell = self.boats[index].crushed_snow(corner);
                let pos = BlockPos::new(cell[0], cell[1], cell[2]);
                if world_map.get_block(pos) != block::Block::SnowLayer {
                    continue;
                }
                world_map.set_block_with_notify(pos, block::Block::Air);
            }

            if self.boats[index].dead {
                let wreck = self.boats.remove(index);
                if step.broke_up || wreck.damage > shim::boat::Boat::BREAK_DAMAGE {
                    self.break_up_boat(wreck, rand);
                }
                continue;
            }
            index += 1;
        }
    }
}

fn play_arrow_impact(world_map: &World, arrow: &shim::arrow::Arrow, rand: &mut JavaRandom) {
    world_map.play_sound_effect(
        arrow.base.position,
        shim::assets::sounds::random::DRR,
        shim::arrow::Arrow::IMPACT_VOLUME,
        shim::arrow::Arrow::impact_pitch(rand),
    );
}

const PICKUP_REACH: f64 = 1.0;

impl Entities {
    pub fn tick_arrows(
        &mut self,
        world_map: &World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut i: usize = 0;
        while i < self.arrows.len() {
            let owned_here = self.arrows[i].base.remote.is_none();

            if !self.arrows[i].settle(world_map, rand) {
                let block_hit = self.arrows[i].block_impact(world_map);
                let limit: f64 = match &block_hit {
                    Some(hit) => hit.distance,
                    None => 1.0,
                };

                let strike = if owned_here {
                    self.arrow_strike(self.arrows[i].clone(), roster, limit)
                } else {
                    None
                };
                if let Some(strike) = strike {
                    let source = self.arrow_shooter(self.arrows[i].clone(), roster);
                    let landed = match strike {
                        ArrowStrike::Mob(target) => self.hurt_target(
                            world_map,
                            &target,
                            shim::arrow::Arrow::DAMAGE,
                            source,
                            rand,
                        ),
                        ArrowStrike::Player(id) => {
                            let mut landed = false;
                            if let Some(struck) = player_by_id(roster, id) {
                                if !(!world_map.pvp && self.arrows[i].from_player) {
                                    let absorbed = struck.absorbs_hit(shim::arrow::Arrow::DAMAGE);
                                    if world_map
                                        .difficulty
                                        .scale_hostile_damage(shim::arrow::Arrow::DAMAGE)
                                        != 0
                                    {
                                        if let Some(shooter) = self.quarry_of(source) {
                                            shim::wolf::Wolf::defend_owner(
                                                self,
                                                struck,
                                                shooter,
                                                world_map.pvp,
                                            );
                                        }
                                    }
                                    struck.hurt_by_hostile(
                                        world_map,
                                        shim::arrow::Arrow::DAMAGE,
                                        None,
                                    );
                                    landed = !absorbed;
                                }
                            }
                            landed
                        }
                    };
                    if landed {
                        play_arrow_impact(world_map, &self.arrows[i], rand);
                        self.arrows[i].dead = true;
                    } else {
                        self.arrows[i].deflect();
                    }
                } else if let Some(hit) = block_hit {
                    self.arrows[i].stick_into(world_map, hit);
                    play_arrow_impact(world_map, &self.arrows[i], rand);
                }

                if let Some(trail) = self.arrows[i].fly() {
                    for _ in 0..shim::arrow::Arrow::BUBBLES_PER_TRAIL {
                        self.particles.push(shim::particle::Particle::spawn_bubble(
                            trail.position,
                            trail.drift,
                            rand,
                        ));
                    }
                }
            }

            for player in roster {
                // SAFETY: the roster owns live players for the duration of the call.
                let player = unsafe { &mut **player };
                let reach = player
                    .base
                    .bounding_box()
                    .expand(PICKUP_REACH, 0.0, PICKUP_REACH);
                if !self.arrows[i].can_be_picked_up() || player.health <= 0 {
                    continue;
                }
                if !self.arrows[i].base.bounding_box().intersects(reach) {
                    continue;
                }

                let stack = Stack {
                    id: item::Id::Item(item::Item::Arrow),
                    count: 1,
                    meta: 0,
                };
                if player.inventory.add_stack(stack) == 0 {
                    let collected = shim::item_entity::ItemEntity {
                        base: Entity::init(
                            self.arrows[i].base.position,
                            shim::item_entity::ItemEntity::WIDTH,
                            shim::item_entity::ItemEntity::HEIGHT,
                        ),
                        stack,
                        ..Default::default()
                    };
                    world_map.play_sound_effect(
                        self.arrows[i].base.position,
                        shim::assets::sounds::random::POP,
                        shim::item_entity::ItemEntity::PICKUP_VOLUME,
                        shim::item_entity::ItemEntity::pickup_pitch(rand),
                    );
                    self.pickups
                        .push(shim::pickup_fx::PickupFx::spawn(collected));
                    self.arrows[i].dead = true;
                }
                break;
            }

            if self.arrows[i].dead {
                self.arrows.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}

impl Entities {
    pub fn shoot_fireball(
        &mut self,
        shooter: entity::Id,
        shot: shim::ghast::Shot,
        rand: &mut JavaRandom,
    ) {
        self.fireballs.push(shim::fireball::Fireball::shot_by(
            shot.from,
            shooter,
            shot.toward,
            rand,
        ));
    }

    fn fireball_strike(
        &mut self,
        ball: shim::fireball::Fireball,
        roster: &[*mut shim::player::Player],
        limit: f64,
    ) -> Option<ArrowStrike> {
        let start = ball.base.position;
        let along = ball.base.motion;
        let swept = ball
            .base
            .bounding_box()
            .add_coord(along.x, along.y, along.z)
            .expand(1.0, 1.0, 1.0);

        let mut found: Option<ArrowStrike> = None;
        let mut nearest: f64 = 0.0;
        let spent = ball.ticks_in_air >= shim::fireball::Fireball::OWNER_GRACE_TICKS;

        for entry in &self.mobs {
            let animal = entry.animal();
            if animal.base.id == ball.shooter && !spent {
                continue;
            }
            let box_ = animal.base.bounding_box();
            if !box_.intersects(swept) {
                continue;
            }
            let grown = box_.expand(
                shim::fireball::Fireball::HIT_BORDER,
                shim::fireball::Fireball::HIT_BORDER,
                shim::fireball::Fireball::HIT_BORDER,
            );
            let distance = match box_ray_distance(grown, start, along, limit) {
                Some(distance) => distance,
                None => continue,
            };
            if found.is_none() || distance < nearest {
                found = Some(ArrowStrike::Mob(Target::Mob(animal.base.id)));
                nearest = distance;
            }
        }

        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            let player = unsafe { &mut **player };
            if player.base.id == ball.shooter && !spent {
                continue;
            }
            let box_ = player.base.bounding_box();
            if !box_.intersects(swept) {
                continue;
            }
            let grown = box_.expand(
                shim::fireball::Fireball::HIT_BORDER,
                shim::fireball::Fireball::HIT_BORDER,
                shim::fireball::Fireball::HIT_BORDER,
            );
            let distance = match box_ray_distance(grown, start, along, limit) {
                Some(distance) => distance,
                None => continue,
            };
            if found.is_none() || distance < nearest {
                found = Some(ArrowStrike::Player(player.base.id));
                nearest = distance;
            }
        }

        found
    }

    pub fn tick_fireballs(
        &mut self,
        world_map: &mut World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.fireballs.len() {
            let mut ball = self.fireballs[index].clone();
            ball.settle(world_map);

            let owned_here = ball.base.remote.is_none();
            let block_hit = if owned_here {
                ball.block_impact(world_map)
            } else {
                None
            };
            let limit: f64 = match &block_hit {
                Some(hit) => hit.distance,
                None => 1.0,
            };
            let strike = if owned_here {
                self.fireball_strike(ball.clone(), roster, limit)
            } else {
                None
            };

            if strike.is_some() || block_hit.is_some() {
                if let Some(ArrowStrike::Mob(target)) = &strike {
                    self.hurt_target(
                        world_map,
                        target,
                        0,
                        Some(shim::animal::Attacker {
                            position: ball.base.position,
                            ..shim::animal::Attacker::default()
                        }),
                        rand,
                    );
                }
                shim::explosion::detonate(
                    self,
                    world_map,
                    roster,
                    ball.base.position,
                    shim::fireball::Fireball::EXPLOSION_SIZE,
                    shim::fireball::Fireball::EXPLOSION_IS_FLAMING,
                    rand,
                );
                ball.dead = true;
            }

            if let Some(trail) = ball.fly() {
                for _ in 0..shim::fireball::Fireball::BUBBLES_PER_TRAIL {
                    self.particles.push(shim::particle::Particle::spawn_bubble(
                        trail.position,
                        trail.drift,
                        rand,
                    ));
                }
            }
            self.particles.push(shim::particle::Particle::spawn_smoke(
                ball.smoke_trail_position(),
                Vec3::ZERO,
                rand,
            ));

            self.fireballs[index] = ball;

            if self.fireballs[index].dead {
                self.fireballs.swap_remove(index);
            } else {
                index += 1;
            }
        }
    }

    pub fn throw_item(
        &mut self,
        kind: shim::thrown::Kind,
        player: &shim::player::Player,
        rand: &mut JavaRandom,
    ) {
        self.thrown
            .push(shim::thrown::Thrown::thrown_by(kind, player, rand));
    }

    fn thrown_strike(
        &mut self,
        projectile: shim::thrown::Thrown,
        roster: &[*mut shim::player::Player],
        limit: f64,
    ) -> Option<ArrowStrike> {
        let start = projectile.base.position;
        let along = projectile.base.motion;
        let swept = projectile
            .base
            .bounding_box()
            .add_coord(along.x, along.y, along.z)
            .expand(1.0, 1.0, 1.0);

        let mut found: Option<ArrowStrike> = None;
        let mut nearest: f64 = 0.0;
        let spent = projectile.ticks_in_air >= shim::thrown::Thrown::OWNER_GRACE_TICKS;

        for entry in &self.mobs {
            let animal = entry.animal();
            if animal.base.id == projectile.owner && !spent {
                continue;
            }
            let box_ = animal.base.bounding_box();
            if !box_.intersects(swept) {
                continue;
            }
            let grown = box_.expand(
                shim::thrown::Thrown::HIT_BORDER,
                shim::thrown::Thrown::HIT_BORDER,
                shim::thrown::Thrown::HIT_BORDER,
            );
            let distance = match box_ray_distance(grown, start, along, limit) {
                Some(distance) => distance,
                None => continue,
            };
            if found.is_none() || distance < nearest {
                found = Some(ArrowStrike::Mob(Target::Mob(animal.base.id)));
                nearest = distance;
            }
        }

        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            let player = unsafe { &mut **player };
            if player.base.id == projectile.owner && !spent {
                continue;
            }
            let box_ = player.base.bounding_box();
            if !box_.intersects(swept) {
                continue;
            }
            let grown = box_.expand(
                shim::thrown::Thrown::HIT_BORDER,
                shim::thrown::Thrown::HIT_BORDER,
                shim::thrown::Thrown::HIT_BORDER,
            );
            let distance = match box_ray_distance(grown, start, along, limit) {
                Some(distance) => distance,
                None => continue,
            };
            if found.is_none() || distance < nearest {
                found = Some(ArrowStrike::Player(player.base.id));
                nearest = distance;
            }
        }

        found
    }

    pub fn tick_thrown(
        &mut self,
        world_map: &World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.thrown.len() {
            let mut projectile = self.thrown[index].clone();
            let owned_here = projectile.base.remote.is_none();
            projectile.settle(world_map);

            let block_hit = projectile.block_impact(world_map);
            let limit: f64 = match &block_hit {
                Some(hit) => hit.distance,
                None => 1.0,
            };
            let strike = if owned_here {
                self.thrown_strike(projectile.clone(), roster, limit)
            } else {
                None
            };

            if strike.is_some() || block_hit.is_some() {
                if let Some(ArrowStrike::Mob(target)) = &strike {
                    let thrower = self.thrower_of(projectile.clone(), roster);
                    self.hurt_target(world_map, target, 0, thrower, rand);
                }
                let broken = projectile.base.position;
                if owned_here && projectile.kind == shim::thrown::Kind::Egg {
                    for _ in 0..shim::thrown::Thrown::hatched(rand) {
                        self.spawn_chicken(broken, rand);
                    }
                }
                for _ in 0..shim::thrown::Thrown::POOF_PARTICLES {
                    self.particles
                        .push(shim::particle::Particle::spawn_item_poof(
                            broken,
                            item::Item::Snowball,
                            rand,
                        ));
                }
                projectile.dead = true;
            }

            if let Some(trail) = projectile.fly() {
                for _ in 0..shim::thrown::Thrown::BUBBLES_PER_TRAIL {
                    self.particles.push(shim::particle::Particle::spawn_bubble(
                        trail.position,
                        trail.drift,
                        rand,
                    ));
                }
            }

            self.thrown[index] = projectile;

            if self.thrown[index].dead {
                self.thrown.swap_remove(index);
            } else {
                index += 1;
            }
        }
    }

    fn thrower_of(
        &self,
        projectile: shim::thrown::Thrown,
        roster: &[*mut shim::player::Player],
    ) -> Option<shim::animal::Attacker> {
        if projectile.from_player {
            let thrower = player_by_id(roster, projectile.owner)?;
            return Some(shim::animal::Attacker {
                position: thrower.base.position,
                player: thrower.base.id,
                ..shim::animal::Attacker::default()
            });
        }

        let entry = self.mob_by_id(projectile.owner)?;
        let animal = entry.animal();
        Some(shim::animal::Attacker {
            position: animal.base.position,
            mob: animal.base.id,
            mob_type: Some(entry.type_id),
            ..shim::animal::Attacker::default()
        })
    }
}

impl Entities {
    pub fn spawn_pig(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::PIG, position, &mut unused);
    }

    pub fn spawn_sheep(&mut self, position: Vec3, rand: &mut JavaRandom) {
        let _ = self.spawn_mob(shim::mob::SHEEP, position, rand);
    }

    pub fn spawn_cow(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::COW, position, &mut unused);
    }

    pub fn spawn_chicken(&mut self, position: Vec3, rand: &mut JavaRandom) {
        let _ = self.spawn_mob(shim::mob::CHICKEN, position, rand);
    }

    pub fn spawn_slime(&mut self, position: Vec3, rand: &mut JavaRandom) {
        let _ = self.spawn_mob(shim::mob::SLIME, position, rand);
    }

    pub fn spawn_ghast(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::GHAST, position, &mut unused);
    }

    pub fn spawn_squid(&mut self, position: Vec3, rand: &mut JavaRandom) {
        let _ = self.spawn_mob(shim::mob::SQUID, position, rand);
    }

    pub fn spawn_spider(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::SPIDER, position, &mut unused);
    }

    pub fn spawn_skeleton(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::SKELETON, position, &mut unused);
    }

    pub fn spawn_creeper(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::CREEPER, position, &mut unused);
    }

    pub fn spawn_zombie(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::ZOMBIE, position, &mut unused);
    }

    pub fn spawn_pig_zombie(&mut self, position: Vec3) {
        let mut unused = JavaRandom::new(0);
        let _ = self.spawn_mob(shim::mob::PIG_ZOMBIE, position, &mut unused);
    }

    pub fn spawn_wolf(&mut self, position: Vec3, rand: &mut JavaRandom) {
        let _ = self.spawn_mob(shim::mob::WOLF, position, rand);
    }

    pub fn spawn_wolf_splash(&mut self, position: Vec3, motion: Vec3, rand: &mut JavaRandom) {
        self.particles.push(shim::particle::Particle::spawn_splash(
            position, motion, rand,
        ));
    }

    pub fn spawn_treat_reaction(&mut self, animal: Animal, pleased: bool, rand: &mut JavaRandom) {
        for _ in 0..shim::wolf::Wolf::TREAT_PARTICLES {
            let drift = Vec3::new(
                rand.next_gaussian() * 0.02,
                rand.next_gaussian() * 0.02,
                rand.next_gaussian() * 0.02,
            );
            let offset_x = rand.next_float() as f64 * animal.base.width * 2.0 - animal.base.width;
            let offset_y = rand.next_float() as f64 * animal.base.height;
            let offset_z = rand.next_float() as f64 * animal.base.width * 2.0 - animal.base.width;
            let at = Vec3::new(
                animal.base.position.x + offset_x,
                animal.base.position.y + 0.5 + offset_y,
                animal.base.position.z + offset_z,
            );
            self.particles.push(if pleased {
                shim::particle::Particle::spawn_heart(at, rand)
            } else {
                shim::particle::Particle::spawn_smoke(at, drift, rand)
            });
        }
    }
}

impl Entities {
    pub fn tick_items(
        &mut self,
        world_map: &World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            self.tick_items_for(world_map, unsafe { &mut **player }, rand);
        }
    }

    fn tick_items_for(
        &mut self,
        world_map: &World,
        player: &mut shim::player::Player,
        rand: &mut JavaRandom,
    ) {
        let reach = player
            .base
            .bounding_box()
            .expand(PICKUP_REACH, 0.0, PICKUP_REACH);
        let mut i: usize = 0;
        while i < self.items.len() {
            self.items[i].tick(world_map, rand);

            let mut picked_up = false;
            if self.items[i].base.remote.is_none()
                && player.health > 0
                && self.items[i].can_pick_up()
                && self.items[i].base.bounding_box().intersects(reach)
            {
                let collected = self.items[i].stack.id;
                let leftover = player.inventory.add_stack(self.items[i].stack);
                if leftover < self.items[i].stack.count {
                    if collected.eql(item::Id::Block(block::Block::Log)) {
                        player.earn(shim::achievements::Id::MineWood);
                    }
                    if collected.eql(item::Id::Item(item::Item::Leather)) {
                        player.earn(shim::achievements::Id::KillCow);
                    }
                    world_map.play_sound_effect(
                        self.items[i].base.position,
                        shim::assets::sounds::random::POP,
                        shim::item_entity::ItemEntity::PICKUP_VOLUME,
                        shim::item_entity::ItemEntity::pickup_pitch(rand),
                    );
                    self.items[i].stack.count = leftover;
                    self.pickups
                        .push(shim::pickup_fx::PickupFx::spawn(self.items[i].clone()));
                    picked_up = leftover == 0;
                    if picked_up {
                        self.collected.push(Collected {
                            item: self.items[i].base.id,
                            by: player.base.id,
                        });
                    }
                }
            }

            if picked_up
                || (self.items[i].base.remote.is_none()
                    && (self.items[i].is_expired() || self.items[i].is_destroyed()))
            {
                self.items.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    pub fn strike_lightning(&mut self, world_map: &mut World, at: Vec3, rand: &mut JavaRandom) {
        let mut bolt = shim::lightning::Lightning::strike(at, rand);
        bolt.base.id = self.take_id();
        bolt.scorch(world_map, rand);
        self.struck.push(Struck {
            id: bolt.base.id,
            at,
        });
        self.bolts.push(bolt);
    }

    pub fn show_lightning(&mut self, id: entity::Id, at: Vec3, rand: &mut JavaRandom) {
        let mut bolt = shim::lightning::Lightning::strike(at, rand);
        bolt.base.id = id;
        bolt.base.remote = Some(shim::entity::Remote::at(0, 0, 0));
        self.bolts.push(bolt);
    }

    pub fn clear_struck(&mut self) {
        self.struck.clear();
    }

    pub fn tick_lightning(
        &mut self,
        world_map: &mut World,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.bolts.len() {
            let step = self.bolts[index].tick(rand);

            if step.struck {
                let position = self.bolts[index].base.position;
                world_map.play_sound_effect(
                    position,
                    shim::assets::sounds::ambient::weather::THUNDER,
                    shim::lightning::Lightning::THUNDER_VOLUME,
                    0.8 + rand.next_float() * 0.2,
                );
                world_map.play_sound_effect(
                    position,
                    shim::assets::sounds::random::EXPLODE,
                    shim::lightning::Lightning::CRACK_VOLUME,
                    0.5 + rand.next_float() * 0.2,
                );
            }
            let owned_here = self.bolts[index].base.remote.is_none();
            if step.reflash && owned_here {
                self.bolts[index].scorch(world_map, rand);
            }

            if self.bolts[index].is_visible() {
                world_map.weather.flash = shim::world::FLASH_TICKS;
                if owned_here {
                    let bolt = self.bolts[index].clone();
                    self.shock_entities(world_map, bolt, roster, rand);
                }
            }

            if self.bolts[index].dead {
                self.bolts.swap_remove(index);
                continue;
            }
            index += 1;
        }
    }

    fn shock_entities(
        &mut self,
        world_map: &World,
        bolt: shim::lightning::Lightning,
        roster: &[*mut shim::player::Player],
        rand: &mut JavaRandom,
    ) {
        let box_ = bolt.bounding_box();

        for player in roster {
            // SAFETY: the roster owns live players for the duration of the call.
            let player = unsafe { &mut **player };
            if !player.base.bounding_box().intersects(box_) {
                continue;
            }
            player.hurt(world_map, shim::lightning::Lightning::FIRE_DAMAGE);
            if player.fire == 0 {
                player.fire = shim::lightning::Lightning::BURN_TICKS;
            }
        }

        let mut index: usize = 0;
        while index < self.mobs.len() {
            let entry = self.mobs[index];
            // SAFETY: the entry owns a live allocation while it stays listed.
            let animal = unsafe { &mut *entry.animal };
            if !animal.base.bounding_box().intersects(box_) {
                index += 1;
                continue;
            }

            if entry.type_id == shim::mob::PIG {
                let at = animal.base.position;
                let facing = animal.yaw;
                self.remove_mob(entry.animal().base.id);
                let zombie = self.spawn_mob(LIGHTNING_PIG_ZOMBIE, at, rand);
                // SAFETY: `spawn_mob` returned a live allocation.
                unsafe {
                    (*zombie).yaw = facing;
                    (*zombie).prev_yaw = facing;
                }
                index += 1;
                continue;
            }

            let _ = shim::mob::get(entry.type_id).hurt(
                entry.animal,
                world_map,
                shim::lightning::Lightning::FIRE_DAMAGE,
                None,
                rand,
            );
            if animal.fire == 0 {
                animal.fire = shim::lightning::Lightning::BURN_TICKS;
            }
            if entry.type_id == shim::mob::CREEPER {
                // `charged.powered = true` lives on the concrete Creeper body,
                // which the shared Animal shim does not carry.
            }
            index += 1;
        }
    }

    pub fn tick_pickups(&mut self) {
        let mut i: usize = 0;
        while i < self.pickups.len() {
            self.pickups[i].tick();
            if self.pickups[i].is_expired() {
                self.pickups.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }
}

fn chunk_of(coordinate: f64) -> i32 {
    floor_double(coordinate).div_euclid(shim::world::Chunk::WIDTH)
}

impl Entities {
    pub fn collect_chunk_entities(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        out: &mut Vec<shim::world::nbt::Tag>,
    ) {
        for entry in &self.mobs {
            let position = entry.animal().base.position;
            if chunk_of(position.x) != chunk_x || chunk_of(position.z) != chunk_z {
                continue;
            }
            out.push(shim::mob::get(entry.type_id).store(entry.animal));
        }
        for it in &self.items {
            if chunk_of(it.base.position.x) != chunk_x || chunk_of(it.base.position.z) != chunk_z {
                continue;
            }
            out.push(shim::world::entity_nbt::store_item(it.to_record()));
        }
        for arrow in &self.arrows {
            if arrow.dead {
                continue;
            }
            if chunk_of(arrow.base.position.x) != chunk_x
                || chunk_of(arrow.base.position.z) != chunk_z
            {
                continue;
            }
            out.push(shim::world::entity_nbt::store_arrow(arrow.to_record()));
        }
        for painting in &self.paintings {
            if chunk_of(painting.position.x) != chunk_x || chunk_of(painting.position.z) != chunk_z
            {
                continue;
            }
            out.push(shim::world::entity_nbt::store_painting(
                painting.to_record(),
            ));
        }
        for boat in &self.boats {
            if boat.dead {
                continue;
            }
            if chunk_of(boat.base.position.x) != chunk_x
                || chunk_of(boat.base.position.z) != chunk_z
            {
                continue;
            }
            out.push(shim::world::entity_nbt::store_boat(boat.to_record()));
        }
        for cart in &self.minecarts {
            if cart.dead {
                continue;
            }
            if chunk_of(cart.base.position.x) != chunk_x
                || chunk_of(cart.base.position.z) != chunk_z
            {
                continue;
            }
            out.push(shim::world::entity_nbt::store_minecart(cart.to_record()));
        }
    }

    pub fn restore_chunk_entity(&mut self, entity: shim::world::nbt::Compound) {
        let mut type_id: shim::mob::Id = 0;
        while type_id < shim::mob::registered() {
            let animal = shim::mob::get(type_id).load(&entity);
            type_id += 1;
            let animal = match animal {
                Some(animal) => animal,
                None => continue,
            };
            self.adopt_mob(type_id - 1, animal);
            return;
        }
        if let Some(record) = shim::world::entity_nbt::load_item(&entity) {
            self.items
                .push(shim::item_entity::ItemEntity::from_record(record));
        } else if let Some(record) = shim::world::entity_nbt::load_arrow(&entity) {
            self.arrows.push(shim::arrow::Arrow::from_record(record));
        } else if let Some(record) = shim::world::entity_nbt::load_painting(&entity) {
            if let Some(painting) = shim::painting::Painting::from_record(record) {
                self.spawn_painting(painting);
            }
        } else if let Some(record) = shim::world::entity_nbt::load_boat(&entity) {
            let mut boat = shim::boat::Boat::from_record(record);
            boat.base.id = self.take_id();
            self.boats.push(boat);
        } else if let Some(record) = shim::world::entity_nbt::load_minecart(&entity) {
            let mut cart = shim::minecart::Minecart::from_record(record);
            cart.base.id = self.take_id();
            self.minecarts.push(cart);
        }
    }

    pub fn any_in_box(&mut self, box_: Aabb, living_only: bool) -> bool {
        for entry in &self.mobs {
            if entry.animal().base.bounding_box().intersects(box_) {
                return true;
            }
        }
        if living_only {
            return false;
        }

        for dropped in &self.items {
            if dropped.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for arrow in &self.arrows {
            if arrow.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for ball in &self.fireballs {
            if ball.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for egg in &self.thrown {
            if egg.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for boat in &self.boats {
            if boat.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        for cart in &self.minecarts {
            if cart.base.bounding_box().intersects(box_) {
                return true;
            }
        }
        false
    }

    pub fn entity_io(&mut self) -> shim::world::EntityIo {
        shim::world::EntityIo {
            context: self as *mut Entities,
            collect: |context, chunk_x, chunk_z, out| {
                // SAFETY: the context is the `Entities` that handed out this io.
                unsafe { (*context).collect_chunk_entities(chunk_x, chunk_z, out) }
            },
            restore: |context, entity| {
                // SAFETY: the context is the `Entities` that handed out this io.
                unsafe { (*context).restore_chunk_entity(entity) }
            },
        }
    }
}

const MOB_PUSH_REACH: f64 = 0.2;
const MOB_PUSH_STRENGTH: f64 = 0.05;

fn push_apart(pusher: &mut Animal, pushed: &mut Animal) {
    let mut dx = pushed.base.position.x - pusher.base.position.x;
    let mut dz = pushed.base.position.z - pusher.base.position.z;

    let mut spread = abs_max(dx, dz);
    if spread < 0.01 {
        return;
    }

    spread = spread.sqrt();
    dx /= spread;
    dz /= spread;

    let falloff = (1.0 / spread).min(1.0);
    dx *= falloff * MOB_PUSH_STRENGTH;
    dz *= falloff * MOB_PUSH_STRENGTH;

    pusher.base.motion.x -= dx;
    pusher.base.motion.z -= dz;
    pushed.base.motion.x += dx;
    pushed.base.motion.z += dz;
}

impl Entities {
    fn push_neighbours(&mut self, animal: *mut Animal) {
        let reach =
            unsafe { (*animal).base.bounding_box() }.expand(MOB_PUSH_REACH, 0.0, MOB_PUSH_REACH);
        for index in 0..self.mobs.len() {
            let entry = self.mobs[index];
            if entry.animal == animal {
                continue;
            }
            // SAFETY: the entry owns a live allocation while it stays listed.
            let other = unsafe { &mut *entry.animal };
            if other.riding == unsafe { (*animal).base.id }
                || unsafe { (*animal).riding } == other.base.id
            {
                continue;
            }
            if !other.base.bounding_box().intersects(reach) {
                continue;
            }
            // SAFETY: `animal` is a distinct allocation from `entry.animal`.
            push_apart(other, unsafe { &mut *animal });
        }
    }

    pub fn tick_mobs(
        &mut self,
        world_map: &mut World,
        roster: &[*mut shim::player::Player],
        players: Players,
        rand: &mut JavaRandom,
    ) {
        let mut index: usize = 0;
        while index < self.mobs.len() {
            let entry = self.mobs[index];
            let kind = shim::mob::get(entry.type_id);

            kind.tick(entry.animal, world_map, players, rand);
            if shim::physics::touches_block(
                world_map,
                entry.animal().base.bounding_box(),
                block::Block::Cactus,
            ) {
                let _ = kind.hurt(entry.animal, world_map, CACTUS_DAMAGE, None, rand);
            }
            self.push_neighbours(entry.animal);
            {
                let mut context = shim::mob::Tick {
                    entities: &mut *self,
                    world_map: &mut *world_map,
                    roster,
                    players,
                    rand: &mut *rand,
                };
                kind.after_tick(entry.animal, &mut context);
            }

            if entry.animal().drowned {
                let (position, motion) = (entry.animal().base.position, entry.animal().base.motion);
                self.spawn_drowning_bubbles(position, motion, rand);
            }

            while let Some(drops) = kind.take_drops(entry.animal) {
                let position = entry.animal().base.position;
                for _ in 0..drops.count {
                    self.items.push(shim::item_entity::ItemEntity::spawn(
                        position,
                        drops.stack,
                        rand,
                    ));
                }
            }

            if kind.vanishes_on_peaceful
                && world_map.difficulty == shim::world::Difficulty::Peaceful
            {
                self.mobs.remove(index);
                kind.destroy(entry.animal);
                continue;
            }

            if entry.animal().dead {
                if kind.monster && entry.animal().health <= 0 {
                    if let Some(slayer) = entry.animal().killer {
                        if let Some(slain_by) = player_by_id(roster, slayer.player) {
                            slain_by.earn(shim::achievements::Id::KillEnemy);
                        }
                    }
                }
                {
                    let mut context = shim::mob::Tick {
                        entities: &mut *self,
                        world_map: &mut *world_map,
                        roster,
                        players,
                        rand: &mut *rand,
                    };
                    kind.on_death(entry.animal, &mut context);
                }
                self.mobs.remove(index);
                kind.destroy(entry.animal);
                continue;
            }
            index += 1;
        }
    }
}

impl Entities {
    pub fn spawn_slime_landing_particles(
        &mut self,
        slime: shim::slime::Slime,
        rand: &mut JavaRandom,
    ) {
        let size: f32 = slime.size as f32;
        let floor = slime.animal.base.bounding_box().min_y;

        for _ in 0..slime.size as usize * shim::slime::Slime::PARTICLES_PER_SIZE {
            let angle = rand.next_float() * std::f32::consts::PI * 2.0;
            let spread = rand.next_float() * 0.5 + 0.5;
            let dx =
                rosebed_core::math::util::sin(angle) as f64 * size as f64 * 0.5 * spread as f64;
            let dz =
                rosebed_core::math::util::cos(angle) as f64 * size as f64 * 0.5 * spread as f64;

            self.particles.push(shim::particle::Particle::spawn_slime(
                Vec3::new(
                    slime.animal.base.position.x + dx,
                    floor,
                    slime.animal.base.position.z + dz,
                ),
                rand,
            ));
        }
    }
}

fn shove_box(shove: &shim::world::PistonShove) -> Option<Aabb> {
    let stored = shove.state.stored;
    if stored == block::Block::Air || stored == block::Block::PistonMoving {
        return None;
    }
    if !stored.has_collision() {
        return None;
    }

    let bounds = stored.selection_bounds(shove.state.stored_metadata);
    let along = shove.state.offset_at(shove.progress);
    let delta = shove.state.facing.step();
    let shift = [
        along as f64 * delta[0] as f64,
        along as f64 * delta[1] as f64,
        along as f64 * delta[2] as f64,
    ];

    Some(Aabb::new(
        shove.pos.x as f64 + bounds.min[0] as f64 + shift[0],
        shove.pos.y as f64 + bounds.min[1] as f64 + shift[1],
        shove.pos.z as f64 + bounds.min[2] as f64 + shift[2],
        shove.pos.x as f64 + bounds.max[0] as f64 + shift[0],
        shove.pos.y as f64 + bounds.max[1] as f64 + shift[1],
        shove.pos.z as f64 + bounds.max[2] as f64 + shift[2],
    ))
}

impl Entities {
    pub fn apply_piston_shoves(
        &mut self,
        world_map: &mut World,
        roster: &[*mut shim::player::Player],
    ) {
        for index in 0..world_map.piston_shoves.len() {
            let shove = world_map.piston_shoves[index].clone();
            let box_ = match shove_box(&shove) {
                Some(box_) => box_,
                None => continue,
            };
            let push = shove.state.shove_along(shove.amount);

            for player in roster {
                // SAFETY: the roster owns live players for the duration of the call.
                let player = unsafe { &mut **player };
                if !player.base.bounding_box().intersects(box_) {
                    continue;
                }
                player.base.motion = player.base.motion.add(push);
                player.base.r#move(world_map);
                player.base.motion = player.base.motion.sub(push);
            }

            for entry in self.mobs.iter_mut() {
                if !entry.animal().base.bounding_box().intersects(box_) {
                    continue;
                }
                shove_entity(&mut entry.animal_mut().base, world_map, push);
            }
            for dropped in &mut self.items {
                if !dropped.base.bounding_box().intersects(box_) {
                    continue;
                }
                shove_entity(&mut dropped.base, world_map, push);
            }
        }
    }
}

fn shove_entity(base: &mut Entity, world_map: &World, push: Vec3) {
    let kept = base.motion;
    base.motion = push;
    base.r#move(world_map);
    base.motion = kept;
}

// =========================================================================
// PORT-STUB shims
// =========================================================================

pub mod shim {
    //! PORT-STUB: local stand-ins for every rosebed module `Entities.zig`
    //! imports that has not been ported to Rust yet. Each submodule names the
    //! Zig source it was extracted from and models only the surface
    //! `Entities.zig` (plus the ported tests) touches.

    // Shims keep the original's full signature even where a parameter is not
    // used by the stand-in body.
    #![allow(unused_imports, dead_code)]

    pub mod assets {
        //! PORT-STUB: stand-in for `src/assets/`; only the sound keys survive.

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Sound {
            pub key: &'static str,
        }

        impl Sound {
            pub const fn new(key: &'static str) -> Sound {
                Sound { key }
            }
        }

        pub mod sounds {
            use super::Sound;

            pub mod random {
                use super::Sound;
                pub const SPLASH: Sound = Sound::new("random.splash");
                pub const DRR: Sound = Sound::new("random.drr");
                pub const POP: Sound = Sound::new("random.pop");
                pub const EXPLODE: Sound = Sound::new("random.explode");
            }

            pub mod ambient {
                pub mod weather {
                    use super::super::super::Sound;
                    pub const THUNDER: Sound = Sound::new("ambient.weather.thunder");
                }
            }

            pub mod mob {
                pub mod ghast {
                    use super::super::super::Sound;
                    pub const CHARGE: Sound = Sound::new("mob.ghast.charge");
                    pub const FIREBALL: Sound = Sound::new("mob.ghast.fireball");
                }
            }
        }
    }

    pub mod block {
        //! PORT-STUB: minimal stand-in for `src/world/block.zig`.

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct Block(pub u8);

        #[allow(non_upper_case_globals)]
        impl Block {
            pub const Air: Block = Block(0);
            pub const Stone: Block = Block(1);
            pub const Cobblestone: Block = Block(4);
            pub const Planks: Block = Block(5);
            pub const Sand: Block = Block(12);
            pub const Log: Block = Block(17);
            pub const Web: Block = Block(30);
            pub const Wool: Block = Block(35);
            pub const PistonMoving: Block = Block(36);
            pub const Fire: Block = Block(51);
            pub const Rail: Block = Block(66);
            pub const Ladder: Block = Block(65);
            pub const SnowLayer: Block = Block(78);
            pub const Cactus: Block = Block(81);
            pub const Farmland: Block = Block(60);
            pub const SoulSand: Block = Block(88);
            pub const StationaryWater: Block = Block(9);
            pub const PressurePlateStone: Block = Block(70);
        }

        impl Block {
            pub fn is_normal_cube(self) -> bool {
                !matches!(
                    self,
                    Block::Air
                        | Block::Fire
                        | Block::Web
                        | Block::Ladder
                        | Block::SnowLayer
                        | Block::PistonMoving
                        | Block::StationaryWater
                        | Block::Rail
                )
            }

            pub fn is_flammable(self) -> bool {
                matches!(self, Block::Planks | Block::Wool | Block::Log)
            }

            pub fn is_opaque_cube(self) -> bool {
                self.is_normal_cube()
            }

            pub fn is_solid(self) -> bool {
                self.has_collision()
            }

            pub fn has_collision(self) -> bool {
                !matches!(
                    self,
                    Block::Air
                        | Block::Fire
                        | Block::Web
                        | Block::Ladder
                        | Block::PistonMoving
                        | Block::StationaryWater
                        | Block::Rail
                )
            }

            pub fn selection_bounds(self, metadata: u8) -> Bounds {
                match self {
                    Block::PressurePlateStone => plate_bounds(metadata),
                    _ => Bounds {
                        min: [0.0, 0.0, 0.0],
                        max: [1.0, 1.0, 1.0],
                    },
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Bounds {
            pub min: [f32; 3],
            pub max: [f32; 3],
        }

        fn plate_bounds(metadata: u8) -> Bounds {
            let margin: f32 = 1.0 / 16.0;
            let height: f32 = if metadata == 1 {
                1.0 / 32.0
            } else {
                1.0 / 16.0
            };
            Bounds {
                min: [margin, 0.0, margin],
                max: [1.0 - margin, height, 1.0 - margin],
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Side {
            Down,
            Up,
            North,
            South,
            West,
            East,
        }

        impl Side {
            pub fn step(self) -> [i32; 3] {
                match self {
                    Side::Down => [0, -1, 0],
                    Side::Up => [0, 1, 0],
                    Side::North => [0, 0, -1],
                    Side::South => [0, 0, 1],
                    Side::West => [-1, 0, 0],
                    Side::East => [1, 0, 0],
                }
            }
        }

        pub fn repeater_facing(metadata: u8) -> u8 {
            metadata & 3
        }

        pub fn repeater_delay(metadata: u8) -> u8 {
            (metadata & 12) >> 2
        }

        pub const REPEATER_TORCH_OFFSETS: [f32; 4] =
            [-1.0 / 16.0, 1.0 / 16.0, 3.0 / 16.0, 5.0 / 16.0];

        pub fn furnace_facing(metadata: u8) -> Side {
            match metadata {
                2 => Side::North,
                4 => Side::West,
                5 => Side::East,
                _ => Side::South,
            }
        }
    }

    pub mod item {
        //! PORT-STUB: minimal stand-in for `src/world/item.zig` and the
        //! `Id`/`Stack` half of `src/world/block.zig`.

        use super::block::Block;

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Item {
            FishRaw,
            Painting,
            Minecart,
            Arrow,
            Egg,
            Snowball,
            Feather,
            Bone,
            Leather,
            Diamond,
            SlimeBall,
            Stick,
            Gunpowder,
            Coal,
        }

        impl Item {
            /// PORT-STUB: `item.zig`'s texture lookup is not ported.
            pub fn icon_tile(self, _meta: u8) -> Option<u8> {
                None
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Id {
            Block(Block),
            Item(Item),
        }

        impl Id {
            pub fn eql(self, other: Id) -> bool {
                self == other
            }

            pub fn max_stack_size(self) -> u8 {
                match self {
                    Id::Block(_) => 64,
                    Id::Item(id) => match id {
                        Item::Egg | Item::Snowball => 16,
                        _ => 64,
                    },
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Stack {
            pub id: Id,
            pub count: u8,
            pub meta: u16,
        }

        impl Stack {
            pub fn new(id: Id, count: u8) -> Stack {
                Stack { id, count, meta: 0 }
            }

            pub fn max_stack_size(self) -> u8 {
                self.id.max_stack_size()
            }
        }
    }

    pub mod entity {
        //! PORT-STUB: minimal stand-in for `src/game/Entity.zig`.

        use rosebed_core::math::{Aabb, Vec3};

        pub type Id = u32;
        pub const NO_ID: Id = 0;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Remote {
            pub server_x: i32,
            pub server_y: i32,
            pub server_z: i32,
            pub position: Vec3,
            pub yaw: f64,
            pub pitch: f64,
            pub increments: i32,
        }

        impl Remote {
            pub const SCALE: f64 = 32.0;

            pub fn decode(value: i32) -> f64 {
                value as f64 / Self::SCALE
            }

            pub fn at(x: i32, y: i32, z: i32) -> Remote {
                Remote {
                    server_x: x,
                    server_y: y,
                    server_z: z,
                    position: Vec3::new(Self::decode(x), Self::decode(y), Self::decode(z)),
                    yaw: 0.0,
                    pitch: 0.0,
                    increments: 0,
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Moved {
            pub dx: f64,
            pub dy: f64,
            pub dz: f64,
            pub blocked_x: bool,
            pub blocked_y: bool,
            pub blocked_z: bool,
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Entity {
            pub id: Id,
            pub position: Vec3,
            pub prev_position: Vec3,
            pub motion: Vec3,
            pub on_ground: bool,
            pub in_water: bool,
            pub width: f64,
            pub height: f64,
            pub remote: Option<Remote>,
        }

        impl Default for Entity {
            fn default() -> Entity {
                Entity::init(Vec3::ZERO, 0.0, 0.0)
            }
        }

        impl Entity {
            pub const NO_ID: Id = NO_ID;

            pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
                Entity {
                    id: NO_ID,
                    position,
                    prev_position: position,
                    motion: Vec3::ZERO,
                    on_ground: false,
                    in_water: false,
                    width,
                    height,
                    remote: None,
                }
            }

            pub fn bounding_box(&self) -> Aabb {
                let half = self.width / 2.0;
                Aabb::new(
                    self.position.x - half,
                    self.position.y,
                    self.position.z - half,
                    self.position.x + half,
                    self.position.y + self.height,
                    self.position.z + half,
                )
            }

            pub fn dismount_position(mount: &Entity) -> Vec3 {
                Vec3::new(
                    mount.position.x,
                    mount.position.y + mount.height,
                    mount.position.z,
                )
            }

            pub fn begin_tick(&mut self) {
                self.prev_position = self.position;
            }

            /// PORT-STUB: the physics module is not ported; motion is applied
            /// without collision.
            pub fn r#move(&mut self, _world_map: &super::world::World) -> Moved {
                let dx = self.motion.x;
                let dy = self.motion.y;
                let dz = self.motion.z;
                self.position = Vec3::new(
                    self.position.x + dx,
                    self.position.y + dy,
                    self.position.z + dz,
                );
                Moved {
                    dx,
                    dy,
                    dz,
                    blocked_x: false,
                    blocked_y: false,
                    blocked_z: false,
                }
            }
        }
    }

    pub mod animal {
        //! PORT-STUB: minimal stand-in for `src/game/entity/Animal.zig`.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::item::Item;
        use super::mob;
        use super::sheep;
        use super::world::World;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Attacker {
            pub position: Vec3,
            pub player: entity::Id,
            pub mob: entity::Id,
            pub mob_type: Option<mob::Id>,
        }

        impl Default for Attacker {
            fn default() -> Attacker {
                Attacker {
                    position: Vec3::ZERO,
                    player: Entity::NO_ID,
                    mob: Entity::NO_ID,
                    mob_type: None,
                }
            }
        }

        #[derive(Clone, Debug, PartialEq)]
        pub struct PlayerView {
            pub id: entity::Id,
            pub position: Vec3,
            pub eye_height: f64,
            pub alive: bool,
            pub height: f64,
            pub held: Option<Item>,
            pub name: String,
        }

        #[derive(Clone, Copy)]
        pub struct Players<'a> {
            pub views: &'a [PlayerView],
        }

        impl<'a> Players<'a> {
            pub fn of(views: &'a [PlayerView]) -> Players<'a> {
                Players { views }
            }
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Animal {
            pub base: Entity,
            pub max_health: i32,
            pub health: i32,
            pub dead: bool,
            pub riding: entity::Id,
            pub yaw: f32,
            pub prev_yaw: f32,
            pub fire: i32,
            pub drowned: bool,
            pub killer: Option<Attacker>,
            pub can_despawn: bool,
            pub climbs_walls: bool,
            pub air: i32,
            // PORT-STUB: the only Sheep state this ported file touches.
            pub fleece_color: u8,
            pub sheared: bool,
        }

        impl Animal {
            pub const DEATH_TICKS: i32 = 20;

            pub fn spawn_simple(
                position: Vec3,
                width: f64,
                height: f64,
                max_health: i32,
            ) -> Animal {
                Animal {
                    base: Entity::init(position, width, height),
                    max_health,
                    health: max_health,
                    dead: false,
                    riding: Entity::NO_ID,
                    yaw: 0.0,
                    prev_yaw: 0.0,
                    fire: 0,
                    drowned: false,
                    killer: None,
                    can_despawn: true,
                    climbs_walls: false,
                    air: 300,
                    fleece_color: 0,
                    sheared: false,
                }
            }

            pub fn is_alive(&self) -> bool {
                !self.dead && self.health > 0
            }

            /// PORT-STUB: keeps the health bookkeeping and the killer credit
            /// that `Entities.zig` reads; the hurt timers and knockback live in
            /// the full `Animal.zig`.
            pub fn hurt(
                &mut self,
                _world_map: &World,
                amount: i32,
                source: Option<Attacker>,
                _rand: &mut JavaRandom,
            ) -> bool {
                if self.health <= 0 || amount == 0 {
                    return false;
                }
                self.health -= amount;
                if self.health <= 0 {
                    self.health = 0;
                    if source.is_some() {
                        self.killer = source;
                    }
                    self.dead = true;
                }
                true
            }

            /// PORT-STUB: the Sheep body's `shear`, kept on the shared Animal
            /// because the concrete kinds are not ported.
            pub fn shear(&mut self, rand: &mut JavaRandom) -> Option<sheep::Drops> {
                if self.sheared {
                    return None;
                }
                self.sheared = true;
                Some(sheep::Drops {
                    count: sheep::SHEARED_MIN_WOOL + rand.next_int_bound(sheep::WOOL_SPREAD) as u8,
                    color: self.fleece_color,
                })
            }
        }
    }

    pub mod achievements {
        //! PORT-STUB: stand-in for `src/game/achievements.zig`.

        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Id {
            MineWood,
            KillCow,
            KillEnemy,
        }
    }

    pub mod inventory {
        //! PORT-STUB: stand-in for `src/game/Inventory.zig`.

        use super::item::Stack;

        #[derive(Clone, Debug)]
        pub struct Inventory {
            pub slots: [Option<Stack>; 36],
            pub armor: [Option<Stack>; 4],
            pub selected: u8,
        }

        impl Default for Inventory {
            fn default() -> Inventory {
                Inventory {
                    slots: std::array::from_fn(|_| None),
                    armor: std::array::from_fn(|_| None),
                    selected: 0,
                }
            }
        }

        impl Inventory {
            pub const MAX_STACK_SIZE: u8 = 64;
            pub const HOTBAR_SIZE: u8 = 9;
            pub const SIZE: usize = 36;
            pub const ARMOR_SIZE: usize = 4;

            pub fn selected_stack(&self) -> Option<Stack> {
                self.slots[self.selected as usize]
            }

            fn first_empty_slot(&self) -> Option<usize> {
                self.slots.iter().position(|slot| slot.is_none())
            }

            fn matching_slot(&self, id: super::item::Id, meta: u16, limit: u8) -> Option<usize> {
                self.slots.iter().position(|slot| match slot {
                    Some(stack) => stack.id.eql(id) && stack.meta == meta && stack.count < limit,
                    None => false,
                })
            }

            pub fn add_stack(&mut self, stack: Stack) -> u8 {
                let mut remaining = stack.count;
                let limit = stack.id.max_stack_size();

                while remaining > 0 {
                    let slot_index = match self.matching_slot(stack.id, stack.meta, limit) {
                        Some(index) => index,
                        None => match self.first_empty_slot() {
                            Some(index) => index,
                            None => break,
                        },
                    };
                    let existing: u8 = match self.slots[slot_index] {
                        Some(stack) => stack.count,
                        None => 0,
                    };
                    let room = limit - existing;
                    let added = room.min(remaining);
                    self.slots[slot_index] = Some(Stack {
                        id: stack.id,
                        count: existing + added,
                        meta: stack.meta,
                    });
                    remaining -= added;
                }

                remaining
            }
        }
    }

    pub mod player {
        //! PORT-STUB: minimal stand-in for `src/game/Player.zig`.

        use rosebed_core::math::Vec3;

        use super::achievements;
        use super::entity::{self, Entity};
        use super::inventory::Inventory;
        use super::world::World;

        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct Name {
            pub bytes: String,
        }

        impl Name {
            pub fn set(&mut self, value: &str) {
                self.bytes = value.to_string();
            }

            pub fn text(&self) -> &str {
                &self.bytes
            }
        }

        #[derive(Clone, Debug, Default)]
        pub struct Earned {
            ids: Vec<achievements::Id>,
        }

        impl Earned {
            pub fn insert(&mut self, id: achievements::Id) {
                if !self.ids.contains(&id) {
                    self.ids.push(id);
                }
            }

            pub fn contains(&self, id: achievements::Id) -> bool {
                self.ids.contains(&id)
            }

            pub fn count(&self) -> usize {
                self.ids.len()
            }
        }

        #[derive(Clone, Debug)]
        pub struct Player {
            pub base: Entity,
            pub yaw: f32,
            pub pitch: f32,
            pub health: i32,
            pub fire: i32,
            pub hurt_resistance: i32,
            pub last_damage: i32,
            pub inventory: Inventory,
            pub name: Name,
            pub earned: Earned,
        }

        impl Player {
            pub const WIDTH: f64 = 0.6;
            pub const HEIGHT: f64 = 1.8;
            pub const EYE_HEIGHT: f64 = 1.62;

            pub fn spawn(position: Vec3) -> Player {
                Player {
                    base: Entity::init(position, Self::WIDTH, Self::HEIGHT),
                    yaw: 0.0,
                    pitch: 0.0,
                    health: 20,
                    fire: 0,
                    hurt_resistance: 0,
                    last_damage: 0,
                    inventory: Inventory::default(),
                    name: Name::default(),
                    earned: Earned::default(),
                }
            }

            pub fn earn(&mut self, id: achievements::Id) {
                self.earned.insert(id);
            }

            pub fn look_vector(&self) -> [f32; 3] {
                let yaw_rad = self.yaw * std::f32::consts::PI / 180.0;
                let pitch_rad = self.pitch * std::f32::consts::PI / 180.0;
                [
                    -yaw_rad.sin() * pitch_rad.cos(),
                    -pitch_rad.sin(),
                    yaw_rad.cos() * pitch_rad.cos(),
                ]
            }

            pub fn absorbs_hit(&self, amount: i32) -> bool {
                if self.health <= 0 || amount == 0 {
                    return true;
                }
                self.hurt_resistance > 20 / 2 && amount <= self.last_damage
            }

            pub fn hurt(&mut self, world_map: &World, amount: i32) {
                self.damage_from(world_map, amount, None);
            }

            pub fn hurt_by_hostile(
                &mut self,
                world_map: &World,
                amount: i32,
                source: Option<Vec3>,
            ) {
                self.damage_from(
                    world_map,
                    world_map.difficulty.scale_hostile_damage(amount),
                    source,
                );
            }

            /// PORT-STUB: the armour, hurt animation and knockback of
            /// `Player.damageFrom` are not modelled; health and the
            /// invulnerability window are.
            fn damage_from(&mut self, _world_map: &World, amount: i32, _source: Option<Vec3>) {
                if self.health <= 0 || amount == 0 {
                    return;
                }
                self.health -= amount;
                self.hurt_resistance = 20;
                self.last_damage = amount;
            }
        }
    }

    pub mod projectile {
        //! PORT-STUB: the heading helper of `src/game/entity/projectile.zig`.

        use rosebed_core::math::Vec3;
        use rosebed_core::math::util::sqrt_f;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};

        pub const SPREAD_SCALE: f32 = 0.0075;
        pub const DRAG: f32 = 0.99;
        pub const WATER_DRAG: f32 = 0.8;
        pub const GRAVITY: f32 = 0.03;
        pub const ROTATION_SMOOTHING: f32 = 0.2;
        pub const TRAIL_BACK: f32 = 0.25;
        pub const VOID_FLOOR: f64 = -64.0;

        #[derive(Clone, Copy, Debug)]
        pub struct BubbleTrail {
            pub position: Vec3,
            pub drift: Vec3,
        }

        pub fn flat_speed(x: f64, z: f64) -> f64 {
            sqrt_f(x * x + z * z) as f64
        }

        pub fn heading_yaw(x: f64, z: f64) -> f32 {
            (x.atan2(z) * 180.0 / std::f32::consts::PI as f64) as f32
        }

        pub fn heading_pitch(y: f64, flat: f64) -> f32 {
            (y.atan2(flat) * 180.0 / std::f32::consts::PI as f64) as f32
        }

        /// Sets `base.motion` from a heading the way `projectile.setHeading`
        /// does and returns the resulting `(yaw, pitch)`.
        pub fn set_heading(
            base: &mut Entity,
            direction: Vec3,
            speed: f32,
            spread: f32,
            rand: &mut JavaRandom,
        ) -> (f32, f32) {
            let length: f64 = sqrt_f(
                direction.x * direction.x + direction.y * direction.y + direction.z * direction.z,
            ) as f64;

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
            (heading_yaw(x, z), heading_pitch(y, flat_speed(x, z)))
        }
    }

    pub mod raycast {
        //! PORT-STUB: the collision ray of `src/game/raycast.zig`, ported so
        //! the thrown-projectile tests exercise the real `Entities` loops.

        use rosebed_core::math::Vec3;
        use rosebed_core::math::util::floor_double;
        use rosebed_core::world::block_pos::BlockPos;

        use super::block::{Bounds, Side};
        use super::world::World;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Hit {
            pub pos: BlockPos,
            pub face: Side,
            pub distance: f64,
        }

        const MAX_STEPS: u32 = 200;

        const LOW_FACES: [Side; 3] = [Side::West, Side::Down, Side::North];
        const HIGH_FACES: [Side; 3] = [Side::East, Side::Up, Side::South];

        fn bounds_hit(
            bounds: Bounds,
            cell: [i32; 3],
            origin: [f64; 3],
            direction: [f64; 3],
            max_distance: f64,
        ) -> Option<(Side, f64)> {
            let mut entry: f64 = 0.0;
            let mut exit = max_distance;
            let mut entry_face = Side::Down;
            let mut exit_face = Side::Down;
            let mut entered = false;

            for axis in 0..3 {
                let base: f64 = cell[axis] as f64;
                let low = base + bounds.min[axis] as f64;
                let high = base + bounds.max[axis] as f64;

                if direction[axis] == 0.0 {
                    if origin[axis] < low || origin[axis] > high {
                        return None;
                    }
                    continue;
                }

                let to_low = (low - origin[axis]) / direction[axis];
                let to_high = (high - origin[axis]) / direction[axis];
                let near = to_low.min(to_high);
                let far = to_low.max(to_high);

                if near > entry {
                    entry = near;
                    entry_face = if to_low < to_high {
                        LOW_FACES[axis]
                    } else {
                        HIGH_FACES[axis]
                    };
                    entered = true;
                }
                if far < exit {
                    exit = far;
                    exit_face = if to_low < to_high {
                        HIGH_FACES[axis]
                    } else {
                        LOW_FACES[axis]
                    };
                }
            }

            if entry > exit {
                return None;
            }
            Some((if entered { entry_face } else { exit_face }, entry))
        }

        pub fn cast_collision(
            world_map: &World,
            origin: Vec3,
            direction: Vec3,
            max_distance: f64,
        ) -> Option<Hit> {
            let start = [origin.x, origin.y, origin.z];
            let along = [direction.x, direction.y, direction.z];

            let mut cell = [
                floor_double(start[0]),
                floor_double(start[1]),
                floor_double(start[2]),
            ];

            for _ in 0..MAX_STEPS {
                let pos = BlockPos::new(cell[0], cell[1], cell[2]);
                let id = world_map.get_block(pos);
                let metadata = world_map.get_block_metadata(pos);
                if id.has_collision() {
                    if let Some((face, distance)) = bounds_hit(
                        id.selection_bounds(metadata),
                        cell,
                        start,
                        along,
                        max_distance,
                    ) {
                        return Some(Hit {
                            pos,
                            face,
                            distance,
                        });
                    }
                }

                let mut crossed: f64 = f64::INFINITY;
                let mut axis: usize = 3;
                for candidate in 0..3 {
                    if along[candidate] == 0.0 {
                        continue;
                    }
                    let boundary: f64 =
                        (cell[candidate] + if along[candidate] > 0.0 { 1 } else { 0 }) as f64;
                    let distance = (boundary - start[candidate]) / along[candidate];
                    if distance < crossed {
                        crossed = distance;
                        axis = candidate;
                    }
                }

                if axis == 3 || crossed > max_distance {
                    return None;
                }
                cell[axis] += if along[axis] > 0.0 { 1 } else { -1 };
            }

            None
        }
    }

    pub mod world {
        //! PORT-STUB: minimal stand-in for `src/world/World.zig`,
        //! `Chunk.zig`, `testing.zig`, `nbt.zig`, `entity_nbt.zig`,
        //! `redstone.zig` and `piston.zig`.

        use std::collections::HashMap;

        use rosebed_core::math::{Aabb, Vec3};

        pub use rosebed_core::world::block_pos::BlockPos;
        pub use rosebed_core::world::java_random::JavaRandom;
        pub use rosebed_core::world::weather::{FLASH_TICKS, Weather};

        pub use super::block::{Block, Side};
        pub use super::item::{Id, Item, Stack};

        use super::animal::Animal;
        use super::assets;
        use super::entity::{self, Entity};
        use super::mob;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Difficulty {
            Peaceful,
            Easy,
            Normal,
            Hard,
        }

        impl Difficulty {
            pub fn scale_hostile_damage(self, amount: i32) -> i32 {
                match self {
                    Difficulty::Peaceful => 0,
                    Difficulty::Easy => amount / 3 + 1,
                    Difficulty::Normal => amount,
                    Difficulty::Hard => amount * 3 / 2,
                }
            }
        }

        #[derive(Clone)]
        pub struct Chunk {
            pub x: i32,
            pub z: i32,
            blocks: Vec<Block>,
            metadata: Vec<u8>,
            pub modified: bool,
        }

        impl Chunk {
            pub const WIDTH: i32 = 16;
            pub const HEIGHT: i32 = 128;
            pub const VOLUME: usize = (Self::WIDTH * Self::HEIGHT * Self::WIDTH) as usize;

            pub fn new(x: i32, z: i32) -> Chunk {
                Chunk {
                    x,
                    z,
                    blocks: vec![Block::Air; Self::VOLUME],
                    metadata: vec![0; Self::VOLUME],
                    modified: false,
                }
            }

            fn block_index(x: u32, y: u32, z: u32) -> usize {
                ((x << 11) | (z << 7) | y) as usize
            }

            pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
                self.blocks[Self::block_index(x, y, z)]
            }

            pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
                self.blocks[Self::block_index(x, y, z)] = id;
                self.modified = true;
            }

            pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
                self.metadata[Self::block_index(x, y, z)]
            }

            pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
                self.metadata[Self::block_index(x, y, z)] = value & 0x0F;
                self.modified = true;
            }
        }

        #[derive(Clone, Copy)]
        pub struct SoundSink {
            pub context: *mut std::ffi::c_void,
            pub play_sound: fn(*mut std::ffi::c_void, assets::Sound, Vec3, f32, f32),
            pub play_record: fn(*mut std::ffi::c_void, Option<&str>, BlockPos),
        }

        #[derive(Clone, Copy)]
        pub struct Dispensed {
            pub pos: BlockPos,
            pub step: [i32; 2],
            pub stack: Stack,
        }

        #[derive(Clone, Copy)]
        pub struct PrimedTnt {
            pub pos: BlockPos,
            pub fuse: i32,
        }

        pub struct World {
            pub chunks: HashMap<(i32, i32), Chunk>,
            pub pvp: bool,
            pub difficulty: Difficulty,
            pub weather: Weather,
            pub piston_shoves: Vec<PistonShove>,
            pub sound_sink: Option<SoundSink>,
            pub entity_io: Option<EntityIo>,
            pub rand: JavaRandom,
        }

        impl Default for World {
            fn default() -> World {
                World::new()
            }
        }

        impl World {
            pub fn new() -> World {
                World {
                    chunks: HashMap::new(),
                    pvp: true,
                    difficulty: Difficulty::Normal,
                    weather: Weather::default(),
                    piston_shoves: Vec::new(),
                    sound_sink: None,
                    entity_io: None,
                    rand: JavaRandom::new(0),
                }
            }

            pub fn deinit(&mut self) {
                self.chunks.clear();
            }

            pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
                self.chunks.get(&(chunk_x, chunk_z))
            }

            pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
                self.chunks
                    .entry((chunk_x, chunk_z))
                    .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
            }

            pub fn get_block(&self, pos: BlockPos) -> Block {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return Block::Air;
                }
                let chunk = match self.get_chunk(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                ) {
                    Some(chunk) => chunk,
                    None => return Block::Air,
                };
                chunk.get_block(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                )
            }

            pub fn set_block(&mut self, pos: BlockPos, id: Block) {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return;
                }
                let chunk = match self.chunks.get_mut(&(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                )) {
                    Some(chunk) => chunk,
                    None => return,
                };
                chunk.set_block(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                    id,
                );
            }

            pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
                self.set_block(pos, id);
            }

            pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
                if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                    return 0;
                }
                let chunk = match self.get_chunk(
                    pos.x.div_euclid(Chunk::WIDTH),
                    pos.z.div_euclid(Chunk::WIDTH),
                ) {
                    Some(chunk) => chunk,
                    None => return 0,
                };
                chunk.get_block_metadata(
                    pos.x.rem_euclid(Chunk::WIDTH) as u32,
                    pos.y as u32,
                    pos.z.rem_euclid(Chunk::WIDTH) as u32,
                )
            }

            pub fn play_sound_effect(
                &self,
                at: Vec3,
                sound: assets::Sound,
                volume: f32,
                pitch: f32,
            ) {
                let sink = match self.sound_sink {
                    Some(sink) => sink,
                    None => return,
                };
                (sink.play_sound)(sink.context, sound, at, volume, pitch);
            }

            pub fn play_record(&self, name: Option<&str>, pos: BlockPos) {
                let sink = match self.sound_sink {
                    Some(sink) => sink,
                    None => return,
                };
                (sink.play_record)(sink.context, name, pos);
            }

            /// PORT-STUB: chunk persistence is not modelled; kept so the
            /// entity-io call sites keep their shape.
            pub fn save_loaded_chunks(&mut self) {}

            pub fn get_or_generate_chunk(
                &mut self,
                _generator: &mut TerrainGenerator,
                x: i32,
                z: i32,
            ) -> &mut Chunk {
                self.create_chunk(x, z)
            }
        }

        pub struct TerrainGenerator;

        impl TerrainGenerator {
            pub fn init(_seed: i64) -> TerrainGenerator {
                TerrainGenerator
            }

            pub fn deinit(&mut self) {}
        }

        #[derive(Clone, Copy)]
        pub struct EntityIo {
            pub context: *mut super::super::Entities,
            pub collect: fn(*mut super::super::Entities, i32, i32, &mut Vec<nbt::Tag>),
            pub restore: fn(*mut super::super::Entities, nbt::Compound),
        }

        pub mod nbt {
            //! PORT-STUB: the `Tag`/`Compound` shapes of `src/world/nbt.zig`,
            //! reduced to what entity io needs.

            #[derive(Clone, Debug, Default)]
            pub struct Compound {
                pub mob_type: Option<super::super::mob::Id>,
            }

            #[derive(Clone, Debug, Default)]
            pub struct Tag {
                pub compound: Compound,
            }

            pub fn deinit(_tag: &mut Tag) {}
        }

        pub mod entity_nbt {
            //! PORT-STUB: the record shapes of `src/world/entity_nbt.zig`,
            //! collapsed to one opaque record type.

            use super::super::animal::Animal;
            use super::super::mob;
            use super::nbt;

            #[derive(Clone, Copy, Debug, Default)]
            pub struct Record;

            pub fn store_item(_record: Record) -> nbt::Tag {
                nbt::Tag::default()
            }

            pub fn store_arrow(_record: Record) -> nbt::Tag {
                nbt::Tag::default()
            }

            pub fn store_painting(_record: Record) -> nbt::Tag {
                nbt::Tag::default()
            }

            pub fn store_boat(_record: Record) -> nbt::Tag {
                nbt::Tag::default()
            }

            pub fn store_minecart(_record: Record) -> nbt::Tag {
                nbt::Tag::default()
            }

            pub fn load_item(_entity: &nbt::Compound) -> Option<Record> {
                None
            }

            pub fn load_arrow(_entity: &nbt::Compound) -> Option<Record> {
                None
            }

            pub fn load_painting(_entity: &nbt::Compound) -> Option<Record> {
                None
            }

            pub fn load_boat(_entity: &nbt::Compound) -> Option<Record> {
                None
            }

            pub fn load_minecart(_entity: &nbt::Compound) -> Option<Record> {
                None
            }

            pub fn store_cow(_animal: &Animal) -> nbt::Tag {
                nbt::Tag {
                    compound: nbt::Compound {
                        mob_type: Some(mob::COW),
                    },
                }
            }
        }

        pub mod redstone {
            //! PORT-STUB: `src/world/redstone.zig`'s minecart hook.

            use rosebed_core::math::Aabb;

            pub fn on_minecart_over_rail(_world_map: &mut super::World, _box: Aabb) {}
        }

        pub mod piston {
            //! PORT-STUB: `Moving` from `src/world/piston.zig`.

            use rosebed_core::math::Vec3;

            use super::super::block::Block;
            use super::Side;

            #[derive(Clone, Copy, Debug, PartialEq)]
            pub struct Moving {
                pub stored: Block,
                pub stored_metadata: u8,
                pub facing: Side,
                pub extending: bool,
                pub progress: f32,
                pub prev_progress: f32,
            }

            impl Moving {
                pub fn offset_at(self, progress: f32) -> f32 {
                    if self.extending {
                        progress - 1.0
                    } else {
                        1.0 - progress
                    }
                }

                pub fn shove_along(self, amount: f32) -> Vec3 {
                    let delta = self.facing.step();
                    Vec3::new(
                        amount as f64 * delta[0] as f64,
                        amount as f64 * delta[1] as f64,
                        amount as f64 * delta[2] as f64,
                    )
                }
            }
        }

        #[derive(Clone, Copy)]
        pub struct PistonShove {
            pub pos: BlockPos,
            pub state: piston::Moving,
            pub progress: f32,
            pub amount: f32,
        }

        pub mod testing {
            //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

            use super::super::block::Block;
            use super::{Chunk, World};

            pub fn flat_world(floor_height: u32) -> World {
                let mut w = World::new();
                let chunk = w.create_chunk(0, 0);
                for x in 0..Chunk::WIDTH {
                    for z in 0..Chunk::WIDTH {
                        let mut y: i32 = 0;
                        while y < floor_height as i32 {
                            chunk.set_block(x as u32, y as u32, z as u32, Block::Stone);
                            y += 1;
                        }
                    }
                }
                w
            }
        }
    }

    pub mod physics {
        //! PORT-STUB: the block-contact query of `src/game/physics.zig`.

        use rosebed_core::math::Aabb;
        use rosebed_core::math::util::floor_double;
        use rosebed_core::world::block_pos::BlockPos;

        use super::block::Block;
        use super::world::World;

        pub fn touches_block(world_map: &World, box_: Aabb, id: Block) -> bool {
            let min_x = floor_double(box_.min_x);
            let max_x = floor_double(box_.max_x);
            let min_y = floor_double(box_.min_y);
            let max_y = floor_double(box_.max_y);
            let min_z = floor_double(box_.min_z);
            let max_z = floor_double(box_.max_z);

            for x in min_x..=max_x {
                for y in min_y..=max_y {
                    for z in min_z..=max_z {
                        if world_map.get_block(BlockPos::new(x, y, z)) == id {
                            return true;
                        }
                    }
                }
            }
            false
        }
    }

    pub mod explosion {
        //! PORT-STUB: `src/game/explosion.zig` is not modelled. The Entity
        //! lists the blast would have filled are left untouched.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::super::Entities;
        use super::player::Player;
        use super::world::World;

        #[allow(clippy::too_many_arguments)]
        pub fn detonate(
            _entities: &mut Entities,
            _world_map: &mut World,
            _roster: &[*mut Player],
            _at: Vec3,
            _size: f32,
            _flaming: bool,
            _rand: &mut JavaRandom,
        ) {
        }
    }

    pub mod mob {
        //! PORT-STUB: the registry of `src/game/mob.zig`. The vanilla types
        //! keep their ids and function-pointer table; their bodies are the
        //! shared [`super::animal::Animal`] shim.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::animal::{Animal, Attacker, Players};
        use super::entity::{self, Entity};
        use super::item::Stack;
        use super::player::Player;
        use super::world::{World, nbt};

        use super::super::{Entities, player_by_id};

        pub type Id = u16;
        pub const CAPACITY: usize = 64;

        pub const PIG: Id = 0;
        pub const SHEEP: Id = 1;
        pub const COW: Id = 2;
        pub const CHICKEN: Id = 3;
        pub const SLIME: Id = 4;
        pub const WOLF: Id = 5;
        pub const GHAST: Id = 6;
        pub const CREEPER: Id = 7;
        pub const SKELETON: Id = 8;
        pub const SPIDER: Id = 9;
        pub const ZOMBIE: Id = 10;
        pub const PIG_ZOMBIE: Id = 11;
        pub const SQUID: Id = 12;
        pub const GIANT: Id = 13;
        pub const VANILLA_COUNT: usize = 14;

        #[derive(Clone, Copy, Debug)]
        pub struct Drops {
            pub count: u8,
            pub stack: Stack,
        }

        pub struct Tick<'a> {
            pub entities: &'a mut Entities,
            pub world_map: &'a mut World,
            pub roster: &'a [*mut Player],
            pub players: Players<'a>,
            pub rand: &'a mut JavaRandom,
        }

        impl Tick<'_> {
            pub fn player_by_id(&mut self, id: entity::Id) -> Option<&mut Player> {
                player_by_id(self.roster, id)
            }
        }

        pub type SpawnFn = fn(Vec3, &mut JavaRandom) -> *mut Animal;
        pub type TickFn = fn(*mut Animal, &mut World, Players, &mut JavaRandom);
        pub type TakeDropsFn = fn(*mut Animal) -> Option<Drops>;
        pub type StoreFn = fn(*mut Animal) -> nbt::Tag;
        pub type LoadFn = fn(&nbt::Compound) -> Option<*mut Animal>;
        pub type DestroyFn = fn(*mut Animal);
        pub type HurtFn = fn(*mut Animal, &World, i32, Option<Attacker>, &mut JavaRandom) -> bool;
        pub type AfterTickFn = fn(*mut Animal, &mut Tick<'_>);
        pub type OnDeathFn = fn(*mut Animal, &mut Tick<'_>);

        #[derive(Clone, Copy)]
        pub struct Type {
            pub name: &'static str,
            pub wire_id: Option<u8>,
            pub monster: bool,
            pub vanishes_on_peaceful: bool,
            pub spawn: SpawnFn,
            pub tick: TickFn,
            pub take_drops: TakeDropsFn,
            pub store: StoreFn,
            pub load: LoadFn,
            pub destroy: DestroyFn,
            pub hurt: HurtFn,
            pub after_tick: AfterTickFn,
            pub on_death: OnDeathFn,
        }

        impl Type {
            pub fn new(name: &'static str, spawn: SpawnFn) -> Type {
                Type {
                    name,
                    wire_id: None,
                    monster: false,
                    vanishes_on_peaceful: false,
                    spawn,
                    tick: ignore_tick,
                    take_drops: no_drops,
                    store: store_default,
                    load: load_default,
                    destroy: destroy_default,
                    hurt: hurt_default,
                    after_tick: ignore_tick_context,
                    on_death: ignore_tick_context,
                }
            }

            pub fn spawn(&self, position: Vec3, rand: &mut JavaRandom) -> *mut Animal {
                (self.spawn)(position, rand)
            }

            pub fn tick(
                &self,
                animal: *mut Animal,
                world_map: &mut World,
                players: Players,
                rand: &mut JavaRandom,
            ) {
                (self.tick)(animal, world_map, players, rand)
            }

            pub fn take_drops(&self, animal: *mut Animal) -> Option<Drops> {
                (self.take_drops)(animal)
            }

            pub fn store(&self, animal: *mut Animal) -> nbt::Tag {
                (self.store)(animal)
            }

            pub fn load(&self, entity: &nbt::Compound) -> Option<*mut Animal> {
                (self.load)(entity)
            }

            pub fn destroy(&self, animal: *mut Animal) {
                (self.destroy)(animal)
            }

            pub fn hurt(
                &self,
                animal: *mut Animal,
                world_map: &World,
                amount: i32,
                source: Option<Attacker>,
                rand: &mut JavaRandom,
            ) -> bool {
                (self.hurt)(animal, world_map, amount, source, rand)
            }

            pub fn after_tick(&self, animal: *mut Animal, context: &mut Tick<'_>) {
                (self.after_tick)(animal, context)
            }

            pub fn on_death(&self, animal: *mut Animal, context: &mut Tick<'_>) {
                (self.on_death)(animal, context)
            }
        }

        fn ignore_tick(
            _animal: *mut Animal,
            _world_map: &mut World,
            _players: Players,
            _rand: &mut JavaRandom,
        ) {
        }

        fn ignore_tick_context(_animal: *mut Animal, _context: &mut Tick<'_>) {}

        fn no_drops(_animal: *mut Animal) -> Option<Drops> {
            None
        }

        fn store_default(_animal: *mut Animal) -> nbt::Tag {
            nbt::Tag::default()
        }

        fn load_default(_entity: &nbt::Compound) -> Option<*mut Animal> {
            None
        }

        macro_rules! store_load {
            ($store:ident, $load:ident, $id:expr) => {
                fn $store(_animal: *mut Animal) -> nbt::Tag {
                    nbt::Tag {
                        compound: nbt::Compound {
                            mob_type: Some($id),
                        },
                    }
                }

                fn $load(entity: &nbt::Compound) -> Option<*mut Animal> {
                    if entity.mob_type != Some($id) {
                        return None;
                    }
                    Some(Box::into_raw(Box::new(Animal::spawn_simple(
                        Vec3::ZERO,
                        0.6,
                        1.8,
                        10,
                    ))))
                }
            };
        }

        store_load!(store_pig, load_pig, PIG);
        store_load!(store_sheep, load_sheep, SHEEP);
        store_load!(store_cow, load_cow, COW);
        store_load!(store_chicken, load_chicken, CHICKEN);
        store_load!(store_slime, load_slime, SLIME);
        store_load!(store_wolf, load_wolf, WOLF);
        store_load!(store_ghast, load_ghast, GHAST);
        store_load!(store_creeper, load_creeper, CREEPER);
        store_load!(store_skeleton, load_skeleton, SKELETON);
        store_load!(store_spider, load_spider, SPIDER);
        store_load!(store_zombie, load_zombie, ZOMBIE);
        store_load!(store_pig_zombie, load_pig_zombie, PIG_ZOMBIE);
        store_load!(store_squid, load_squid, SQUID);
        store_load!(store_giant, load_giant, GIANT);

        fn destroy_default(animal: *mut Animal) {
            // SAFETY: every registered body is a `Box<Animal>` handed out by spawn.
            unsafe {
                drop(Box::from_raw(animal));
            }
        }

        fn hurt_default(
            animal: *mut Animal,
            world_map: &World,
            amount: i32,
            source: Option<Attacker>,
            rand: &mut JavaRandom,
        ) -> bool {
            // SAFETY: the registry only holds live animals.
            unsafe { (*animal).hurt(world_map, amount, source, rand) }
        }

        fn spawn_animal(position: Vec3, width: f64, height: f64, max_health: i32) -> *mut Animal {
            Box::into_raw(Box::new(Animal::spawn_simple(
                position, width, height, max_health,
            )))
        }

        fn spawn_pig(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.9, 0.9, 10)
        }

        fn random_fleece_color(rand: &mut JavaRandom) -> u8 {
            let roll = rand.next_int_bound(100);
            if roll < 5 {
                return 15;
            }
            if roll < 10 {
                return 7;
            }
            if roll < 15 {
                return 8;
            }
            if roll < 18 {
                return 12;
            }
            if rand.next_int_bound(500) == 0 { 6 } else { 0 }
        }

        fn spawn_sheep(position: Vec3, rand: &mut JavaRandom) -> *mut Animal {
            let mut animal = Animal::spawn_simple(position, 0.9, 1.3, 10);
            animal.fleece_color = random_fleece_color(rand);
            Box::into_raw(Box::new(animal))
        }

        fn spawn_cow(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.9, 1.3, 10)
        }

        fn spawn_chicken(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.3, 0.4, 4)
        }

        fn spawn_slime(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.6, 0.6, 1)
        }

        fn spawn_wolf(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.8, 0.8, 8)
        }

        fn spawn_ghast(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 4.0, 4.0, 10)
        }

        fn spawn_creeper(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.6, 1.8, 20)
        }

        fn spawn_skeleton(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.6, 1.8, 20)
        }

        fn spawn_spider(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 1.4, 0.9, 20)
        }

        fn spawn_zombie(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.6, 1.8, 20)
        }

        fn spawn_pig_zombie(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.6, 1.8, 20)
        }

        fn spawn_squid(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 0.95, 0.95, 10)
        }

        fn spawn_giant(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, 3.6, 10.8, 100)
        }

        fn vanilla() -> Vec<Type> {
            macro_rules! typed {
                ($name:expr, $spawn:ident, $wire:expr, $store:ident, $load:ident) => {{
                    let mut entry = Type::new($name, $spawn);
                    entry.wire_id = Some($wire);
                    entry.store = $store;
                    entry.load = $load;
                    entry
                }};
            }
            let pig = typed!("Pig", spawn_pig, 90, store_pig, load_pig);
            let sheep = typed!("Sheep", spawn_sheep, 91, store_sheep, load_sheep);
            let cow = typed!("Cow", spawn_cow, 92, store_cow, load_cow);
            let chicken = typed!("Chicken", spawn_chicken, 93, store_chicken, load_chicken);
            let mut slime = typed!("Slime", spawn_slime, 55, store_slime, load_slime);
            slime.monster = true;
            let wolf = typed!("Wolf", spawn_wolf, 95, store_wolf, load_wolf);
            let mut ghast = typed!("Ghast", spawn_ghast, 56, store_ghast, load_ghast);
            ghast.monster = true;
            let mut creeper = typed!("Creeper", spawn_creeper, 50, store_creeper, load_creeper);
            creeper.monster = true;
            let mut skeleton = typed!(
                "Skeleton",
                spawn_skeleton,
                51,
                store_skeleton,
                load_skeleton
            );
            skeleton.monster = true;
            let mut spider = typed!("Spider", spawn_spider, 52, store_spider, load_spider);
            spider.monster = true;
            let mut zombie = typed!("Zombie", spawn_zombie, 54, store_zombie, load_zombie);
            zombie.monster = true;
            let mut pig_zombie = typed!(
                "PigZombie",
                spawn_pig_zombie,
                57,
                store_pig_zombie,
                load_pig_zombie
            );
            pig_zombie.monster = true;
            let squid = typed!("Squid", spawn_squid, 94, store_squid, load_squid);
            let mut giant = typed!("Giant", spawn_giant, 53, store_giant, load_giant);
            giant.monster = true;
            vec![
                pig, sheep, cow, chicken, slime, wolf, ghast, creeper, skeleton, spider, zombie,
                pig_zombie, squid, giant,
            ]
        }

        std::thread_local! {
            static TYPES: std::cell::RefCell<Vec<Type>> = std::cell::RefCell::new(vanilla());
        }

        /// PORT-STUB deviation: Zig hands out `*const Type`; Rust hands out
        /// the `Copy` value because the registry lives in a `RefCell`.
        pub fn get(id: Id) -> Type {
            TYPES.with(|types| types.borrow()[id as usize])
        }

        pub fn registered() -> Id {
            TYPES.with(|types| types.borrow().len() as Id)
        }

        pub fn register(entry: Type) -> Id {
            TYPES.with(|types| {
                let mut types = types.borrow_mut();
                types.push(entry);
                (types.len() - 1) as Id
            })
        }

        pub fn reset() {
            TYPES.with(|types| {
                let mut types = types.borrow_mut();
                types.truncate(VANILLA_COUNT);
            });
        }
    }

    pub mod falling_block {
        //! PORT-STUB: `src/game/entity/FallingBlock.zig`.

        use rosebed_core::math::Vec3;

        use super::block::Block;
        use super::entity::{self, Entity};
        use super::world::World;

        #[derive(Clone, Copy, Debug)]
        pub struct FallingBlock {
            pub base: Entity,
            pub block_id: Block,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Outcome {
            Falling,
            Landed,
        }

        impl FallingBlock {
            pub fn spawn(position: Vec3, block_id: Block) -> FallingBlock {
                FallingBlock {
                    base: Entity::init(position, 0.98, 0.98),
                    block_id,
                }
            }

            pub fn tick(&mut self, _world_map: &World) -> Outcome {
                Outcome::Landed
            }
        }
    }

    pub mod primed_tnt {
        //! PORT-STUB: `src/game/entity/PrimedTnt.zig`.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::block_pos::BlockPos;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::world::World;

        #[derive(Clone, Copy, Debug)]
        pub struct PrimedTnt {
            pub base: Entity,
            pub fuse: i32,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Outcome {
            Burning,
            Exploded,
        }

        impl PrimedTnt {
            pub const EXPLOSION_SIZE: f32 = 4.0;
            pub const EXPLOSION_IS_FLAMING: bool = false;

            pub fn spawn_in_block(pos: BlockPos, fuse: i32, _rand: &mut JavaRandom) -> PrimedTnt {
                PrimedTnt {
                    base: Entity::init(
                        Vec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5),
                        0.98,
                        0.98,
                    ),
                    fuse,
                }
            }

            pub fn tick(&mut self, _world_map: &World) -> Outcome {
                if self.fuse > 0 {
                    self.fuse -= 1;
                    Outcome::Burning
                } else {
                    Outcome::Exploded
                }
            }

            pub fn blast_position(&self) -> Vec3 {
                self.base.position
            }

            pub fn smoke_position(&self) -> Vec3 {
                Vec3::new(
                    self.base.position.x,
                    self.base.position.y + 0.5,
                    self.base.position.z,
                )
            }
        }
    }

    pub mod pickup_fx {
        //! PORT-STUB: `src/game/entity/PickupFx.zig`; the swallow animation is
        //! not modelled, only its lifetime.

        use super::item_entity::ItemEntity;

        #[derive(Clone, Debug)]
        pub struct PickupFx {
            pub item: ItemEntity,
            pub age: u8,
        }

        impl PickupFx {
            pub const DURATION: u8 = 3;

            pub fn spawn(item: ItemEntity) -> PickupFx {
                let mut frozen = item;
                frozen.base.prev_position = frozen.base.position;
                PickupFx {
                    item: frozen,
                    age: 0,
                }
            }

            pub fn tick(&mut self) {
                self.age += 1;
            }

            pub fn is_expired(&self) -> bool {
                self.age >= Self::DURATION
            }
        }
    }

    pub mod item_entity {
        //! PORT-STUB: `src/game/entity/ItemEntity.zig`; the item tick keeps
        //! gravity and the pickup delay, not the full fire/lava handling.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::item::Stack;
        use super::world::World;

        #[derive(Clone, Debug)]
        pub struct ItemEntity {
            pub base: Entity,
            pub stack: Stack,
            pub age: u32,
            pub health: i32,
            pub fire: i32,
            pub pickup_delay: u16,
            pub hover: f32,
        }

        impl Default for ItemEntity {
            fn default() -> ItemEntity {
                ItemEntity {
                    base: Entity::default(),
                    stack: Stack::new(super::item::Id::Block(super::block::Block::Stone), 1),
                    age: 0,
                    health: Self::MAX_HEALTH,
                    fire: 0,
                    pickup_delay: 10,
                    hover: 0.0,
                }
            }
        }

        impl ItemEntity {
            pub const WIDTH: f64 = 0.25;
            pub const HEIGHT: f64 = 0.25;
            pub const MAX_HEALTH: i32 = 5;
            pub const PICKUP_VOLUME: f32 = 0.2;
            const DESPAWN_AGE: u32 = 6000;

            pub fn spawn(position: Vec3, stack: Stack, rand: &mut JavaRandom) -> ItemEntity {
                let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
                base.motion = Vec3::new(
                    rand.next_float() as f64 * 0.2 - 0.1,
                    0.2,
                    rand.next_float() as f64 * 0.2 - 0.1,
                );
                ItemEntity {
                    base,
                    stack,
                    age: 0,
                    health: Self::MAX_HEALTH,
                    fire: 0,
                    pickup_delay: 10,
                    hover: (rand.next_double() * std::f64::consts::PI * 2.0) as f32,
                }
            }

            pub fn tick(&mut self, world_map: &World, _rand: &mut JavaRandom) {
                self.base.begin_tick();
                if self.pickup_delay > 0 {
                    self.pickup_delay -= 1;
                }

                self.base.motion.y -= 0.04;
                self.base.r#move(world_map);
                self.base.motion.x *= 0.98;
                self.base.motion.z *= 0.98;
                self.base.motion.y *= 0.98;
                if self.base.on_ground {
                    self.base.motion.y *= -0.5;
                }

                self.age += 1;
            }

            pub fn is_expired(&self) -> bool {
                self.age >= Self::DESPAWN_AGE
            }

            pub fn is_destroyed(&self) -> bool {
                self.health <= 0
            }

            pub fn can_pick_up(&self) -> bool {
                self.pickup_delay == 0
            }

            pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
                ((rand.next_float() - rand.next_float()) * 0.7 + 1.0) * 2.0
            }

            pub fn to_record(&self) -> super::world::entity_nbt::Record {
                Default::default()
            }

            pub fn from_record(_record: super::world::entity_nbt::Record) -> ItemEntity {
                ItemEntity::default()
            }
        }
    }

    pub mod sheep {
        //! PORT-STUB: the `Drops` shape of `src/game/entity/Sheep.zig`.

        use super::block::Block;
        use super::item::{Id, Stack};

        pub const SHEARED_MIN_WOOL: u8 = 2;
        pub const WOOL_SPREAD: i32 = 3;
        pub const MAX_HEALTH: i32 = 10;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Drops {
            pub count: u8,
            pub color: u8,
        }

        impl Drops {
            pub fn stack(self) -> Stack {
                Stack {
                    id: Id::Block(Block::Wool),
                    count: 1,
                    meta: self.color as u16,
                }
            }
        }
    }

    pub mod slime {
        //! PORT-STUB: `src/game/entity/Slime.zig`, reduced to size and the
        //! landing-particle constants.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::animal::Animal;

        #[derive(Clone, Copy, Debug)]
        pub struct Slime {
            pub animal: Animal,
            pub size: u8,
        }

        impl Slime {
            pub const SPLIT_COUNT: usize = 4;
            pub const PARTICLES_PER_SIZE: usize = 8;

            pub fn spawn(position: Vec3, _rand: &mut JavaRandom) -> Slime {
                Slime {
                    animal: Animal::spawn_simple(position, 0.6, 0.6, 1),
                    size: 1,
                }
            }

            pub fn set_size(&mut self, size: u8) {
                self.size = size;
                self.animal.base.width = 0.6 * size as f64;
                self.animal.base.height = 0.6 * size as f64;
                self.animal.max_health = size as i32 * size as i32;
                self.animal.health = self.animal.max_health;
            }
        }
    }

    pub mod skeleton {
        //! PORT-STUB: the `Shot` shape and constants of
        //! `src/game/entity/Skeleton.zig`.

        use rosebed_core::math::Vec3;

        use super::entity::{self, Entity};

        pub const ARROW_SPEED: f32 = 0.6;
        pub const ARROW_SPREAD: f32 = 12.0;
        pub const ARROW_LIFT: f64 = 1.4;
        pub const MAX_HEALTH: i32 = 20;

        #[derive(Clone, Copy, Debug)]
        pub struct Shot {
            pub owner: entity::Id,
            pub from: Vec3,
            pub toward: Vec3,
        }
    }

    pub mod ghast {
        //! PORT-STUB: the `Shot` shape and constants of
        //! `src/game/entity/Ghast.zig`.

        use rosebed_core::math::Vec3;

        pub const RELOAD_AT: i32 = -40;

        #[derive(Clone, Copy, Debug)]
        pub struct Shot {
            pub from: Vec3,
            pub toward: Vec3,
        }
    }

    pub mod wolf {
        //! PORT-STUB: the `Quarry` shape and pack-alert hooks of
        //! `src/game/entity/Wolf.zig`; the pack behaviour itself is not
        //! modelled.

        use super::super::Entities;
        use super::animal::{Animal, Attacker};
        use super::entity::{self, Entity};
        use super::mob;
        use super::player::Player;

        #[derive(Clone, Copy, Debug)]
        pub enum Quarry {
            Player(entity::Id),
            Mob {
                type_id: mob::Id,
                animal: *mut Animal,
            },
        }

        pub struct Wolf;

        impl Wolf {
            pub const TREAT_PARTICLES: usize = 7;
            pub const BITE_DAMAGE: i32 = 2;
            pub const TAMED_HEALTH: i32 = 20;

            pub fn alert_owned(
                _entities: &mut Entities,
                _owner: Attacker,
                _quarry: Quarry,
                _pvp: bool,
                _skip_sitting: bool,
            ) {
            }

            pub fn defend_owner(
                entities: &mut Entities,
                victim: &Player,
                attacker: Quarry,
                pvp: bool,
            ) {
                let owner = Attacker {
                    position: victim.base.position,
                    player: victim.base.id,
                    ..Attacker::default()
                };
                Wolf::alert_owned(entities, owner, attacker, pvp, false);
            }
        }
    }

    pub mod particle {
        //! PORT-STUB: `src/game/entity/Particle.zig`. The spawn functions match
        //! the original's random draw order exactly (the ported tests pin it);
        //! the tick is reduced to motion integration.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::item::Item;
        use super::world::World;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind {
            Digging,
            Smoke,
            Splash,
            Lava,
            Flame,
            Bubble,
            Reddust,
            Slime,
            Heart,
            Portal,
            Explode,
            Note,
            Rain,
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Particle {
            pub base: Entity,
            pub kind: Kind,
            pub age: i32,
            pub max_age: i32,
            pub scale: f32,
            pub jitter_u: f32,
            pub jitter_v: f32,
            pub tile: u8,
            pub color: [f32; 3],
            pub tint: [u8; 3],
            pub origin: Vec3,
        }

        pub const SIZE: f64 = 0.2;
        pub const GRAVITY: f64 = 0.04;
        pub const DRAG: f64 = 0.98;
        pub const GROUND_FRICTION: f64 = 0.7;
        pub const DIGGING_SHADE: f32 = 0.6;
        pub const SMOKE_LIFT: f64 = 0.004;
        pub const SMOKE_DRAG: f64 = 0.96;
        pub const LAVA_GRAVITY: f64 = 0.03;
        pub const LAVA_DRAG: f64 = 0.999;
        pub const LAVA_TILE: u8 = 49;
        pub const FLAME_TILE: u8 = 48;
        pub const FLAME_DRAG: f64 = 0.96;
        pub const FLAME_DRIFT: f64 = 0.01;
        pub const BUBBLE_TILE: u8 = 32;
        pub const BUBBLE_SIZE: f64 = 0.02;
        pub const BUBBLE_LIFT: f64 = 0.002;
        pub const BUBBLE_DRAG: f64 = 0.85;
        pub const REDDUST_DRAG: f64 = 0.96;
        pub const REDDUST_LAUNCH: f64 = 0.1;
        pub const SLIME_TILE: u8 = 1 * 16 + 14;
        pub const HEART_TILE: u8 = 5 * 16 + 0;
        pub const HEART_DRAG: f64 = 0.86;
        pub const HEART_SCALE: f32 = 2.0;
        pub const HEART_LIFT: f64 = 0.1;
        pub const HEART_AGE: i32 = 16;
        pub const PORTAL_MIN_AGE: i32 = 40;
        pub const PORTAL_AGE_SPREAD: i32 = 10;
        pub const PORTAL_TILES: i32 = 8;
        pub const LARGE_SMOKE_SCALE: f32 = 2.5;

        fn spawn_base(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
            let mut base = Entity::init(position, SIZE, SIZE);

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
            base.motion = motion;

            let jitter_u = rand.next_float() * 3.0;
            let jitter_v = rand.next_float() * 3.0;
            let spread = rand.next_float();

            Particle {
                base,
                kind: Kind::Digging,
                age: 0,
                max_age: (4.0 / (rand.next_float() * 0.9 + 0.1)) as i32,
                scale: (spread * 0.5 + 0.5) * 2.0,
                jitter_u,
                jitter_v,
                tile: 0,
                color: [1.0, 1.0, 1.0],
                tint: [255, 255, 255],
                origin: Vec3::ZERO,
            }
        }

        impl Particle {
            pub fn spawn(position: Vec3, drift: Vec3, tile: u8, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, drift, rand);
                particle.scale /= 2.0;
                particle.tile = tile;
                particle.color = [DIGGING_SHADE, DIGGING_SHADE, DIGGING_SHADE];
                particle
            }

            pub fn spawn_smoke(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
                Self::spawn_smoke_scaled(position, drift, rand, 1.0)
            }

            pub fn spawn_large_smoke(
                position: Vec3,
                drift: Vec3,
                rand: &mut JavaRandom,
            ) -> Particle {
                Self::spawn_smoke_scaled(position, drift, rand, LARGE_SMOKE_SCALE)
            }

            fn spawn_smoke_scaled(
                position: Vec3,
                drift: Vec3,
                rand: &mut JavaRandom,
                scale: f32,
            ) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Smoke;
                particle.base.motion = Vec3::new(
                    particle.base.motion.x * 0.1 + drift.x,
                    particle.base.motion.y * 0.1 + drift.y,
                    particle.base.motion.z * 0.1 + drift.z,
                );
                let shade = rand.next_float() * 0.3;
                particle.color = [shade, shade, shade];
                particle.scale *= 12.0 / 16.0;
                particle.scale *= scale;

                let base_age: i32 = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
                particle.max_age = (base_age as f32 * scale) as i32;

                particle.tile = 7;
                particle
            }

            pub fn spawn_splash(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Splash;
                particle.base.motion.x *= 0.3;
                particle.base.motion.y = rand.next_float() as f64 * 0.2 + 0.1;
                particle.base.motion.z *= 0.3;
                particle.tile = 20 + rand.next_int_bound(4) as u8;
                particle.base.width = 0.01;
                particle.base.height = 0.01;
                particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
                if drift.y == 0.0 && (drift.x != 0.0 || drift.z != 0.0) {
                    particle.base.motion = Vec3::new(drift.x, 0.1, drift.z);
                }
                particle
            }

            pub fn spawn_lava(position: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Lava;
                particle.base.motion.x *= 0.8;
                particle.base.motion.y = rand.next_float() as f64 * 0.4 + 0.05;
                particle.base.motion.z *= 0.8;
                particle.scale *= rand.next_float() * 2.0 + 0.2;
                particle.max_age = (16.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
                particle.tile = LAVA_TILE;
                particle
            }

            pub fn spawn_flame(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, drift, rand);
                particle.kind = Kind::Flame;
                particle.base.motion = Vec3::new(
                    particle.base.motion.x * FLAME_DRIFT + drift.x,
                    particle.base.motion.y * FLAME_DRIFT + drift.y,
                    particle.base.motion.z * FLAME_DRIFT + drift.z,
                );
                particle.color = [1.0, 1.0, 1.0];
                particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32 + 4;
                particle.tile = FLAME_TILE;
                particle
            }

            pub fn spawn_bubble(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, drift, rand);
                particle.kind = Kind::Bubble;
                particle.tile = BUBBLE_TILE;
                particle.base.width = BUBBLE_SIZE;
                particle.base.height = BUBBLE_SIZE;
                particle.scale *= rand.next_float() * 0.6 + 0.2;
                particle.base.motion = Vec3::new(
                    drift.x * 0.2 + (rand.next_float() as f64 * 2.0 - 1.0) * 0.02,
                    drift.y * 0.2 + (rand.next_float() as f64 * 2.0 - 1.0) * 0.02,
                    drift.z * 0.2 + (rand.next_float() as f64 * 2.0 - 1.0) * 0.02,
                );
                particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
                particle
            }

            pub fn spawn_reddust(
                position: Vec3,
                color: [f32; 3],
                rand: &mut JavaRandom,
            ) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Reddust;
                particle.base.motion.x *= REDDUST_LAUNCH;
                particle.base.motion.y *= REDDUST_LAUNCH;
                particle.base.motion.z *= REDDUST_LAUNCH;

                let red = if color[0] == 0.0 { 1.0 } else { color[0] };
                let shade = rand.next_float() * 0.4 + 0.6;
                particle.color = [
                    (rand.next_float() * 0.2 + 0.8) * red * shade,
                    (rand.next_float() * 0.2 + 0.8) * color[1] * shade,
                    (rand.next_float() * 0.2 + 0.8) * color[2] * shade,
                ];
                particle.scale *= 12.0 / 16.0;
                particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
                particle.tile = 7;
                particle
            }

            pub fn spawn_heart(position: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Heart;
                particle.base.motion = Vec3::new(
                    particle.base.motion.x * 0.01,
                    particle.base.motion.y * 0.01 + HEART_LIFT,
                    particle.base.motion.z * 0.01,
                );
                particle.scale *= 12.0 / 16.0 * HEART_SCALE;
                particle.max_age = HEART_AGE;
                particle.tile = HEART_TILE;
                particle
            }

            pub fn spawn_slime(position: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Slime;
                particle.scale /= 2.0;
                particle.tile = SLIME_TILE;
                particle
            }

            pub fn spawn_item_poof(position: Vec3, item: Item, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, Vec3::ZERO, rand);
                particle.kind = Kind::Slime;
                particle.scale /= 2.0;
                particle.tile = item.icon_tile(0).unwrap_or(0);
                particle
            }

            pub fn spawn_portal(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
                let mut particle = spawn_base(position, drift, rand);
                particle.kind = Kind::Portal;
                particle.base.motion = drift;
                particle.origin = position;

                let shade = rand.next_float() * 0.6 + 0.4;
                particle.scale = rand.next_float() * 0.2 + 0.5;
                particle.color = [shade * 0.9, shade * 0.3, shade];
                particle.max_age = rand.next_int_bound(PORTAL_AGE_SPREAD) + PORTAL_MIN_AGE;
                particle.tile = rand.next_int_bound(PORTAL_TILES) as u8;
                particle
            }
        }

        impl Particle {
            pub fn slowed_by(self, factor: f32) -> Particle {
                let mut slowed = self;
                slowed.base.motion.x *= factor as f64;
                slowed.base.motion.y = (slowed.base.motion.y - 0.1) * factor as f64 + 0.1;
                slowed.base.motion.z *= factor as f64;
                slowed
            }

            pub fn scaled_by(self, factor: f32) -> Particle {
                let mut smaller = self;
                smaller.base.width = SIZE * factor as f64;
                smaller.base.height = SIZE * factor as f64;
                smaller.scale *= factor;
                smaller
            }

            pub fn tick(&mut self, world_map: &World, _rand: &mut JavaRandom) {
                self.base.begin_tick();
                self.age += 1;

                match self.kind {
                    Kind::Lava => {
                        self.base.motion.y -= LAVA_GRAVITY;
                        self.base.r#move(world_map);
                        self.apply_drag(LAVA_DRAG);
                        self.apply_ground_friction();
                    }
                    Kind::Flame => {
                        self.base.position.x += self.base.motion.x;
                        self.base.position.y += self.base.motion.y;
                        self.base.position.z += self.base.motion.z;
                        self.apply_drag(FLAME_DRAG);
                    }
                    Kind::Smoke => {
                        self.base.motion.y += SMOKE_LIFT;
                        self.base.r#move(world_map);
                        self.apply_drag(SMOKE_DRAG);
                        self.apply_ground_friction();
                    }
                    _ => {
                        self.base.r#move(world_map);
                        self.apply_drag(DRAG);
                        self.apply_ground_friction();
                    }
                }
            }

            fn apply_drag(&mut self, factor: f64) {
                self.base.motion.x *= factor;
                self.base.motion.y *= factor;
                self.base.motion.z *= factor;
            }

            fn apply_ground_friction(&mut self) {
                if self.base.on_ground {
                    self.base.motion.x *= GROUND_FRICTION;
                    self.base.motion.z *= GROUND_FRICTION;
                }
            }

            pub fn is_expired(&self) -> bool {
                self.age > self.max_age
            }
        }
    }

    pub mod arrow {
        //! PORT-STUB: `src/game/entity/Arrow.zig`; the launch, settle,
        //! raycast and flight bookkeeping are the original's, the collision
        //! move and water state are not.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::block_pos::BlockPos;
        use rosebed_core::world::java_random::JavaRandom;

        use super::block::Block;
        use super::entity::{self, Entity};
        use super::player::Player;
        use super::projectile;
        use super::raycast;
        use super::raycast::Hit;
        use super::world::World;

        const GROUND_LIFETIME: i32 = 1200;
        const POP_OUT_SCALE: f64 = 0.2;
        const STICK_BACKOFF: f32 = 0.05;
        const SHAKE_TICKS: i32 = 7;
        const DEFLECT_REBOUND: f32 = -0.1;

        #[derive(Clone, Copy, Debug)]
        pub struct Arrow {
            pub base: Entity,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
            pub owner: entity::Id,
            pub from_player: bool,
            pub ticks_in_air: i32,
            pub ticks_in_ground: i32,
            pub in_ground: bool,
            pub in_tile: Block,
            pub in_tile_metadata: u8,
            pub tile: [i32; 3],
            pub shake: i32,
            pub dead: bool,
        }

        impl Default for Arrow {
            fn default() -> Arrow {
                Arrow {
                    base: Entity::default(),
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                    owner: Entity::NO_ID,
                    from_player: false,
                    ticks_in_air: 0,
                    ticks_in_ground: 0,
                    in_ground: false,
                    in_tile: Block::Air,
                    in_tile_metadata: 0,
                    tile: [0, 0, 0],
                    shake: 0,
                    dead: false,
                }
            }
        }

        impl Arrow {
            pub const SIZE: f64 = 0.5;
            pub const DAMAGE: i32 = 4;
            pub const HIT_BORDER: f64 = 0.3;
            pub const OWNER_GRACE_TICKS: i32 = 5;
            pub const BUBBLES_PER_TRAIL: usize = 4;
            pub const IMPACT_VOLUME: f32 = 1.0;

            pub fn impact_pitch(rand: &mut JavaRandom) -> f32 {
                1.2 / (rand.next_float() * 0.2 + 0.9)
            }

            pub fn shot_by(player: &Player, rand: &mut JavaRandom) -> Arrow {
                let eye = Vec3::new(
                    player.base.position.x,
                    player.base.position.y + super::player::Player::EYE_HEIGHT,
                    player.base.position.z,
                );
                let yaw_radians = player.yaw / 180.0 * std::f32::consts::PI;
                let pitch_radians = player.pitch / 180.0 * std::f32::consts::PI;
                let hand_offset: f32 = 0.16;
                let eye_offset: f32 = 0.12;
                let hand_drop: f32 = 0.1;

                let position = Vec3::new(
                    eye.x - (rosebed_core::math::util::cos(yaw_radians) * hand_offset) as f64,
                    eye.y + eye_offset as f64 - hand_drop as f64,
                    eye.z - (rosebed_core::math::util::sin(yaw_radians) * hand_offset) as f64,
                );

                let mut arrow = Arrow {
                    base: Entity::init(position, Self::SIZE, Self::SIZE),
                    from_player: true,
                    owner: player.base.id,
                    ..Arrow::default()
                };

                let heading = Vec3::new(
                    -(rosebed_core::math::util::sin(yaw_radians)
                        * rosebed_core::math::util::cos(pitch_radians)) as f64,
                    -rosebed_core::math::util::sin(pitch_radians) as f64,
                    (rosebed_core::math::util::cos(yaw_radians)
                        * rosebed_core::math::util::cos(pitch_radians)) as f64,
                );
                let (yaw, pitch) =
                    projectile::set_heading(&mut arrow.base, heading, 1.5, 1.0, rand);
                arrow.yaw = yaw;
                arrow.pitch = pitch;
                arrow.prev_yaw = yaw;
                arrow.prev_pitch = pitch;
                arrow
            }

            pub fn loosed_by(
                owner: entity::Id,
                from: Vec3,
                toward: Vec3,
                speed: f32,
                spread: f32,
                rand: &mut JavaRandom,
            ) -> Arrow {
                let mut arrow = Arrow {
                    base: Entity::init(from, Self::SIZE, Self::SIZE),
                    owner,
                    ..Arrow::default()
                };
                let (yaw, pitch) =
                    projectile::set_heading(&mut arrow.base, toward, speed, spread, rand);
                arrow.yaw = yaw;
                arrow.pitch = pitch;
                arrow.prev_yaw = yaw;
                arrow.prev_pitch = pitch;
                arrow.ticks_in_ground = 0;
                arrow
            }

            pub fn settle(&mut self, world_map: &World, rand: &mut JavaRandom) -> bool {
                self.base.begin_tick();
                self.prev_yaw = self.yaw;
                self.prev_pitch = self.pitch;
                // PORT-STUB: `base.updateWaterState` is not modelled.
                if self.base.position.y < projectile::VOID_FLOOR {
                    self.dead = true;
                }

                if self.buried_in_tile(world_map) {
                    self.in_ground = true;
                }
                if self.shake > 0 {
                    self.shake -= 1;
                }

                if !self.in_ground {
                    self.ticks_in_air += 1;
                    return false;
                }

                let pos = BlockPos::new(self.tile[0], self.tile[1], self.tile[2]);
                let block = world_map.get_block(pos);
                let metadata = world_map.get_block_metadata(pos);
                if block == self.in_tile && metadata == self.in_tile_metadata {
                    self.ticks_in_ground += 1;
                    if self.ticks_in_ground == GROUND_LIFETIME {
                        self.dead = true;
                    }
                    return true;
                }

                self.in_ground = false;
                self.base.motion.x *= rand.next_float() as f64 * POP_OUT_SCALE;
                self.base.motion.y *= rand.next_float() as f64 * POP_OUT_SCALE;
                self.base.motion.z *= rand.next_float() as f64 * POP_OUT_SCALE;
                self.ticks_in_ground = 0;
                self.ticks_in_air = 0;
                true
            }

            fn buried_in_tile(&self, world_map: &World) -> bool {
                let pos = BlockPos::new(self.tile[0], self.tile[1], self.tile[2]);
                let block = world_map.get_block(pos);
                if !block.is_solid() {
                    return false;
                }

                let bounds = block.selection_bounds(world_map.get_block_metadata(pos));
                let point = [
                    self.base.position.x,
                    self.base.position.y,
                    self.base.position.z,
                ];
                for axis in 0..3 {
                    let base: f64 = self.tile[axis] as f64;
                    if point[axis] <= base + bounds.min[axis] as f64
                        || point[axis] >= base + bounds.max[axis] as f64
                    {
                        return false;
                    }
                }
                true
            }

            pub fn block_impact(&self, world_map: &World) -> Option<Hit> {
                raycast::cast_collision(world_map, self.base.position, self.base.motion, 1.0)
            }

            pub fn reached_this_tick(&self, fraction: f64) -> Vec3 {
                Vec3::new(
                    self.base.position.x + self.base.motion.x * fraction,
                    self.base.position.y + self.base.motion.y * fraction,
                    self.base.position.z + self.base.motion.z * fraction,
                )
            }

            pub fn stick_into(&mut self, world_map: &World, hit: Hit) {
                self.tile = [hit.pos.x, hit.pos.y, hit.pos.z];
                self.in_tile = world_map.get_block(hit.pos);
                self.in_tile_metadata = world_map.get_block_metadata(hit.pos);

                let reach = self.reached_this_tick(hit.distance);
                let dx: f64 = (reach.x - self.base.position.x) as f32 as f64;
                let dy: f64 = (reach.y - self.base.position.y) as f32 as f64;
                let dz: f64 = (reach.z - self.base.position.z) as f32 as f64;
                self.base.motion = Vec3::new(dx, dy, dz);

                let length: f64 =
                    rosebed_core::math::util::sqrt_f(dx * dx + dy * dy + dz * dz) as f64;
                self.base.position.x -= dx / length * STICK_BACKOFF as f64;
                self.base.position.y -= dy / length * STICK_BACKOFF as f64;
                self.base.position.z -= dz / length * STICK_BACKOFF as f64;

                self.in_ground = true;
                self.shake = SHAKE_TICKS;
            }

            pub fn fly(&mut self) -> Option<projectile::BubbleTrail> {
                self.base.position.x += self.base.motion.x;
                self.base.position.y += self.base.motion.y;
                self.base.position.z += self.base.motion.z;

                self.yaw = projectile::heading_yaw(self.base.motion.x, self.base.motion.z);
                self.pitch = projectile::heading_pitch(
                    self.base.motion.y,
                    projectile::flat_speed(self.base.motion.x, self.base.motion.z),
                );

                while self.pitch - self.prev_pitch < -180.0 {
                    self.prev_pitch -= 360.0;
                }
                while self.pitch - self.prev_pitch >= 180.0 {
                    self.prev_pitch += 360.0;
                }
                while self.yaw - self.prev_yaw < -180.0 {
                    self.prev_yaw -= 360.0;
                }
                while self.yaw - self.prev_yaw >= 180.0 {
                    self.prev_yaw += 360.0;
                }
                self.pitch = self.prev_pitch
                    + (self.pitch - self.prev_pitch) * projectile::ROTATION_SMOOTHING;
                self.yaw =
                    self.prev_yaw + (self.yaw - self.prev_yaw) * projectile::ROTATION_SMOOTHING;

                let trail = if self.base.in_water {
                    Some(projectile::BubbleTrail {
                        position: Vec3::new(
                            self.base.position.x
                                - self.base.motion.x * projectile::TRAIL_BACK as f64,
                            self.base.position.y
                                - self.base.motion.y * projectile::TRAIL_BACK as f64,
                            self.base.position.z
                                - self.base.motion.z * projectile::TRAIL_BACK as f64,
                        ),
                        drift: self.base.motion,
                    })
                } else {
                    None
                };

                let factor: f64 = if self.base.in_water {
                    projectile::WATER_DRAG as f64
                } else {
                    projectile::DRAG as f64
                };
                self.base.motion.x *= factor;
                self.base.motion.y *= factor;
                self.base.motion.z *= factor;
                self.base.motion.y -= projectile::GRAVITY as f64;

                trail
            }

            pub fn can_be_picked_up(&self) -> bool {
                self.in_ground && self.from_player && self.shake <= 0
            }

            pub fn deflect(&mut self) {
                self.base.motion.x *= DEFLECT_REBOUND as f64;
                self.base.motion.y *= DEFLECT_REBOUND as f64;
                self.base.motion.z *= DEFLECT_REBOUND as f64;
                self.yaw += 180.0;
                self.prev_yaw += 180.0;
                self.ticks_in_air = 0;
            }

            pub fn to_record(&self) -> super::world::entity_nbt::Record {
                Default::default()
            }

            pub fn from_record(_record: super::world::entity_nbt::Record) -> Arrow {
                Arrow::default()
            }
        }
    }

    pub mod thrown {
        //! PORT-STUB: `src/game/entity/Thrown.zig`; the launch math is the
        //! original's, the block raycast is not.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::item::Item;
        use super::player::Player;
        use super::projectile;
        use super::raycast::Hit;
        use super::world::World;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind {
            Egg,
            Snowball,
        }

        impl Kind {
            pub fn item(self) -> Item {
                match self {
                    Kind::Egg => Item::Egg,
                    Kind::Snowball => Item::Snowball,
                }
            }
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Thrown {
            pub kind: Kind,
            pub base: Entity,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
            pub owner: entity::Id,
            pub from_player: bool,
            pub ticks_in_air: i32,
            pub dead: bool,
        }

        impl Default for Thrown {
            fn default() -> Thrown {
                Thrown {
                    kind: Kind::Egg,
                    base: Entity::default(),
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                    owner: Entity::NO_ID,
                    from_player: false,
                    ticks_in_air: 0,
                    dead: false,
                }
            }
        }

        impl Thrown {
            pub const SIZE: f64 = 0.25;
            pub const HIT_BORDER: f64 = 0.3;
            pub const OWNER_GRACE_TICKS: i32 = 5;
            pub const BUBBLES_PER_TRAIL: usize = 4;
            pub const POOF_PARTICLES: usize = 8;

            pub fn thrown_by(kind: Kind, player: &Player, rand: &mut JavaRandom) -> Thrown {
                let eye = Vec3::new(
                    player.base.position.x,
                    player.base.position.y + super::player::Player::EYE_HEIGHT,
                    player.base.position.z,
                );
                let yaw_radians = player.yaw / 180.0 * std::f32::consts::PI;
                let pitch_radians = player.pitch / 180.0 * std::f32::consts::PI;
                let hand_offset: f32 = 0.16;
                let eye_offset: f32 = 0.12;
                let hand_drop: f32 = 0.1;

                let position = Vec3::new(
                    eye.x - (rosebed_core::math::util::cos(yaw_radians) * hand_offset) as f64,
                    eye.y + eye_offset as f64 - hand_drop as f64,
                    eye.z - (rosebed_core::math::util::sin(yaw_radians) * hand_offset) as f64,
                );

                let mut thrown = Thrown {
                    kind,
                    base: Entity::init(position, Self::SIZE, Self::SIZE),
                    owner: player.base.id,
                    from_player: true,
                    ..Thrown::default()
                };

                let heading = Vec3::new(
                    -(rosebed_core::math::util::sin(yaw_radians)
                        * rosebed_core::math::util::cos(pitch_radians)) as f64,
                    -rosebed_core::math::util::sin(pitch_radians) as f64,
                    (rosebed_core::math::util::cos(yaw_radians)
                        * rosebed_core::math::util::cos(pitch_radians)) as f64,
                );
                let (yaw, pitch) =
                    projectile::set_heading(&mut thrown.base, heading, 1.5, 1.0, rand);
                thrown.yaw = yaw;
                thrown.pitch = pitch;
                thrown.prev_yaw = yaw;
                thrown.prev_pitch = pitch;
                thrown
            }

            pub fn dispensed_from(
                kind: Kind,
                from: Vec3,
                toward: Vec3,
                speed: f32,
                spread: f32,
                rand: &mut JavaRandom,
            ) -> Thrown {
                let mut thrown = Thrown {
                    kind,
                    base: Entity::init(from, Self::SIZE, Self::SIZE),
                    ..Thrown::default()
                };
                let (yaw, pitch) =
                    projectile::set_heading(&mut thrown.base, toward, speed, spread, rand);
                thrown.yaw = yaw;
                thrown.pitch = pitch;
                thrown.prev_yaw = yaw;
                thrown.prev_pitch = pitch;
                thrown
            }

            pub fn settle(&mut self, _world_map: &World) {
                self.base.begin_tick();
                self.prev_yaw = self.yaw;
                self.prev_pitch = self.pitch;
                self.ticks_in_air += 1;
            }

            pub fn block_impact(&self, world_map: &World) -> Option<Hit> {
                super::raycast::cast_collision(world_map, self.base.position, self.base.motion, 1.0)
            }

            pub fn hatched(rand: &mut JavaRandom) -> usize {
                if rand.next_int_bound(8) != 0 {
                    return 0;
                }
                if rand.next_int_bound(32) == 0 { 4 } else { 1 }
            }

            pub fn fly(&mut self) -> Option<projectile::BubbleTrail> {
                self.base.position.x += self.base.motion.x;
                self.base.position.y += self.base.motion.y;
                self.base.position.z += self.base.motion.z;

                self.yaw = projectile::heading_yaw(self.base.motion.x, self.base.motion.z);
                self.pitch = projectile::heading_pitch(
                    self.base.motion.y,
                    projectile::flat_speed(self.base.motion.x, self.base.motion.z),
                );

                while self.pitch - self.prev_pitch < -180.0 {
                    self.prev_pitch -= 360.0;
                }
                while self.pitch - self.prev_pitch >= 180.0 {
                    self.prev_pitch += 360.0;
                }
                while self.yaw - self.prev_yaw < -180.0 {
                    self.prev_yaw -= 360.0;
                }
                while self.yaw - self.prev_yaw >= 180.0 {
                    self.prev_yaw += 360.0;
                }
                self.pitch = self.prev_pitch
                    + (self.pitch - self.prev_pitch) * projectile::ROTATION_SMOOTHING;
                self.yaw =
                    self.prev_yaw + (self.yaw - self.prev_yaw) * projectile::ROTATION_SMOOTHING;

                let trail = if self.base.in_water {
                    Some(projectile::BubbleTrail {
                        position: Vec3::new(
                            self.base.position.x
                                - self.base.motion.x * projectile::TRAIL_BACK as f64,
                            self.base.position.y
                                - self.base.motion.y * projectile::TRAIL_BACK as f64,
                            self.base.position.z
                                - self.base.motion.z * projectile::TRAIL_BACK as f64,
                        ),
                        drift: self.base.motion,
                    })
                } else {
                    None
                };

                let factor: f64 = if self.base.in_water {
                    projectile::WATER_DRAG as f64
                } else {
                    projectile::DRAG as f64
                };
                self.base.motion.x *= factor;
                self.base.motion.y *= factor;
                self.base.motion.z *= factor;
                self.base.motion.y -= projectile::GRAVITY as f64;

                trail
            }
        }
    }

    pub mod fireball {
        //! PORT-STUB: `src/game/entity/Fireball.zig`; the trajectory is not
        //! modelled.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::projectile;
        use super::raycast::Hit;
        use super::world::World;

        #[derive(Clone, Copy, Debug)]
        pub struct Fireball {
            pub base: Entity,
            pub shooter: entity::Id,
            pub ticks_in_air: i32,
            pub dead: bool,
        }

        impl Default for Fireball {
            fn default() -> Fireball {
                Fireball {
                    base: Entity::default(),
                    shooter: Entity::NO_ID,
                    ticks_in_air: 0,
                    dead: false,
                }
            }
        }

        impl Fireball {
            pub const HIT_BORDER: f64 = 0.3;
            pub const OWNER_GRACE_TICKS: i32 = 25;
            pub const EXPLOSION_SIZE: f32 = 1.0;
            pub const EXPLOSION_IS_FLAMING: bool = true;
            pub const BUBBLES_PER_TRAIL: usize = 4;

            pub fn shot_by(
                from: Vec3,
                shooter: entity::Id,
                toward: Vec3,
                rand: &mut JavaRandom,
            ) -> Fireball {
                let mut ball = Fireball {
                    base: Entity::init(from, 1.0, 1.0),
                    shooter,
                    ..Fireball::default()
                };
                let _ = projectile::set_heading(&mut ball.base, toward, 0.1, 0.0, rand);
                ball
            }

            pub fn settle(&mut self, _world_map: &World) {
                self.base.begin_tick();
                self.ticks_in_air += 1;
            }

            pub fn block_impact(&self, _world_map: &World) -> Option<Hit> {
                None
            }

            pub fn smoke_trail_position(&self) -> Vec3 {
                Vec3::new(
                    self.base.position.x + self.base.motion.x * 0.5,
                    self.base.position.y + 0.1,
                    self.base.position.z + self.base.motion.z * 0.5,
                )
            }

            pub fn fly(&mut self) -> Option<projectile::BubbleTrail> {
                None
            }
        }
    }

    pub mod minecart {
        //! PORT-STUB: `src/game/entity/Minecart.zig`; rail physics is not
        //! modelled, seating and damage bookkeeping is.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::item::{Id, Item, Stack};
        use super::player::Player;
        use super::world::{World, entity_nbt};

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind {
            Empty,
            Chest,
        }

        #[derive(Clone)]
        pub struct Minecart {
            pub base: Entity,
            pub kind: Kind,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
            pub damage: i32,
            pub time_since_hit: i32,
            pub rider: entity::Id,
            pub push: Vec3,
            pub fuel: i32,
            pub items: [Option<Stack>; 27],
            pub dead: bool,
        }

        impl Default for Minecart {
            fn default() -> Minecart {
                Minecart {
                    base: Entity::default(),
                    kind: Kind::Empty,
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                    damage: 0,
                    time_since_hit: 0,
                    rider: Entity::NO_ID,
                    push: Vec3::ZERO,
                    fuel: 0,
                    items: [None; 27],
                    dead: false,
                }
            }
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Step {
            pub smoking: bool,
        }

        impl Minecart {
            pub const WIDTH: f64 = 0.98;
            pub const HEIGHT: f64 = 0.7;
            pub const Y_OFFSET: f64 = Self::HEIGHT / 2.0;
            pub const SPEED_CAP: f64 = 0.4;
            pub const COLLISION_REACH: f64 = 0.2;
            pub const BREAK_DAMAGE: i32 = 40;

            pub fn spawn(position: Vec3, kind: Kind) -> Minecart {
                Minecart {
                    base: Entity::init(position, Self::WIDTH, Self::HEIGHT),
                    kind,
                    ..Minecart::default()
                }
            }

            pub fn tick(
                &mut self,
                world_map: &mut World,
                _obstacles: &[rosebed_core::math::Aabb],
                rider_on: bool,
            ) -> Step {
                if rider_on {
                    self.push = self.push.scale(0.9);
                }
                self.base.motion = self.base.motion.add(self.push);
                self.base.r#move(world_map);
                Step { smoking: false }
            }

            pub fn hurt(&mut self, amount: i32) -> bool {
                self.damage += amount;
                if self.damage > Self::BREAK_DAMAGE {
                    self.dead = true;
                    return true;
                }
                false
            }

            pub fn would_scoop(&self) -> bool {
                if self.kind != Kind::Empty {
                    return false;
                }
                if self.rider != Entity::NO_ID {
                    return false;
                }
                let speed = self.base.motion.x * self.base.motion.x
                    + self.base.motion.z * self.base.motion.z;
                speed > 0.01
            }

            pub fn shove_off(&mut self, other: &mut Entity) {
                let mut dx = other.position.x - self.base.position.x;
                let mut dz = other.position.z - self.base.position.z;
                let square = dx * dx + dz * dz;
                if square < 1.0e-4 {
                    return;
                }
                let distance = square.sqrt();
                dx /= distance;
                dz /= distance;
                let scale = (1.0 / distance).min(1.0);
                dx *= scale * 0.05;
                dz *= scale * 0.05;
                self.base.motion.x -= dx;
                self.base.motion.z -= dz;
                other.motion.x += dx / 4.0;
                other.motion.z += dz / 4.0;
            }

            pub fn collide_with(&mut self, other: &mut Minecart) {
                self.base.motion = self.base.motion.add(other.base.motion.scale(0.5));
            }

            pub fn dropped_item(_kind: Kind) -> Id {
                Id::Item(Item::Minecart)
            }

            pub fn to_record(&self) -> entity_nbt::Record {
                Default::default()
            }

            pub fn from_record(_record: entity_nbt::Record) -> Minecart {
                Minecart::default()
            }
        }
    }

    pub mod boat {
        //! PORT-STUB: `src/game/entity/Boat.zig`; buoyancy is not modelled.

        use rosebed_core::math::Vec3;
        use rosebed_core::math::util::floor_double;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::world::{World, entity_nbt};

        #[derive(Clone, Copy, Debug)]
        pub struct Wake {
            pub position: Vec3,
            pub motion: Vec3,
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Step {
            pub speed: f64,
            pub broke_up: bool,
        }

        #[derive(Clone, Debug)]
        pub struct Boat {
            pub base: Entity,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
            pub damage: i32,
            pub dead: bool,
        }

        impl Default for Boat {
            fn default() -> Boat {
                Boat {
                    base: Entity::default(),
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                    damage: 0,
                    dead: false,
                }
            }
        }

        impl Boat {
            pub const WIDTH: f64 = 1.5;
            pub const HEIGHT: f64 = 0.6;
            pub const Y_OFFSET: f64 = Self::HEIGHT / 2.0;
            pub const COLLISION_REACH: f64 = 0.2;
            pub const PLANK_DROPS: usize = 3;
            pub const STICK_DROPS: usize = 2;
            pub const BREAK_DAMAGE: i32 = 40;
            pub const WAKE_SPEED: f64 = 0.15;

            pub fn spawn(position: Vec3) -> Boat {
                Boat {
                    base: Entity::init(
                        Vec3::new(position.x, position.y + Self::Y_OFFSET, position.z),
                        Self::WIDTH,
                        Self::HEIGHT,
                    ),
                    ..Boat::default()
                }
            }

            pub fn tick(&mut self, world_map: &mut World, rider_motion: Option<Vec3>) -> Step {
                if let Some(push) = rider_motion {
                    self.base.motion = self.base.motion.add(push.scale(0.2));
                }
                self.base.r#move(world_map);
                Step {
                    speed: self.base.motion.length(),
                    broke_up: false,
                }
            }

            pub fn hurt(&mut self, amount: i32) -> bool {
                self.damage += amount;
                if self.damage > Self::BREAK_DAMAGE {
                    self.dead = true;
                    return true;
                }
                false
            }

            pub fn wake_at(&self, _rand: &mut JavaRandom) -> Wake {
                Wake {
                    position: self.base.position,
                    motion: self.base.motion,
                }
            }

            pub fn wake_count(speed: f64) -> usize {
                if speed <= Self::WAKE_SPEED {
                    return 0;
                }
                (1.0 + speed * 60.0).floor() as usize
            }

            pub fn crushed_snow(&self, corner: usize) -> [i32; 3] {
                let across: f64 = (corner % 2) as f64;
                let along: f64 = (corner / 2) as f64;
                [
                    floor_double(self.base.position.x + (across - 0.5) * self.base.width),
                    floor_double(self.base.position.y + 0.01),
                    floor_double(self.base.position.z + (along - 0.5) * self.base.width),
                ]
            }

            pub fn collide_with(&mut self, other: &mut Boat) {
                self.base.motion = self.base.motion.add(other.base.motion.scale(0.5));
            }

            pub fn to_record(&self) -> entity_nbt::Record {
                Default::default()
            }

            pub fn from_record(_record: entity_nbt::Record) -> Boat {
                Boat::default()
            }
        }
    }

    pub mod fish_hook {
        //! PORT-STUB: `src/game/entity/FishHook.zig`; water physics is not
        //! modelled, the reel bookkeeping is.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::player::Player;
        use super::world::World;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Catch {
            Nothing,
            Fish,
            Stuck,
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Step {
            pub bit: bool,
        }

        #[derive(Clone, Copy, Debug)]
        pub struct FishHook {
            pub base: Entity,
            pub angler: entity::Id,
            pub dead: bool,
            pub ticks_catchable: i32,
            pub in_ground: bool,
        }

        impl Default for FishHook {
            fn default() -> FishHook {
                FishHook {
                    base: Entity::default(),
                    angler: Entity::NO_ID,
                    dead: false,
                    ticks_catchable: 0,
                    in_ground: false,
                }
            }
        }

        impl FishHook {
            pub const SIZE: f64 = 0.25;
            pub const REEL_RANGE_SQUARED: f64 = 1024.0;
            pub const REEL_PULL: f64 = 0.1;
            pub const REEL_LIFT: f64 = 0.08;

            pub fn cast_by(player: &Player, _rand: &mut JavaRandom) -> FishHook {
                let eye = Vec3::new(
                    player.base.position.x,
                    player.base.position.y + super::player::Player::EYE_HEIGHT,
                    player.base.position.z,
                );
                FishHook {
                    base: Entity::init(eye, Self::SIZE, Self::SIZE),
                    angler: player.base.id,
                    ..FishHook::default()
                }
            }

            pub fn tick(&mut self, _world_map: &World, _rand: &mut JavaRandom) -> Step {
                Step { bit: false }
            }

            pub fn reel_in(&mut self) -> Catch {
                self.dead = true;
                if self.ticks_catchable > 0 {
                    return Catch::Fish;
                }
                if self.in_ground {
                    return Catch::Stuck;
                }
                Catch::Nothing
            }

            pub fn pull_toward(&self, angler: Vec3) -> Vec3 {
                let dx = angler.x - self.base.position.x;
                let dy = angler.y - self.base.position.y;
                let dz = angler.z - self.base.position.z;
                let distance = rosebed_core::math::util::sqrt_f(dx * dx + dy * dy + dz * dz) as f64;
                Vec3::new(
                    dx * Self::REEL_PULL,
                    dy * Self::REEL_PULL
                        + rosebed_core::math::util::sqrt_f(distance) as f64 * Self::REEL_LIFT,
                    dz * Self::REEL_PULL,
                )
            }

            pub fn out_of_range(&self, angler: Vec3) -> bool {
                let dx = angler.x - self.base.position.x;
                let dy = angler.y - self.base.position.y;
                let dz = angler.z - self.base.position.z;
                dx * dx + dy * dy + dz * dz > Self::REEL_RANGE_SQUARED
            }
        }
    }

    pub mod lightning {
        //! PORT-STUB: `src/game/entity/Lightning.zig`; the bolt's life is
        //! modelled, its visual segments are not.

        use rosebed_core::math::{Aabb, Vec3};
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::world::World;

        #[derive(Clone, Copy, Debug)]
        pub struct Step {
            pub struck: bool,
            pub reflash: bool,
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Lightning {
            pub base: Entity,
            pub life: i32,
            pub dead: bool,
        }

        impl Default for Lightning {
            fn default() -> Lightning {
                Lightning {
                    base: Entity::default(),
                    life: 0,
                    dead: false,
                }
            }
        }

        impl Lightning {
            pub const FIRE_DAMAGE: i32 = 5;
            pub const BURN_TICKS: i32 = 300;
            pub const THUNDER_VOLUME: f32 = 10000.0;
            pub const CRACK_VOLUME: f32 = 2.0;

            pub fn strike(at: Vec3, _rand: &mut JavaRandom) -> Lightning {
                Lightning {
                    base: Entity::init(at, 0.0, 0.0),
                    life: 2,
                    dead: false,
                }
            }

            pub fn tick(&mut self, _rand: &mut JavaRandom) -> Step {
                let struck = self.life == 2;
                let reflash = self.life == 1;
                self.life -= 1;
                if self.life <= 0 {
                    self.dead = true;
                }
                Step { struck, reflash }
            }

            pub fn scorch(&self, _world_map: &mut World, _rand: &mut JavaRandom) {}

            pub fn is_visible(&self) -> bool {
                self.life > 0
            }

            pub fn bounding_box(&self) -> Aabb {
                Aabb::new(
                    self.base.position.x,
                    self.base.position.y,
                    self.base.position.z,
                    self.base.position.x + 1.0,
                    self.base.position.y + 6.0,
                    self.base.position.z + 1.0,
                )
            }
        }
    }

    pub mod painting {
        //! PORT-STUB: `src/game/entity/Painting.zig`; placement and the
        //! recheck clock are the original's, the obstruction test is reduced
        //! to the wall block the painting hangs on.

        use rosebed_core::math::{Aabb, Vec3};
        use rosebed_core::world::block_pos::BlockPos;

        use super::block::Block;
        use super::entity::{self, Entity};
        use super::world::World;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Info {
            pub size_x: u8,
            pub size_y: u8,
            pub offset_x: u16,
            pub offset_y: u16,
            pub title: &'static str,
        }

        impl Art {
            pub fn info(self) -> Info {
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
                Info {
                    size_x,
                    size_y,
                    offset_x,
                    offset_y,
                    title,
                }
            }
        }

        #[derive(Clone, Copy, Debug)]
        pub struct Painting {
            pub id: entity::Id,
            pub tile: [i32; 3],
            pub direction: u8,
            pub art: Art,
            pub position: Vec3,
            pub box_: Aabb,
            pub age: u32,
        }

        impl Painting {
            pub const RECHECK_TICKS: u32 = 100;
            const HANG_DEPTH: f32 = 9.0 / 16.0;
            const BOX_SHRINK: f64 = 0.1 / 16.0;

            fn centre_offset(size: u8) -> f32 {
                if size == 32 || size == 64 { 0.5 } else { 0.0 }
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
                    0 => z -= Self::HANG_DEPTH,
                    1 => x -= Self::HANG_DEPTH,
                    2 => z += Self::HANG_DEPTH,
                    _ => x += Self::HANG_DEPTH,
                }
                match direction {
                    0 => x -= Self::centre_offset(size.size_x),
                    1 => z += Self::centre_offset(size.size_x),
                    2 => x += Self::centre_offset(size.size_x),
                    _ => z -= Self::centre_offset(size.size_x),
                }
                y += Self::centre_offset(size.size_y);

                Painting {
                    id: Entity::NO_ID,
                    tile,
                    direction,
                    art,
                    position: Vec3::new(x as f64, y as f64, z as f64),
                    box_: Aabb::new(
                        ((x - half_x) as f64) + Self::BOX_SHRINK,
                        ((y - half_y) as f64) + Self::BOX_SHRINK,
                        ((z - half_z) as f64) + Self::BOX_SHRINK,
                        ((x + half_x) as f64) - Self::BOX_SHRINK,
                        ((y + half_y) as f64) - Self::BOX_SHRINK,
                        ((z + half_z) as f64) - Self::BOX_SHRINK,
                    ),
                    age: 0,
                }
            }

            pub fn due_for_recheck(&mut self) -> bool {
                if self.age == Self::RECHECK_TICKS {
                    self.age = 0;
                    return true;
                }
                self.age += 1;
                false
            }

            pub fn fits(
                &self,
                world_map: &World,
                _others: &[Painting],
                _skip: Option<usize>,
            ) -> bool {
                // PORT-STUB: `game_physics.isBoxObstructed` and the
                // painting-overlap scan are not modelled; a painting stays
                // while the block it hangs on is still there.
                world_map.get_block(BlockPos::new(self.tile[0], self.tile[1], self.tile[2]))
                    != Block::Air
            }

            pub fn to_record(&self) -> super::world::entity_nbt::Record {
                Default::default()
            }

            pub fn from_record(_record: super::world::entity_nbt::Record) -> Option<Painting> {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests_items {
    use super::*;
    use shim::world::testing;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn roster(players: &mut [&mut shim::player::Player]) -> Vec<*mut shim::player::Player> {
        players.iter_mut().map(|p| *p as *mut _).collect()
    }

    #[test]
    fn a_pig_is_only_written_into_the_chunk_it_is_standing_in() {
        let mut entities = Entities::new();

        entities.spawn_pig(Vec3::new(8.5, 1.0, 8.5));
        entities.spawn_pig(Vec3::new(-24.0, 1.0, 40.0));

        let io = entities.entity_io();

        let mut here: Vec<shim::world::nbt::Tag> = Vec::new();
        (io.collect)(io.context, 0, 0, &mut here);
        assert_eq!(1, here.len());
        for tag in &mut here {
            shim::world::nbt::deinit(tag);
        }

        let mut neighbour: Vec<shim::world::nbt::Tag> = Vec::new();
        (io.collect)(io.context, -2, 2, &mut neighbour);
        assert_eq!(1, neighbour.len());
        for tag in &mut neighbour {
            shim::world::nbt::deinit(tag);
        }

        let mut empty: Vec<shim::world::nbt::Tag> = Vec::new();
        (io.collect)(io.context, 5, 5, &mut empty);
        assert_eq!(0, empty.len());
    }

    #[test]
    fn a_thrown_item_flies_out_in_front_of_the_player_with_a_pickup_delay() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        entities.throw_from_player(
            &player,
            Stack::new(item::Id::Block(block::Block::Stone), 1),
            &mut rand,
        );

        let item = entities.items[0].clone();
        assert_eq!(40, item.pickup_delay);
        assert!(!item.can_pick_up());
        approx(
            1.0 + shim::player::Player::EYE_HEIGHT - 0.18,
            item.base.position.y,
            1.0e-9,
        );
        assert!(item.base.motion.z > 0.25);
        assert!(item.base.motion.x.abs() < 0.05);
    }

    #[test]
    fn walking_over_a_dropped_stack_picks_it_up() {
        let w = testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 3),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        assert_eq!(0, entities.items.len());
        assert_eq!(3, player.inventory.slots[0].unwrap().count);
    }

    #[test]
    fn picking_up_wood_or_leather_earns_the_achievement_that_hangs_off_it() {
        let cases = [
            (
                item::Id::Block(block::Block::Log),
                shim::achievements::Id::MineWood,
            ),
            (
                item::Id::Item(item::Item::Leather),
                shim::achievements::Id::KillCow,
            ),
        ];

        for (stack_id, earns) in cases {
            let w = testing::flat_world(1);
            let mut entities = Entities::new();
            let mut rand = JavaRandom::new(0);

            let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
            entities.drop_stack(BlockPos::new(8, 1, 8), Stack::new(stack_id, 1), &mut rand);
            entities.items[0].pickup_delay = 0;
            entities.items[0].base.position = player.base.position;

            entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);
            assert!(player.earned.contains(earns));
        }
    }

    #[test]
    fn picking_up_anything_else_earns_nothing() {
        let w = testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Planks), 1),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);
        assert_eq!(0, player.earned.count());
    }

    #[test]
    fn a_stack_that_does_not_fit_keeps_whatever_is_left_over_on_the_ground() {
        let w = testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        for slot in &mut player.inventory.slots {
            *slot = Some(Stack::new(item::Id::Block(block::Block::Stone), 64));
        }
        player.inventory.slots[0].as_mut().unwrap().count = 63;

        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 5),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        assert_eq!(1, entities.items.len());
        assert_eq!(4, entities.items[0].stack.count);
    }

    #[test]
    fn picking_a_stack_up_leaves_a_swallow_effect_behind_a_full_inventory_does_not() {
        let w = testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 3),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        let swallowed = entities.pickups[0].item.clone();
        assert_eq!(1, entities.pickups.len());
        assert_eq!(0, swallowed.stack.count);
        assert_eq!(swallowed.base.position, swallowed.base.prev_position);
        assert!((player.base.position.x - swallowed.base.position.x).abs() < 0.1);

        for slot in &mut player.inventory.slots {
            *slot = Some(Stack::new(item::Id::Item(item::Item::Coal), 64));
        }
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 3),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        assert_eq!(1, entities.pickups.len());
    }

    #[test]
    fn swallow_effects_are_dropped_once_they_have_run_their_three_ticks() {
        let w = testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 1),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;
        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        for _ in 0..shim::pickup_fx::PickupFx::DURATION - 1 {
            entities.tick_pickups();
            assert_eq!(1, entities.pickups.len());
        }
        entities.tick_pickups();
        assert_eq!(0, entities.pickups.len());
    }

    #[test]
    fn an_item_out_of_reach_of_the_player_is_left_alone() {
        let w = testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 0.0));
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 1),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        assert_eq!(1, entities.items.len());
        assert!(player.inventory.slots[0].is_none());
    }

    #[test]
    fn count_sums_every_kind_of_entity() {
        let mut w = testing::flat_world(1);
        let mut entities = Entities::new();

        entities.drop_stack(
            BlockPos::new(0, 1, 0),
            Stack::new(item::Id::Block(block::Block::Stone), 1),
            &mut w.rand,
        );
        entities.spawn_falling_block(BlockPos::new(0, 5, 0), block::Block::Sand);
        entities.spawn_pig(Vec3::new(0.0, 1.0, 0.0));
        entities.spawn_sheep(Vec3::new(0.0, 1.0, 0.0), &mut w.rand);
        entities.spawn_cow(Vec3::new(0.0, 1.0, 0.0));
        entities.spawn_chicken(Vec3::new(0.0, 1.0, 0.0), &mut w.rand);

        assert_eq!(4, entities.animal_count());
        assert_eq!(6, entities.count());
    }

    #[test]
    fn sheared_wool_falls_from_over_the_sheeps_back_one_stack_at_a_time() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(2);

        entities.spawn_sheep(Vec3::new(8.5, 64.0, 8.5), &mut rand);
        let mut sheep = entities.first(shim::mob::SHEEP).unwrap();
        sheep.animal_mut().fleece_color = 12;

        let drops = sheep.animal_mut().shear(&mut rand).unwrap();
        entities.drop_sheared_wool(sheep, drops, &mut rand);

        assert_eq!(drops.count as usize, entities.items.len());
        for wool in &entities.items {
            assert_eq!(item::Id::Block(block::Block::Wool), wool.stack.id);
            assert_eq!(12, wool.stack.meta);
            assert_eq!(1, wool.stack.count);
            approx(65.0, wool.base.position.y, 1.0e-9);
            assert!(wool.base.motion.y > 0.2);
        }
    }
}

#[cfg(test)]
mod tests_entities {
    use super::*;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn roster(players: &mut [&mut shim::player::Player]) -> Vec<*mut shim::player::Player> {
        players.iter_mut().map(|p| *p as *mut _).collect()
    }

    #[test]
    fn a_dispenser_throws_an_egg_instead_of_dropping_it() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(2);

        entities.dispense(
            shim::world::Dispensed {
                pos: BlockPos::new(8, 2, 8),
                step: [1, 0],
                stack: Stack::new(item::Id::Item(item::Item::Egg), 1),
            },
            &mut rand,
        );

        assert_eq!(1, entities.thrown.len());
        assert_eq!(0, entities.items.len());
        assert!(entities.thrown[0].base.motion.x > 1.0);
    }

    #[test]
    fn a_dispenser_throws_a_snowball_instead_of_dropping_it() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(2);

        entities.dispense(
            shim::world::Dispensed {
                pos: BlockPos::new(8, 2, 8),
                step: [1, 0],
                stack: Stack::new(item::Id::Item(item::Item::Snowball), 1),
            },
            &mut rand,
        );

        assert_eq!(1, entities.thrown.len());
        assert_eq!(0, entities.items.len());
        assert_eq!(shim::thrown::Kind::Snowball, entities.thrown[0].kind);
        assert!(entities.thrown[0].base.motion.x > 1.0);
    }

    #[test]
    fn boarding_a_cart_bumps_a_mob_out_of_the_seat_but_leaves_another_players_seat_alone() {
        let mut entities = Entities::new();

        entities.spawn_pig(Vec3::new(8.5, 12.15, 8.5));
        let cart_id =
            entities.spawn_minecart(Vec3::new(8.5, 12.5, 8.5), shim::minecart::Kind::Empty);
        let mut pig = entities.first(shim::mob::PIG).unwrap();

        entities.minecart_by_id(cart_id).unwrap().rider = pig.animal().base.id;
        pig.animal_mut().riding = cart_id;

        let rider: entity::Id = 4096;
        assert!(entities.board_minecart(cart_id, rider));
        assert_eq!(rider, entities.minecart_by_id(cart_id).unwrap().rider);
        assert_eq!(
            Entity::NO_ID,
            entities.first(shim::mob::PIG).unwrap().animal().riding
        );

        assert!(!entities.board_minecart(cart_id, 4097));
        assert_eq!(rider, entities.minecart_by_id(cart_id).unwrap().rider);
        assert!(entities.board_minecart(cart_id, rider));
    }

    #[test]
    fn boarding_one_cart_empties_the_seat_you_left_behind() {
        let mut entities = Entities::new();

        let first_cart =
            entities.spawn_minecart(Vec3::new(8.5, 12.5, 8.5), shim::minecart::Kind::Empty);
        let second_cart =
            entities.spawn_minecart(Vec3::new(10.5, 12.5, 8.5), shim::minecart::Kind::Empty);

        let rider: entity::Id = 4096;
        assert!(entities.board_minecart(first_cart, rider));
        assert!(entities.board_minecart(second_cart, rider));

        assert_eq!(
            Entity::NO_ID,
            entities.minecart_by_id(first_cart).unwrap().rider
        );
        assert_eq!(rider, entities.minecart_by_id(second_cart).unwrap().rider);
    }

    #[test]
    fn a_dispenser_lobs_an_ordinary_stack_out_of_its_face() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        entities.dispense(
            shim::world::Dispensed {
                pos: BlockPos::new(8, 12, 8),
                step: [0, 1],
                stack: Stack::new(item::Id::Block(block::Block::Cobblestone), 1),
            },
            &mut rand,
        );

        assert_eq!(1, entities.items.len());
        assert_eq!(0, entities.arrows.len());

        let thrown = entities.items[0].clone();
        approx(8.5, thrown.base.position.x, 1.0e-9);
        approx(12.2, thrown.base.position.y, 1.0e-9);
        approx(9.1, thrown.base.position.z, 1.0e-9);
        assert!(thrown.base.motion.z > 0.1);
        assert!(thrown.base.motion.x.abs() < 0.1);
        assert!(thrown.can_pick_up());
    }

    #[test]
    fn a_dispenser_loaded_with_arrows_shoots_them_instead_of_dropping_them() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        entities.dispense(
            shim::world::Dispensed {
                pos: BlockPos::new(8, 12, 8),
                step: [-1, 0],
                stack: Stack::new(item::Id::Item(item::Item::Arrow), 1),
            },
            &mut rand,
        );

        assert_eq!(1, entities.arrows.len());
        assert_eq!(0, entities.items.len());

        let shot = entities.arrows[0];
        approx(7.9, shot.base.position.x, 1.0e-9);
        approx(12.5, shot.base.position.y, 1.0e-9);
        assert!(shot.base.motion.x < -1.0);
        assert!(shot.from_player);
        assert_eq!(Entity::NO_ID, shot.owner);
    }

    #[test]
    fn a_firing_dispenser_puffs_smoke_out_of_the_face_it_fired_from() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        entities.dispense(
            shim::world::Dispensed {
                pos: BlockPos::new(8, 12, 8),
                step: [0, 1],
                stack: Stack::new(item::Id::Block(block::Block::Cobblestone), 1),
            },
            &mut rand,
        );

        assert_eq!(DISPENSE_PUFFS, entities.particles.len());

        for puff in &entities.particles {
            assert_eq!(shim::particle::Kind::Smoke, puff.kind);
            approx(9.11, puff.base.position.z, 1.0e-9);
            approx(8.5, puff.base.position.x, 0.25);
            approx(12.5, puff.base.position.y, 0.25);
        }
    }

    #[test]
    fn a_young_lava_ember_sheds_a_smoke_puff_as_it_flies() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        entities
            .particles
            .push(shim::particle::Particle::spawn_lava(
                Vec3::new(8.0, 10.0, 8.0),
                &mut rand,
            ));
        entities.tick_particles(&w, &mut rand);

        assert_eq!(2, entities.particles.len());
        assert_eq!(shim::particle::Kind::Lava, entities.particles[0].kind);
        assert_eq!(shim::particle::Kind::Smoke, entities.particles[1].kind);
    }

    #[test]
    fn wading_into_water_throws_a_ring_of_bubbles_and_splash_droplets_at_the_surface() {
        let w = shim::world::World::new();
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(6);

        let mut base = Entity::init(Vec3::new(8.0, 4.4, 8.0), 0.6, 1.8);
        base.motion = Vec3::new(0.0, -0.3, 0.0);
        entities.spawn_water_splash(&w, base, &mut rand);

        assert_eq!(26, entities.particles.len());
        for (i, droplet) in entities.particles.iter().enumerate() {
            let expected = if i < 13 {
                shim::particle::Kind::Bubble
            } else {
                shim::particle::Kind::Splash
            };
            assert_eq!(expected, droplet.kind);
            approx(5.0, droplet.base.position.y, 1.0e-9);
            assert!((droplet.base.position.x - 8.0).abs() <= 0.6);
        }
    }

    struct SplashSound {
        key: &'static str,
        volume: f32,
        pitch: f32,
        count: usize,
    }

    fn record_splash(
        context: *mut std::ffi::c_void,
        sound: shim::assets::Sound,
        _at: Vec3,
        volume: f32,
        pitch: f32,
    ) {
        // SAFETY: the sink context points at a live SplashSound for the call.
        let this = unsafe { &mut *(context as *mut SplashSound) };
        this.key = sound.key;
        this.volume = volume;
        this.pitch = pitch;
        this.count += 1;
    }

    fn ignore_record(_context: *mut std::ffi::c_void, _name: Option<&str>, _pos: BlockPos) {}

    #[test]
    fn hitting_the_water_is_heard_and_the_loudest_a_fall_can_splash_is_full_volume() {
        let mut w = shim::world::World::new();

        let mut heard = SplashSound {
            key: "",
            volume: 0.0,
            pitch: 0.0,
            count: 0,
        };
        w.sound_sink = Some(shim::world::SoundSink {
            context: &mut heard as *mut SplashSound as *mut std::ffi::c_void,
            play_sound: record_splash,
            play_record: ignore_record,
        });

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(6);

        let mut base = Entity::init(Vec3::new(8.0, 4.4, 8.0), 0.6, 1.8);
        base.motion = Vec3::new(0.0, -0.3, 0.0);
        entities.spawn_water_splash(&w, base, &mut rand);

        assert_eq!(1, heard.count);
        assert_eq!(shim::assets::sounds::random::SPLASH.key, heard.key);
        assert!((0.06 - heard.volume).abs() < 1.0e-5);
        assert!(heard.pitch >= 0.6 && heard.pitch <= 1.4);

        base.motion = Vec3::new(0.0, -30.0, 0.0);
        entities.spawn_water_splash(&w, base, &mut rand);
        assert_eq!(1.0, heard.volume);
    }

    #[test]
    fn drowning_coughs_up_eight_bubbles_around_the_entity() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(6);

        entities.spawn_drowning_bubbles(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);

        assert_eq!(8, entities.particles.len());
        for bubble in &entities.particles {
            assert_eq!(shim::particle::Kind::Bubble, bubble.kind);
            assert!((bubble.base.position.x - 8.0).abs() <= 1.0);
            assert!((bubble.base.position.y - 40.0).abs() <= 1.0);
            assert!((bubble.base.position.z - 8.0).abs() <= 1.0);
        }
    }

    #[test]
    fn a_hit_particle_lands_on_the_face_being_mined() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        entities.spawn_block_hit_particle(
            BlockPos::new(5, 9, 3),
            block::Side::Up,
            FULL_CUBE,
            1,
            [255, 255, 255],
            &mut rand,
        );
        entities.spawn_block_hit_particle(
            BlockPos::new(5, 9, 3),
            block::Side::West,
            FULL_CUBE,
            1,
            [255, 255, 255],
            &mut rand,
        );

        let on_top = &entities.particles[0];
        approx(10.0 + HIT_INSET, on_top.base.position.y, 1.0e-9);
        assert!(on_top.base.position.x > 5.0 && on_top.base.position.x < 6.0);

        let on_side = &entities.particles[1];
        approx(5.0 - HIT_INSET, on_side.base.position.x, 1.0e-9);
    }

    #[test]
    fn a_hit_particle_is_smaller_and_slower_than_a_destroy_shard() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        entities.spawn_block_hit_particle(
            BlockPos::new(0, 0, 0),
            block::Side::Up,
            FULL_CUBE,
            1,
            [255, 255, 255],
            &mut rand,
        );
        let hit = entities.particles[0];

        let mut same_rand = JavaRandom::new(4);
        let _ = same_rand.next_double();
        let _ = same_rand.next_double();
        let _ = same_rand.next_double();
        let plain = shim::particle::Particle::spawn(Vec3::ZERO, Vec3::ZERO, 1, &mut same_rand);

        assert!(hit.scale < plain.scale);
        approx(
            plain.scale as f64 * HIT_SHRINK as f64,
            hit.scale as f64,
            1.0e-6,
        );
        assert!(hit.base.motion.x.abs() < plain.base.motion.x.abs());
    }

    #[test]
    fn an_item_within_a_block_of_the_player_is_drawn_in_one_further_out_is_not() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        for x in [9.4, 9.5] {
            entities.drop_stack(
                BlockPos::new(8, 1, 8),
                Stack::new(item::Id::Block(block::Block::Stone), 1),
                &mut rand,
            );
            let item = entities.items.last_mut().unwrap();
            item.pickup_delay = 0;
            item.base.position = Vec3::new(x, 1.0, 8.0);
            item.base.motion = Vec3::ZERO;
        }

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        assert_eq!(1, entities.items.len());
        approx(9.5, entities.items[0].base.position.x, 1.0e-9);
    }

    #[test]
    fn a_dead_player_leaves_items_on_the_ground() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut player = shim::player::Player::spawn(Vec3::new(8.0, 1.0, 8.0));
        player.health = 0;
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::Stone), 1),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;

        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        assert_eq!(1, entities.items.len());
    }

    #[test]
    fn a_torch_emits_one_smoke_and_one_flame_from_the_same_point() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(3);

        entities.spawn_torch_particles(BlockPos::new(8, 40, 8), 5, &mut rand);

        assert_eq!(2, entities.particles.len());
        assert_eq!(shim::particle::Kind::Smoke, entities.particles[0].kind);
        assert_eq!(shim::particle::Kind::Flame, entities.particles[1].kind);
        assert_eq!(
            entities.particles[0].base.position,
            entities.particles[1].base.position
        );
    }

    #[test]
    fn a_standing_torch_burns_at_its_own_centre_a_wall_torch_out_over_its_bracket() {
        let standing = torch_flame_position(BlockPos::new(8, 40, 8), 5);
        approx(8.5, standing.x, 1.0e-9);
        approx(40.7, standing.y, 1.0e-9);
        approx(8.5, standing.z, 1.0e-9);
        assert_eq!(standing, torch_flame_position(BlockPos::new(8, 40, 8), 0));

        let west = torch_flame_position(BlockPos::new(8, 40, 8), 1);
        approx(8.23, west.x, 1.0e-9);
        approx(40.92, west.y, 1.0e-9);
        approx(8.5, west.z, 1.0e-9);

        approx(
            8.77,
            torch_flame_position(BlockPos::new(8, 40, 8), 2).x,
            1.0e-9,
        );
        approx(
            8.23,
            torch_flame_position(BlockPos::new(8, 40, 8), 3).z,
            1.0e-9,
        );
        approx(
            8.77,
            torch_flame_position(BlockPos::new(8, 40, 8), 4).z,
            1.0e-9,
        );
    }
}

#[cfg(test)]
mod tests_pick {
    use super::*;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn no_players() -> [*mut shim::player::Player; 0] {
        []
    }

    fn solo_tick(
        entities: &mut Entities,
        world_map: &mut shim::world::World,
        player: &mut shim::player::Player,
        rand: &mut JavaRandom,
    ) {
        let roster = [player as *mut shim::player::Player];
        let views = [view_of(player)];
        entities.tick_mobs(world_map, &roster, Players::of(&views), rand);
    }

    #[test]
    fn the_crosshair_picks_the_animal_it_is_aimed_at_and_nothing_off_to_the_side() {
        let mut entities = Entities::new();

        entities.spawn_cow(Vec3::new(0.0, 0.0, 2.0));
        entities.spawn_pig(Vec3::new(5.0, 0.0, 0.0));

        let cow = entities.first(shim::mob::COW).unwrap().animal().base.id;
        let eye = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(
            Target::Mob(cow),
            entities
                .pick(eye, [0.0, 0.0, 1.0], ENTITY_REACH, &no_players())
                .unwrap()
        );
        assert!(
            entities
                .pick(eye, [0.0, 0.0, -1.0], ENTITY_REACH, &no_players())
                .is_none()
        );
        assert!(
            entities
                .pick(eye, [0.0, 1.0, 0.0], ENTITY_REACH, &no_players())
                .is_none()
        );
    }

    #[test]
    fn an_animal_beyond_the_three_block_reach_is_not_picked() {
        let mut entities = Entities::new();
        entities.spawn_cow(Vec3::new(0.0, 0.0, 6.0));

        let cow = entities.first(shim::mob::COW).unwrap().animal().base.id;
        let eye = Vec3::new(0.0, 1.0, 0.0);
        assert!(
            entities
                .pick(eye, [0.0, 0.0, 1.0], ENTITY_REACH, &no_players())
                .is_none()
        );
        assert_eq!(
            Target::Mob(cow),
            entities
                .pick(eye, [0.0, 0.0, 1.0], 8.0, &no_players())
                .unwrap()
        );
    }

    #[test]
    fn the_nearer_of_two_animals_in_a_line_is_the_one_picked() {
        let mut entities = Entities::new();

        entities.spawn_cow(Vec3::new(0.0, 0.0, 3.0));
        entities.spawn_pig(Vec3::new(0.0, 0.0, 1.5));

        let eye = Vec3::new(0.0, 1.0, 0.0);
        let picked = entities
            .pick(eye, [0.0, 0.0, 1.0], ENTITY_REACH, &no_players())
            .unwrap();
        assert_eq!(shim::mob::PIG, entities.mob_at(&picked).unwrap().type_id);
    }

    #[test]
    fn a_dead_animal_is_no_longer_picked() {
        let mut entities = Entities::new();
        entities.spawn_cow(Vec3::new(0.0, 0.0, 2.0));

        let eye = Vec3::new(0.0, 1.0, 0.0);
        assert!(
            entities
                .pick(eye, [0.0, 0.0, 1.0], ENTITY_REACH, &no_players())
                .is_some()
        );

        let mut cow = entities.first(shim::mob::COW).unwrap();
        cow.animal_mut().health = 0;
        assert!(
            entities
                .pick(eye, [0.0, 0.0, 1.0], ENTITY_REACH, &no_players())
                .is_none()
        );
    }

    #[test]
    fn a_hit_takes_health_off_the_animal_the_crosshair_found() {
        let w = shim::world::World::new();
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.spawn_cow(Vec3::new(0.0, 0.0, 2.0));
        let before = entities.first(shim::mob::COW).unwrap().animal().health;

        let cow = entities.first(shim::mob::COW).unwrap().animal().base.id;
        let hit = entities.hurt_target(
            &w,
            &Target::Mob(cow),
            4,
            Some(shim::animal::Attacker {
                position: Vec3::new(0.0, 1.0, 0.0),
                ..Default::default()
            }),
            &mut rand,
        );
        assert!(hit);
        assert_eq!(
            before - 4,
            entities.first(shim::mob::COW).unwrap().animal().health
        );
    }

    #[test]
    fn a_painting_whose_wall_is_gone_falls_as_an_item_where_it_hung() {
        let mut w = shim::world::testing::flat_world(1);
        w.set_block_with_notify(BlockPos::new(8, 4, 8), block::Block::Stone);

        let mut entities = Entities::new();
        let hung = shim::painting::Painting::place([8, 4, 8], 0, shim::painting::Art::Kebab);
        entities.spawn_painting(hung);

        let mut rand = JavaRandom::new(7);
        for _ in 0..shim::painting::Painting::RECHECK_TICKS * 2 {
            entities.tick_paintings(&w, &mut rand);
        }
        assert_eq!(1, entities.paintings.len());
        assert_eq!(0, entities.items.len());

        w.set_block_with_notify(BlockPos::new(8, 4, 8), block::Block::Air);
        for _ in 0..shim::painting::Painting::RECHECK_TICKS * 2 {
            entities.tick_paintings(&w, &mut rand);
        }
        assert_eq!(0, entities.paintings.len());
        assert_eq!(1, entities.items.len());

        let dropped = &entities.items[0];
        assert_eq!(item::Id::Item(item::Item::Painting), dropped.stack.id);
        approx(hung.position.x, dropped.base.position.x, 1.0e-6);
        approx(hung.position.z, dropped.base.position.z, 1.0e-6);
    }

    #[test]
    fn hit_particles_off_a_pressure_plate_stay_down_at_plate_height_not_mid_block() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        let plate = block::Block::PressurePlateStone;
        let bounds = plate.selection_bounds(0);

        for _ in 0..64 {
            entities.spawn_block_hit_particle(
                BlockPos::new(5, 9, 3),
                block::Side::Up,
                bounds,
                1,
                [255, 255, 255],
                &mut rand,
            );
        }

        for particle in &entities.particles {
            approx(
                9.0 + bounds.max[1] as f64 + HIT_INSET,
                particle.base.position.y,
                1.0e-9,
            );
            assert!(particle.base.position.x >= 5.0 + bounds.min[0] as f64);
            assert!(particle.base.position.x <= 5.0 + bounds.max[0] as f64);
        }
    }

    #[test]
    fn hit_particles_off_a_full_cube_still_span_the_whole_block_face() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        for _ in 0..64 {
            entities.spawn_block_hit_particle(
                BlockPos::new(0, 0, 0),
                block::Side::West,
                FULL_CUBE,
                1,
                [255, 255, 255],
                &mut rand,
            );
        }

        let mut lowest: f64 = f64::MAX;
        let mut highest: f64 = -f64::MAX;
        for particle in &entities.particles {
            approx(-HIT_INSET, particle.base.position.x, 1.0e-9);
            lowest = lowest.min(particle.base.position.y);
            highest = highest.max(particle.base.position.y);
        }
        assert!(lowest >= HIT_INSET);
        assert!(highest <= 1.0 - HIT_INSET);
    }

    #[test]
    fn a_mob_type_registered_at_runtime_ticks_and_is_stored_alongside_the_vanilla_ones() {
        let rosebug = shim::mob::register(shim::mob::Type {
            name: "Rosebug",
            spawn: shim::mob::get(shim::mob::PIG).spawn,
            tick: shim::mob::get(shim::mob::PIG).tick,
            take_drops: shim::mob::get(shim::mob::PIG).take_drops,
            store: shim::mob::get(shim::mob::PIG).store,
            load: shim::mob::get(shim::mob::PIG).load,
            destroy: shim::mob::get(shim::mob::PIG).destroy,
            ..shim::mob::Type::new("", shim::mob::get(shim::mob::PIG).spawn)
        });

        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(7);

        entities.spawn_pig(Vec3::new(8.5, 1.0, 8.5));
        entities.spawn_mob(rosebug, Vec3::new(10.5, 1.0, 10.5), &mut rand);

        assert_eq!(1, entities.count_of(shim::mob::PIG));
        assert_eq!(1, entities.count_of(rosebug));
        assert_eq!(2, entities.count());

        let mut player = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 0.0));
        let before = entities.mobs[1].animal().base.position;
        for _ in 0..20 {
            solo_tick(&mut entities, &mut w, &mut player, &mut rand);
        }

        assert_eq!(2, entities.mobs.len());
        assert_eq!(rosebug, entities.mobs[1].type_id);
        assert!(entities.mobs[1].animal().is_alive());
        approx(before.y, entities.mobs[1].animal().base.position.y, 1.0e-9);

        drop(entities);
        shim::mob::reset();
    }

    #[test]
    fn a_registered_type_outnumbering_the_vanilla_ones_still_ticks_in_insertion_order() {
        let mut entities = Entities::new();

        entities.spawn_cow(Vec3::new(0.0, 1.0, 0.0));
        entities.spawn_pig(Vec3::new(2.0, 1.0, 0.0));
        entities.spawn_cow(Vec3::new(4.0, 1.0, 0.0));

        assert_eq!(shim::mob::COW, entities.mobs[0].type_id);
        assert_eq!(shim::mob::PIG, entities.mobs[1].type_id);
        assert_eq!(shim::mob::COW, entities.mobs[2].type_id);
    }

    #[test]
    fn killing_a_monster_earns_monster_hunter_killing_an_animal_does_not() {
        let cases = [(shim::mob::ZOMBIE, true), (shim::mob::COW, false)];

        for (type_id, earns) in cases {
            let mut w = shim::world::testing::flat_world(1);
            let mut entities = Entities::new();

            let mut rand = JavaRandom::new(3);
            let mut player = shim::player::Player::spawn(Vec3::new(8.5, 1.0, 8.5));
            player.base.id = 7;

            let animal = entities.spawn_mob(type_id, Vec3::new(10.5, 1.0, 8.5), &mut rand);
            // SAFETY: spawn_mob returned a live allocation.
            unsafe {
                let max = (*animal).max_health;
                let source = shim::animal::Attacker {
                    position: player.base.position,
                    player: player.base.id,
                    ..Default::default()
                };
                (*animal).hurt(&w, max, Some(source), &mut rand);
                (*animal).dead = true;
            }

            solo_tick(&mut entities, &mut w, &mut player, &mut rand);
            assert_eq!(
                earns,
                player.earned.contains(shim::achievements::Id::KillEnemy)
            );
        }
    }

    #[test]
    fn a_mob_standing_on_a_cactus_is_pricked_by_it() {
        let mut w = shim::world::testing::flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), block::Block::Cactus);

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(3);
        let mut player = shim::player::Player::spawn(Vec3::new(0.5, 1.0, 0.5));
        let pig = entities.spawn_mob(
            shim::mob::PIG,
            Vec3::new(8.5, 2.0 - 1.0 / 16.0, 8.5),
            &mut rand,
        );
        // SAFETY: spawn_mob returned a live allocation.
        let unhurt = unsafe { (*pig).health };

        solo_tick(&mut entities, &mut w, &mut player, &mut rand);
        // SAFETY: the pig is still listed and alive.
        assert_eq!(unhurt - 1, unsafe { (*pig).health });
    }

    #[test]
    fn a_monster_that_dies_with_nobody_to_blame_earns_nothing() {
        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();

        let mut rand = JavaRandom::new(3);
        let mut player = shim::player::Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        player.base.id = 7;

        let animal = entities.spawn_mob(shim::mob::ZOMBIE, Vec3::new(10.5, 1.0, 8.5), &mut rand);
        // SAFETY: spawn_mob returned a live allocation.
        unsafe {
            let max = (*animal).max_health;
            (*animal).hurt(&w, max, None, &mut rand);
            (*animal).dead = true;
        }

        solo_tick(&mut entities, &mut w, &mut player, &mut rand);
        assert!(!player.earned.contains(shim::achievements::Id::KillEnemy));
    }

    #[test]
    fn every_entity_in_the_world_is_handed_its_own_id() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.spawn_cow(Vec3::new(0.0, 1.0, 0.0));
        entities.spawn_pig(Vec3::new(2.0, 1.0, 0.0));
        entities.spawn_sheep(Vec3::new(4.0, 1.0, 0.0), &mut rand);

        let mut seen = std::collections::HashSet::new();
        for entry in &entities.mobs {
            let id = entry.animal().base.id;
            assert_ne!(Entity::NO_ID, id);
            assert!(seen.insert(id));
        }
        assert_eq!(3, seen.len());
    }

    #[test]
    fn a_target_still_names_the_same_animal_after_an_earlier_one_is_removed() {
        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.spawn_cow(Vec3::new(4.5, 1.0, 4.5));
        entities.spawn_cow(Vec3::new(6.5, 1.0, 6.5));
        entities.spawn_cow(Vec3::new(8.5, 1.0, 8.5));

        let doomed = entities.mobs[0];
        let watched = entities.mobs[2];
        let target: Target = Target::Mob(watched.animal().base.id);
        let middle = entities.mobs[1];
        let middle_health = middle.animal().health;

        let mut player = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 0.0));
        // SAFETY: the entries are live while listed.
        unsafe {
            (*doomed.animal).health = 0;
            (*doomed.animal).dead = true;
        }
        solo_tick(&mut entities, &mut w, &mut player, &mut rand);

        assert_eq!(2, entities.mobs.len());
        assert!(std::ptr::eq(
            watched.animal(),
            entities.mob_at(&target).unwrap().animal()
        ));

        let before = watched.animal().health;
        assert!(entities.hurt_target(
            &w,
            &target,
            3,
            Some(shim::animal::Attacker {
                position: Vec3::new(0.0, 1.0, 0.0),
                ..Default::default()
            }),
            &mut rand,
        ));
        assert_eq!(before - 3, watched.animal().health);
        assert_eq!(middle_health, middle.animal().health);
    }

    #[test]
    fn a_target_naming_an_animal_that_has_gone_hits_nothing_at_all() {
        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.spawn_cow(Vec3::new(8.5, 1.0, 8.5));
        let doomed = entities.mobs[0];
        let stale: Target = Target::Mob(doomed.animal().base.id);

        let mut player = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 0.0));
        // SAFETY: the entry is live while listed.
        unsafe {
            (*doomed.animal).health = 0;
            (*doomed.animal).dead = true;
        }
        solo_tick(&mut entities, &mut w, &mut player, &mut rand);

        assert_eq!(0, entities.mobs.len());
        assert!(entities.mob_at(&stale).is_none());
        assert!(!entities.hurt_target(
            &w,
            &stale,
            3,
            Some(shim::animal::Attacker {
                position: Vec3::new(0.0, 1.0, 0.0),
                ..Default::default()
            }),
            &mut rand,
        ));
    }

    #[test]
    fn an_id_is_never_handed_out_twice_even_after_the_holder_is_gone() {
        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.spawn_cow(Vec3::new(8.5, 1.0, 8.5));
        let retired = entities.mobs[0].animal().base.id;

        let mut player = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 0.0));
        // SAFETY: the entry is live while listed.
        unsafe {
            (*entities.mobs[0].animal).health = 0;
            (*entities.mobs[0].animal).dead = true;
        }
        solo_tick(&mut entities, &mut w, &mut player, &mut rand);

        entities.spawn_cow(Vec3::new(8.5, 1.0, 8.5));
        assert_ne!(retired, entities.mobs[0].animal().base.id);
    }

    #[test]
    fn a_painting_is_taken_down_by_its_id_rather_than_its_place_in_the_list() {
        let mut entities = Entities::new();

        entities.spawn_painting(shim::painting::Painting {
            id: Entity::NO_ID,
            tile: [8, 4, 8],
            direction: 0,
            art: shim::painting::Art::Kebab,
            position: Vec3::new(8.0, 4.0, 8.0),
            box_: Aabb::new(8.0, 4.0, 8.0, 9.0, 5.0, 9.0),
            age: 0,
        });
        entities.spawn_painting(shim::painting::Painting {
            id: Entity::NO_ID,
            tile: [12, 4, 8],
            direction: 0,
            art: shim::painting::Art::Alban,
            position: Vec3::new(12.0, 4.0, 8.0),
            box_: Aabb::new(12.0, 4.0, 8.0, 13.0, 5.0, 9.0),
            age: 0,
        });

        let second = entities.paintings[1].id;
        assert_ne!(entities.paintings[0].id, second);

        assert_eq!(
            shim::painting::Art::Alban,
            entities.remove_painting(second).unwrap().art
        );
        assert_eq!(1, entities.paintings.len());
        assert_eq!(shim::painting::Art::Kebab, entities.paintings[0].art);
        assert!(entities.remove_painting(second).is_none());
    }

    #[test]
    fn animals_loaded_back_from_a_save_are_given_fresh_ids() {
        let mut entities = Entities::new();

        entities.spawn_cow(Vec3::new(8.5, 1.0, 8.5));
        let saved = entities.mobs[0].animal().base.id;

        let stored =
            shim::world::entity_nbt::store_cow(entities.first(shim::mob::COW).unwrap().animal());
        entities.restore_chunk_entity(stored.compound);

        assert_eq!(2, entities.mobs.len());
        let restored = entities.mobs[1].animal().base.id;
        assert_ne!(Entity::NO_ID, restored);
        assert_ne!(saved, restored);
    }

    fn held_count(player: &shim::player::Player, id: item::Id) -> u32 {
        let mut total: u32 = 0;
        for slot in &player.inventory.slots {
            let stack = match slot {
                Some(stack) => stack,
                None => continue,
            };
            if stack.id.eql(id) {
                total += stack.count as u32;
            }
        }
        total
    }

    #[test]
    fn a_dropped_item_is_picked_up_by_whichever_player_reaches_it() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        let mut distant = shim::player::Player::spawn(Vec3::new(60.5, 1.0, 8.5));
        let mut close_by = shim::player::Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        distant.base.id = 1;
        close_by.base.id = 2;

        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Item(item::Item::Bone), 1),
            &mut rand,
        );
        for dropped in &mut entities.items {
            dropped.pickup_delay = 0;
        }

        let roster = [
            &mut distant as *mut shim::player::Player,
            &mut close_by as *mut shim::player::Player,
        ];
        for _ in 0..40 {
            entities.tick_items(&w, &roster, &mut rand);
            if entities.items.is_empty() {
                break;
            }
        }

        assert_eq!(0, entities.items.len());
        assert!(held_count(&close_by, item::Id::Item(item::Item::Bone)) > 0);
        assert_eq!(0, held_count(&distant, item::Id::Item(item::Item::Bone)));
    }

    #[test]
    fn a_portal_breathes_four_particles_a_tick_out_of_the_face_it_presents() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(5);

        entities.spawn_portal_particles(BlockPos::new(8, 64, 8), false, &mut rand);

        assert_eq!(PORTAL_PARTICLES_PER_TICK, entities.particles.len());
        for particle in &entities.particles {
            assert_eq!(shim::particle::Kind::Portal, particle.kind);
            let from_middle = (particle.origin.x - 8.5).abs();
            approx(PORTAL_MOUTH_INSET, from_middle, 1.0e-9);
            assert!(particle.origin.y >= 64.0 && particle.origin.y < 65.0);
            assert!(particle.origin.z >= 8.0 && particle.origin.z < 9.0);
            assert!(particle.base.motion.x.abs() > particle.base.motion.y.abs());
        }
    }

    #[test]
    fn a_portal_that_runs_along_x_throws_its_particles_across_z_instead() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(5);

        entities.spawn_portal_particles(BlockPos::new(8, 64, 8), true, &mut rand);

        for particle in &entities.particles {
            approx(PORTAL_MOUTH_INSET, (particle.origin.z - 8.5).abs(), 1.0e-9);
            assert!(particle.origin.x >= 8.0 && particle.origin.x < 9.0);
            assert!(particle.base.motion.z.abs() > particle.base.motion.y.abs());
        }
    }

    #[test]
    fn fire_standing_on_the_ground_smokes_from_its_upper_half() {
        let mut world_map = shim::world::testing::flat_world(64);
        world_map.set_block(BlockPos::new(8, 64, 8), block::Block::Fire);

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(7);

        entities.spawn_fire_particles(&world_map, BlockPos::new(8, 64, 8), &mut rand);

        assert_eq!(FIRE_STANDING_PARTICLES, entities.particles.len());
        for particle in &entities.particles {
            assert!(particle.base.position.y >= 64.5);
            assert!(particle.base.position.y <= 65.0);
        }
    }

    #[test]
    fn fire_clinging_to_a_wall_smokes_along_that_wall_only() {
        let mut world_map = shim::world::World::new();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 65, 8, block::Block::Fire);
        chunk.set_block(7, 65, 8, block::Block::Planks);

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(7);

        entities.spawn_fire_particles(&world_map, BlockPos::new(8, 65, 8), &mut rand);

        assert_eq!(FIRE_EDGE_PARTICLES, entities.particles.len());
        for particle in &entities.particles {
            assert!(particle.base.position.x <= 8.1);
        }
    }

    #[test]
    fn fire_with_nothing_to_burn_beside_it_makes_no_smoke() {
        let mut world_map = shim::world::World::new();
        let chunk = world_map.create_chunk(0, 0);
        chunk.set_block(8, 65, 8, block::Block::Fire);

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(7);

        entities.spawn_fire_particles(&world_map, BlockPos::new(8, 65, 8), &mut rand);

        assert_eq!(0, entities.particles.len());
    }

    #[test]
    fn a_mob_and_the_one_riding_it_are_the_one_pair_that_never_shoves_itself_apart() {
        let mut entities = Entities::new();

        entities.spawn_spider(Vec3::new(8.5, 1.0, 8.5));
        entities.spawn_skeleton(Vec3::new(8.8, 1.0, 8.5));

        let spider = entities.mobs[0];
        let skeleton = entities.mobs[1];

        entities.push_neighbours(spider.animal);
        assert!(spider.animal().base.motion.x != 0.0);
        assert!(skeleton.animal().base.motion.x != 0.0);

        unsafe {
            (*spider.animal).base.motion = Vec3::ZERO;
            (*skeleton.animal).base.motion = Vec3::ZERO;
            (*skeleton.animal).riding = (*spider.animal).base.id;
        }

        entities.push_neighbours(spider.animal);
        assert_eq!(Vec3::ZERO, spider.animal().base.motion);
        assert_eq!(Vec3::ZERO, skeleton.animal().base.motion);
    }

    #[test]
    fn a_player_standing_in_the_line_of_sight_is_picked_and_a_dead_one_is_not() {
        let mut entities = Entities::new();

        let mut other = shim::player::Player::spawn(Vec3::new(0.0, 0.0, 3.0));
        other.base.id = entities.take_id();

        let eye = Vec3::new(0.0, 1.0, 0.0);
        let look = [0.0f32, 0.0, 1.0];
        let roster = [&mut other as *mut shim::player::Player];

        assert_eq!(
            Target::Player(other.base.id),
            entities.pick(eye, look, 4.0, &roster).unwrap()
        );

        other.health = 0;
        assert!(entities.pick(eye, look, 4.0, &roster).is_none());
    }

    #[test]
    fn whichever_of_a_player_and_an_animal_stands_nearer_is_the_one_picked() {
        let mut entities = Entities::new();

        entities.spawn_cow(Vec3::new(0.0, 1.0, 2.0));
        let cow = entities.mobs[0];

        let mut other = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 4.0));
        other.base.id = entities.take_id();

        let eye = Vec3::new(0.0, 2.0, 0.0);
        let look = [0.0f32, 0.0, 1.0];
        let roster = [&mut other as *mut shim::player::Player];

        assert_eq!(
            Target::Mob(cow.animal().base.id),
            entities.pick(eye, look, 5.0, &roster).unwrap()
        );

        other.base.position = Vec3::new(0.0, 1.0, 1.0);
        assert_eq!(
            Target::Player(other.base.id),
            entities.pick(eye, look, 5.0, &roster).unwrap()
        );
    }
}

#[cfg(test)]
mod tests_misc {
    use super::*;

    fn roster(players: &mut [&mut shim::player::Player]) -> Vec<*mut shim::player::Player> {
        players.iter_mut().map(|p| *p as *mut _).collect()
    }

    fn solo_tick(
        entities: &mut Entities,
        world_map: &mut shim::world::World,
        player: &mut shim::player::Player,
        rand: &mut JavaRandom,
    ) {
        let roster = [player as *mut shim::player::Player];
        let views = [view_of(player)];
        entities.tick_mobs(world_map, &roster, Players::of(&views), rand);
    }

    #[test]
    fn two_herds_share_one_shoving_space() {
        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.spawn_pig(Vec3::new(8.5, 1.0, 8.5));
        entities.spawn_sheep(Vec3::new(8.6, 1.0, 8.5), &mut rand);

        let mut player = shim::player::Player::spawn(Vec3::new(0.0, 1.0, 0.0));
        solo_tick(&mut entities, &mut w, &mut player, &mut rand);

        assert!(
            entities
                .first(shim::mob::PIG)
                .unwrap()
                .animal()
                .base
                .motion
                .x
                < 0.0
        );
        assert!(
            entities
                .first(shim::mob::SHEEP)
                .unwrap()
                .animal()
                .base
                .motion
                .x
                > 0.0
        );
    }

    #[test]
    fn an_arrow_resting_in_a_block_is_collected_back_into_the_quiver() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        let mut player = shim::player::Player::spawn(Vec3::new(8.5, 1.0, 8.5));

        let mut arrow = shim::arrow::Arrow {
            base: Entity::init(
                Vec3::new(8.5, 1.5, 8.5),
                shim::arrow::Arrow::SIZE,
                shim::arrow::Arrow::SIZE,
            ),
            from_player: true,
            in_ground: true,
            shake: 2,
            tile: [8, 0, 8],
            ..Default::default()
        };
        arrow.in_tile = w.get_block(BlockPos::new(8, 0, 8));
        entities.arrows.push(arrow);

        entities.tick_arrows(&w, &roster(&mut [&mut player]), &mut rand);
        assert_eq!(1, entities.arrows.len());
        assert!(player.inventory.slots[0].is_none());

        entities.tick_arrows(&w, &roster(&mut [&mut player]), &mut rand);
        assert_eq!(0, entities.arrows.len());
        assert_eq!(
            item::Id::Item(item::Item::Arrow),
            player.inventory.slots[0].unwrap().id
        );
        assert_eq!(1, player.inventory.slots[0].unwrap().count);
        assert_eq!(1, entities.pickups.len());
    }

    #[test]
    fn an_arrow_still_in_flight_is_not_collectable() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        let mut player = shim::player::Player::spawn(Vec3::new(8.5, 1.0, 8.5));
        entities.shoot_arrow(&player, &mut rand);
        entities.arrows[0].base.position = Vec3::new(8.5, 1.5, 8.5);

        entities.tick_arrows(&w, &roster(&mut [&mut player]), &mut rand);
        assert!(player.inventory.slots[0].is_none());
    }
}

#[cfg(test)]
mod tests_thrown {
    use super::*;

    fn archer(position: Vec3, yaw: f32, pitch: f32) -> shim::player::Player {
        let mut player = shim::player::Player::spawn(position);
        player.yaw = yaw;
        player.pitch = pitch;
        player
    }

    fn walled_world() -> shim::world::World {
        let mut w = shim::world::testing::flat_world(1);
        for y in 1..=4 {
            w.set_block_with_notify(BlockPos::new(12, y, 8), block::Block::Stone);
        }
        w
    }

    #[test]
    fn an_egg_thrown_at_a_wall_breaks_against_it_in_a_puff_of_shell() {
        let w = walled_world();
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), -90.0, 0.0);
        entities.throw_item(shim::thrown::Kind::Egg, &player, &mut rand);
        assert_eq!(1, entities.thrown.len());

        let roster = [&mut player as *mut shim::player::Player];
        for _ in 0..4 {
            entities.tick_thrown(&w, &roster, &mut rand);
        }

        assert_eq!(0, entities.thrown.len());
        let mut poofs: usize = 0;
        for particle in &entities.particles {
            if particle.kind == shim::particle::Kind::Slime {
                poofs += 1;
            }
        }
        assert_eq!(shim::thrown::Thrown::POOF_PARTICLES, poofs);
    }

    #[test]
    fn a_snowball_bursts_against_a_wall_and_hatches_nothing() {
        let w = walled_world();
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(5);

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), -90.0, 0.0);
        let roster = [&mut player as *mut shim::player::Player];

        for _ in 0..200 {
            entities.throw_item(shim::thrown::Kind::Snowball, &player, &mut rand);
            assert_eq!(shim::thrown::Kind::Snowball, entities.thrown[0].kind);
            for _ in 0..4 {
                entities.tick_thrown(&w, &roster, &mut rand);
            }
        }

        assert_eq!(0, entities.thrown.len());
        assert_eq!(0, entities.count_of(shim::mob::CHICKEN));
    }

    #[test]
    fn a_snowball_thrown_at_a_pig_bursts_on_it_and_leaves_it_unhurt() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        entities.spawn_pig(Vec3::new(8.5, 1.0, 12.5));
        let before = entities.first(shim::mob::PIG).unwrap().animal().health;

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), 0.0, 15.0);
        entities.throw_item(shim::thrown::Kind::Snowball, &player, &mut rand);

        let roster = [&mut player as *mut shim::player::Player];
        for _ in 0..4 {
            entities.tick_thrown(&w, &roster, &mut rand);
        }

        assert_eq!(0, entities.thrown.len());
        assert_eq!(
            before,
            entities.first(shim::mob::PIG).unwrap().animal().health
        );
    }

    #[test]
    fn an_egg_thrown_at_a_pig_bursts_on_it_and_leaves_it_unhurt() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        entities.spawn_pig(Vec3::new(8.5, 1.0, 12.5));
        let before = entities.first(shim::mob::PIG).unwrap().animal().health;

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), 0.0, 15.0);
        entities.throw_item(shim::thrown::Kind::Egg, &player, &mut rand);

        let roster = [&mut player as *mut shim::player::Player];
        for _ in 0..4 {
            entities.tick_thrown(&w, &roster, &mut rand);
        }

        assert_eq!(0, entities.thrown.len());
        assert_eq!(
            before,
            entities.first(shim::mob::PIG).unwrap().animal().health
        );
    }

    #[test]
    fn eggs_broken_against_a_wall_hatch_a_chicken_now_and_then() {
        let w = walled_world();
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(5);

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), -90.0, 0.0);
        let roster = [&mut player as *mut shim::player::Player];

        let throws = 200;
        for _ in 0..throws {
            entities.throw_item(shim::thrown::Kind::Egg, &player, &mut rand);
            for _ in 0..4 {
                entities.tick_thrown(&w, &roster, &mut rand);
            }
        }

        let hatched = entities.count_of(shim::mob::CHICKEN);
        assert!(hatched > 0);
        assert!(hatched < throws);
    }
}

#[cfg(test)]
mod tests_arrows {
    use std::ffi::c_void;

    use super::*;

    fn archer(position: Vec3, yaw: f32, pitch: f32) -> shim::player::Player {
        let mut player = shim::player::Player::spawn(position);
        player.yaw = yaw;
        player.pitch = pitch;
        player
    }

    struct SoundLog {
        keys: Vec<&'static str>,
    }

    fn log_record(
        context: *mut c_void,
        sound: shim::assets::Sound,
        _at: Vec3,
        _volume: f32,
        _pitch: f32,
    ) {
        // SAFETY: the sink context points at a live SoundLog for the call.
        let log = unsafe { &mut *(context as *mut SoundLog) };
        log.keys.push(sound.key);
    }

    fn log_ignore_record(_context: *mut c_void, _name: Option<&str>, _pos: BlockPos) {}

    fn log_index_of(log: &SoundLog, key: &str) -> Option<usize> {
        log.keys.iter().position(|heard| *heard == key)
    }

    #[test]
    fn an_arrow_shot_at_a_pig_sticks_in_it_hurts_it_and_is_gone() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        entities.spawn_pig(Vec3::new(8.5, 1.0, 12.5));
        let before = entities.first(shim::mob::PIG).unwrap().animal().health;

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), 0.0, 15.0);
        entities.shoot_arrow(&player, &mut rand);
        assert_eq!(1, entities.arrows.len());

        let roster = [&mut player as *mut shim::player::Player];
        for _ in 0..4 {
            entities.tick_arrows(&w, &roster, &mut rand);
        }

        assert_eq!(0, entities.arrows.len());
        assert_eq!(
            before - shim::arrow::Arrow::DAMAGE,
            entities.first(shim::mob::PIG).unwrap().animal().health
        );
    }

    #[test]
    fn an_arrow_is_heard_landing_both_in_a_wall_and_in_a_mob() {
        let mut w = shim::world::testing::flat_world(1);
        for y in 1..=4 {
            w.set_block_with_notify(BlockPos::new(12, y, 8), block::Block::Stone);
        }

        let mut heard = SoundLog { keys: Vec::new() };
        w.sound_sink = Some(shim::world::SoundSink {
            context: &mut heard as *mut SoundLog as *mut c_void,
            play_sound: log_record,
            play_record: log_ignore_record,
        });

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), -90.0, 0.0);
        entities.shoot_arrow(&player, &mut rand);
        let roster = [&mut player as *mut shim::player::Player];
        for _ in 0..4 {
            entities.tick_arrows(&w, &roster, &mut rand);
        }

        assert!(entities.arrows[0].in_ground);
        assert!(log_index_of(&heard, shim::assets::sounds::random::DRR.key).is_some());

        heard.keys.clear();
        entities.spawn_pig(Vec3::new(8.5, 1.0, 12.5));
        let before = entities.first(shim::mob::PIG).unwrap().animal().health;
        let mut shooter = archer(Vec3::new(8.5, 1.0, 8.5), 0.0, 15.0);
        entities.shoot_arrow(&shooter, &mut rand);
        let roster = [&mut shooter as *mut shim::player::Player];
        for _ in 0..4 {
            entities.tick_arrows(&w, &roster, &mut rand);
        }

        assert_eq!(
            before - shim::arrow::Arrow::DAMAGE,
            entities.first(shim::mob::PIG).unwrap().animal().health
        );
        assert!(log_index_of(&heard, shim::assets::sounds::random::DRR.key).is_some());
    }

    #[test]
    fn an_arrow_ignores_the_archer_who_just_fired_it() {
        let w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        let mut player = archer(Vec3::new(8.5, 1.0, 8.5), 0.0, 0.0);
        entities.shoot_arrow(&player, &mut rand);

        let chest = Vec3::new(
            player.base.position.x,
            player.base.position.y + 1.0,
            player.base.position.z,
        );
        entities.arrows[0].base.position = chest;
        entities.arrows[0].base.motion = Vec3::new(0.01, 0.0, 0.0);
        let roster = [&mut player as *mut shim::player::Player];
        for _ in 0..shim::arrow::Arrow::OWNER_GRACE_TICKS - 1 {
            entities.tick_arrows(&w, &roster, &mut rand);
            entities.arrows[0].base.position = chest;
        }
        assert_eq!(20, player.health);

        entities.tick_arrows(&w, &roster, &mut rand);
        assert_eq!(20 - shim::arrow::Arrow::DAMAGE, player.health);
    }

    #[test]
    fn with_pvp_off_an_arrow_one_player_looses_glances_off_another() {
        let mut w = shim::world::testing::flat_world(1);
        w.pvp = false;

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        let mut shooter = archer(Vec3::new(8.5, 1.0, 8.5), 0.0, 0.0);
        shooter.base.id = entities.take_id();
        let mut struck = shim::player::Player::spawn(Vec3::new(12.5, 1.0, 8.5));
        struck.base.id = entities.take_id();
        let roster = [
            &mut shooter as *mut shim::player::Player,
            &mut struck as *mut shim::player::Player,
        ];

        entities.shoot_arrow(&shooter, &mut rand);
        let chest = Vec3::new(
            struck.base.position.x,
            struck.base.position.y + 1.0,
            struck.base.position.z,
        );

        entities.arrows[0].base.position = chest;
        entities.arrows[0].base.motion = Vec3::new(0.01, 0.0, 0.0);
        entities.tick_arrows(&w, &roster, &mut rand);
        assert_eq!(20, struck.health);
        assert_eq!(1, entities.arrows.len());

        w.pvp = true;
        entities.arrows[0].base.position = chest;
        entities.arrows[0].base.motion = Vec3::new(0.01, 0.0, 0.0);
        entities.tick_arrows(&w, &roster, &mut rand);
        assert_eq!(20 - shim::arrow::Arrow::DAMAGE, struck.health);
    }

    #[test]
    fn with_pvp_off_an_arrow_a_skeleton_loosed_still_finds_the_player() {
        let mut w = shim::world::testing::flat_world(1);
        w.pvp = false;

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(1);

        entities.spawn_skeleton(Vec3::new(8.5, 1.0, 8.5));
        let bowman = entities
            .first(shim::mob::SKELETON)
            .unwrap()
            .animal()
            .base
            .id;

        let mut target = shim::player::Player::spawn(Vec3::new(12.5, 1.0, 8.5));
        target.base.id = entities.take_id();

        entities.loose(
            shim::skeleton::Shot {
                owner: bowman,
                from: Vec3::new(8.5, 2.0, 8.5),
                toward: Vec3::new(1.0, 0.0, 0.0),
            },
            &mut rand,
        );

        let chest = Vec3::new(
            target.base.position.x,
            target.base.position.y + 1.0,
            target.base.position.z,
        );
        entities.arrows[0].base.position = chest;
        entities.arrows[0].base.motion = Vec3::new(0.01, 0.0, 0.0);
        let roster = [&mut target as *mut shim::player::Player];
        entities.tick_arrows(&w, &roster, &mut rand);

        assert_eq!(20 - shim::arrow::Arrow::DAMAGE, target.health);
    }
}

/// The remaining tests of `Entities.zig` are carried over by name, but every
/// one of them drives a subsystem this crate only stubs out (mob AI, projectile
/// flight, world save/load, ...). Running them here would either panic in a
/// shim or, worse, assert nothing: they are ignored until those crates land.
#[cfg(test)]
mod tests_unported {
    // Entities.zig:2641
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and per-kind entity NBT"]
    fn a_pig_is_written_into_the_chunk_it_stands_in_and_comes_back_on_reload() {}

    // Entities.zig:2718
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and per-kind entity NBT"]
    fn a_slime_comes_back_from_its_chunk_the_size_it_went_in() {}

    // Entities.zig:2769
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and per-kind entity NBT"]
    fn dropped_items_arrows_and_paintings_come_back_with_their_chunk() {}

    // Entities.zig:3061
    #[test]
    #[ignore = "needs the unported Chicken tick and death drops (Chicken.zig); the local mob shim has no AI"]
    fn a_chicken_hands_over_both_the_egg_it_laid_and_the_feathers_it_died_leaving() {}

    // Entities.zig:3089
    #[test]
    #[ignore = "needs the unported Cow death drops (Cow.zig); the local mob shim has no AI"]
    fn a_cow_killed_by_the_world_leaves_its_hide_behind() {}

    // Entities.zig:3122
    #[test]
    #[ignore = "needs the unported Slime death split (Slime.zig); the local mob shim has no AI"]
    fn a_slain_slime_splits_into_four_of_the_next_size_down() {}

    // Entities.zig:3142
    #[test]
    #[ignore = "needs the unported Slime death drops (Slime.zig); the local mob shim has no AI"]
    fn the_smallest_slime_leaves_slimeballs_rather_than_more_slimes() {}

    // Entities.zig:3166
    #[test]
    #[ignore = "needs the unported Slime landing behaviour (Slime.zig); the local mob shim has no AI"]
    fn a_landing_slime_throws_out_eight_shards_for_every_size_step() {}

    // Entities.zig:3190
    #[test]
    #[ignore = "needs the unported Slime attack (Slime.zig); the local mob shim has no AI"]
    fn a_big_slime_hurts_and_shoves_the_player_it_lands_on() {}

    // Entities.zig:3210
    #[test]
    #[ignore = "needs the unported Slime attack (Slime.zig); the local mob shim has no AI"]
    fn the_smallest_slime_is_harmless_to_walk_into() {}

    // Entities.zig:3228
    #[test]
    #[ignore = "needs the unported Sheep death drops (Sheep.zig); the local mob shim has no AI"]
    fn the_wool_a_slain_sheep_loses_is_left_on_the_ground_in_its_own_colour() {}

    // Entities.zig:3276
    #[test]
    #[ignore = "needs the unported Animal drowning and air bookkeeping (Animal.zig)"]
    fn a_pig_that_runs_out_of_air_breathes_out_a_burst_of_bubbles() {}

    // Entities.zig:3515
    #[test]
    #[ignore = "needs the unported Minecart rail physics and pig AI (Minecart.zig, Pig.zig)"]
    fn a_rolling_empty_cart_scoops_up_a_pig_it_runs_into_and_a_chest_cart_does_not() {}

    // Entities.zig:3543
    #[test]
    #[ignore = "needs the unported Minecart rail physics (Minecart.zig)"]
    fn a_cart_is_stopped_by_whatever_is_standing_on_the_track_not_driven_through_it() {}

    // Entities.zig:3606
    #[test]
    #[ignore = "needs the unported Minecart rail physics (Minecart.zig)"]
    fn a_wrecked_cart_sets_its_passenger_down_on_top_of_where_it_stood() {}

    // Entities.zig:3633
    #[test]
    #[ignore = "needs the unported Minecart rail physics and pig AI (Minecart.zig, Pig.zig)"]
    fn a_chest_cart_bumps_a_pig_aside_instead_of_carrying_it() {}

    // Entities.zig:3726
    #[test]
    #[ignore = "needs the unported Arrow flight physics and Creeper/Skeleton AI (Arrow.zig, Skeleton.zig)"]
    fn an_arrow_a_skeleton_loosed_credits_the_skeleton_not_the_nearest_player() {}

    // Entities.zig:4346
    #[test]
    #[ignore = "needs the unported Wolf hunt AI (Wolf.zig); the local wolf shim has no behaviour"]
    fn an_untamed_wolf_that_rolls_a_hunt_takes_a_nearby_sheep_as_its_target() {}

    // Entities.zig:4369
    #[test]
    #[ignore = "needs the unported Wolf hunt AI (Wolf.zig); the local wolf shim has no behaviour"]
    fn a_sheep_out_of_range_is_never_hunted() {}

    // Entities.zig:4390
    #[test]
    #[ignore = "needs the unported Wolf hunt AI (Wolf.zig); the local wolf shim has no behaviour"]
    fn a_wolfs_bite_lands_on_the_sheep_it_is_hunting() {}

    // Entities.zig:4414
    #[test]
    #[ignore = "needs the unported Wolf hunt AI (Wolf.zig); the local wolf shim has no behaviour"]
    fn a_wolf_whose_prey_is_gone_forgets_it_rather_than_chasing_a_ghost() {}

    // Entities.zig:4444
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn hitting_one_wolf_of_a_pack_turns_the_whole_pack_on_the_player() {}

    // Entities.zig:4473
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn a_tamed_wolf_sets_on_whatever_its_owner_strikes_unless_it_is_sitting() {}

    // Entities.zig:4505
    #[test]
    #[ignore = "needs the unported Wolf attack AI (Wolf.zig); the local wolf shim has no behaviour"]
    fn an_angry_wolf_standing_on_the_player_bites_into_the_health_bar() {}

    // Entities.zig:4531
    #[test]
    #[ignore = "needs the unported Animal despawn logic (Animal.zig); the shim never despawns, so the assertion would be vacuous"]
    fn a_tamed_wolf_is_never_counted_out_of_the_world_by_distance() {}

    // Entities.zig:4552
    #[test]
    #[ignore = "needs the unported Wolf tick and shake behaviour (Wolf.zig)"]
    fn a_wolf_shaking_itself_dry_throws_water_off_its_coat() {}

    // Entities.zig:4743
    #[test]
    #[ignore = "needs the unported Slime attack (Slime.zig); the local mob shim has no AI"]
    fn a_slime_attacks_whichever_player_is_standing_on_it() {}

    // Entities.zig:4799
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn a_wolf_roused_by_one_players_blow_leaves_the_other_player_alone() {}

    // Entities.zig:4868
    #[test]
    #[ignore = "needs the unported PigZombie anger AI (PigZombie.zig); the local mob shim has no AI"]
    fn hitting_one_pig_zombie_turns_the_whole_horde_within_thirty_two_blocks_on_the_player() {}

    // Entities.zig:4905
    #[test]
    #[ignore = "needs the unported PigZombie attack AI (PigZombie.zig); the local mob shim has no AI"]
    fn a_pig_zombie_in_reach_takes_five_hearts_off_the_player_it_is_angry_at() {}

    // Entities.zig:4931
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and PigZombie NBT"]
    fn an_angry_pig_zombie_comes_back_angry_from_its_chunk() {}

    // Entities.zig:4976
    #[test]
    #[ignore = "needs the unported Zombie attack AI (Zombie.zig); the local mob shim has no AI"]
    fn a_zombie_in_reach_takes_five_hearts_off_the_player_without_being_provoked() {}

    // Entities.zig:5000
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and Zombie NBT"]
    fn a_zombie_comes_back_from_its_chunk_with_its_wounds() {}

    // Entities.zig:5042
    #[test]
    #[ignore = "needs the unported Creeper AI and explosion simulation (Creeper.zig, explosion.zig)"]
    fn a_creeper_that_reaches_the_player_blows_a_hole_in_the_world_and_leaves_no_gunpowder() {}

    // Entities.zig:5072
    #[test]
    #[ignore = "needs the unported Creeper death drops (Creeper.zig); the local mob shim has no AI"]
    fn a_creeper_killed_before_its_fuse_runs_out_leaves_its_gunpowder_behind() {}

    // Entities.zig:5125
    #[test]
    #[ignore = "needs the unported Ghast AI and Fireball spawning (Ghast.zig)"]
    fn a_ghast_draws_breath_halfway_through_its_wind_up_and_barks_as_the_fireball_leaves() {}

    // Entities.zig:5156
    #[test]
    #[ignore = "needs the unported Skeleton AI and Arrow spawning (Skeleton.zig)"]
    fn a_skeleton_that_sees_the_player_looses_a_real_arrow_into_the_world() {}

    // Entities.zig:5187
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and Skeleton drops"]
    fn a_skeleton_comes_back_from_its_chunk_and_leaves_arrows_and_bones_when_killed() {}

    // Entities.zig:5253
    #[test]
    #[ignore = "needs the unported Spider attack AI (Spider.zig); the local mob shim has no AI"]
    fn a_spider_bites_the_player_it_caught_in_the_dark() {}

    // Entities.zig:5277
    #[test]
    #[ignore = "needs the unported world save/load round trip (save.zig, chunk_nbt.zig, TerrainGenerator) and Spider NBT"]
    fn a_spider_comes_back_from_its_chunk_still_able_to_climb() {}

    // Entities.zig:5513
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn a_tamed_wolf_sets_on_whatever_just_hurt_its_owner_sitting_or_not() {}

    // Entities.zig:5549
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn a_wolf_sitting_when_its_owner_throws_the_punch_stays_put() {}

    // Entities.zig:5580
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn punching_a_creeper_leaves_the_pack_out_of_it() {}

    // Entities.zig:5609
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn a_players_own_wolf_biting_them_does_not_set_the_rest_of_the_pack_on_it() {}

    // Entities.zig:5636
    #[test]
    #[ignore = "needs the unported Wolf pack alert (Wolf.zig); the shim's alert_owned is a no-op, so the assertions would be vacuous"]
    fn with_pvp_off_a_punch_does_not_set_the_struck_players_wolves_on_the_puncher() {}
}
