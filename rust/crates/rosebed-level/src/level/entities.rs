//! Bridge over the real `rosebed-entities` manager (`src/game/Entities.zig`).
//!
//! The real [`rosebed_entities::entities::Entities`] is the source of truth for
//! this level's entity collection: items, projectiles, particles, primed TNT,
//! boats, minecarts, hooks and the mob list all live there, and the level's
//! spawn, lookup and tick entry points forward to it. Two pieces stay local:
//!
//! - [`Entities::mobs`]: the real manager stores heap-pinned
//!   `*mut shim::animal::Animal` bodies, while the ported Level code and its
//!   tests read `entities.mobs[i].animal.base...` as a value. [`MobView`] is a
//!   thin pointer view rebuilt from the real list after every mutation.
//! - [`Entities::falling_blocks`]: the real `FallingBlock::tick` is a stub
//!   that lands immediately without gravity, so the ported falling-block test
//!   (a block falls from y=6 onto the floor) keeps the local falling
//!   implementation.
//!
//! PORT-STUB: the player roster is `Rc<RefCell<rosebed_player::Player>>` while
//! the real manager's tick entry points take `&[*mut shim::player::Player]`;
//! they are called with an empty roster (the read-only [`PlayerView`] list is
//! still handed to `tick_mobs`). Bridging a second reduced player copy would
//! silently drop every mutation the manager makes to it.

#![allow(dead_code)]

use std::ops::{Deref, DerefMut};

use rosebed_animal::animal::{Animal, PlayerView, Players};
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{Compound, Tag};
use rosebed_entities::entities as real;
use rosebed_entities::entities::shim::animal::{
    Animal as ShimAnimal, PlayerView as ShimView, Players as ShimPlayers,
};
use rosebed_entity::entity::{Entity, Id, NO_ID};
use rosebed_player::player::{self, Player};
use rosebed_world::world::{Dispensed, EntityIo, PrimedTnt, World};

use super::inventory::ItemStack;
use super::world::Block;
use super::{BlockPos, PlayerRef};

pub use rosebed_entities::entities::BoatRider;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FallingOutcome {
    Falling,
    Landed,
    GaveUp,
}

#[derive(Clone, Debug)]
pub struct FallingBlockEntity {
    pub base: Entity,
    pub block_id: Block,
    pub fall_time: u32,
}

impl FallingBlockEntity {
    pub const SIZE: f64 = 0.98;
    const GRAVITY: f64 = 0.04;
    const DRAG: f64 = 0.98;
    const GIVE_UP_AFTER_TICKS: u32 = 100;

    pub fn spawn(position: Vec3, block_id: Block) -> FallingBlockEntity {
        FallingBlockEntity {
            base: Entity::init(position, Self::SIZE, Self::SIZE),
            block_id,
            fall_time: 0,
        }
    }

    /// PORT-STUB: a simplified gravity fall; the real entity moves through
    /// the world's collision. Good enough for the block to land and turn
    /// back into a block.
    pub fn tick(&mut self, world_map: &World) -> FallingOutcome {
        self.fall_time += 1;
        self.base.motion.y -= Self::GRAVITY;
        self.base.position.y += self.base.motion.y;
        self.base.motion.y *= Self::DRAG;

        let below = world_map.get_block(BlockPos::new(
            self.base.position.x.floor() as i32,
            self.base.position.y.floor() as i32 - 1,
            self.base.position.z.floor() as i32,
        ));
        if below.is_solid() && self.base.motion.y <= 0.0 {
            self.base.motion.y *= -0.5;
            return FallingOutcome::Landed;
        }
        if self.fall_time > Self::GIVE_UP_AFTER_TICKS {
            return FallingOutcome::GaveUp;
        }
        FallingOutcome::Falling
    }
}

/// A handle to one heap-pinned mob body.
///
/// It dereferences straight to the shared `rosebed_animal` body, so
/// `mobs[i].animal.base` and `mobs[i].animal.riding = id` keep the exact shape
/// the ported Level code and tests use.
#[derive(Clone, Copy)]
pub struct AnimalRef(*mut ShimAnimal);

impl AnimalRef {
    fn get(&self) -> &ShimAnimal {
        // SAFETY: views are rebuilt from the manager's live entries and the
        // bodies are boxed, so a listed body stays at this address until it is
        // removed (and the views are rebuilt right after).
        unsafe { &*self.0 }
    }

