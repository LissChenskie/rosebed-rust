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
//! `rosebed-core` plus the real workspace ports that cover the modules
//! `Entities.zig` imports: `rosebed-block` (block), `rosebed-item` /
//! `rosebed-inventory` (item, inventory), `rosebed-world` (World, Chunk),
//! `rosebed-achievements`, `rosebed-game-physics` (physics, raycast),
//! `rosebed-entity` (Entity), `rosebed-player` (Name and body dimensions),
//! `rosebed-animal` (Animal and Attacker), `rosebed-animals` (sheep drops),
//! `rosebed-mobs` (mob ids), `rosebed-monsters` (skeleton shot),
//! `rosebed-monsters-rare` (ghast shot), `rosebed-entities-misc` (painting art
//! and lightning constants), `rosebed-vehicles` (boat and minecart),
//! `rosebed-projectiles` (arrow, thrown, fireball, projectile helpers) and
//! `rosebed-entity-fx` (particle, fish hook, pickup effect). The remaining
//! pieces are still stood in for by the local [`shim`] module at the bottom of
//! this file, each marked `// PORT-STUB:` with the Zig source it was extracted
//! from and why it was kept.

use rosebed_achievements::achievements;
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
                    if entity.base.id == entity::NO_ID {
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
            if hung.id == entity::NO_ID {
                hung.id = self.next_entity_id;
                self.next_entity_id += 1;
            }
        }
    }

    pub fn mob_by_id(&self, id: entity::Id) -> Option<Mob> {
        self.mobs
            .iter()
            .copied()
            .find(|entry| unsafe { (&*entry.animal).base.id } == id)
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
        let mut hook = shim::fish_hook::cast_by(player, rand);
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
                    self.particles.push(shim::particle::spawn_splash(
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
                    id: item::Id::Item(item::Item::fish_raw),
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
        let mut cart = shim::minecart::spawn(
            Vec3::new(
                position.x,
                position.y - shim::minecart::Y_OFFSET,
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
        let mut boat = shim::boat::spawn(Vec3::new(position.x, position.y + shim::boat::Y_OFFSET, position.z));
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
            (&mut *animal).base.id = self.take_id();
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
            (&mut *animal).base.id = id;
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
        name: String::from_utf8_lossy(player.name.text()).into_owned(),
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
            let mut wool = shim::item_entity::ItemEntity::spawn(position, shim::sheep::stack(drops), rand);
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
            if shim::painting::fits(&self.paintings[index], world_map, &self.paintings, Some(index)) {
                continue;
            }

            let fallen = self.paintings.remove(index);
            self.drop_stack_at(
                fallen.position,
                Stack {
                    id: item::Id::Item(item::Item::painting),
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
        item::Item::egg => Some(shim::thrown::Kind::Egg),
        item::Item::snowball => Some(shim::thrown::Kind::Snowball),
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
                item::Item::arrow | item::Item::egg | item::Item::snowball => Some(id),
                _ => None,
            },
            item::Id::Block(_) => None,
        };
        let heading = Vec3::new(dx, DISPENSE_SHOT_LIFT, dz);

        if shot_item == Some(item::Item::arrow) {
            let mut arrow = shim::arrow::loosed_by(
                entity::NO_ID,
                muzzle,
                heading,
                DISPENSE_SHOT_SPEED,
                DISPENSE_SHOT_SPREAD,
                rand,
            );
            arrow.from_player = true;
            self.arrows.push(arrow);
        } else if let Some(kind) = thrown_kind(shot_item) {
            self.thrown.push(shim::thrown::dispensed_from(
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
                .push(shim::particle::spawn_smoke(at, drift, rand));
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
                self.particles.push(shim::particle::spawn_smoke(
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
                    let mut shard = shim::particle::spawn(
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
            shim::particle::spawn(Vec3::new(px, py, pz), Vec3::ZERO, tile, rand);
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
            .push(shim::particle::spawn_smoke(position, still, rand));
        self.particles
            .push(shim::particle::spawn_flame(position, still, rand));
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
            self.particles.push(shim::particle::spawn_smoke(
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
                .push(shim::particle::spawn_large_smoke(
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
                        .push(shim::particle::spawn_large_smoke(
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
                        .push(shim::particle::spawn_large_smoke(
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
                        .push(shim::particle::spawn_large_smoke(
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
                        .push(shim::particle::spawn_large_smoke(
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
                        .push(shim::particle::spawn_large_smoke(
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
                .push(shim::particle::spawn_large_smoke(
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

            self.particles.push(shim::particle::spawn_portal(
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
        self.particles.push(shim::particle::spawn_reddust(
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
        self.particles.push(shim::particle::spawn_reddust(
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
                block::repeater_torch_offsets[block::repeater_delay(metadata) as usize] as f64;
            match block::repeater_facing(metadata) {
                0 => across = offset,
                1 => along = -offset,
                2 => across = -offset,
                3 => along = offset,
                _ => {}
            }
        }

        let position = Vec3::new(centre_x + along, centre_y, centre_z + across);
        self.particles.push(shim::particle::spawn_reddust(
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

            self.particles.push(shim::particle::spawn_reddust(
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
            .push(shim::particle::spawn_smoke(position, still, rand));
        self.particles
            .push(shim::particle::spawn_flame(position, still, rand));
    }

    pub fn tick_particles(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let mut i: usize = 0;
        while i < self.particles.len() {
            self.particles[i].tick(world_map, rand);
            let particle = self.particles[i].clone();
            if particle.is_expired() {
                self.particles.swap_remove(i);
                continue;
            }
            i += 1;
            if particle.kind == shim::particle::Kind::Lava {
                let progress = particle.age as f32 / particle.max_age as f32;
                if rand.next_float() > progress {
                    self.particles.push(shim::particle::spawn_smoke(
                        particle.base.position,
                        particle.base.motion,
                        rand,
                    ));
                }
            }
        }
    }

    pub fn spawn_water_splash(&mut self, world_map: &World, base: &Entity, rand: &mut JavaRandom) {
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
            self.particles.push(shim::particle::spawn_bubble(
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
            self.particles.push(shim::particle::spawn_splash(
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
            self.particles.push(shim::particle::spawn_bubble(
                Vec3::new(position.x + dx, position.y + dy, position.z + dz),
                motion,
                rand,
            ));
        }
    }
}

impl Entities {
    pub fn loose(&mut self, shot: shim::skeleton::Shot, rand: &mut JavaRandom) {
        self.arrows.push(shim::arrow::loosed_by(
            shot.owner,
            shot.from,
            shot.toward,
            shim::skeleton::ARROW_SPEED,
            shim::skeleton::ARROW_SPREAD,
            rand,
        ));
    }

    pub fn shoot_arrow(&mut self, player: &shim::player::Player, rand: &mut JavaRandom) {
        self.arrows.push(shim::arrow::shot_by(player, rand));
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
                shim::arrow::HIT_BORDER,
                shim::arrow::HIT_BORDER,
                shim::arrow::HIT_BORDER,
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

        let shielded = arrow.ticks_in_air < shim::arrow::OWNER_GRACE_TICKS;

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
        if from.player != entity::NO_ID {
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

            let reach = shim::minecart::SPEED_CAP + CART_OBSTACLE_REACH;
            let rolling = self.minecarts[index].base.clone();
            let swept = rolling
                .bounding_box()
                .add_coord(rolling.motion.x, rolling.motion.y, rolling.motion.z)
                .expand(reach, CART_OBSTACLE_REACH, reach);
            self.gather_obstacles(&mut obstacles, roster, swept, rolling.id);

            let step = {
                let cart = &mut self.minecarts[index];
                cart.tick(world_map, &obstacles, cart.rider != entity::NO_ID)
            };
            if self.minecarts[index].base.remote.is_none()
                && shim::physics::touches_block(
                    world_map,
                    self.minecarts[index].base.bounding_box(),
                    block::Block::cactus,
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
                    cart.base.position.y + shim::minecart::Y_OFFSET + 0.8,
                    cart.base.position.z,
                );
                self.particles
                    .push(shim::particle::spawn_large_smoke(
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
                self.release_rider(wreck.rider, wreck.base.clone());
                self.minecarts.remove(index);
                self.break_up_minecart(wreck, rand);
                continue;
            }
            index += 1;
        }
    }

    fn jostle_bystanders(&mut self, index: usize, roster: &[*mut shim::player::Player]) {
        let reach = shim::minecart::COLLISION_REACH;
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
            if animal.riding == entity::NO_ID && cart.would_scoop() {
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
        let reach = shim::minecart::COLLISION_REACH;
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
        if rider != entity::NO_ID && rider != passenger {
            let mut seated = match self.mob_by_id(rider) {
                Some(seated) => seated,
                None => return false,
            };
            seated.animal_mut().riding = entity::NO_ID;
        }
        for other in &mut self.minecarts {
            if other.rider == passenger {
                other.rider = entity::NO_ID;
            }
        }
        self.minecarts[cart_index].rider = passenger;
        true
    }

    pub fn release_rider(&mut self, id: entity::Id, mount: Entity) {
        if id == entity::NO_ID {
            return;
        }
        for mob_index in 0..self.mobs.len() {
            // SAFETY: the entry owns a live allocation while it stays listed.
            let animal = unsafe { &mut *self.mobs[mob_index].animal };
            if animal.base.id != id {
                continue;
            }
            animal.riding = entity::NO_ID;
            animal.base.position = entity::dismount_position(&mount);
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
                id: item::Id::Item(item::Item::minecart),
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
                    // PORT-STUB: the real cart stores `rosebed-block`'s
                    // stack pair; its numeric id is the same registry index.
                    id: item::Id::from_numeric(stack.id.numeric()),
                    count: stack.count,
                    meta: stack.meta,
                },
                rand,
            );
        }

        if cart.kind == shim::minecart::Kind::Empty {
            return;
        }
        let extra = item::Id::from_numeric(shim::minecart::Minecart::dropped_item(cart.kind).numeric());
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
        let reach = shim::boat::COLLISION_REACH;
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

        for _ in 0..shim::boat::PLANK_DROPS {
            self.drop_stack(
                BlockPos::new(x, y, z),
                Stack {
                    id: item::Id::Block(block::Block::planks),
                    count: 1,
                    meta: 0,
                },
                rand,
            );
        }
        for _ in 0..shim::boat::STICK_DROPS {
            self.drop_stack(
                BlockPos::new(x, y, z),
                Stack {
                    id: item::Id::Item(item::Item::stick),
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
                    block::Block::cactus,
                )
            {
                let _ = self.boats[index].hurt(CACTUS_DAMAGE);
            }

            for _ in 0..shim::boat::Boat::wake_count(step.speed) {
                let wake = self.boats[index].wake_at(rand);
                self.particles.push(shim::particle::spawn_splash(
                    wake.position,
                    wake.motion,
                    rand,
                ));
            }

            self.shove_boats(index);

            for corner in 0..4 {
                let cell = self.boats[index].crushed_snow(corner);
                let pos = BlockPos::new(cell[0], cell[1], cell[2]);
                if world_map.get_block(pos) != block::Block::snow_layer {
                    continue;
                }
                world_map.set_block_with_notify(pos, block::Block::air);
            }

            if self.boats[index].dead {
                let wreck = self.boats.remove(index);
                if step.broke_up || wreck.damage > shim::boat::BREAK_DAMAGE {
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
        shim::arrow::IMPACT_VOLUME,
        shim::arrow::impact_pitch(rand),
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
                            shim::arrow::DAMAGE,
                            source,
                            rand,
                        ),
                        ArrowStrike::Player(id) => {
                            let mut landed = false;
                            if let Some(struck) = player_by_id(roster, id) {
                                if !(!world_map.pvp && self.arrows[i].from_player) {
                                    let absorbed = struck.absorbs_hit(shim::arrow::DAMAGE);
                                    if world_map
                                        .difficulty
                                        .scale_hostile_damage(shim::arrow::DAMAGE)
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
                                        shim::arrow::DAMAGE,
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
                    for _ in 0..shim::arrow::BUBBLES_PER_TRAIL {
                        self.particles.push(shim::particle::spawn_bubble(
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
                    id: item::Id::Item(item::Item::arrow),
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
                        .push(shim::pickup_fx::spawn(collected));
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
        self.fireballs.push(shim::fireball::shot_by(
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
        let spent = ball.ticks_in_air >= shim::fireball::OWNER_GRACE_TICKS;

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
                shim::fireball::HIT_BORDER,
                shim::fireball::HIT_BORDER,
                shim::fireball::HIT_BORDER,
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
                shim::fireball::HIT_BORDER,
                shim::fireball::HIT_BORDER,
                shim::fireball::HIT_BORDER,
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
                    shim::fireball::EXPLOSION_SIZE,
                    shim::fireball::EXPLOSION_IS_FLAMING,
                    rand,
                );
                ball.dead = true;
            }

            if let Some(trail) = ball.fly() {
                for _ in 0..shim::fireball::BUBBLES_PER_TRAIL {
                    self.particles.push(shim::particle::spawn_bubble(
                        trail.position,
                        trail.drift,
                        rand,
                    ));
                }
            }
            self.particles.push(shim::particle::spawn_smoke(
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
            .push(shim::thrown::thrown_by(kind, player, rand));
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
        let spent = projectile.ticks_in_air >= shim::thrown::OWNER_GRACE_TICKS;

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
                shim::thrown::HIT_BORDER,
                shim::thrown::HIT_BORDER,
                shim::thrown::HIT_BORDER,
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
                shim::thrown::HIT_BORDER,
                shim::thrown::HIT_BORDER,
                shim::thrown::HIT_BORDER,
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
                    for _ in 0..shim::thrown::hatched(rand) {
                        self.spawn_chicken(broken, rand);
                    }
                }
                for _ in 0..shim::thrown::POOF_PARTICLES {
                    self.particles
                        .push(shim::particle::spawn_item_poof(
                            broken,
                            item::Item::snowball,
                            rand,
                        ));
                }
                projectile.dead = true;
            }

            if let Some(trail) = projectile.fly() {
                for _ in 0..shim::thrown::BUBBLES_PER_TRAIL {
                    self.particles.push(shim::particle::spawn_bubble(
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
        self.particles.push(shim::particle::spawn_splash(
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
                shim::particle::spawn_heart(at, rand)
            } else {
                shim::particle::spawn_smoke(at, drift, rand)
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
                    if collected.eql(item::Id::Block(block::Block::log)) {
                        player.earn(achievements::Id::MineWood);
                    }
                    if collected.eql(item::Id::Item(item::Item::leather)) {
                        player.earn(achievements::Id::KillCow);
                    }
                    world_map.play_sound_effect(
                        self.items[i].base.position,
                        shim::assets::sounds::random::POP,
                        shim::item_entity::ItemEntity::PICKUP_VOLUME,
                        shim::item_entity::ItemEntity::pickup_pitch(rand),
                    );
                    self.items[i].stack.count = leftover;
                    self.pickups
                        .push(shim::pickup_fx::spawn(self.items[i].clone()));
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
                    (&mut *zombie).yaw = facing;
                    (&mut *zombie).prev_yaw = facing;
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
    floor_double(coordinate).div_euclid(shim::world::CHUNK_WIDTH)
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
            out.push(shim::world::entity_nbt::store_item(&it.to_record()));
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
            out.push(shim::world::entity_nbt::store_arrow(
                &shim::arrow::to_record(arrow),
            ));
        }
        for painting in &self.paintings {
            if chunk_of(painting.position.x) != chunk_x || chunk_of(painting.position.z) != chunk_z
            {
                continue;
            }
            out.push(shim::world::entity_nbt::store_painting(
                &shim::painting::to_record(painting),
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
            out.push(shim::world::entity_nbt::store_boat(
                &shim::boat::to_record(boat),
            ));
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
            out.push(shim::world::entity_nbt::store_minecart(
                &shim::minecart::to_record(cart),
            ));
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
            let mut item = shim::item_entity::ItemEntity::from_record(record);
            item.base.id = self.take_id();
            self.items.push(item);
        } else if let Some(record) = shim::world::entity_nbt::load_arrow(&entity) {
            let mut arrow = shim::arrow::from_record(record);
            arrow.base.id = self.take_id();
            self.arrows.push(arrow);
        } else if let Some(record) = shim::world::entity_nbt::load_painting(&entity) {
            if let Some(painting) = shim::painting::from_record(record) {
                self.spawn_painting(painting);
            }
        } else if let Some(record) = shim::world::entity_nbt::load_boat(&entity) {
            let mut boat = shim::boat::from_record(record);
            boat.base.id = self.take_id();
            self.boats.push(boat);
        } else if let Some(record) = shim::world::entity_nbt::load_minecart(&entity) {
            let mut cart = shim::minecart::from_record(record);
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
            context: self as *mut Entities as *mut (),
            collect: |context, chunk_x, chunk_z, out| {
                // SAFETY: the context is the `Entities` that handed out this io.
                unsafe {
                    (*(context as *mut Entities)).collect_chunk_entities(chunk_x, chunk_z, out)
                }
            },
            restore: |context, entity| {
                // SAFETY: the context is the `Entities` that handed out this io.
                unsafe { (*(context as *mut Entities)).restore_chunk_entity(entity) }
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
            unsafe { (&*animal).base.bounding_box() }.expand(MOB_PUSH_REACH, 0.0, MOB_PUSH_REACH);
        for index in 0..self.mobs.len() {
            let entry = self.mobs[index];
            if entry.animal == animal {
                continue;
            }
            // SAFETY: the entry owns a live allocation while it stays listed.
            let other = unsafe { &mut *entry.animal };
            if other.riding == unsafe { (&*animal).base.id }
                || unsafe { (&*animal).riding } == other.base.id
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
                block::Block::cactus,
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
                            slain_by.earn(achievements::Id::KillEnemy);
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

            self.particles.push(shim::particle::spawn_slime(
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
    if stored == block::Block::air || stored == block::Block::piston_moving {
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
    //! Local stand-ins for the rosebed modules `Entities.zig` imports that
    //! could not be swapped for a real workspace port. Each submodule names
    //! the Zig source it was extracted from, and the ones that are still
    //! stubs are marked `// PORT-STUB:` with the reason.

    // Shims keep the original's full signature even where a parameter is not
    // used by the stand-in body.
    #![allow(unused_imports, dead_code)]

    pub mod assets {
        //! Adapter over the generated `rosebed-assets` registry for
        //! `Entities.zig`'s `assets` import.
        //!
        //! `rosebed-assets` embeds `rust/assets/` and generates the same
        //! nested module tree the Zig build wrote to `src/assets/root.zig`,
        //! including the grouped `sounds.<group>.<name>` entries of type
        //! [`rosebed_assets::Sound`] (`Sound { key, variants }`).
        //!
        //! The manager only hands the key to `World`'s `SoundSink`, whose
        //! callback takes `rosebed-world`'s key-only [`Sound`], so each
        //! constant below adapts a generated registry entry to that shape;
        //! the audio variants stay with `rosebed-assets`. The historical
        //! upper-case names are kept as aliases next to the generated
        //! lower-case re-exports.

        pub use rosebed_assets::{Asset, IS_STUB};
        pub use rosebed_world::assets_shim::Sound;

        pub mod sounds {
            pub mod random {
                pub use rosebed_assets::sounds::random::*;

                use crate::entities::shim::assets::Sound;

                pub const SPLASH: Sound = Sound::from_asset(rosebed_assets::sounds::random::splash);
                pub const DRR: Sound = Sound::from_asset(rosebed_assets::sounds::random::drr);
                pub const POP: Sound = Sound::from_asset(rosebed_assets::sounds::random::pop);
                pub const EXPLODE: Sound = Sound::from_asset(rosebed_assets::sounds::random::explode);
                pub const FIZZ: Sound = Sound::from_asset(rosebed_assets::sounds::random::fizz);
            }

            pub mod ambient {
                pub mod weather {
                    pub use rosebed_assets::sounds::ambient::weather::*;

                    use crate::entities::shim::assets::Sound;

                    pub const THUNDER: Sound =
                        Sound::from_asset(rosebed_assets::sounds::ambient::weather::thunder);
                }
            }

            pub mod mob {
                pub mod ghast {
                    pub use rosebed_assets::sounds::mob::ghast::*;

                    use crate::entities::shim::assets::Sound;

                    pub const CHARGE: Sound =
                        Sound::from_asset(rosebed_assets::sounds::mob::ghast::charge);
                    pub const FIREBALL: Sound =
                        Sound::from_asset(rosebed_assets::sounds::mob::ghast::fireball);
                }
            }
        }
    }

    pub mod block {
        //! The real `rosebed-block` port of `src/world/block.zig`.

        pub use rosebed_block::block::*;
    }

    pub mod item {
        //! The real item registry (`rosebed-item`) and the `Id`/`Stack` pair
        //! `rosebed-inventory` builds on top of it.

        pub use rosebed_inventory::inventory::{Id, Stack};
        pub use rosebed_item::item::Item;
    }

    pub mod entity {
        //! The real `rosebed-entity` port of `src/game/Entity.zig`.

        pub use rosebed_entity::entity::{
            dismount_position, step_fire_contact, Entity, FireContact, Id, Moved, Remote, NO_ID,
        };

        use rosebed_core::math::Vec3;

        /// Rust stand-in for Zig's struct-literal defaults: the real
        /// `Entity` has no `Default` (it owns more state than the reduced
        /// stand-in did), so an empty body is an explicit `init`.
        pub fn empty() -> Entity {
            Entity::init(Vec3::ZERO, 0.0, 0.0)
        }
    }
    pub mod animal {
        //! Adapter over the real `rosebed-animal` port of
        //! `src/game/entity/Animal.zig`.
        //!
        //! PORT-STUB: [`Animal`] wraps the real body and adds the only Sheep
        //! state this manager reads (fleece colour and the sheared flag),
        //! because in the real tree those live on `rosebed-animals`' `Sheep` 
        //! rather than on `Animal`. `PlayerView` keeps an owned name because
        //! the roster's shim `Player` carries one, so `Players` wraps it too;
        //! the attacker shape is the real one.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        pub use rosebed_animal::animal::Attacker;

        use super::entity::{self, Entity};
        use super::item::Item;
        use super::sheep;
        use super::world::World;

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

        /// The real animal body plus the Sheep state this manager reads.
        ///
        /// PORT-STUB: in the real tree the fleece colour and sheared flag
        /// live on `rosebed-animals`' `Sheep`, not on `Animal`; the manager
        /// lists one body type for every mob, so they ride along here.
        pub struct Animal {
            inner: rosebed_animal::animal::Animal,
            pub fleece_color: u8,
            pub sheared: bool,
        }

        impl std::ops::Deref for Animal {
            type Target = rosebed_animal::animal::Animal;

            fn deref(&self) -> &Self::Target {
                &self.inner
            }
        }

        impl std::ops::DerefMut for Animal {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.inner
            }
        }

        impl Animal {
            pub fn spawn_simple(
                position: Vec3,
                width: f64,
                height: f64,
                max_health: i32,
            ) -> Animal {
                Animal {
                    inner: rosebed_animal::animal::spawn(
                        position,
                        rosebed_animal::animal::Spec {
                            width,
                            height,
                            max_health,
                            ..Default::default()
                        },
                    ),
                    fleece_color: 0,
                    sheared: false,
                }
            }

            /// PORT-STUB: the Sheep body's `shear`, kept on the shared Animal
            /// because the manager lists one body type for every mob.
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

    pub mod inventory {
        //! The real `rosebed-inventory` port of `src/game/Inventory.zig`.

        pub use rosebed_inventory::inventory::Inventory;
    }
    pub mod player {
        //! PARTIAL: `Name` and the body dimensions are the real
        //! `rosebed-player` types.
        //!
        //! PORT-STUB: `rosebed-player` ports `src/game/Player.zig`, but its
        //! `AchievementSet` is a fixed bitset without the `count` the ported
        //! tests inspect, and its `Player` owns a full tick/AI surface. The
        //! manager keeps the reduced player shape those tests drive.

        use rosebed_achievements::achievements;
        use rosebed_core::math::Vec3;

        use super::entity::{self, Entity};
        use super::inventory::Inventory;
        use super::world::World;

        pub use rosebed_player::player::Name;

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

        #[derive(Clone)]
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
            pub const WIDTH: f64 = rosebed_player::player::WIDTH;
            pub const HEIGHT: f64 = rosebed_player::player::HEIGHT;
            pub const EYE_HEIGHT: f64 = rosebed_player::player::EYE_HEIGHT;

            pub fn spawn(position: Vec3) -> Player {
                Player {
                    base: Entity::init(position, Self::WIDTH, Self::HEIGHT),
                    yaw: 0.0,
                    pitch: 0.0,
                    health: rosebed_player::player::MAX_HEALTH,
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

            /// Adapter for the real entity kinds: they launch from
            /// `rosebed-player`'s `Player`, while the manager roster holds
            /// this reduced shim. Only the launch inputs (position, id and
            /// look angles) cross over.
            pub fn as_real(&self) -> rosebed_player::player::Player {
                let mut real = rosebed_player::player::Player::spawn(self.base.position);
                real.base.id = self.base.id;
                real.yaw = self.yaw;
                real.pitch = self.pitch;
                real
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
        //! The real `rosebed-projectiles` port of
        //! `src/game/entity/projectile.zig`.

        pub use rosebed_projectiles::projectile::*;
    }

    pub mod raycast {
        //! The real `rosebed-game-physics` port of `src/game/raycast.zig`.

        pub use rosebed_game_physics::raycast::*;
    }

    pub mod world {
        //! Adapter over the real `rosebed-world` port of `src/world/World.zig`.
        //!
        //! `World`, `Chunk`, `Difficulty`, `PistonShove`, `piston::Moving`,
        //! `SoundSink`, `EntityIo`, the weather types, NBT and the per-kind
        //! entity records are the real ports. Only the dispenser payload stays
        //! local: `rosebed-world`'s `Dispensed` carries its own `Stack` shim,
        //! which is a different item identity than this manager's.

        pub use rosebed_chunk::chunk::Chunk;
        pub use rosebed_core::world::block_pos::BlockPos;
        pub use rosebed_core::world::java_random::JavaRandom;
        pub use rosebed_core::world::weather::{FLASH_TICKS, Weather};
        pub use rosebed_world::world::{Difficulty, EntityIo, PistonShove, SoundSink, World};

        pub use super::block::{Block, Side};
        pub use super::item::{Id, Item, Stack};

        /// `Chunk.WIDTH` as the entity code's `i32` chunk coordinates.
        pub const CHUNK_WIDTH: i32 = rosebed_chunk::chunk::WIDTH as i32;

        /// PORT-STUB: the dispenser payload the entity manager accepts. The
        /// real `rosebed-world` `Dispensed` carries `rosebed-world`'s own
        /// `Stack` shim, which is a different item identity than the one this
        /// manager uses.
        #[derive(Clone, Copy)]
        pub struct Dispensed {
            pub pos: BlockPos,
            pub step: [i32; 2],
            pub stack: Stack,
        }

        /// The lit-TNT payload the entity manager accepts, from the real
        /// `rosebed-world` port.
        pub use rosebed_world::world::PrimedTnt;

        pub mod piston {
            //! `piston.zig`'s `Moving`, from the real `rosebed-world` port.

            pub use rosebed_world::tile_shims::piston::Moving;
        }

        pub mod nbt {
            //! The real `rosebed_core::world::nbt` port of `src/world/nbt.zig`.

            pub use rosebed_core::world::nbt::*;

            /// Rust NBT owns its buffers, so dropping the tag is the deinit.
            pub fn deinit(_tag: &mut Tag) {}
        }

        pub mod entity_nbt {
            //! The real `rosebed-entity-nbt` port of
            //! `src/world/entity_nbt.zig`: the per-kind records plus their
            //! store/load functions over the real NBT.

            pub use rosebed_entity_nbt::entity_nbt::*;
        }

        pub mod redstone {
            //! `src/world/redstone.zig`'s detector-rail hook, ported over the
            //! real `rosebed-world` world (`rosebed-redstone` keeps the same
            //! logic but is typed over its own world shim).

            use rosebed_core::math::util::floor_double;
            use rosebed_core::math::Aabb;
            use rosebed_core::world::block_pos::BlockPos;

            use super::super::block::{Block, rail_flag_bit, rail_shape_mask};
            use super::World;

            const DETECTOR_INSET: f64 = 2.0 / 16.0;
            const DETECTOR_HEIGHT: f64 = 0.25;

            pub fn detector_box(pos: BlockPos) -> Aabb {
                let fx: f64 = f64::from(pos.x);
                let fy: f64 = f64::from(pos.y);
                let fz: f64 = f64::from(pos.z);
                Aabb::new(
                    fx + DETECTOR_INSET,
                    fy,
                    fz + DETECTOR_INSET,
                    fx + 1.0 - DETECTOR_INSET,
                    fy + DETECTOR_HEIGHT,
                    fz + 1.0 - DETECTOR_INSET,
                )
            }

            pub fn on_minecart_over_rail(world_map: &mut World, cart: Aabb) {
                let min_x = floor_double(cart.min_x);
                let max_x = floor_double(cart.max_x);
                let min_y = floor_double(cart.min_y);
                let max_y = floor_double(cart.max_y);
                let min_z = floor_double(cart.min_z);
                let max_z = floor_double(cart.max_z);
                for x in min_x..=max_x {
                    for y in min_y..=max_y {
                        for z in min_z..=max_z {
                            let pos = BlockPos::new(x, y, z);
                            if world_map.get_block(pos) != Block::rail_detector {
                                continue;
                            }
                            if !detector_box(pos).intersects(cart) {
                                continue;
                            }
                            set_detector_rail(world_map, pos, true);
                        }
                    }
                }
            }

            fn set_detector_rail(world_map: &mut World, pos: BlockPos, occupied: bool) {
                let metadata = world_map.get_block_metadata(pos);
                let live = metadata & rail_flag_bit != 0;

                if occupied && !live {
                    world_map.set_block_metadata_with_notify(pos, metadata | rail_flag_bit);
                    world_map.notify_blocks_of_neighbor_change(pos, Block::rail_detector);
                    world_map.notify_blocks_of_neighbor_change(
                        pos.offset(0, -1, 0),
                        Block::rail_detector,
                    );
                }

                if !occupied && live {
                    world_map.set_block_metadata_with_notify(pos, metadata & rail_shape_mask);
                    world_map.notify_blocks_of_neighbor_change(pos, Block::rail_detector);
                    world_map.notify_blocks_of_neighbor_change(
                        pos.offset(0, -1, 0),
                        Block::rail_detector,
                    );
                }

                if occupied {
                    world_map.schedule_block_update(
                        pos,
                        Block::rail_detector,
                        Block::rail_detector.tick_rate(),
                    );
                }
            }
        }

        pub mod testing {
            //! `flatWorld` from `src/world/testing.zig`, over the real World.

            use rosebed_chunk::chunk::{HEIGHT, WIDTH};

            use super::super::block::Block;
            use super::World;

            pub fn flat_world(floor_height: u32) -> World {
                let mut w = World::new();
                let chunk = w.create_chunk(0, 0);
                let floor = (floor_height as usize).min(HEIGHT);
                for x in 0..WIDTH {
                    for z in 0..WIDTH {
                        for y in 0..floor {
                            chunk.set_block(x as u32, y as u32, z as u32, Block::stone);
                        }
                    }
                }
                w
            }
        }
    }

    pub mod physics {
        //! The real `rosebed-game-physics` port of `src/game/physics.zig`.

        pub use rosebed_game_physics::physics::*;
    }

    pub mod explosion {
        //! `src/game/explosion.zig`, over the manager's entity lists and the
        //! real `rosebed-world` world.

        use std::collections::HashSet;

        use rosebed_core::math::util;
        use rosebed_core::math::{Aabb, Vec3};
        use rosebed_core::world::block_pos::BlockPos;
        use rosebed_core::world::java_random::JavaRandom;

        use super::super::Entities;
        use super::assets;
        use super::block::Block;
        use super::entity::Entity;
        use super::particle;
        use super::player::Player;
        use super::raycast;
        use super::world::World;

        pub const SHELL_RESOLUTION: usize = 16;
        pub const RAY_STEP: f32 = 0.3;
        pub const RAY_FALLOFF: f32 = 12.0 / 16.0;
        pub const STRENGTH_SPREAD_LOW: f32 = 0.7;
        pub const STRENGTH_SPREAD_HIGH: f32 = 0.6;
        pub const DAMAGE_RADIUS_SCALE: f32 = 2.0;
        pub const DAMAGE_SCALE: f64 = 8.0;
        pub const DROP_CHANCE: f32 = 0.3;
        pub const FIRE_CHANCE: i32 = 3;
        pub const PARTICLE_SPREAD: f64 = 0.5;
        pub const PARTICLE_FALLOFF: f64 = 0.1;
        pub const BLAST_VOLUME: f32 = 4.0;
        pub const BLAST_PITCH_SPREAD: f32 = 0.2;
        pub const BLAST_PITCH_SCALE: f32 = 0.7;

        const TNT_FUSE_TICKS: i32 = 80;

        pub fn blast_pitch(rand: &mut JavaRandom) -> f32 {
            (1.0 + (rand.next_float() - rand.next_float()) * BLAST_PITCH_SPREAD)
                * BLAST_PITCH_SCALE
        }

        pub type Destroyed = Vec<BlockPos>;

        #[allow(clippy::too_many_arguments)]
        pub fn detonate(
            entities: &mut Entities,
            world_map: &mut World,
            roster: &[*mut Player],
            at: Vec3,
            size: f32,
            flaming: bool,
            rand: &mut JavaRandom,
        ) {
            let mut destroyed: Destroyed = Vec::new();

            carve_blocks(world_map, at, size, rand, &mut destroyed);
            throw_entities(entities, world_map, roster, at, size, rand);
            if flaming {
                light_fires(world_map, &destroyed, rand);
            }
            world_map.play_sound_effect(
                at,
                assets::sounds::random::EXPLODE,
                BLAST_VOLUME,
                blast_pitch(rand),
            );
            scatter_rubble(entities, world_map, at, size, &destroyed, rand);
            entities.record_blast(at, size, &destroyed);
        }

        fn carve_blocks(
            world_map: &World,
            at: Vec3,
            size: f32,
            rand: &mut JavaRandom,
            destroyed: &mut Destroyed,
        ) {
            let mut seen: HashSet<BlockPos> = HashSet::new();

            let span: f32 = (SHELL_RESOLUTION - 1) as f32;
            for ix in 0..SHELL_RESOLUTION {
                for iy in 0..SHELL_RESOLUTION {
                    for iz in 0..SHELL_RESOLUTION {
                        if !on_shell(ix, iy, iz) {
                            continue;
                        }

                        let mut dx: f64 = (ix as f32 / span * 2.0 - 1.0) as f64;
                        let mut dy: f64 = (iy as f32 / span * 2.0 - 1.0) as f64;
                        let mut dz: f64 = (iz as f32 / span * 2.0 - 1.0) as f64;
                        let length = (dx * dx + dy * dy + dz * dz).sqrt();
                        dx /= length;
                        dy /= length;
                        dz /= length;

                        let mut strength = size
                            * (STRENGTH_SPREAD_LOW + rand.next_float() * STRENGTH_SPREAD_HIGH);
                        let mut x = at.x;
                        let mut y = at.y;
                        let mut z = at.z;

                        while strength > 0.0 {
                            let cell = BlockPos::new(
                                util::floor_double(x),
                                util::floor_double(y),
                                util::floor_double(z),
                            );

                            let id = world_map.get_block(cell);
                            if id != Block::air {
                                strength -= (id.explosion_resistance() + RAY_STEP) * RAY_STEP;
                            }
                            if strength > 0.0 && seen.insert(cell) {
                                destroyed.push(cell);
                            }

                            x += dx * RAY_STEP as f64;
                            y += dy * RAY_STEP as f64;
                            z += dz * RAY_STEP as f64;

                            strength -= RAY_STEP * RAY_FALLOFF;
                        }
                    }
                }
            }
        }

        fn on_shell(ix: usize, iy: usize, iz: usize) -> bool {
            let last = SHELL_RESOLUTION - 1;
            ix == 0 || ix == last || iy == 0 || iy == last || iz == 0 || iz == last
        }

        fn throw_entities(
            entities: &mut Entities,
            world_map: &World,
            roster: &[*mut Player],
            at: Vec3,
            size: f32,
            rand: &mut JavaRandom,
        ) {
            let reach: f64 = (size * DAMAGE_RADIUS_SCALE) as f64;

            for entry in &mut entities.mobs {
                let animal = entry.animal_mut();
                let Some(impact) = impact_on(world_map, at, reach, &animal.base) else {
                    continue;
                };
                animal.hurt(world_map, impact_damage(impact.strength, reach), None, rand);
                push_back(&mut animal.base, impact);
            }

            for player in roster {
                // SAFETY: roster entries stay alive for the duration of the call.
                let player = unsafe { &mut **player };
                let Some(impact) = impact_on(world_map, at, reach, &player.base) else {
                    continue;
                };
                player.hurt(world_map, impact_damage(impact.strength, reach));
                push_back(&mut player.base, impact);
            }
        }

        struct Impact {
            strength: f64,
            along: Vec3,
        }

        fn impact_on(world_map: &World, at: Vec3, reach: f64, base: &Entity) -> Option<Impact> {
            let mut dx = base.position.x - at.x;
            let mut dy = base.position.y - at.y;
            let mut dz = base.position.z - at.z;

            let away: f64 = ((dx * dx + dy * dy + dz * dz).sqrt() as f32) as f64;
            if away / reach > 1.0 {
                return None;
            }

            dx /= away;
            dy /= away;
            dz /= away;

            let exposure: f64 = block_density(world_map, at, base.bounding_box()) as f64;
            Some(Impact {
                strength: (1.0 - away / reach) * exposure,
                along: Vec3::new(dx, dy, dz),
            })
        }

        fn impact_damage(strength: f64, reach: f64) -> i32 {
            ((strength * strength + strength) / 2.0 * DAMAGE_SCALE * reach + 1.0) as i32
        }

        fn push_back(base: &mut Entity, impact: Impact) {
            base.motion = base.motion.add(impact.along.scale(impact.strength));
        }

        pub fn block_density(world_map: &World, at: Vec3, box_: Aabb) -> f32 {
            let step_x = 1.0 / ((box_.max_x - box_.min_x) * 2.0 + 1.0);
            let step_y = 1.0 / ((box_.max_y - box_.min_y) * 2.0 + 1.0);
            let step_z = 1.0 / ((box_.max_z - box_.min_z) * 2.0 + 1.0);

            let mut clear: u32 = 0;
            let mut total: u32 = 0;

            let mut fx: f32 = 0.0;
            while fx <= 1.0 {
                let mut fy: f32 = 0.0;
                while fy <= 1.0 {
                    let mut fz: f32 = 0.0;
                    while fz <= 1.0 {
                        let from = Vec3::new(
                            box_.min_x + (box_.max_x - box_.min_x) * fx as f64,
                            box_.min_y + (box_.max_y - box_.min_y) * fy as f64,
                            box_.min_z + (box_.max_z - box_.min_z) * fz as f64,
                        );
                        if !is_obstructed_between(world_map, from, at) {
                            clear += 1;
                        }
                        total += 1;
                        fz = (fz as f64 + step_z) as f32;
                    }
                    fy = (fy as f64 + step_y) as f32;
                }
                fx = (fx as f64 + step_x) as f32;
            }

            clear as f32 / total as f32
        }

        fn is_obstructed_between(world_map: &World, from: Vec3, to: Vec3) -> bool {
            let along = to.sub(from);
            let reach = along.length_squared().sqrt();
            if reach == 0.0 {
                return false;
            }

            let unit = Vec3::new(along.x / reach, along.y / reach, along.z / reach);
            raycast::cast_blocks(world_map, from, unit, reach).is_some()
        }

        fn light_fires(world_map: &mut World, destroyed: &[BlockPos], rand: &mut JavaRandom) {
            let mut index = destroyed.len();
            while index > 0 {
                index -= 1;
                let cell = destroyed[index];
                if world_map.get_block(cell) != Block::air {
                    continue;
                }
                if !world_map.get_block(cell.offset(0, -1, 0)).is_opaque_cube() {
                    continue;
                }
                if rand.next_int_bound(FIRE_CHANCE) != 0 {
                    continue;
                }
                world_map.set_block_with_notify(cell, Block::fire);
            }
        }

        fn scatter_rubble(
            entities: &mut Entities,
            world_map: &mut World,
            at: Vec3,
            size: f32,
            destroyed: &[BlockPos],
            rand: &mut JavaRandom,
        ) {
            let mut index = destroyed.len();
            while index > 0 {
                index -= 1;
                let cell = destroyed[index];
                let id = world_map.get_block(cell);

                let puff_x = (cell.x as f32 + rand.next_float()) as f64;
                let puff_y = (cell.y as f32 + rand.next_float()) as f64;
                let puff_z = (cell.z as f32 + rand.next_float()) as f64;

                let mut dx = puff_x - at.x;
                let mut dy = puff_y - at.y;
                let mut dz = puff_z - at.z;
                let away: f64 = ((dx * dx + dy * dy + dz * dz).sqrt() as f32) as f64;
                dx /= away;
                dy /= away;
                dz /= away;

                let mut speed = PARTICLE_SPREAD / (away / size as f64 + PARTICLE_FALLOFF);
                speed *= (rand.next_float() * rand.next_float() + 0.3) as f64;
                let drift = Vec3::new(dx * speed, dy * speed, dz * speed);

                entities.particles.push(particle::spawn_explode(
                    Vec3::new(
                        (puff_x + at.x) / 2.0,
                        (puff_y + at.y) / 2.0,
                        (puff_z + at.z) / 2.0,
                    ),
                    drift,
                    rand,
                ));
                entities
                    .particles
                    .push(particle::spawn_smoke(Vec3::new(puff_x, puff_y, puff_z), drift, rand));

                if id == Block::air {
                    continue;
                }

                if id == Block::tnt {
                    world_map.set_block_with_notify(cell, Block::air);
                    let fuse = rand.next_int_bound(TNT_FUSE_TICKS / 4) + TNT_FUSE_TICKS / 8;
                    world_map
                        .primed
                        .push(rosebed_world::world::PrimedTnt { pos: cell, fuse });
                    continue;
                }

                if let Some(stack) = id.drop(world_map.get_block_metadata(cell), rand) {
                    let mut kept: u8 = 0;
                    for _ in 0..stack.count {
                        if rand.next_float() <= DROP_CHANCE {
                            kept += 1;
                        }
                    }
                    if kept > 0 {
                        world_map.dropped.push(rosebed_world::world::DroppedBlock {
                            pos: cell,
                            stack: rosebed_world::stack_shim::Stack {
                                id: rosebed_world::stack_shim::Id::from_numeric(stack.id.numeric()),
                                count: kept,
                                meta: stack.meta,
                            },
                        });
                    }
                }
                if id.is_sign() {
                    let _ = world_map.remove_sign(cell);
                }
                world_map.set_block_with_notify(cell, Block::air);
            }
        }
    }

    pub mod mob {
        //! PARTIAL: the id type and vanilla table come from the real
        //! `rosebed-mobs` port of `src/game/mob.zig`.
        //!
        //! PORT-STUB: `rosebed-mobs`' `mob::Type` is parameterised over that
        //! crate's own shim `Animal` and `Players`, while this manager drives a
        //! function-pointer `Type` registry over the shared
        //! [`super::animal::Animal`] body. The registry below therefore stays
        //! local; the ids index the same vanilla order as the real one.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        pub use rosebed_mobs::mob::{
            Id, CHICKEN, COW, CREEPER, GHAST, GIANT, PIG, PIG_ZOMBIE, SHEEP, SKELETON, SLIME,
            SPIDER, SQUID, WOLF, ZOMBIE,
        };

        use super::animal::{Animal, Attacker, Players};
        use super::entity::{self, Entity};
        use super::item::Stack;
        use super::player::Player;
        use super::world::entity_nbt::{
            Chicken as ChickenRecord, Cow as CowRecord, Creeper as CreeperRecord,
            Ghast as GhastRecord, Giant as GiantRecord, Pig as PigRecord,
            PigZombie as PigZombieRecord, Skeleton as SkeletonRecord, Slime as SlimeRecord,
            Spider as SpiderRecord, Squid as SquidRecord, Wolf as WolfRecord,
            Zombie as ZombieRecord,
        };
        use super::world::{entity_nbt, nbt, World};

        use super::super::{Entities, player_by_id};

        pub const CAPACITY: usize = 64;

        /// The number of vanilla entries in the real table, which the local
        /// registry mirrors in the same order.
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
            nbt::Tag::Compound(nbt::Compound::new())
        }

        fn load_default(_entity: &nbt::Compound) -> Option<*mut Animal> {
            None
        }

        fn living_of(animal: &Animal) -> entity_nbt::Living {
            entity_nbt::Living {
                position: animal.base.position,
                motion: animal.base.motion,
                yaw: animal.yaw,
                pitch: animal.pitch,
                fall_distance: animal.fall_distance,
                fire: animal.fire as i16,
                air: animal.air as i16,
                on_ground: animal.base.on_ground,
                health: animal.health as i16,
                hurt_time: animal.hurt_time as i16,
                death_time: animal.death_time as i16,
            }
        }

        fn animal_from_living(
            living: &entity_nbt::Living,
            width: f64,
            height: f64,
            max_health: i32,
        ) -> *mut Animal {
            let mut animal = Animal::spawn_simple(living.position, width, height, max_health);
            animal.base.motion = living.motion;
            animal.yaw = living.yaw;
            animal.prev_yaw = living.yaw;
            animal.pitch = living.pitch;
            animal.prev_pitch = living.pitch;
            animal.fall_distance = living.fall_distance;
            animal.fire = living.fire as i32;
            animal.air = living.air as i32;
            animal.base.on_ground = living.on_ground;
            animal.health = living.health as i32;
            animal.hurt_time = living.hurt_time as i32;
            animal.death_time = living.death_time as i32;
            Box::into_raw(Box::new(animal))
        }

        macro_rules! store_load {
            ($store:ident, $load:ident, $record:ident, $is:path, $load_fn:path, $store_fn:path, $width:expr, $height:expr, $health:expr) => {
                fn $store(animal: *mut Animal) -> nbt::Tag {
                    // SAFETY: the registry only holds live animals.
                    let animal = unsafe { &*animal };
                    let record = $record {
                        living: living_of(animal),
                        ..Default::default()
                    };
                    $store_fn(&record)
                }

                fn $load(entity: &nbt::Compound) -> Option<*mut Animal> {
                    if !$is(entity) {
                        return None;
                    }
                    let record = $load_fn(entity)?;
                    Some(animal_from_living(
                        &record.living,
                        $width,
                        $height,
                        $health,
                    ))
                }
            };
        }

        fn store_sheep(animal: *mut Animal) -> nbt::Tag {
            // SAFETY: the registry only holds live animals.
            let animal = unsafe { &*animal };
            let record = entity_nbt::Sheep {
                living: living_of(animal),
                sheared: animal.sheared,
                color: animal.fleece_color,
            };
            entity_nbt::store_sheep(&record)
        }

        fn load_sheep(entity: &nbt::Compound) -> Option<*mut Animal> {
            if !entity_nbt::is_sheep(entity) {
                return None;
            }
            let record = entity_nbt::load_sheep(entity)?;
            let animal = animal_from_living(
                &record.living,
                rosebed_animals::sheep::WIDTH,
                rosebed_animals::sheep::HEIGHT,
                rosebed_animals::sheep::MAX_HEALTH,
            );
            // SAFETY: `animal_from_living` returned a fresh allocation.
            unsafe {
                (*animal).sheared = record.sheared;
                (*animal).fleece_color = record.color & 0xF;
            }
            Some(animal)
        }

        store_load!(store_pig, load_pig, PigRecord, entity_nbt::is_pig, entity_nbt::load_pig, entity_nbt::store_pig, rosebed_animals::pig::WIDTH, rosebed_animals::pig::HEIGHT, rosebed_animals::pig::MAX_HEALTH);
        store_load!(store_cow, load_cow, CowRecord, entity_nbt::is_cow, entity_nbt::load_cow, entity_nbt::store_cow, rosebed_animals::cow::WIDTH, rosebed_animals::cow::HEIGHT, rosebed_animals::cow::MAX_HEALTH);
        store_load!(store_chicken, load_chicken, ChickenRecord, entity_nbt::is_chicken, entity_nbt::load_chicken, entity_nbt::store_chicken, rosebed_animals::chicken::WIDTH, rosebed_animals::chicken::HEIGHT, rosebed_animals::chicken::MAX_HEALTH);
        store_load!(store_slime, load_slime, SlimeRecord, entity_nbt::is_slime, entity_nbt::load_slime, entity_nbt::store_slime, rosebed_monsters_rare::slime::size_scale, rosebed_monsters_rare::slime::size_scale, 1);
        store_load!(store_wolf, load_wolf, WolfRecord, entity_nbt::is_wolf, entity_nbt::load_wolf, entity_nbt::store_wolf, rosebed_monsters_rare::wolf::width, rosebed_monsters_rare::wolf::height, rosebed_monsters_rare::wolf::max_health);
        store_load!(store_ghast, load_ghast, GhastRecord, entity_nbt::is_ghast, entity_nbt::load_ghast, entity_nbt::store_ghast, rosebed_monsters_rare::ghast::width, rosebed_monsters_rare::ghast::height, 10);
        store_load!(store_creeper, load_creeper, CreeperRecord, entity_nbt::is_creeper, entity_nbt::load_creeper, entity_nbt::store_creeper, rosebed_monsters::creeper::WIDTH, rosebed_monsters::creeper::HEIGHT, rosebed_monsters::creeper::MAX_HEALTH);
        store_load!(store_skeleton, load_skeleton, SkeletonRecord, entity_nbt::is_skeleton, entity_nbt::load_skeleton, entity_nbt::store_skeleton, rosebed_monsters::skeleton::WIDTH, rosebed_monsters::skeleton::HEIGHT, rosebed_monsters::skeleton::MAX_HEALTH);
        store_load!(store_spider, load_spider, SpiderRecord, entity_nbt::is_spider, entity_nbt::load_spider, entity_nbt::store_spider, rosebed_monsters::spider::WIDTH, rosebed_monsters::spider::HEIGHT, rosebed_monsters::spider::MAX_HEALTH);
        store_load!(store_zombie, load_zombie, ZombieRecord, entity_nbt::is_zombie, entity_nbt::load_zombie, entity_nbt::store_zombie, rosebed_monsters::zombie::WIDTH, rosebed_monsters::zombie::HEIGHT, rosebed_monsters::zombie::MAX_HEALTH);
        store_load!(store_pig_zombie, load_pig_zombie, PigZombieRecord, entity_nbt::is_pig_zombie, entity_nbt::load_pig_zombie, entity_nbt::store_pig_zombie, rosebed_monsters_rare::pig_zombie::width, rosebed_monsters_rare::pig_zombie::height, rosebed_monsters_rare::pig_zombie::max_health);
        store_load!(store_squid, load_squid, SquidRecord, entity_nbt::is_squid, entity_nbt::load_squid, entity_nbt::store_squid, rosebed_monsters_rare::squid::width, rosebed_monsters_rare::squid::height, 10);
        store_load!(store_giant, load_giant, GiantRecord, entity_nbt::is_giant, entity_nbt::load_giant, entity_nbt::store_giant, rosebed_monsters_rare::giant::width, rosebed_monsters_rare::giant::height, rosebed_monsters_rare::giant::max_health);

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
            spawn_animal(position, rosebed_animals::pig::WIDTH, rosebed_animals::pig::HEIGHT, rosebed_animals::pig::MAX_HEALTH)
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
            let mut animal = Animal::spawn_simple(
                position,
                rosebed_animals::sheep::WIDTH,
                rosebed_animals::sheep::HEIGHT,
                rosebed_animals::sheep::MAX_HEALTH,
            );
            animal.fleece_color = random_fleece_color(rand);
            Box::into_raw(Box::new(animal))
        }

        fn spawn_cow(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_animals::cow::WIDTH, rosebed_animals::cow::HEIGHT, rosebed_animals::cow::MAX_HEALTH)
        }

        fn spawn_chicken(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_animals::chicken::WIDTH, rosebed_animals::chicken::HEIGHT, rosebed_animals::chicken::MAX_HEALTH)
        }

        fn spawn_slime(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(
                position,
                rosebed_monsters_rare::slime::size_scale,
                rosebed_monsters_rare::slime::size_scale,
                1,
            )
        }

        fn spawn_wolf(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters_rare::wolf::width, rosebed_monsters_rare::wolf::height, rosebed_monsters_rare::wolf::max_health)
        }

        fn spawn_ghast(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters_rare::ghast::width, rosebed_monsters_rare::ghast::height, 10)
        }

        fn spawn_creeper(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters::creeper::WIDTH, rosebed_monsters::creeper::HEIGHT, rosebed_monsters::creeper::MAX_HEALTH)
        }

        fn spawn_skeleton(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters::skeleton::WIDTH, rosebed_monsters::skeleton::HEIGHT, rosebed_monsters::skeleton::MAX_HEALTH)
        }

        fn spawn_spider(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters::spider::WIDTH, rosebed_monsters::spider::HEIGHT, rosebed_monsters::spider::MAX_HEALTH)
        }

        fn spawn_zombie(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters::zombie::WIDTH, rosebed_monsters::zombie::HEIGHT, rosebed_monsters::zombie::MAX_HEALTH)
        }

        fn spawn_pig_zombie(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters_rare::pig_zombie::width, rosebed_monsters_rare::pig_zombie::height, rosebed_monsters_rare::pig_zombie::max_health)
        }

        fn spawn_squid(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters_rare::squid::width, rosebed_monsters_rare::squid::height, 10)
        }

        fn spawn_giant(position: Vec3, _rand: &mut JavaRandom) -> *mut Animal {
            spawn_animal(position, rosebed_monsters_rare::giant::width, rosebed_monsters_rare::giant::height, rosebed_monsters_rare::giant::max_health)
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
            let pig = typed!("Pig", spawn_pig, rosebed_animals::pig::WIRE_ID, store_pig, load_pig);
            let sheep = typed!("Sheep", spawn_sheep, rosebed_animals::sheep::WIRE_ID, store_sheep, load_sheep);
            let cow = typed!("Cow", spawn_cow, rosebed_animals::cow::WIRE_ID, store_cow, load_cow);
            let chicken = typed!("Chicken", spawn_chicken, rosebed_animals::chicken::WIRE_ID, store_chicken, load_chicken);
            let mut slime = typed!("Slime", spawn_slime, rosebed_monsters_rare::slime::wire_id, store_slime, load_slime);
            slime.monster = true;
            let wolf = typed!("Wolf", spawn_wolf, rosebed_monsters_rare::wolf::wire_id, store_wolf, load_wolf);
            let mut ghast = typed!("Ghast", spawn_ghast, rosebed_monsters_rare::ghast::wire_id, store_ghast, load_ghast);
            ghast.monster = true;
            let mut creeper = typed!("Creeper", spawn_creeper, rosebed_monsters::creeper::WIRE_ID, store_creeper, load_creeper);
            creeper.monster = true;
            let mut skeleton = typed!(
                "Skeleton",
                spawn_skeleton,
                rosebed_monsters::skeleton::WIRE_ID,
                store_skeleton,
                load_skeleton
            );
            skeleton.monster = true;
            let mut spider = typed!("Spider", spawn_spider, rosebed_monsters::spider::WIRE_ID, store_spider, load_spider);
            spider.monster = true;
            let mut zombie = typed!("Zombie", spawn_zombie, rosebed_monsters::zombie::WIRE_ID, store_zombie, load_zombie);
            zombie.monster = true;
            let mut pig_zombie = typed!(
                "PigZombie",
                spawn_pig_zombie,
                rosebed_monsters_rare::pig_zombie::wire_id,
                store_pig_zombie,
                load_pig_zombie
            );
            pig_zombie.monster = true;
            let squid = typed!("Squid", spawn_squid, rosebed_monsters_rare::squid::wire_id, store_squid, load_squid);
            let mut giant = typed!("Giant", spawn_giant, rosebed_monsters_rare::giant::wire_id, store_giant, load_giant);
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
        //! `src/game/entity/FallingBlock.zig`, over the real `rosebed-entity`
        //! base and `rosebed-world` world.

        use rosebed_core::math::Vec3;

        use super::block::Block;
        use super::entity::{self, Entity};
        use super::world::World;

        const GRAVITY: f64 = 0.04;
        const DRAG: f64 = 0.98;
        const GIVE_UP_AFTER_TICKS: u32 = 100;

        #[derive(Clone, Debug)]
        pub struct FallingBlock {
            pub base: Entity,
            pub block_id: Block,
            pub fall_time: u32,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Outcome {
            Falling,
            Landed,
            GaveUp,
        }

        impl FallingBlock {
            pub fn spawn(position: Vec3, block_id: Block) -> FallingBlock {
                let mut base = Entity::init(
                    position,
                    rosebed_entities_misc::falling_block::SIZE,
                    rosebed_entities_misc::falling_block::SIZE,
                );
                base.triggers_walking = false;
                FallingBlock {
                    base,
                    block_id,
                    fall_time: 0,
                }
            }

            pub fn tick(&mut self, world_map: &World) -> Outcome {
                self.base.begin_tick();
                self.fall_time += 1;
                self.base.motion.y -= GRAVITY;

                let _ = self.base.r#move(world_map);

                self.base.motion.x *= DRAG;
                self.base.motion.y *= DRAG;
                self.base.motion.z *= DRAG;

                if self.base.on_ground {
                    self.base.motion.x *= 0.7;
                    self.base.motion.z *= 0.7;
                    self.base.motion.y *= -0.5;
                    return Outcome::Landed;
                }
                if self.fall_time > GIVE_UP_AFTER_TICKS {
                    return Outcome::GaveUp;
                }
                Outcome::Falling
            }
        }
    }

    pub mod primed_tnt {
        //! `src/game/entity/PrimedTnt.zig`, over the real `rosebed-entity`
        //! base and `rosebed-world` world.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::block_pos::BlockPos;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::world::World;

        const GRAVITY: f64 = 0.04;
        const DRAG: f64 = 0.98;
        const GROUND_FRICTION: f64 = 0.7;
        const GROUND_BOUNCE: f64 = -0.5;
        const SPAWN_LIFT: f64 = 0.2;
        const SPAWN_DRIFT: f64 = 0.02;

        #[derive(Clone, Debug)]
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
            pub const SIZE: f64 = rosebed_entities_misc::primed_tnt::SIZE;
            pub const EXPLOSION_SIZE: f32 = rosebed_entities_misc::primed_tnt::EXPLOSION_SIZE;
            pub const EXPLOSION_IS_FLAMING: bool =
                rosebed_entities_misc::primed_tnt::EXPLOSION_IS_FLAMING;
            const FLASH_PERIOD: i32 = rosebed_entities_misc::primed_tnt::FLASH_PERIOD;
            const SMOKE_LIFT: f64 = rosebed_entities_misc::primed_tnt::SMOKE_LIFT;
            const SWELL_TICKS: f32 = rosebed_entities_misc::primed_tnt::SWELL_TICKS;
            const SWELL_SCALE: f32 = rosebed_entities_misc::primed_tnt::SWELL_SCALE;
            const FLASH_FADE_TICKS: f32 = rosebed_entities_misc::primed_tnt::FLASH_FADE_TICKS;
            const FLASH_ALPHA: f32 = rosebed_entities_misc::primed_tnt::FLASH_ALPHA;

            pub fn spawn_in_block(pos: BlockPos, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
                PrimedTnt::spawn(
                    Vec3::new(
                        pos.x as f64 + 0.5,
                        pos.y as f64 + 0.5 - Self::SIZE / 2.0,
                        pos.z as f64 + 0.5,
                    ),
                    fuse,
                    rand,
                )
            }

            pub fn spawn(position: Vec3, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
                let mut base = Entity::init(position, Self::SIZE, Self::SIZE);
                base.triggers_walking = false;
                let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
                base.motion = Vec3::new(
                    -(angle * std::f64::consts::PI / 180.0).sin() * SPAWN_DRIFT,
                    SPAWN_LIFT,
                    -(angle * std::f64::consts::PI / 180.0).cos() * SPAWN_DRIFT,
                );
                PrimedTnt { base, fuse }
            }

            pub fn tick(&mut self, world_map: &World) -> Outcome {
                self.base.begin_tick();
                self.base.motion.y -= GRAVITY;
                let _ = self.base.r#move(world_map);
                self.base.motion.x *= DRAG;
                self.base.motion.y *= DRAG;
                self.base.motion.z *= DRAG;

                if self.base.on_ground {
                    self.base.motion.x *= GROUND_FRICTION;
                    self.base.motion.z *= GROUND_FRICTION;
                    self.base.motion.y *= GROUND_BOUNCE;
                }

                let spent = self.fuse <= 0;
                self.fuse -= 1;
                if spent {
                    Outcome::Exploded
                } else {
                    Outcome::Burning
                }
            }

            pub fn center(&self, partial_ticks: f32) -> Vec3 {
                let pos = self.base.render_position(partial_ticks);
                Vec3::new(pos.x, pos.y + Self::SIZE / 2.0, pos.z)
            }

            pub fn blast_position(&self) -> Vec3 {
                Vec3::new(
                    self.base.position.x,
                    self.base.position.y + Self::SIZE / 2.0,
                    self.base.position.z,
                )
            }

            pub fn smoke_position(&self) -> Vec3 {
                Vec3::new(
                    self.base.position.x,
                    self.base.position.y + Self::SIZE / 2.0 + Self::SMOKE_LIFT,
                    self.base.position.z,
                )
            }

            pub fn flashing(&self) -> bool {
                (self.fuse / Self::FLASH_PERIOD) & 1 == 0
            }

            fn fuse_left(&self, partial_ticks: f32) -> f32 {
                self.fuse as f32 - partial_ticks + 1.0
            }

            pub fn swell_scale(&self, partial_ticks: f32) -> f32 {
                let remaining = self.fuse_left(partial_ticks);
                if remaining >= Self::SWELL_TICKS {
                    return 1.0;
                }

                let mut swell = (1.0 - remaining / Self::SWELL_TICKS).clamp(0.0, 1.0);
                swell *= swell;
                swell *= swell;
                1.0 + swell * Self::SWELL_SCALE
            }

            pub fn flash_whitening(&self, partial_ticks: f32) -> f32 {
                if !self.flashing() {
                    return 0.0;
                }
                ((1.0 - self.fuse_left(partial_ticks) / Self::FLASH_FADE_TICKS)
                    * Self::FLASH_ALPHA)
                    .clamp(0.0, 1.0)
            }
        }
    }

    pub mod pickup_fx {
        //! The real `rosebed-entity-fx` port of
        //! `src/game/entity/PickupFx.zig`.
        //!
        //! PORT-STUB: `spawn` converts the entity manager's full ItemEntity
        //! (pickup delay, age, health, ...) into the minimal item snapshot the
        //! swallow effect draws; both halves are already the same real
        //! `rosebed-entity` base and `rosebed-inventory` stack.

        pub use rosebed_entity_fx::pickup_fx::{DURATION, PickupFx, TARGET_OFFSET};

        use super::item_entity::ItemEntity;

        pub fn spawn(item: ItemEntity) -> PickupFx {
            rosebed_entity_fx::pickup_fx::spawn(rosebed_entity_fx::shims::item_entity::ItemEntity {
                base: item.base,
                stack: item.stack,
            })
        }
    }
    pub mod item_entity {
        //! `src/game/entity/ItemEntity.zig`, over the real `rosebed-entity`
        //! base, `rosebed-world` world and `rosebed-game-physics` helpers.
        //! The save record is the real `rosebed-entity-nbt` `Item`.

        use rosebed_core::math::util::floor_double;
        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, step_fire_contact, Entity, FireContact};
        use super::item::Stack;
        use super::world::World;

        const GRAVITY: f64 = 0.04;
        const VERTICAL_DRAG: f64 = 0.98;
        const AIR_FRICTION: f32 = 0.98;
        const DESPAWN_AGE: u32 = 6000;
        const CACTUS_DAMAGE: i32 = 1;
        const BURN_DAMAGE: i32 = 1;
        const LAVA_DAMAGE: i32 = 4;
        const LAVA_FIRE_TICKS: i32 = 600;
        const FIRE_RESISTANCE: i32 = 1;
        const EXTINGUISH_VOLUME: f32 = 0.7;
        const EXTINGUISH_PITCH_BASE: f32 = 1.6;
        const LAVA_LIFT: f64 = 0.2;
        const LAVA_SCATTER: f64 = 0.2;
        const LAVA_FIZZ_VOLUME: f32 = 0.4;
        const LAVA_FIZZ_PITCH_BASE: f32 = 2.0;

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
                    base: entity::empty(),
                    stack: Stack::new(super::item::Id::Block(super::block::Block::stone), 1),
                    age: 0,
                    health: Self::MAX_HEALTH,
                    fire: 0,
                    pickup_delay: 10,
                    hover: 0.0,
                }
            }
        }

        impl ItemEntity {
            pub const WIDTH: f64 = rosebed_entities_misc::item_entity::WIDTH;
            pub const HEIGHT: f64 = rosebed_entities_misc::item_entity::HEIGHT;
            pub const MAX_HEALTH: i32 = rosebed_entities_misc::item_entity::MAX_HEALTH;
            pub const PICKUP_VOLUME: f32 = rosebed_entities_misc::item_entity::PICKUP_VOLUME;

            pub fn spawn(position: Vec3, stack: Stack, rand: &mut JavaRandom) -> ItemEntity {
                let mut base = Entity::init(position, Self::WIDTH, Self::HEIGHT);
                base.triggers_walking = false;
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

            pub fn tick(&mut self, world_map: &World, rand: &mut JavaRandom) {
                self.base.begin_tick();
                self.update_fire(world_map);
                if self.pickup_delay > 0 {
                    self.pickup_delay -= 1;
                }

                self.base.motion.y -= GRAVITY;
                let in_block = super::world::BlockPos::new(
                    floor_double(self.base.position.x),
                    floor_double(self.base.position.y + Self::HEIGHT / 2.0),
                    floor_double(self.base.position.z),
                );
                if world_map.get_block(in_block).material() == super::block::Material::Lava {
                    self.base.motion.y = LAVA_LIFT;
                    self.base.motion.x =
                        (rand.next_float() as f64 - rand.next_float() as f64) * LAVA_SCATTER;
                    self.base.motion.z =
                        (rand.next_float() as f64 - rand.next_float() as f64) * LAVA_SCATTER;
                    world_map.play_sound_effect(
                        self.base.position,
                        super::assets::sounds::random::FIZZ,
                        LAVA_FIZZ_VOLUME,
                        LAVA_FIZZ_PITCH_BASE + rand.next_float() * 0.4,
                    );
                }
                let _ = self.base.r#move(world_map);
                if super::physics::touches_block(
                    world_map,
                    self.base.bounding_box(),
                    super::block::Block::cactus,
                ) {
                    self.health -= CACTUS_DAMAGE;
                }
                self.hurt_in_fire(world_map, rand);

                let friction: f32 = if self.base.on_ground {
                    super::physics::ground_friction(
                        world_map,
                        self.base.bounding_box(),
                        self.base.position.x,
                        self.base.position.z,
                        AIR_FRICTION,
                    )
                } else {
                    AIR_FRICTION
                };
                self.base.motion.x *= friction as f64;
                self.base.motion.z *= friction as f64;
                self.base.motion.y *= VERTICAL_DRAG;
                if self.base.on_ground {
                    self.base.motion.y *= -0.5;
                }

                self.age += 1;
            }

            fn update_fire(&mut self, world_map: &World) {
                if self.fire > 0 {
                    if self.fire % 20 == 0 {
                        self.health -= BURN_DAMAGE;
                    }
                    self.fire -= 1;
                }

                if super::physics::is_in_lava(world_map, self.base.bounding_box()) {
                    self.health -= LAVA_DAMAGE;
                    self.fire = LAVA_FIRE_TICKS;
                }
            }

            fn is_wet(&self, world_map: &World) -> bool {
                if self.base.in_water {
                    return true;
                }
                world_map.can_block_be_rained_on(super::world::BlockPos::new(
                    floor_double(self.base.position.x),
                    floor_double(self.base.position.y),
                    floor_double(self.base.position.z),
                ))
            }

            fn hurt_in_fire(&mut self, world_map: &World, rand: &mut JavaRandom) {
                let burning =
                    super::physics::is_bounding_box_burning(world_map, self.base.bounding_box());
                if burning {
                    self.health -= BURN_DAMAGE;
                }
                let wet = self.is_wet(world_map);

                if step_fire_contact(
                    &mut self.fire,
                    FIRE_RESISTANCE,
                    burning,
                    wet,
                ) == FireContact::Sizzled
                {
                    world_map.play_sound_effect(
                        self.base.position,
                        super::assets::sounds::random::FIZZ,
                        EXTINGUISH_VOLUME,
                        EXTINGUISH_PITCH_BASE
                            + (rand.next_float() - rand.next_float()) * 0.4,
                    );
                }
            }

            pub fn is_expired(&self) -> bool {
                self.age >= DESPAWN_AGE
            }

            pub fn is_destroyed(&self) -> bool {
                self.health <= 0
            }

            pub fn can_pick_up(&self) -> bool {
                self.pickup_delay == 0
            }

            pub fn pickup_pitch(rand: &mut JavaRandom) -> f32 {
                rosebed_entities_misc::item_entity::ItemEntity::pickup_pitch(rand)
            }

            pub fn to_record(&self) -> super::world::entity_nbt::Item {
                super::world::entity_nbt::Item {
                    base: super::world::entity_nbt::Base {
                        position: Vec3::new(
                            self.base.position.x,
                            self.base.position.y + self.base.y_size,
                            self.base.position.z,
                        ),
                        motion: self.base.motion,
                        fire: self.fire as i16,
                        on_ground: self.base.on_ground,
                        ..Default::default()
                    },
                    stack: stack_to_record(self.stack),
                    health: self.health as i16,
                    age: self.age as i16,
                }
            }

            pub fn from_record(record: super::world::entity_nbt::Item) -> ItemEntity {
                let mut item = ItemEntity {
                    base: Entity::init(record.base.position, Self::WIDTH, Self::HEIGHT),
                    stack: stack_from_record(record.stack),
                    age: record.age.max(0) as u32,
                    health: record.health as i32,
                    fire: record.base.fire as i32,
                    pickup_delay: 10,
                    hover: 0.0,
                };
                item.base.triggers_walking = false;
                item.base.motion = record.base.motion;
                item.base.on_ground = record.base.on_ground;
                item
            }
        }

        fn stack_to_record(stack: Stack) -> super::world::entity_nbt::Stack {
            super::world::entity_nbt::Stack {
                id: super::world::entity_nbt::Id::from_numeric(stack.id.numeric()),
                count: stack.count,
                meta: stack.meta,
            }
        }

        fn stack_from_record(stack: super::world::entity_nbt::Stack) -> Stack {
            Stack {
                id: super::item::Id::from_numeric(stack.id.numeric()),
                count: stack.count,
                meta: stack.meta,
            }
        }
    }

    pub mod sheep {
        //! PARTIAL: the drops and constants are the real `rosebed-animals`
        //! port of `src/game/entity/Sheep.zig`.
        //!
        //! PORT-STUB: the real `Drops::stack` yields `rosebed-world`'s stack
        //! adapter, while this manager carries `rosebed-inventory`'s `Stack`;
        //! [`stack`] converts between them.

        pub use rosebed_animals::sheep::{Drops, MAX_HEALTH, SHEARED_MIN_WOOL, WOOL_SPREAD};

        use super::block::Block;
        use super::item::{Id, Stack};

        pub fn stack(drops: Drops) -> Stack {
            Stack {
                id: Id::Block(Block::wool),
                count: 1,
                meta: drops.color as u16,
            }
        }
    }

    pub mod slime {
        //! PORT-STUB: `src/game/entity/Slime.zig`, reduced to size and the
        //! landing-particle constants.

        use rosebed_core::math::Vec3;
        use rosebed_core::world::java_random::JavaRandom;

        use super::animal::Animal;

        pub struct Slime {
            pub animal: Animal,
            pub size: u8,
        }

        impl Slime {
            pub const SPLIT_COUNT: usize = rosebed_monsters_rare::slime::split_count;
            pub const PARTICLES_PER_SIZE: usize = rosebed_monsters_rare::slime::particles_per_size;

            pub fn spawn(position: Vec3, _rand: &mut JavaRandom) -> Slime {
                Slime {
                    animal: Animal::spawn_simple(position, 0.6, 0.6, 1),
                    size: 1,
                }
            }

            pub fn set_size(&mut self, size: u8) {
                self.size = size;
                self.animal.base.width = rosebed_monsters_rare::slime::size_scale * size as f64;
                self.animal.base.height = rosebed_monsters_rare::slime::size_scale * size as f64;
                self.animal.max_health = size as i32 * size as i32;
                self.animal.health = self.animal.max_health;
            }
        }
    }

    pub mod skeleton {
        //! The `Shot` shape and constants of `src/game/entity/Skeleton.zig`,
        //! from the real `rosebed-monsters` port.

        pub use rosebed_monsters::skeleton::{
            ARROW_LIFT, ARROW_SPEED, ARROW_SPREAD, MAX_HEALTH, Shot,
        };
    }

    pub mod ghast {
        //! The `Shot` shape of `src/game/entity/Ghast.zig`, from the real
        //! `rosebed-monsters-rare` port.

        pub use rosebed_monsters_rare::ghast::Shot;

        pub const RELOAD_AT: i32 = rosebed_monsters_rare::ghast::reload_at;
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
            pub const TREAT_PARTICLES: usize = rosebed_monsters_rare::wolf::treat_particles;
            pub const BITE_DAMAGE: i32 = rosebed_monsters_rare::wolf::bite_damage;
            pub const TAMED_HEALTH: i32 = rosebed_monsters_rare::wolf::tamed_health;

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
        //! The real `rosebed-entity-fx` port of
        //! `src/game/entity/Particle.zig`.

        pub use rosebed_entity_fx::particle::*;
    }
    pub mod arrow {
        //! The real `rosebed-projectiles` port of `src/game/entity/Arrow.zig`.
        //!
        //! PORT-STUB: `shot_by` is the one adapter kept here. The real launch
        //! takes `rosebed-player`'s `Player`, while the entity manager's
        //! roster is the reduced local player shim; the adapter reads the
        //! shim's eye position and look angles and hands the heading to the
        //! real `loosed_by`.

        pub use rosebed_projectiles::arrow::{
            Arrow, BUBBLES_PER_TRAIL, DAMAGE, HIT_BORDER, IMPACT_VOLUME, OWNER_GRACE_TICKS,
            SHAKE_TICKS, SIZE, impact_pitch, loosed_by,
        };

        use rosebed_core::world::java_random::JavaRandom;

        use super::player::Player;

        pub fn shot_by(player: &Player, rand: &mut JavaRandom) -> Arrow {
            rosebed_projectiles::arrow::shot_by(&player.as_real(), rand)
        }

        pub fn to_record(arrow: &Arrow) -> super::world::entity_nbt::Arrow {
            arrow.to_record()
        }

        pub fn from_record(record: super::world::entity_nbt::Arrow) -> Arrow {
            rosebed_projectiles::arrow::from_record(record)
        }
    }
    pub mod thrown {
        //! The real `rosebed-projectiles` port of `src/game/entity/Thrown.zig`.
        //!
        //! PORT-STUB: `thrown_by` is the one adapter kept: the real launch
        //! takes `rosebed-player`'s `Player`, while the entity manager's
        //! roster is the reduced local player shim. The bridge only copies
        //! the launch inputs (position, id, look angles).

        pub use rosebed_projectiles::thrown::{
            Kind, Thrown, BUBBLES_PER_TRAIL, BROOD_CHANCE, BROOD_SIZE, HATCH_CHANCE, HIT_BORDER,
            OWNER_GRACE_TICKS, POOF_PARTICLES, SIZE, dispensed_from, hatched,
        };

        use rosebed_core::world::java_random::JavaRandom;

        use super::player::Player;

        pub fn thrown_by(kind: Kind, player: &Player, rand: &mut JavaRandom) -> Thrown {
            rosebed_projectiles::thrown::thrown_by(kind, &player.as_real(), rand)
        }
    }
    pub mod fireball {
        //! The real `rosebed-projectiles` port of
        //! `src/game/entity/Fireball.zig`.

        pub use rosebed_projectiles::fireball::*;
    }
    pub mod minecart {
        //! The real `rosebed-vehicles` port of `src/game/entity/Minecart.zig`.
        //!
        //! PORT-STUB: the chest contents are converted at the boundary in
        //! `break_up_minecart`: the real cart stores `rosebed-block`'s stack
        //! pair while the manager carries `rosebed-inventory`'s. Both
        //! enumerate the same block/item ids. The save record is the real one.

        pub use rosebed_vehicles::minecart::{
            CHEST_SLOTS, COLLISION_REACH, HEIGHT, Kind, Minecart, Step, BREAK_DAMAGE, SPEED_CAP,
            WIDTH, Y_OFFSET, spawn,
        };

        use super::world::entity_nbt;

        pub fn to_record(cart: &Minecart) -> entity_nbt::Minecart {
            cart.to_record()
        }

        pub fn from_record(record: entity_nbt::Minecart) -> Minecart {
            Minecart::from_record(record)
        }
    }
    pub mod boat {
        //! The real `rosebed-vehicles` port of `src/game/entity/Boat.zig`.

        pub use rosebed_vehicles::boat::{
            Boat, Step, Wake, BREAK_DAMAGE, COLLISION_REACH, HEIGHT, PLANK_DROPS, STICK_DROPS, WIDTH,
            WAKE_SPEED, Y_OFFSET, spawn,
        };

        use super::world::entity_nbt;

        pub fn to_record(boat: &Boat) -> entity_nbt::Boat {
            boat.to_record()
        }

        pub fn from_record(record: entity_nbt::Boat) -> Boat {
            Boat::from_record(record)
        }
    }
    pub mod fish_hook {
        //! The real `rosebed-entity-fx` port of
        //! `src/game/entity/FishHook.zig`.
        //!
        //! PORT-STUB: `cast_by` is the one adapter kept: the real cast takes
        //! `rosebed-player`'s `Player`, while the entity manager's roster is
        //! the reduced local player shim. The bridge copies only the launch
        //! inputs.

        pub use rosebed_entity_fx::fish_hook::{
            Catch, FishHook, Step, Angler, LINE_LIFT, LINE_SEGMENTS, rod_tip,
        };

        use rosebed_core::world::java_random::JavaRandom;

        use super::player::Player;

        pub fn cast_by(player: &Player, rand: &mut JavaRandom) -> FishHook {
            rosebed_entity_fx::fish_hook::cast_by(&player.as_real(), rand)
        }
    }
    pub mod lightning {
        //! `src/game/entity/Lightning.zig`, over the real `rosebed-entity`
        //! base and `rosebed-world` world. The bolt's flash schedule and the
        //! fires it scatters are modelled; the renderer draws the segments
        //! from the stored seed.

        use rosebed_core::math::util::floor_double;
        use rosebed_core::math::{Aabb, Vec3};
        use rosebed_core::world::block_pos::BlockPos;
        use rosebed_core::world::java_random::JavaRandom;

        use super::entity::{self, Entity};
        use super::world::{Difficulty, World};

        pub use rosebed_entities_misc::lightning::Step;

        const SIZE: f64 = rosebed_entities_misc::lightning::SIZE;
        const FIRST_FLASH: i32 = rosebed_entities_misc::lightning::FIRST_FLASH;
        const STRIKE_REACH: f64 = rosebed_entities_misc::lightning::STRIKE_REACH;
        const STRIKE_LIFT: f64 = rosebed_entities_misc::lightning::STRIKE_LIFT;
        const SCATTER_FIRES: usize = rosebed_entities_misc::lightning::SCATTER_FIRES;
        const FLASH_SPAN: i32 = rosebed_entities_misc::lightning::FLASH_SPAN;
        const MAX_EXTRA_FLASHES: i32 = rosebed_entities_misc::lightning::MAX_EXTRA_FLASHES;

        #[derive(Clone, Debug)]
        pub struct Lightning {
            pub base: Entity,
            pub seed: i64,
            pub life: i32,
            pub flashes_left: i32,
            pub next_flash: i32,
            pub dead: bool,
        }

        impl Default for Lightning {
            fn default() -> Lightning {
                Lightning {
                    base: entity::empty(),
                    seed: 0,
                    life: FIRST_FLASH,
                    flashes_left: 0,
                    next_flash: 0,
                    dead: false,
                }
            }
        }

        impl Lightning {
            pub const FIRE_DAMAGE: i32 = rosebed_entities_misc::lightning::FIRE_DAMAGE;
            pub const BURN_TICKS: i32 = rosebed_entities_misc::lightning::BURN_TICKS;
            pub const THUNDER_VOLUME: f32 = rosebed_entities_misc::lightning::THUNDER_VOLUME;
            pub const CRACK_VOLUME: f32 = rosebed_entities_misc::lightning::CRACK_VOLUME;

            pub fn strike(at: Vec3, rand: &mut JavaRandom) -> Lightning {
                Lightning {
                    base: Entity::init(at, SIZE, SIZE),
                    seed: rand.next_long(),
                    life: FIRST_FLASH,
                    flashes_left: rand.next_int_bound(MAX_EXTRA_FLASHES) + 1,
                    next_flash: 0,
                    dead: false,
                }
            }

            pub fn scorch(&self, world_map: &mut World, rand: &mut JavaRandom) {
                if !world_map.difficulty.at_least(Difficulty::Normal) {
                    return;
                }

                let x = floor_double(self.base.position.x);
                let y = floor_double(self.base.position.y);
                let z = floor_double(self.base.position.z);
                light_fire(world_map, BlockPos::new(x, y, z));

                for _ in 0..SCATTER_FIRES {
                    light_fire(
                        world_map,
                        BlockPos::new(
                            x + rand.next_int_bound(3) - 1,
                            y + rand.next_int_bound(3) - 1,
                            z + rand.next_int_bound(3) - 1,
                        ),
                    );
                }
            }

            pub fn tick(&mut self, rand: &mut JavaRandom) -> Step {
                let mut step = Step::default();

                if self.life == FIRST_FLASH {
                    step.struck = true;
                }

                self.life -= 1;
                if self.life < 0 {
                    if self.flashes_left == 0 {
                        self.dead = true;
                    } else if self.life < -self.next_flash {
                        self.flashes_left -= 1;
                        self.life = 1;
                        self.seed = rand.next_long();
                        self.next_flash = rand.next_int_bound(FLASH_SPAN);
                        step.reflash = true;
                    }
                }
                step
            }

            pub fn is_visible(&self) -> bool {
                self.life >= 0
            }

            pub fn bounding_box(&self) -> Aabb {
                Aabb::new(
                    self.base.position.x - STRIKE_REACH,
                    self.base.position.y - STRIKE_REACH,
                    self.base.position.z - STRIKE_REACH,
                    self.base.position.x + STRIKE_REACH,
                    self.base.position.y + STRIKE_LIFT + STRIKE_REACH,
                    self.base.position.z + STRIKE_REACH,
                )
            }
        }

        fn light_fire(world_map: &mut World, pos: BlockPos) {
            if pos.y < 0 || pos.y >= rosebed_chunk::chunk::HEIGHT as i32 {
                return;
            }
            if world_map.get_block(pos) != super::block::Block::air {
                return;
            }
            world_map.set_block_with_notify(pos, super::block::Block::fire);
        }
    }

    pub mod painting {
        //! The real `rosebed-entities-misc` port of
        //! `src/game/entity/Painting.zig` for the art table, placement, the
        //! recheck clock and the save record; [`fits`] re-runs the real
        //! obstruction and overlap test over this crate's `rosebed-world`
        //! `World`.

        use rosebed_core::math::util::floor_double;
        use rosebed_core::world::block_pos::BlockPos;

        pub use rosebed_entities_misc::painting::{
            Art, Direction, Info, Painting, RECHECK_TICKS,
        };

        use super::world::World;

        pub fn fits(
            painting: &Painting,
            world_map: &World,
            others: &[Painting],
            skip: Option<usize>,
        ) -> bool {
            if rosebed_game_physics::physics::is_box_obstructed(world_map, painting.box_) {
                return false;
            }

            let size = painting.art.info();
            let across = size.size_x / 16;
            let down = size.size_y / 16;

            let mut origin_x = painting.tile[0];
            let mut origin_z = painting.tile[2];
            let half_across: f64 = size.size_x as f64 / 32.0;
            match painting.direction {
                0 | 2 => origin_x = floor_double(painting.position.x - half_across),
                1 | 3 => origin_z = floor_double(painting.position.z - half_across),
                _ => unreachable!("a painting direction is a u2"),
            }
            let origin_y = floor_double(painting.position.y - size.size_y as f64 / 32.0);

            for column in 0..across {
                for row in 0..down {
                    let step = column as i32;
                    let lift = row as i32;
                    let material = match painting.direction {
                        0 | 2 => world_map
                            .get_block(BlockPos::new(
                                origin_x + step,
                                origin_y + lift,
                                painting.tile[2],
                            ))
                            .material(),
                        1 | 3 => world_map
                            .get_block(BlockPos::new(
                                painting.tile[0],
                                origin_y + lift,
                                origin_z + step,
                            ))
                            .material(),
                        _ => unreachable!("a painting direction is a u2"),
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
                if painting.box_.intersects(other.box_) {
                    return false;
                }
            }
            true
        }

        pub fn to_record(painting: &Painting) -> super::world::entity_nbt::Painting<'static> {
            painting.to_record()
        }

        pub fn from_record(
            record: super::world::entity_nbt::Painting<'_>,
        ) -> Option<Painting> {
            Painting::from_record(record)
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
            Stack::new(item::Id::Block(block::Block::stone), 1),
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
            Stack::new(item::Id::Block(block::Block::stone), 3),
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
                item::Id::Block(block::Block::log),
                achievements::Id::MineWood,
            ),
            (
                item::Id::Item(item::Item::leather),
                achievements::Id::KillCow,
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
            Stack::new(item::Id::Block(block::Block::planks), 1),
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
            *slot = Some(Stack::new(item::Id::Block(block::Block::stone), 64));
        }
        player.inventory.slots[0].as_mut().unwrap().count = 63;

        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::stone), 5),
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
            Stack::new(item::Id::Block(block::Block::stone), 3),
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
            *slot = Some(Stack::new(item::Id::Item(item::Item::coal), 64));
        }
        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::stone), 3),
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
            Stack::new(item::Id::Block(block::Block::stone), 1),
            &mut rand,
        );
        entities.items[0].pickup_delay = 0;
        entities.items[0].base.position = player.base.position;
        entities.tick_items(&w, &roster(&mut [&mut player]), &mut rand);

        for _ in 0..shim::pickup_fx::DURATION - 1 {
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
            Stack::new(item::Id::Block(block::Block::stone), 1),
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
            Stack::new(item::Id::Block(block::Block::stone), 1),
            &mut w.rand,
        );
        entities.spawn_falling_block(BlockPos::new(0, 5, 0), block::Block::sand);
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
            assert_eq!(item::Id::Block(block::Block::wool), wool.stack.id);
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
                stack: Stack::new(item::Id::Item(item::Item::egg), 1),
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
                stack: Stack::new(item::Id::Item(item::Item::snowball), 1),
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
            entity::NO_ID,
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
            entity::NO_ID,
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
                stack: Stack::new(item::Id::Block(block::Block::cobblestone), 1),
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
                stack: Stack::new(item::Id::Item(item::Item::arrow), 1),
            },
            &mut rand,
        );

        assert_eq!(1, entities.arrows.len());
        assert_eq!(0, entities.items.len());

        let shot = entities.arrows[0].clone();
        approx(7.9, shot.base.position.x, 1.0e-9);
        approx(12.5, shot.base.position.y, 1.0e-9);
        assert!(shot.base.motion.x < -1.0);
        assert!(shot.from_player);
        assert_eq!(entity::NO_ID, shot.owner);
    }

    #[test]
    fn a_firing_dispenser_puffs_smoke_out_of_the_face_it_fired_from() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        entities.dispense(
            shim::world::Dispensed {
                pos: BlockPos::new(8, 12, 8),
                step: [0, 1],
                stack: Stack::new(item::Id::Block(block::Block::cobblestone), 1),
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
            .push(shim::particle::spawn_lava(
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
        entities.spawn_water_splash(&w, &base, &mut rand);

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
        context: *mut (),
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

    fn ignore_record(_context: *mut (), _name: Option<&[u8]>, _pos: BlockPos) {}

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
            context: &mut heard as *mut SplashSound as *mut (),
            play_sound: record_splash,
            play_record: ignore_record,
        });

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(6);

        let mut base = Entity::init(Vec3::new(8.0, 4.4, 8.0), 0.6, 1.8);
        base.motion = Vec3::new(0.0, -0.3, 0.0);
        entities.spawn_water_splash(&w, &base, &mut rand);

        assert_eq!(1, heard.count);
        assert_eq!(shim::assets::sounds::random::SPLASH.key, heard.key);
        assert!((0.06 - heard.volume).abs() < 1.0e-5);
        assert!(heard.pitch >= 0.6 && heard.pitch <= 1.4);

        base.motion = Vec3::new(0.0, -30.0, 0.0);
        entities.spawn_water_splash(&w, &base, &mut rand);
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
        let hit = entities.particles[0].clone();

        let mut same_rand = JavaRandom::new(4);
        let _ = same_rand.next_double();
        let _ = same_rand.next_double();
        let _ = same_rand.next_double();
        let plain = shim::particle::spawn(Vec3::ZERO, Vec3::ZERO, 1, &mut same_rand);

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
                Stack::new(item::Id::Block(block::Block::stone), 1),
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
            Stack::new(item::Id::Block(block::Block::stone), 1),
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

    #[test]
    fn a_dropped_stack_survives_a_round_trip_through_its_entity_record() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        entities.drop_stack(
            BlockPos::new(8, 1, 8),
            Stack::new(item::Id::Block(block::Block::wool), 3),
            &mut rand,
        );
        let saved = entities.items[0].to_record();
        let restored = shim::item_entity::ItemEntity::from_record(saved);

        assert_eq!(entities.items[0].stack.id, restored.stack.id);
        assert_eq!(3, restored.stack.count);
        assert_eq!(entities.items[0].stack.meta, restored.stack.meta);
    }

    #[test]
    fn a_primed_stick_of_tnt_hops_upward_and_burns_its_fuse() {
        let w = shim::world::testing::flat_world(0);
        let mut rand = JavaRandom::new(0);

        let mut lit =
            shim::primed_tnt::PrimedTnt::spawn_in_block(BlockPos::new(8, 50, 8), 2, &mut rand);
        approx(8.5, lit.base.position.x, 1.0e-9);
        approx(50.01, lit.base.position.y, 1.0e-9);
        approx(0.2, lit.base.motion.y, 1.0e-9);

        assert_eq!(shim::primed_tnt::Outcome::Burning, lit.tick(&w));
        assert_eq!(shim::primed_tnt::Outcome::Burning, lit.tick(&w));
        assert_eq!(shim::primed_tnt::Outcome::Exploded, lit.tick(&w));
    }

    #[test]
    fn a_painting_needs_a_solid_wall_and_no_other_painting_in_its_space() {
        let mut w = shim::world::testing::flat_world(1);
        let painting = shim::painting::Painting::place([8, 2, 8], 0, shim::painting::Art::Kebab);

        assert!(!shim::painting::fits(&painting, &w, &[], None));
        w.set_block(BlockPos::new(8, 2, 8), block::Block::stone);
        assert!(shim::painting::fits(&painting, &w, &[], None));

        let other = painting.clone();
        assert!(!shim::painting::fits(&painting, &w, &[other], None));
        assert!(shim::painting::fits(
            &painting,
            &w,
            &[painting.clone()],
            Some(0)
        ));
    }

    #[test]
    fn a_blast_carves_the_world_and_records_the_blocks_it_broke() {
        let mut w = shim::world::testing::flat_world(1);
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(0);

        shim::explosion::detonate(
            &mut entities,
            &mut w,
            &[],
            Vec3::new(8.5, 1.0, 8.5),
            4.0,
            false,
            &mut rand,
        );

        assert_eq!(1, entities.blasts.len());
        assert!(!entities.blast_blocks.is_empty());
        assert!(!entities.particles.is_empty());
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
        w.set_block_with_notify(BlockPos::new(8, 4, 8), block::Block::stone);

        let mut entities = Entities::new();
        let hung = shim::painting::Painting::place([8, 4, 8], 0, shim::painting::Art::Kebab);
        entities.spawn_painting(hung.clone());

        let mut rand = JavaRandom::new(7);
        for _ in 0..shim::painting::RECHECK_TICKS * 2 {
            entities.tick_paintings(&w, &mut rand);
        }
        assert_eq!(1, entities.paintings.len());
        assert_eq!(0, entities.items.len());

        w.set_block_with_notify(BlockPos::new(8, 4, 8), block::Block::air);
        for _ in 0..shim::painting::RECHECK_TICKS * 2 {
            entities.tick_paintings(&w, &mut rand);
        }
        assert_eq!(0, entities.paintings.len());
        assert_eq!(1, entities.items.len());

        let dropped = &entities.items[0];
        assert_eq!(item::Id::Item(item::Item::painting), dropped.stack.id);
        approx(hung.position.x, dropped.base.position.x, 1.0e-6);
        approx(hung.position.z, dropped.base.position.z, 1.0e-6);
    }

    #[test]
    fn hit_particles_off_a_pressure_plate_stay_down_at_plate_height_not_mid_block() {
        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(4);

        let plate = block::Block::pressure_plate_stone;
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
                let max = (&*animal).max_health;
                let source = shim::animal::Attacker {
                    position: player.base.position,
                    player: player.base.id,
                    ..Default::default()
                };
                (*animal).hurt(&w, max, Some(source), &mut rand);
                (&mut *animal).dead = true;
            }

            solo_tick(&mut entities, &mut w, &mut player, &mut rand);
            assert_eq!(
                earns,
                player.earned.contains(achievements::Id::KillEnemy)
            );
        }
    }

    #[test]
    fn a_mob_standing_on_a_cactus_is_pricked_by_it() {
        let mut w = shim::world::testing::flat_world(1);
        w.set_block(BlockPos::new(8, 1, 8), block::Block::cactus);

        let mut entities = Entities::new();
        let mut rand = JavaRandom::new(3);
        let mut player = shim::player::Player::spawn(Vec3::new(0.5, 1.0, 0.5));
        let pig = entities.spawn_mob(
            shim::mob::PIG,
            Vec3::new(8.5, 2.0 - 1.0 / 16.0, 8.5),
            &mut rand,
        );
        // SAFETY: spawn_mob returned a live allocation.
        let unhurt = unsafe { (&*pig).health };

        solo_tick(&mut entities, &mut w, &mut player, &mut rand);
        // SAFETY: the pig is still listed and alive.
        assert_eq!(unhurt - 1, unsafe { (&*pig).health });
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
            let max = (&*animal).max_health;
            (*animal).hurt(&w, max, None, &mut rand);
            (&mut *animal).dead = true;
        }

        solo_tick(&mut entities, &mut w, &mut player, &mut rand);
        assert!(!player.earned.contains(achievements::Id::KillEnemy));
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
            assert_ne!(entity::NO_ID, id);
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
            (&mut *doomed.animal).health = 0;
            (&mut *doomed.animal).dead = true;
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
            (&mut *doomed.animal).health = 0;
            (&mut *doomed.animal).dead = true;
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
            (&mut *entities.mobs[0].animal).health = 0;
            (&mut *entities.mobs[0].animal).dead = true;
        }
        solo_tick(&mut entities, &mut w, &mut player, &mut rand);

        entities.spawn_cow(Vec3::new(8.5, 1.0, 8.5));
        assert_ne!(retired, entities.mobs[0].animal().base.id);
    }

    #[test]
    fn a_painting_is_taken_down_by_its_id_rather_than_its_place_in_the_list() {
        let mut entities = Entities::new();

        entities.spawn_painting(shim::painting::Painting {
            id: entity::NO_ID,
            tile: [8, 4, 8],
            direction: 0,
            art: shim::painting::Art::Kebab,
            position: Vec3::new(8.0, 4.0, 8.0),
            box_: Aabb::new(8.0, 4.0, 8.0, 9.0, 5.0, 9.0),
            age: 0,
        });
        entities.spawn_painting(shim::painting::Painting {
            id: entity::NO_ID,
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

        let mut cow = entities.first(shim::mob::COW).unwrap();
        let stored =
            shim::mob::get(shim::mob::COW).store(cow.animal_mut() as *mut shim::animal::Animal);
        let shim::world::nbt::Tag::Compound(compound) = stored else {
            panic!("a stored cow is a compound tag");
        };
        entities.restore_chunk_entity(compound);

        assert_eq!(2, entities.mobs.len());
        let restored = entities.mobs[1].animal().base.id;
        assert_ne!(entity::NO_ID, restored);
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
            Stack::new(item::Id::Item(item::Item::bone), 1),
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
        assert!(held_count(&close_by, item::Id::Item(item::Item::bone)) > 0);
        assert_eq!(0, held_count(&distant, item::Id::Item(item::Item::bone)));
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
        world_map.set_block(BlockPos::new(8, 64, 8), block::Block::fire);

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
        chunk.set_block(8, 65, 8, block::Block::fire);
        chunk.set_block(7, 65, 8, block::Block::planks);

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
        chunk.set_block(8, 65, 8, block::Block::fire);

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
            (&mut *spider.animal).base.motion = Vec3::ZERO;
            (&mut *skeleton.animal).base.motion = Vec3::ZERO;
            (&mut *skeleton.animal).riding = (&*spider.animal).base.id;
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

        let mut arrow = shim::arrow::Arrow::new(Entity::init(
            Vec3::new(8.5, 1.5, 8.5),
            shim::arrow::SIZE,
            shim::arrow::SIZE,
        ));
        arrow.from_player = true;
        arrow.in_ground = true;
        arrow.shake = 2;
        arrow.tile = [8, 0, 8];
        arrow.in_tile = w.get_block(BlockPos::new(8, 0, 8));
        entities.arrows.push(arrow);

        entities.tick_arrows(&w, &roster(&mut [&mut player]), &mut rand);
        assert_eq!(1, entities.arrows.len());
        assert!(player.inventory.slots[0].is_none());

        entities.tick_arrows(&w, &roster(&mut [&mut player]), &mut rand);
        assert_eq!(0, entities.arrows.len());
        assert_eq!(
            item::Id::Item(item::Item::arrow),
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
            w.set_block_with_notify(BlockPos::new(12, y, 8), block::Block::stone);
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
        assert_eq!(shim::thrown::POOF_PARTICLES, poofs);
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
        context: *mut (),
        sound: shim::assets::Sound,
        _at: Vec3,
        _volume: f32,
        _pitch: f32,
    ) {
        // SAFETY: the sink context points at a live SoundLog for the call.
        let log = unsafe { &mut *(context as *mut SoundLog) };
        log.keys.push(sound.key);
    }

    fn log_ignore_record(_context: *mut (), _name: Option<&[u8]>, _pos: BlockPos) {}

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
            before - shim::arrow::DAMAGE,
            entities.first(shim::mob::PIG).unwrap().animal().health
        );
    }

    #[test]
    fn an_arrow_is_heard_landing_both_in_a_wall_and_in_a_mob() {
        let mut w = shim::world::testing::flat_world(1);
        for y in 1..=4 {
            w.set_block_with_notify(BlockPos::new(12, y, 8), block::Block::stone);
        }

        let mut heard = SoundLog { keys: Vec::new() };
        w.sound_sink = Some(shim::world::SoundSink {
            context: &mut heard as *mut SoundLog as *mut (),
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
            before - shim::arrow::DAMAGE,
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
        for _ in 0..shim::arrow::OWNER_GRACE_TICKS - 1 {
            entities.tick_arrows(&w, &roster, &mut rand);
            entities.arrows[0].base.position = chest;
        }
        assert_eq!(20, player.health);

        entities.tick_arrows(&w, &roster, &mut rand);
        assert_eq!(20 - shim::arrow::DAMAGE, player.health);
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
        assert_eq!(20 - shim::arrow::DAMAGE, struck.health);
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

        assert_eq!(20 - shim::arrow::DAMAGE, target.health);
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