    fn get_mut(&mut self) -> &mut ShimAnimal {
        // SAFETY: as above; the caller holds the only live view to this body
        // for the duration of the borrow.
        unsafe { &mut *self.0 }
    }
}

impl Deref for AnimalRef {
    type Target = Animal;

    fn deref(&self) -> &Animal {
        self.get()
    }
}

impl DerefMut for AnimalRef {
    fn deref_mut(&mut self) -> &mut Animal {
        self.get_mut()
    }
}

/// One entry of [`Entities::mobs`], mirroring the real manager's mob list.
#[derive(Clone, Copy)]
pub struct MobView {
    pub animal: AnimalRef,
}

/// The real entity manager plus the two compatibility views described in the
/// module docs.
pub struct Entities {
    /// The real manager; all entity state lives here.
    pub real: real::Entities,
    /// PORT-STUB view over `real.mobs` (see [`MobView`]).
    pub mobs: Vec<MobView>,
    /// PORT-STUB local falling-block list (see the module docs).
    pub falling_blocks: Vec<FallingBlockEntity>,
}

impl Default for Entities {
    fn default() -> Entities {
        Entities {
            real: real::Entities::new(),
            mobs: Vec::new(),
            falling_blocks: Vec::new(),
        }
    }
}

impl Deref for Entities {
    type Target = real::Entities;

    fn deref(&self) -> &real::Entities {
        &self.real
    }
}

impl DerefMut for Entities {
    fn deref_mut(&mut self) -> &mut real::Entities {
        &mut self.real
    }
}

fn collect_entities(_: *mut (), _: i32, _: i32, _: &mut Vec<Tag>) {}

fn restore_entity(_: *mut (), _: Compound) {}

impl Entities {
    /// Rebuild the mob views after the real list changed.
    fn sync_mobs(&mut self) {
        self.mobs.clear();
        self.mobs.extend(self.real.mobs.iter().map(|entry| MobView {
            animal: AnimalRef(entry.animal),
        }));
    }

    pub fn take_id(&mut self) -> Id {
        self.real.take_id()
    }

    pub fn stamp_ids(&mut self) {
        self.real.stamp_ids();
        for entity in &mut self.falling_blocks {
            if entity.base.id == NO_ID {
                entity.base.id = self.real.take_id();
            }
        }
    }

    pub fn deinit(&mut self) {
        self.real.deinit();
        self.mobs.clear();
        self.falling_blocks.clear();
    }

    /// PORT-STUB: `rosebed-world`'s entity io carries the real `rosebed_core`
    /// NBT, while per-kind entity NBT is not ported in the entity manager.
    /// Keep the no-op hooks the world calls.
    pub fn entity_io(&mut self) -> EntityIo {
        EntityIo {
            context: self as *mut Entities as *mut (),
            collect: collect_entities,
            restore: restore_entity,
        }
    }

    pub fn any_in_box(&mut self, box_: Aabb, living_only: bool) -> bool {
        self.real.any_in_box(box_, living_only)
    }

    pub fn drop_stack(&mut self, pos: BlockPos, stack: ItemStack, rand: &mut JavaRandom) {
        self.real.drop_stack(pos, stack, rand);
    }

    pub fn spawn_falling_block(&mut self, pos: BlockPos, block_id: Block) {
        // PORT-STUB: the real `FallingBlock::tick` lands immediately without
        // gravity, so the level keeps its own falling list.
        let position = Vec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5);
        self.falling_blocks
            .push(FallingBlockEntity::spawn(position, block_id));
    }

    pub fn prime_tnt(&mut self, lit: PrimedTnt, rand: &mut JavaRandom) {
        self.real.prime_tnt(
            real::shim::world::PrimedTnt {
                pos: lit.pos,
                fuse: lit.fuse,
            },
            rand,
        );
    }

    pub fn dispense(&mut self, shot: Dispensed, rand: &mut JavaRandom) {
        self.real.dispense(
            real::shim::world::Dispensed {
                pos: shot.pos,
                step: shot.step,
                stack: super::carried_stack(shot.stack),
            },
            rand,
        );
    }

    pub fn spawn_torch_burnout_smoke(&mut self, pos: BlockPos, rand: &mut JavaRandom) {
        self.real.spawn_torch_burnout_smoke(pos, rand);
    }

    pub fn spawn_evaporation_smoke(&mut self, pos: BlockPos, rand: &mut JavaRandom) {
        self.real.spawn_evaporation_smoke(pos, rand);
    }

    pub fn spawn_redstone_ore_particles(&mut self, world_map: &mut World, pos: BlockPos) {
        // The world owns the RNG here; lend it to the manager and keep the
        // stream state.
        let mut rand = world_map.rand.clone();
        self.real
            .spawn_redstone_ore_particles(&*world_map, pos, &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_boats(&mut self, world_map: &mut World, rider: Option<BoatRider>) {
        let mut rand = world_map.rand.clone();
        self.real.tick_boats(world_map, rider, &mut rand);
        world_map.rand = rand;
    }

    pub fn boat_by_id(&mut self, id: Id) -> Option<&mut real::shim::boat::Boat> {
        self.real.boat_by_id(id)
    }

    pub fn minecart_by_id(&mut self, id: Id) -> Option<&mut real::shim::minecart::Minecart> {
        self.real.minecart_by_id(id)
    }

    pub fn mob_index_by_id(&self, id: Id) -> Option<usize> {
        self.mobs
            .iter()
            .position(|entry| entry.animal.base.id == id)
    }

    pub fn tick_minecarts(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_minecarts(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_hooks(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_hooks(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_arrows(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_arrows(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_fireballs(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_fireballs(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_thrown(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_thrown(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_items(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_items(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_primed(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_primed(world_map, &[], &mut rand);
        world_map.rand = rand;
    }

    pub fn tick_lightning(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        let mut rand = world_map.rand.clone();
        self.real.tick_lightning(world_map, &[], &mut rand);
        world_map.rand = rand;
        self.sync_mobs();
    }

    pub fn strike_lightning(&mut self, world_map: &mut World, at: Vec3) {
        let mut rand = world_map.rand.clone();
        self.real.strike_lightning(world_map, at, &mut rand);
        world_map.rand = rand;
    }

    pub fn apply_piston_shoves(&mut self, world_map: &mut World, _roster: &[PlayerRef]) {
        self.real.apply_piston_shoves(world_map, &[]);
    }

    pub fn tick_mobs(
        &mut self,
        world_map: &mut World,
        _roster: &[PlayerRef],
        players: Players<'_>,
    ) {
        let views: Vec<ShimView> = players
            .views
            .iter()
            .map(|view| ShimView {
                id: view.id,
                position: view.position,
                eye_height: view.eye_height,
                alive: view.alive,
                height: view.height,
                held: view.held,
                name: view.name.to_string(),
            })
            .collect();
        let mut rand = world_map.rand.clone();
        self.real
            .tick_mobs(world_map, &[], ShimPlayers::of(&views), &mut rand);
        world_map.rand = rand;
        self.sync_mobs();
    }

    pub fn tick_paintings(&mut self, world_map: &mut World) {
        let mut rand = world_map.rand.clone();
        self.real.tick_paintings(world_map, &mut rand);
        world_map.rand = rand;
    }

    pub fn spawn_pig(&mut self, position: Vec3) {
        self.real.spawn_pig(position);
        self.sync_mobs();
    }

    pub fn spawn_spider(&mut self, position: Vec3) {
        self.real.spawn_spider(position);
        // The manager's shared-Animal spawn path drops the concrete Spider
        // body's mounted offset; restore the real constant so riders sit on
        // the spider's back.
        if let Some(entry) = self.real.mobs.last_mut() {
            entry.animal_mut().mounted_offset = rosebed_monsters::spider::MOUNTED_OFFSET;
        }
        self.sync_mobs();
    }

    pub fn spawn_skeleton(&mut self, position: Vec3) {
        self.real.spawn_skeleton(position);
        self.sync_mobs();
    }

    pub fn animal_count(&self) -> usize {
        self.real.animal_count()
    }
}

pub fn view_of(player: &Player) -> PlayerView {
    let held = player
        .inventory
        .selected_stack()
        .and_then(|stack| match stack.id {
            rosebed_inventory::inventory::Id::Item(id) => Some(id),
            rosebed_inventory::inventory::Id::Block(_) => None,
        });

    PlayerView {
        id: player.base.id,
        position: player.base.position,
        eye_height: player::EYE_HEIGHT,
        alive: player.health > 0,
        height: player::HEIGHT,
        held,
        ..PlayerView::default()
    }
}
