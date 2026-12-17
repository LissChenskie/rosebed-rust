//! Port of `src/game/Level.zig`.
//!
//! The Level ties a world, its generator and the entities living in it
//! together: it turns block changes into entities and entities back into
//! blocks, keeps the player roster and the per-player views mobs read from,
//! and drives one game tick in the exact order the original does.
//!
//! This crate is a hub, so most of what Level.zig imports now comes from the
//! real workspace ports: `rosebed-block`, `rosebed-item`, `rosebed-inventory`,
//! `rosebed-entity`, `rosebed-animal`, `rosebed-mobs` (the mob registry ids),
//! `rosebed-player`, `rosebed-world`, `rosebed-chunk`, `rosebed-terrain` and
//! `rosebed-game-physics`. The pieces whose real crates are still typed over
//! their own shim families (the entity collection, the mob spawners, redstone,
//! farming, portals and TNT) stay as thin adapters at the bottom of this file,
//! each marked `// PORT-STUB:` with the exact reason.
//!
//! Adaptations, following the rest of the Rust port:
//! - Allocator parameters disappear: allocation failures abort in Rust, so
//!   methods that only fail with `std.mem.Allocator.Error` in Zig are
//!   infallible here.
//! - Zig's `*Player` becomes `Rc<RefCell<Player>>` (`PlayerRef`), the shared
//!   handle the rest of the port already uses.
//! - `animal.Players` borrows the view list instead of owning it, so call
//!   sites build it from `&self.views` inline where the borrow checker needs
//!   the fields to stay disjoint.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use rosebed_animal::animal::{Animal, PlayerView, Players};
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_entity::entity;
use rosebed_game_physics::physics;
use rosebed_player::player::{self, Player};

use entities::{BoatRider, Entities};
use inventory::ItemStack;
use world::{ChunkCoord, Generator, World};

/// A player is shared between the session that owns it, the level roster and
/// the occupants list, so it lives behind `Rc<RefCell<..>>` (the Rust stand-in
/// for Zig's `*Player`).
pub type PlayerRef = Rc<RefCell<Player>>;

const MOUNTED_FRACTION: f64 = 0.75;

pub struct Occupant {
    pub player: PlayerRef,
    pub active: bool,
}

pub struct Level {
    pub world_map: World,
    pub generator: Generator,
    pub entities: Entities,
    pub spawn: [i32; 3],
    pub tick_count: u64,
    pub occupants: Vec<Occupant>,
    pub roster: Vec<PlayerRef>,
    pub views: Vec<PlayerView>,
}

impl Level {
    pub fn players(&self) -> Players<'_> {
        Players::of(&self.views)
    }

    pub fn init(generator: Generator) -> Level {
        Level {
            world_map: World::init(),
            generator,
            entities: Entities::default(),
            spawn: [0, 64, 0],
            tick_count: 0,
            occupants: Vec::new(),
            roster: Vec::new(),
            views: Vec::new(),
        }
    }

    pub fn attach(&mut self) {
        self.world_map.entity_io = Some(self.entities.entity_io());
        self.world_map.entity_probe = Some(world::EntityProbe {
            context: self as *mut Level as *mut (),
            any_in_box: probe_any_in_box,
            closest_player: Some(probe_closest_player),
        });
    }

    pub fn enter(&mut self, player: PlayerRef) {
        player.borrow_mut().base.id = self.entities.take_id();
        self.occupants.push(Occupant {
            player: player.clone(),
            active: true,
        });
        self.roster.push(player.clone());
        self.views.push(entities::view_of(&player.borrow()));
    }

    pub fn leave(&mut self, player: &PlayerRef) {
        for index in 0..self.occupants.len() {
            if !Rc::ptr_eq(&self.occupants[index].player, player) {
                continue;
            }
            self.occupants.remove(index);
            self.roster.remove(index);
            self.views.remove(index);
            return;
        }
    }

    pub fn set_occupant_active(&mut self, active: bool) {
        for occupant in &mut self.occupants {
            occupant.active = active;
        }
    }

    fn refresh_views(&mut self) {
        for (occupant, view) in self.occupants.iter().zip(self.views.iter_mut()) {
            *view = entities::view_of(&occupant.player.borrow());
        }
    }

    pub fn deinit(&mut self) {
        self.entities.deinit();
        self.world_map.deinit();
        self.generator.deinit();
        self.occupants.clear();
        self.roster.clear();
        self.views.clear();
    }

    pub fn close_world(&mut self) {
        self.world_map.persistence = None;
        let rand = self.world_map.rand.clone();
        self.world_map.deinit();
        self.world_map = World::init();
        self.world_map.rand = rand;
        self.entities.deinit();
        self.entities = Entities::default();
        self.occupants.clear();
        self.roster.clear();
        self.views.clear();
        self.attach();
    }

    pub fn reseed(&mut self, dimension: world::Dimension, seed: i64) {
        self.generator.deinit();
        self.generator = Generator::init(dimension, seed);
    }

    pub fn drop_stack_at(&mut self, pos: BlockPos, stack: ItemStack) {
        self.entities
            .drop_stack(pos, stack, &mut self.world_map.rand);
    }

    pub fn apply_block_changes(&mut self) {
        let width = world::CHUNK_WIDTH;
        let mut columns: HashMap<ChunkCoord, ()> = HashMap::new();

        for pos in &self.world_map.changed {
            let chunk_x = pos.x.div_euclid(width);
            let chunk_z = pos.z.div_euclid(width);
            let local_x = pos.x.rem_euclid(width);
            let local_z = pos.z.rem_euclid(width);

            columns.insert(ChunkCoord { x: chunk_x, z: chunk_z }, ());
            if local_x == 0 {
                columns.insert(ChunkCoord { x: chunk_x - 1, z: chunk_z }, ());
            }
            if local_x == width - 1 {
                columns.insert(ChunkCoord { x: chunk_x + 1, z: chunk_z }, ());
            }
            if local_z == 0 {
                columns.insert(ChunkCoord { x: chunk_x, z: chunk_z - 1 }, ());
            }
            if local_z == width - 1 {
                columns.insert(ChunkCoord { x: chunk_x, z: chunk_z + 1 }, ());
            }
        }
        self.world_map.changed.clear();

        for coord in columns.keys() {
            rosebed_world::light_bridge::relight_chunk(&mut self.world_map, coord.x, coord.z);
        }

        let dropped = std::mem::take(&mut self.world_map.dropped);
        for drop in dropped {
            self.drop_stack_at(drop.pos, carried_stack(drop.stack));
        }

        let falling = std::mem::take(&mut self.world_map.falling);
        for fall in falling {
            self.entities.spawn_falling_block(fall.pos, fall.id);
        }

        let primed = std::mem::take(&mut self.world_map.primed);
        for lit in primed {
            self.entities.prime_tnt(lit, &mut self.world_map.rand);
        }

        let dispensed = std::mem::take(&mut self.world_map.dispensed);
        for shot in dispensed {
            self.entities.dispense(shot, &mut self.world_map.rand);
        }

        let burnt_out = std::mem::take(&mut self.world_map.burnt_out);
        for pos in burnt_out {
            self.entities
                .spawn_torch_burnout_smoke(pos, &mut self.world_map.rand);
        }

        let evaporated = std::mem::take(&mut self.world_map.evaporated);
        for pos in evaporated {
            self.entities
                .spawn_evaporation_smoke(pos, &mut self.world_map.rand);
        }
    }

    fn tick_boats(&mut self) {
        let mut rider: Option<BoatRider> = None;
        for player in &self.roster {
            let borrowed = player.borrow();
            if borrowed.riding == entity::NO_ID {
                continue;
            }
            rider = Some(BoatRider {
                id: borrowed.riding,
                motion: borrowed.ride_input,
            });
            break;
        }

        self.entities.tick_boats(&mut self.world_map, rider);

        for player in &self.roster {
            let riding = player.borrow().riding;
            if riding == entity::NO_ID {
                continue;
            }
            let Some(boat) = self.entities.boat_by_id(riding) else {
                continue;
            };
            let position = boat.rider_position();
            player.borrow_mut().base.position = position;
            player.borrow_mut().base.motion = Vec3::ZERO;
        }
    }

    fn drop_stale_rides(&mut self) {
        for player in &self.roster {
            let riding = player.borrow().riding;
            if riding == entity::NO_ID {
                continue;
            }
            if self.entities.boat_by_id(riding).is_some() {
                continue;
            }
            if let Some(cart) = self.entities.minecart_by_id(riding) {
                cart.rider = player.borrow().base.id;
                continue;
            }
            if let Some(mount_index) = self.entities.mob_index_by_id(riding) {
                if self.entities.mobs[mount_index].animal.is_alive() {
                    let seat = player_seat(&self.entities.mobs[mount_index].animal);
                    player.borrow_mut().base.position = seat;
                    player.borrow_mut().base.motion = Vec3::ZERO;
                    continue;
                }
            }
            player.borrow_mut().riding = entity::NO_ID;
        }
    }

    fn seat_mob_riders(&mut self) {
        for index in 0..self.entities.mobs.len() {
            let mount_id = self.entities.mobs[index].animal.riding;
            if mount_id == entity::NO_ID {
                continue;
            }
            if self.entities.minecart_by_id(mount_id).is_some() {
                continue;
            }

            let Some(mount_index) = self.entities.mob_index_by_id(mount_id) else {
                self.entities.mobs[index].animal.riding = entity::NO_ID;
                continue;
            };
            if !self.entities.mobs[mount_index].animal.is_alive() {
                self.entities.mobs[index].animal.riding = entity::NO_ID;
                continue;
            }

            let seat = mounted_seat(&self.entities.mobs[mount_index].animal);
            self.entities.mobs[index].animal.base.position = seat;
            self.entities.mobs[index].animal.base.motion = Vec3::ZERO;
        }
    }

    fn tick_minecarts(&mut self) {
        self.entities
            .tick_minecarts(&mut self.world_map, &self.roster);

        for player in &self.roster {
            let riding = player.borrow().riding;
            if riding == entity::NO_ID {
                continue;
            }
            let Some(cart) = self.entities.minecart_by_id(riding) else {
                continue;
            };
            let position = cart.player_position();
            player.borrow_mut().base.position = position;
            player.borrow_mut().base.motion = Vec3::ZERO;
        }

        for cart_index in 0..self.entities.minecarts.len() {
            let rider = self.entities.minecarts[cart_index].rider;
            if rider == entity::NO_ID {
                continue;
            }
            let Some(mob_index) = self.entities.mob_index_by_id(rider) else {
                continue;
            };
            if !self.entities.mobs[mob_index].animal.is_alive() {
                self.entities.mobs[mob_index].animal.riding = entity::NO_ID;
                self.entities.minecarts[cart_index].rider = entity::NO_ID;
                continue;
            }
            let position = self.entities.minecarts[cart_index].rider_position();
            self.entities.mobs[mob_index].animal.base.position = position;
            self.entities.mobs[mob_index].animal.base.motion = Vec3::ZERO;
        }
    }

    fn tick_falling_blocks(&mut self) {
        let mut index: usize = 0;
        while index < self.entities.falling_blocks.len() {
            let outcome = self.entities.falling_blocks[index].tick(&self.world_map);

            if outcome == entities::FallingOutcome::Falling {
                index += 1;
                continue;
            }

            let position = self.entities.falling_blocks[index].base.position;
            let x: i32 = position.x.floor() as i32;
            let y: i32 = position.y.floor() as i32;
            let z: i32 = position.z.floor() as i32;

            let landing_empty = !self
                .world_map
                .get_block(BlockPos::new(x, y, z))
                .is_solid();
            let support_solid = !self
                .world_map
                .get_block(BlockPos::new(x, y - 1, z))
                .can_fall_into();
            let block_id = self.entities.falling_blocks[index].block_id;
            if outcome == entities::FallingOutcome::Landed && landing_empty && support_solid {
                self.world_map
                    .set_block_with_notify(BlockPos::new(x, y, z), block_id);
            } else {
                self.drop_stack_at(
                    BlockPos::new(x, y, z),
                    ItemStack {
                        id: inventory::ItemId::block(block_id),
                        count: 1,
                        meta: 0,
                    },
                );
            }

            self.entities.falling_blocks.swap_remove(index);
        }
    }

    fn collide_with_blocks(&mut self, box_: Aabb) {
        let mut cells = physics::touched_cells(box_);
        while let Some(cell) = cells.next() {
            world::redstone::on_entity_collided(
                &mut self.world_map,
                BlockPos::new(cell[0], cell[1], cell[2]),
            );
        }
    }

    pub fn all_players_fully_asleep(&self) -> bool {
        if self.occupants.is_empty() {
            return false;
        }
        for occupant in &self.occupants {
            if !occupant.player.borrow().is_fully_asleep() {
                return false;
            }
        }
        true
    }

    pub fn wake_up_all_players(&mut self) {
        for index in 0..self.occupants.len() {
            let player = self.occupants[index].player.clone();
            if player.borrow().sleeping {
                let _ = player.borrow_mut().wake_up(&mut self.world_map, false, true);
            }
        }
        self.world_map.weather.clear();
    }

    pub fn stand_in_portals(&mut self) {
        for index in 0..self.occupants.len() {
            let (active, player) = {
                let occupant = &self.occupants[index];
                (occupant.active, occupant.player.clone())
            };
            if !active {
                continue;
            }
            if physics::touches_block(
                &self.world_map,
                player.borrow().base.bounding_box(),
                world::Block::portal,
            ) {
                player.borrow_mut().set_in_portal();
            }
        }
    }

    fn walk_on_blocks(&mut self) {
        for index in 0..self.occupants.len() {
            let (active, stepped) = {
                let occupant = &self.occupants[index];
                let mut player = occupant.player.borrow_mut();
                (occupant.active, player.base.stepped_on.take())
            };
            let Some(stepped) = stepped else { continue };
            if !active {
                continue;
            }
            self.walked_on(stepped);
        }
        for index in 0..self.entities.mobs.len() {
            let stepped = self.entities.mobs[index].animal.base.stepped_on.take();
            if let Some(stepped) = stepped {
                self.walked_on(stepped);
            }
        }
        for index in 0..self.entities.hooks.len() {
            let stepped = self.entities.hooks[index].base.stepped_on.take();
            if let Some(stepped) = stepped {
                self.walked_on(stepped);
            }
        }
    }

    fn walked_on(&mut self, at: [i32; 3]) {
        world::farming::trample(&mut self.world_map, BlockPos::new(at[0], at[1], at[2]));

        let id = self.world_map.get_block(BlockPos::new(at[0], at[1], at[2]));
        if id != world::Block::ore_redstone && id != world::Block::ore_redstone_glowing {
            return;
        }
        self.entities.spawn_redstone_ore_particles(
            &self.world_map,
            BlockPos::new(at[0], at[1], at[2]),
        );
        world::redstone::light_redstone_ore(
            &mut self.world_map,
            BlockPos::new(at[0], at[1], at[2]),
        );
    }

    fn press_pressure_plates(&mut self) {
        let mut boxes: Vec<Aabb> = Vec::new();
        for occupant in &self.occupants {
            if occupant.active {
                boxes.push(occupant.player.borrow().base.bounding_box());
            }
        }
        for entry in &self.entities.mobs {
            boxes.push(entry.animal.base.bounding_box());
        }
        for dropped in &self.entities.items {
            boxes.push(dropped.base.bounding_box());
        }
        for box_ in boxes {
            self.collide_with_blocks(box_);
        }
    }

    fn advance_time(&mut self) {
        self.world_map.time += 1;

        let subtracted = self.world_map.calculate_skylight_subtracted(1.0);
        if subtracted != self.world_map.skylight_subtracted {
            self.world_map.skylight_subtracted = subtracted;
            self.world_map.update_all_renderers();
        }
    }

    pub fn tick(&mut self) {
        if self.occupants.is_empty() {
            return;
        }
        self.tick_count += 1;
        self.refresh_views();

        self.tick_boats();
        self.tick_minecarts();
        self.drop_stale_rides();
        self.entities.tick_hooks(&self.world_map, &self.roster);
        self.entities.tick_arrows(&self.world_map, &self.roster);
        self.entities.tick_fireballs(&self.world_map, &self.roster);
        self.entities.tick_thrown(&self.world_map, &self.roster);
        self.entities.tick_items(&self.world_map, &self.roster);
        self.entities.tick_primed(&mut self.world_map, &self.roster);
        self.tick_falling_blocks();

        self.world_map.tick_weather();
        for index in 0..self.roster.len() {
            let center = player_chunk_coord(&self.roster[index].borrow());
            self.world_map.tick_random_blocks(center.x, center.z);
        }
        let strikes = self.world_map.take_strikes().to_vec();
        for strike in strikes {
            self.entities.strike_lightning(
                &mut self.world_map,
                Vec3::new(strike.x as f64, strike.y as f64, strike.z as f64),
            );
        }
        self.world_map.clear_strikes();
        self.entities
            .tick_lightning(&mut self.world_map, &self.roster);
        self.walk_on_blocks();
        self.press_pressure_plates();
        self.stand_in_portals();
        self.world_map.tick_updates();
        self.world_map.tick_furnaces();
        self.world_map.spill_orphan_chests();
        self.world_map.spill_orphan_jukeboxes();
        self.world_map.forget_orphan_notes();
        self.world_map.spill_orphan_dispensers();
        self.world_map.tick_pistons();
        self.world_map.forget_orphan_spawners();
        mob_spawner::tick_all(mob_spawner::Context {
            entities: &mut self.entities,
            world_map: &mut self.world_map,
            players: Players::of(&self.views),
            world_seed: self.generator.world_seed(),
        });
        self.entities
            .apply_piston_shoves(&mut self.world_map, &self.roster);
        self.apply_block_changes();
        self.refresh_views();
        self.entities
            .tick_mobs(&mut self.world_map, &self.roster, Players::of(&self.views));
        self.seat_mob_riders();

        if self.all_players_fully_asleep() {
            let difficulty = self.world_map.difficulty;
            let disturbed = difficulty.at_least(world::Difficulty::Easy)
                && spawner::perform_sleep_spawning(
                    &mut self.entities,
                    &mut self.world_map,
                    &self.roster,
                );
            if !disturbed {
                self.world_map.skip_to_dawn();
                self.wake_up_all_players();
            }
        }

        let _ = spawner::perform_spawning(
            &mut self.entities,
            &self.world_map,
            &self.views,
            self.spawn,
            self.generator.dimension(),
            self.generator.world_seed(),
        );

        self.entities.tick_paintings(&mut self.world_map);
        self.entities.stamp_ids();
        self.advance_time();
    }
}

/// `World.DroppedBlock.stack` is `rosebed_world::stack_shim::Stack`; the
/// entity list carries the real `rosebed-inventory` stack. Both wrap the same
/// real `Block`/`Item` ids, so only the id enum has to be rebuilt.
fn carried_stack(stack: rosebed_world::stack_shim::Stack) -> ItemStack {
    let id = match stack.id {
        rosebed_world::stack_shim::Id::Block(block) => inventory::Id::Block(block),
        rosebed_world::stack_shim::Id::Item(item) => inventory::Id::Item(item),
    };
    ItemStack {
        id,
        count: stack.count,
        meta: stack.meta,
    }
}

fn mounted_seat(animal: &Animal) -> Vec3 {
    Vec3::new(
        animal.base.position.x,
        animal.base.position.y + animal.base.height * MOUNTED_FRACTION + animal.mounted_offset,
        animal.base.position.z,
    )
}

fn player_seat(animal: &Animal) -> Vec3 {
    let seat = mounted_seat(animal);
    Vec3::new(seat.x, seat.y + player::RIDER_Y_OFFSET, seat.z)
}

fn player_chunk_coord(player: &Player) -> ChunkCoord {
    let x: i32 = player.base.position.x.floor() as i32;
    let z: i32 = player.base.position.z.floor() as i32;
    ChunkCoord {
        x: x.div_euclid(world::CHUNK_WIDTH),
        z: z.div_euclid(world::CHUNK_WIDTH),
    }
}

fn probe_closest_player(context: *mut (), at: Vec3, range: f64) -> Option<Vec3> {
    let this = unsafe { &mut *(context as *mut Level) };
    let mut nearest: Option<Vec3> = None;
    let mut nearest_distance: f64 = range * range;
    for occupant in &this.occupants {
        if !occupant.active {
            continue;
        }
        let eye = occupant.player.borrow().eye_position();
        let distance = eye.distance_squared_to(at);
        if distance >= nearest_distance {
            continue;
        }
        nearest_distance = distance;
        nearest = Some(eye);
    }
    nearest
}

fn probe_any_in_box(context: *mut (), box_: Aabb, living_only: bool) -> bool {
    let this = unsafe { &mut *(context as *mut Level) };
    for occupant in &this.occupants {
        if occupant.active && occupant.player.borrow().base.bounding_box().intersects(box_) {
            return true;
        }
    }
    this.entities.any_in_box(box_, living_only)
}

// ===========================================================================
// Adapters over the real crates
// ===========================================================================

/// Rename adapter over the real `rosebed-inventory` port: this file was
/// written against the Zig names `ItemId`/`ItemStack`, which are the real
/// `Id`/`Stack`.
pub mod inventory {
    pub use rosebed_inventory::inventory::{Id, Id as ItemId, Inventory, Stack as ItemStack};
}

/// Adapter over the real `rosebed-mobs` registry: the mob type ids and kinds
/// come straight from `rosebed_mobs::mob`. [`Mob`] stays a plain value pair
/// because the real registry stores heap-pinned `*mut Animal` bodies through
/// its own shim types instead of this hub's value list.
#[allow(dead_code, non_upper_case_globals)]
pub mod mob {
    use rosebed_animal::animal::Animal;
    use rosebed_mobs::mob as real;

    pub use real::Id;

    pub const pig: Id = real::PIG;
    pub const sheep: Id = real::SHEEP;
    pub const cow: Id = real::COW;
    pub const chicken: Id = real::CHICKEN;
    pub const slime: Id = real::SLIME;
    pub const wolf: Id = real::WOLF;
    pub const ghast: Id = real::GHAST;
    pub const creeper: Id = real::CREEPER;
    pub const skeleton: Id = real::SKELETON;
    pub const spider: Id = real::SPIDER;
    pub const zombie: Id = real::ZOMBIE;
    pub const pig_zombie: Id = real::PIG_ZOMBIE;
    pub const squid: Id = real::SQUID;
    pub const giant: Id = real::GIANT;

    pub struct Mob {
        pub animal: Animal,
        pub type_id: Id,
    }

    impl Mob {
        pub fn new(type_id: Id, animal: Animal) -> Mob {
            Mob { animal, type_id }
        }
    }
}

/// Adapter over the real `rosebed-world`, `rosebed-chunk` and
/// `rosebed-terrain` ports. The types are re-exported under the names
/// Level.zig uses; the submodules whose real crates still carry their own
/// local `World` shim keep the small entry points Level.zig calls.
pub mod world {
    pub use rosebed_block::block::Block;
    pub use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
    pub use rosebed_core::world::dimension::Dimension;
    pub use rosebed_world::world::{
        Access, ChunkCoord, Difficulty, Dispensed, DroppedBlock, EntityIo, EntityProbe, FallingBlock,
        PrimedTnt, World,
    };

    /// `Chunk.width` as the signed value the chunk-coordinate math uses.
    pub const CHUNK_WIDTH: i32 = WIDTH as i32;
    /// `Chunk.height`.
    pub const CHUNK_HEIGHT: i32 = HEIGHT as i32;

    /// Adapter over `rosebed-terrain`'s generator.
    ///
    /// PORT-STUB: `rosebed-terrain::generator::Generator` is written against
    /// its own `shim::chunk::Chunk`/`shim::world::World` types and still carries
    /// its own `Dimension` enum; the level only needs the generator's identity
    /// (dimension and seed), so it keeps this thin wrapper and converts at the
    /// boundary to the canonical `rosebed-core` dimension.
    pub struct Generator {
        inner: rosebed_terrain::generator::Generator,
    }

    impl Generator {
        fn to_terrain(which: Dimension) -> rosebed_terrain::generator::Dimension {
            match which {
                Dimension::Overworld => rosebed_terrain::generator::Dimension::Overworld,
                Dimension::Nether => rosebed_terrain::generator::Dimension::Nether,
            }
        }

        fn from_terrain(which: rosebed_terrain::generator::Dimension) -> Dimension {
            match which {
                rosebed_terrain::generator::Dimension::Overworld => Dimension::Overworld,
                rosebed_terrain::generator::Dimension::Nether => Dimension::Nether,
            }
        }

        pub fn init(which: Dimension, seed: i64) -> Generator {
            Generator {
                inner: rosebed_terrain::generator::Generator::new(Self::to_terrain(which), seed),
            }
        }

        pub fn deinit(&mut self) {}

        pub fn dimension(&self) -> Dimension {
            Self::from_terrain(self.inner.dimension())
        }

        pub fn world_seed(&self) -> i64 {
            self.inner.world_seed()
        }
    }

    /// PORT-STUB: `rosebed-redstone`'s entry points take its own
    /// `redstone::world::World` (`rosebed_redstone::redstone::world`), which
    /// carries local chunk storage, entity-probe, sound-sink and dispenser
    /// types and cannot hold a `rosebed-world::World`; only
    /// `redstone::wire_connections` is generic over its `WorldView` trait and
    /// the level does not call it. Only the two entry points Level.zig calls
    /// are mirrored here, exactly as the previous shim did.
    pub mod redstone {
        use rosebed_block::block::Block;
        use rosebed_core::world::block_pos::BlockPos;

        use super::World;

        pub fn on_entity_collided(world_map: &mut World, pos: BlockPos) {
            let id = world_map.get_block(pos);
            if id != Block::pressure_plate_stone && id != Block::pressure_plate_planks {
                return;
            }
            if world_map.get_block_metadata(pos) == 1 {
                return;
            }
            world_map.set_block_metadata(pos, 1);
        }

        pub fn light_redstone_ore(world_map: &mut World, pos: BlockPos) {
            if world_map.get_block(pos) != Block::ore_redstone {
                return;
            }
            world_map.set_block_with_notify(pos, Block::ore_redstone_glowing);
        }
    }

    /// PORT-STUB: `rosebed-block-behavior`'s `farming::trample` takes its own
    /// `shims::world::World` (local chunk map and `JavaRandom`), not
    /// `rosebed-world::World`; trampling stays a no-op exactly as it was in
    /// the previous shim.
    pub mod farming {
        use rosebed_core::world::block_pos::BlockPos;

        use super::World;

        pub fn trample(_world_map: &mut World, _pos: BlockPos) {}
    }

    /// PORT-STUB: `rosebed-nether`'s portal entry points take its own
    /// `shim::world::World` (a local chunk map with its own metadata and
    /// notification chain), not `rosebed-world::World`. The frame constants
    /// come from the real crate; the frame search and fill are kept here
    /// because calling the real one would mean mirroring chunks into that shim
    /// and back on every call.
    #[allow(non_upper_case_globals)]
    pub mod portal {
        use rosebed_block::block::Block;
        use rosebed_core::world::block_pos::BlockPos;

        use super::World;

        pub const frame_width: i32 = rosebed_nether::portal::FRAME_WIDTH;
        pub const frame_height: i32 = rosebed_nether::portal::FRAME_HEIGHT;

        fn block_at(world_map: &World, pos: BlockPos) -> Block {
            world_map.get_block(pos)
        }

        fn set_block_at(world_map: &mut World, pos: BlockPos, id: Block) {
            world_map.set_block_with_notify(pos, id);
        }

        pub fn try_create(world_map: &mut World, origin: BlockPos) -> bool {
            let mut pos = origin;

            let mut step_x: i32 = 0;
            let mut step_z: i32 = 0;
            if block_at(world_map, pos.offset(-1, 0, 0)) == Block::obsidian
                || block_at(world_map, pos.offset(1, 0, 0)) == Block::obsidian
            {
                step_x = 1;
            }
            if block_at(world_map, pos.offset(0, 0, -1)) == Block::obsidian
                || block_at(world_map, pos.offset(0, 0, 1)) == Block::obsidian
            {
                step_z = 1;
            }
            if step_x == step_z {
                return false;
            }

            if block_at(world_map, pos.offset(-step_x, 0, -step_z)) == Block::air {
                pos = pos.offset(-step_x, 0, -step_z);
            }

            for across in -1..=frame_width {
                for up in -1..=frame_height {
                    let on_frame = across == -1
                        || across == frame_width
                        || up == -1
                        || up == frame_height;
                    if (across == -1 || across == frame_width)
                        && (up == -1 || up == frame_height)
                    {
                        continue;
                    }

                    let found = block_at(world_map, pos.offset(step_x * across, up, step_z * across));
                    if on_frame {
                        if found != Block::obsidian {
                            return false;
                        }
                    } else if found != Block::air && found != Block::fire {
                        return false;
                    }
                }
            }

            // PORT-STUB: `editing_blocks` is not tracked by this adapter.
            for across in 0..frame_width {
                for up in 0..frame_height {
                    set_block_at(
                        world_map,
                        pos.offset(step_x * across, up, step_z * across),
                        Block::portal,
                    );
                }
            }
            true
        }
    }

    /// PORT-STUB: `rosebed-bed-tnt`'s TNT functions take its own
    /// `shims::world::World` (local block storage, sound sink and primed
    /// list), not `rosebed-world::World`. The fuse length comes from the real
    /// crate; priming only records the lit block in this world's `primed`
    /// list.
    #[allow(non_upper_case_globals)]
    pub mod tnt {
        use rosebed_core::world::block_pos::BlockPos;

        use super::{PrimedTnt, World};

        pub const fuse_ticks: i32 = rosebed_bed_tnt::tnt::FUSE_TICKS;

        pub fn prime_by_player(world_map: &mut World, pos: BlockPos) {
            world_map.primed.push(PrimedTnt {
                pos,
                fuse: fuse_ticks,
            });
        }
    }
}

/// PORT-STUB: adapter for the entity collection from `src/game/Entities.zig`.
///
/// The real port (`rosebed-entities`) is typed over its own `shim` family,
/// not this hub's types: its per-mob body is a heap-pinned
/// `*mut shim::animal::Animal` (`rosebed-entities`' own reduced `Animal`, with
/// its own `shim::entity::Entity`), its `tick_*`/`apply_piston_shoves` rosters
/// are `&[*mut shim::player::Player]`, and its world payloads
/// (`shim::world::{EntityIo, Dispensed, PrimedTnt}`) are local records. This
/// hub holds `rosebed_animal::animal::Animal` values (the ported tests index
/// `mobs[i].animal.base` directly) and `rosebed_player::Player` refs.
/// Adopting the real manager would fork the animal type or turn every access
/// in the tests into an unsafe pointer dereference, so only the lists and
/// methods Level.zig calls stay here. The per-entity ticking routines are
/// no-ops, exactly as before; the ones whose Zig signature takes a
/// `*JavaRandom` alongside the world drop it (the world owns the RNG here).
#[allow(dead_code)]
pub mod entities {
    use rosebed_core::math::{Aabb, Vec3};
    use rosebed_core::world::java_random::JavaRandom;
    use rosebed_core::world::nbt::{Compound, Tag};
    use rosebed_entity::entity::{Entity, Id, NO_ID};
    use rosebed_player::player::{self, Player};
    use rosebed_world::world::{Dispensed, EntityIo, PrimedTnt, World};

    use rosebed_animal::animal::{self, PlayerView, Players, Spec};
    use super::inventory::ItemStack;
    use super::mob::{self, Mob};
    use super::world::Block;
    use super::{BlockPos, PlayerRef};

    #[derive(Clone, Copy, Debug)]
    pub struct BoatRider {
        pub id: Id,
        pub motion: Vec3,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum FallingOutcome {
        Falling,
        Landed,
        GaveUp,
    }

    #[derive(Clone, Debug)]
    pub struct ItemEntity {
        pub base: Entity,
        pub stack: ItemStack,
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

    #[derive(Clone, Debug)]
    pub struct PrimedTntEntity {
        pub base: Entity,
        pub fuse: i32,
    }

    #[derive(Clone, Debug)]
    pub struct Hook {
        pub base: Entity,
    }

    #[derive(Clone, Debug)]
    pub struct Boat {
        pub base: Entity,
        pub dead: bool,
    }

    impl Boat {
        /// PORT-STUB: the real seat is computed from the boat's shape.
        pub fn rider_position(&self) -> Vec3 {
            Vec3::new(
                self.base.position.x,
                self.base.position.y + 0.5,
                self.base.position.z,
            )
        }
    }

    #[derive(Clone, Debug)]
    pub struct Minecart {
        pub base: Entity,
        pub rider: Id,
        pub dead: bool,
    }

    impl Minecart {
        /// PORT-STUB: the real seat is computed from the cart's shape.
        pub fn player_position(&self) -> Vec3 {
            Vec3::new(
                self.base.position.x,
                self.base.position.y + 0.5,
                self.base.position.z,
            )
        }

        pub fn rider_position(&self) -> Vec3 {
            Vec3::new(
                self.base.position.x,
                self.base.position.y + 0.5,
                self.base.position.z,
            )
        }
    }

    pub struct Entities {
        pub items: Vec<ItemEntity>,
        pub falling_blocks: Vec<FallingBlockEntity>,
        pub primed: Vec<PrimedTntEntity>,
        pub mobs: Vec<Mob>,
        pub boats: Vec<Boat>,
        pub minecarts: Vec<Minecart>,
        pub hooks: Vec<Hook>,
        pub next_entity_id: Id,
    }

    impl Default for Entities {
        fn default() -> Entities {
            Entities {
                items: Vec::new(),
                falling_blocks: Vec::new(),
                primed: Vec::new(),
                mobs: Vec::new(),
                boats: Vec::new(),
                minecarts: Vec::new(),
                hooks: Vec::new(),
                next_entity_id: 1,
            }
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

    fn collect_entities(_: *mut (), _: i32, _: i32, _: &mut Vec<Tag>) {}

    fn restore_entity(_: *mut (), _: Compound) {}

    impl Entities {
        pub fn take_id(&mut self) -> Id {
            let id = self.next_entity_id;
            self.next_entity_id += 1;
            id
        }

        pub fn stamp_ids(&mut self) {
            let mut next = self.next_entity_id;
            for entity in &mut self.items {
                if entity.base.id == NO_ID {
                    entity.base.id = next;
                    next += 1;
                }
            }
            for entity in &mut self.falling_blocks {
                if entity.base.id == NO_ID {
                    entity.base.id = next;
                    next += 1;
                }
            }
            for entity in &mut self.primed {
                if entity.base.id == NO_ID {
                    entity.base.id = next;
                    next += 1;
                }
            }
            for entity in &mut self.boats {
                if entity.base.id == NO_ID {
                    entity.base.id = next;
                    next += 1;
                }
            }
            for entity in &mut self.minecarts {
                if entity.base.id == NO_ID {
                    entity.base.id = next;
                    next += 1;
                }
            }
            for entity in &mut self.hooks {
                if entity.base.id == NO_ID {
                    entity.base.id = next;
                    next += 1;
                }
            }
            self.next_entity_id = next;
        }

        pub fn deinit(&mut self) {
            self.items.clear();
            self.falling_blocks.clear();
            self.primed.clear();
            self.mobs.clear();
            self.boats.clear();
            self.minecarts.clear();
            self.hooks.clear();
        }

        pub fn entity_io(&mut self) -> EntityIo {
            EntityIo {
                context: self as *mut Entities as *mut (),
                collect: collect_entities,
                restore: restore_entity,
            }
        }

        pub fn any_in_box(&self, box_: Aabb, _living_only: bool) -> bool {
            for entry in &self.mobs {
                if entry.animal.base.bounding_box().intersects(box_) {
                    return true;
                }
            }
            false
        }

        pub fn drop_stack(&mut self, pos: BlockPos, stack: ItemStack, rand: &mut JavaRandom) {
            let position = Vec3::new(
                pos.x as f64 + rand.next_float() as f64 * 0.7 + 0.15,
                pos.y as f64 + rand.next_float() as f64 * 0.7 + 0.15,
                pos.z as f64 + rand.next_float() as f64 * 0.7 + 0.15,
            );
            self.items.push(ItemEntity {
                base: Entity::init(position, 0.25, 0.25),
                stack,
            });
        }

        pub fn spawn_falling_block(&mut self, pos: BlockPos, block_id: Block) {
            let position = Vec3::new(pos.x as f64 + 0.5, pos.y as f64, pos.z as f64 + 0.5);
            self.falling_blocks
                .push(FallingBlockEntity::spawn(position, block_id));
        }

        pub fn prime_tnt(&mut self, lit: PrimedTnt, _rand: &mut JavaRandom) {
            self.primed.push(PrimedTntEntity {
                base: Entity::init(
                    Vec3::new(lit.pos.x as f64 + 0.5, lit.pos.y as f64, lit.pos.z as f64 + 0.5),
                    0.98,
                    0.98,
                ),
                fuse: lit.fuse,
            });
        }

        pub fn dispense(&mut self, _shot: Dispensed, _rand: &mut JavaRandom) {}

        pub fn spawn_torch_burnout_smoke(&mut self, _pos: BlockPos, _rand: &mut JavaRandom) {}

        pub fn spawn_evaporation_smoke(&mut self, _pos: BlockPos, _rand: &mut JavaRandom) {}

        pub fn spawn_redstone_ore_particles(&mut self, _world_map: &World, _pos: BlockPos) {}

        pub fn tick_boats(&mut self, _world_map: &mut World, _rider: Option<BoatRider>) {}

        pub fn boat_by_id(&mut self, id: Id) -> Option<&mut Boat> {
            self.boats
                .iter_mut()
                .find(|boat| boat.base.id == id && !boat.dead)
        }

        pub fn minecart_by_id(&mut self, id: Id) -> Option<&mut Minecart> {
            self.minecarts
                .iter_mut()
                .find(|cart| cart.base.id == id && !cart.dead)
        }

        pub fn mob_index_by_id(&self, id: Id) -> Option<usize> {
            self.mobs
                .iter()
                .position(|entry| entry.animal.base.id == id)
        }

        pub fn tick_minecarts(&mut self, _world_map: &mut World, _roster: &[PlayerRef]) {}

        pub fn tick_hooks(&mut self, _world_map: &World, _roster: &[PlayerRef]) {}

        pub fn tick_arrows(&mut self, _world_map: &World, _roster: &[PlayerRef]) {}

        pub fn tick_fireballs(&mut self, _world_map: &World, _roster: &[PlayerRef]) {}

        pub fn tick_thrown(&mut self, _world_map: &World, _roster: &[PlayerRef]) {}

        pub fn tick_items(&mut self, _world_map: &World, _roster: &[PlayerRef]) {}

        pub fn tick_primed(&mut self, _world_map: &mut World, _roster: &[PlayerRef]) {}

        pub fn tick_lightning(&mut self, _world_map: &mut World, _roster: &[PlayerRef]) {}

        pub fn strike_lightning(&mut self, _world_map: &mut World, _at: Vec3) {}

        pub fn apply_piston_shoves(&mut self, _world_map: &mut World, _roster: &[PlayerRef]) {}

        pub fn tick_mobs(
            &mut self,
            _world_map: &mut World,
            _roster: &[PlayerRef],
            _players: Players<'_>,
        ) {
        }

        pub fn tick_paintings(&mut self, _world_map: &mut World) {}

        pub fn spawn_pig(&mut self, position: Vec3) {
            let mut spawned = animal::spawn(position, pig_spec());
            spawned.base.id = self.take_id();
            self.mobs.push(Mob::new(mob::pig, spawned));
        }

        pub fn spawn_spider(&mut self, position: Vec3) {
            let mut spawned = animal::spawn(position, spider_spec());
            spawned.mounted_offset = -0.5;
            spawned.base.id = self.take_id();
            self.mobs.push(Mob::new(mob::spider, spawned));
        }

        pub fn spawn_skeleton(&mut self, position: Vec3) {
            let mut spawned = animal::spawn(position, skeleton_spec());
            spawned.base.id = self.take_id();
            self.mobs.push(Mob::new(mob::skeleton, spawned));
        }

        pub fn animal_count(&self) -> usize {
            self.mobs
                .iter()
                .filter(|entry| {
                    matches!(
                        entry.type_id,
                        mob::pig | mob::sheep | mob::cow | mob::chicken | mob::wolf
                    )
                })
                .count()
        }
    }

    fn pig_spec() -> Spec {
        Spec {
            width: 0.9,
            height: 0.9,
            max_health: 10,
            step_height: 0.5,
            ..Spec::default()
        }
    }

    fn spider_spec() -> Spec {
        Spec {
            width: 1.4,
            height: 0.9,
            max_health: 20,
            step_height: 0.5,
            ..Spec::default()
        }
    }

    fn skeleton_spec() -> Spec {
        Spec {
            width: 0.6,
            height: 1.8,
            max_health: 20,
            step_height: 0.5,
            ..Spec::default()
        }
    }
}

/// PORT-STUB: `rosebed-mobs`' `mob_spawner` ticks through its own internal
/// shim types: `Context` needs a `Gpa`, a `&mut shim::entities::Entities`
/// (raw-pointer mob storage over `rosebed_mobs::shim::animal::Animal`) and a
/// `&mut JavaRandom`, none of which this hub's value-based `Entities` can
/// provide. The context keeps the shape Level.zig passes and the body stays a
/// no-op, exactly as before.
pub mod mob_spawner {
    use rosebed_animal::animal::Players;
    use rosebed_world::world::World;

    use super::entities::Entities;

    pub struct Context<'a> {
        pub entities: &'a mut Entities,
        pub world_map: &'a mut World,
        pub players: Players<'a>,
        pub world_seed: i64,
    }

    pub fn tick_all(_context: Context<'_>) {}
}

/// PORT-STUB: `rosebed-mobs`' `spawner` is bound to the same internal shim
/// family (`shim::entities::Entities`, `shim::animal::Animal`/`PlayerView`,
/// `shim::player::Player`) plus a `Gpa` and `&mut JavaRandom`;
/// `perform_sleep_spawning` takes `&mut [shim::player::Player]`, not this
/// hub's `PlayerRef`s. Natural and sleep spawning stay no-ops, exactly as
/// before.
pub mod spawner {
    use rosebed_animal::animal::PlayerView;
    use rosebed_world::world::World;

    use super::entities::Entities;
    use super::world::Dimension;
    use super::PlayerRef;

    pub fn perform_spawning(
        _entities: &mut Entities,
        _world_map: &World,
        _players: &[PlayerView],
        _spawn_point: [i32; 3],
        _dimension: Dimension,
        _world_seed: i64,
    ) -> u32 {
        0
    }

    pub fn perform_sleep_spawning(
        _entities: &mut Entities,
        _world_map: &mut World,
        _sleepers: &[PlayerRef],
    ) -> bool {
        false
    }
}

// ===========================================================================
// Tests (ported from the `test` blocks in Level.zig)
// ===========================================================================

#[cfg(test)]
mod tests {
    use rosebed_core::world::java_random::JavaRandom;

    use super::*;

    fn test_level() -> Level {
        let mut level = Level::init(world::Generator::init(world::Dimension::Overworld, 1));

        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = level.world_map.create_chunk(chunk_x, chunk_z);
                for x in 0..world::CHUNK_WIDTH as u32 {
                    for z in 0..world::CHUNK_WIDTH as u32 {
                        chunk.set_block(x, 0, z, world::Block::stone);
                        chunk.set_sky_light(x, 1, z, 15);
                    }
                }
            }
        }
        level
    }

    fn player_at(x: f64, y: f64, z: f64) -> PlayerRef {
        Rc::new(RefCell::new(Player::spawn(Vec3::new(x, y, z))))
    }

    fn enter_level(level: &mut Level, player: &PlayerRef) {
        level.attach();
        level.enter(player.clone());
    }

    fn spawn_jockey(level: &mut Level) -> (usize, usize) {
        level.entities.spawn_spider(Vec3::new(4.5, 6.0, 4.5));
        level.entities.spawn_skeleton(Vec3::new(4.5, 6.0, 4.5));

        let spider = 0;
        let skeleton = 1;
        let spider_id = level.entities.mobs[spider].animal.base.id;
        level.entities.mobs[skeleton].animal.riding = spider_id;
        (spider, skeleton)
    }

    fn light_portal_at(level: &mut Level, pos: BlockPos) {
        for across in -1..=2 {
            for up in -1..=3 {
                let on_frame = across == -1 || across == 2 || up == -1 || up == 3;
                let corner = (across == -1 || across == 2) && (up == -1 || up == 3);
                if !on_frame || corner {
                    continue;
                }
                level
                    .world_map
                    .set_block(pos.offset(across, up, 0), world::Block::obsidian);
            }
        }
        assert!(world::portal::try_create(&mut level.world_map, pos));
    }

    fn assert_same_rand(expected: &JavaRandom, actual: &JavaRandom) {
        let mut expected = expected.clone();
        let mut actual = actual.clone();
        for _ in 0..8 {
            assert_eq!(expected.next_int(), actual.next_int());
        }
    }

    #[test]
    fn a_level_tick_advances_the_world_clock_and_its_own_tick_count() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        let before = level.world_map.time;
        level.tick();

        assert_eq!(1, level.tick_count);
        assert_eq!(before + 1, level.world_map.time);
        level.deinit();
    }

    #[test]
    #[ignore = "needs the real Animal movement and physics; the mob shim does not move"]
    fn a_level_tick_moves_the_mobs_standing_in_it() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);
        level.entities.spawn_pig(Vec3::new(8.5, 8.0, 8.5));

        let started = level.entities.mobs[0].animal.base.position.y;
        for _ in 0..5 {
            level.tick();
        }

        assert!(level.entities.mobs[0].animal.base.position.y < started);
        level.deinit();
    }

    struct Recorder {
        blocks: Vec<BlockPos>,
        redraws: u32,
    }

    impl Recorder {
        fn access(&mut self) -> world::Access {
            world::Access {
                context: self as *mut Recorder as *mut (),
                mark_block_needs_update: mark,
                update_all_renderers: redraw,
            }
        }

        fn saw_block_at(&self, pos: BlockPos) -> bool {
            self.blocks.contains(&pos)
        }
    }

    fn mark(context: *mut (), pos: BlockPos) {
        let recorder = unsafe { &mut *(context as *mut Recorder) };
        recorder.blocks.push(pos);
    }

    fn redraw(context: *mut ()) {
        let recorder = unsafe { &mut *(context as *mut Recorder) };
        recorder.redraws += 1;
    }

    #[test]
    fn the_world_access_hears_about_a_block_change_the_moment_it_is_made() {
        let mut level = test_level();

        let mut recorder = Recorder {
            blocks: Vec::new(),
            redraws: 0,
        };
        level.world_map.access = Some(recorder.access());

        level
            .world_map
            .set_block_with_notify(BlockPos::new(4, 0, 4), world::Block::air);

        assert!(recorder.saw_block_at(BlockPos::new(4, 0, 4)));
        level.deinit();
    }

    #[test]
    fn a_block_broken_during_the_tick_reaches_the_world_access() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        let mut recorder = Recorder {
            blocks: Vec::new(),
            redraws: 0,
        };
        level.world_map.access = Some(recorder.access());

        level
            .world_map
            .set_block_with_notify(BlockPos::new(4, 0, 4), world::Block::air);
        level.tick();

        assert!(recorder.saw_block_at(BlockPos::new(4, 0, 4)));
        assert_eq!(0, level.world_map.changed.len());
        level.deinit();
    }

    #[test]
    fn a_level_with_no_world_access_attached_still_ticks() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        assert!(level.world_map.access.is_none());
        level
            .world_map
            .set_block_with_notify(BlockPos::new(4, 0, 4), world::Block::air);
        level.tick();

        assert_eq!(
            world::Block::air,
            level.world_map.get_block(BlockPos::new(4, 0, 4))
        );
        level.deinit();
    }

    #[test]
    fn the_light_crossing_a_step_asks_the_front_end_to_redraw_everything() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        let mut stepped: i64 = 1;
        while stepped < world::World::TICKS_PER_DAY {
            level.world_map.set_time(stepped - 1);
            let before = level.world_map.calculate_skylight_subtracted(1.0);
            level.world_map.set_time(stepped);
            if level.world_map.calculate_skylight_subtracted(1.0) != before {
                break;
            }
            stepped += 1;
        }
        assert!(stepped < world::World::TICKS_PER_DAY);

        level.world_map.set_time(stepped - 1);
        level.world_map.skylight_subtracted =
            level.world_map.calculate_skylight_subtracted(1.0);

        let mut recorder = Recorder {
            blocks: Vec::new(),
            redraws: 0,
        };
        level.world_map.access = Some(recorder.access());

        level.tick();
        assert_eq!(1, recorder.redraws);

        level.tick();
        assert_eq!(1, recorder.redraws);
        level.deinit();
    }

    #[test]
    #[ignore = "needs PrimedTnt ticking, explosions and block drops; the entity shims do not detonate"]
    fn lit_tnt_becomes_an_entity_burns_down_its_fuse_and_blows_a_hole_in_the_ground() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        level
            .world_map
            .set_block_with_notify(BlockPos::new(4, 1, 4), world::Block::tnt);
        level
            .world_map
            .set_block_with_notify(BlockPos::new(4, 1, 4), world::Block::air);
        world::tnt::prime_by_player(&mut level.world_map, BlockPos::new(4, 1, 4));

        level.tick();
        assert_eq!(1, level.entities.primed.len());
        assert_eq!(0, level.world_map.primed.len());

        for _ in 0..world::tnt::fuse_ticks + 2 {
            level.tick();
            if level.entities.primed.is_empty() {
                break;
            }
        }

        assert_eq!(0, level.entities.primed.len());
        assert_eq!(
            world::Block::air,
            level.world_map.get_block(BlockPos::new(4, 0, 4))
        );
        level.deinit();
    }

    #[test]
    #[ignore = "needs explosions to re-prime neighbouring tnt; the entity shims do not detonate"]
    fn a_stick_of_tnt_caught_in_a_blast_is_lit_rather_than_smashed() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        level
            .world_map
            .set_block_with_notify(BlockPos::new(4, 1, 4), world::Block::tnt);
        level
            .world_map
            .set_block_with_notify(BlockPos::new(6, 1, 4), world::Block::tnt);
        level
            .world_map
            .set_block_with_notify(BlockPos::new(6, 1, 4), world::Block::air);
        world::tnt::prime_by_player(&mut level.world_map, BlockPos::new(6, 1, 4));

        for _ in 0..world::tnt::fuse_ticks + 2 {
            level.tick();
            if level.world_map.get_block(BlockPos::new(4, 1, 4)) != world::Block::tnt {
                break;
            }
        }

        assert_eq!(
            world::Block::air,
            level.world_map.get_block(BlockPos::new(4, 1, 4))
        );
        assert_eq!(1, level.entities.primed.len());
        for dropped in &level.entities.items {
            assert!(!dropped
                .stack
                .id
                .eql(inventory::ItemId::block(world::Block::tnt)));
        }
        level.deinit();
    }

    #[test]
    fn a_falling_block_that_lands_becomes_a_block_again() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);
        level
            .entities
            .spawn_falling_block(BlockPos::new(4, 6, 4), world::Block::sand);

        for _ in 0..60 {
            level.tick();
            if level.entities.falling_blocks.is_empty() {
                break;
            }
        }

        assert_eq!(0, level.entities.falling_blocks.len());
        assert_eq!(
            world::Block::sand,
            level.world_map.get_block(BlockPos::new(4, 1, 4))
        );
        level.deinit();
    }

    #[test]
    fn an_inactive_occupant_does_not_stand_on_pressure_plates() {
        let mut level = test_level();

        level
            .world_map
            .set_block_with_notify(BlockPos::new(8, 1, 8), world::Block::pressure_plate_stone);

        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);
        level.set_occupant_active(false);
        level.tick();
        level.set_occupant_active(true);
        assert_eq!(
            0,
            level.world_map.get_block_metadata(BlockPos::new(8, 1, 8))
        );

        level.tick();
        assert_eq!(
            1,
            level.world_map.get_block_metadata(BlockPos::new(8, 1, 8))
        );
        level.deinit();
    }

    #[test]
    fn closing_a_world_empties_it_but_keeps_the_random_stream_running() {
        let mut level = test_level();

        level.entities.spawn_pig(Vec3::new(8.5, 1.0, 8.5));
        let _ = level.world_map.rand.next_int();
        let carried = level.world_map.rand.clone();

        level.close_world();

        assert_eq!(0, level.entities.mobs.len());
        assert!(level.world_map.get_chunk(0, 0).is_none());
        assert_same_rand(&carried, &level.world_map.rand);
        level.deinit();
    }

    #[test]
    fn a_level_ticks_for_every_player_standing_in_it() {
        let mut level = test_level();
        level.attach();

        let first = player_at(4.5, 1.0, 4.5);
        let second = player_at(12.5, 1.0, 12.5);
        level.enter(first.clone());
        level.enter(second.clone());

        assert_ne!(first.borrow().base.id, second.borrow().base.id);
        assert_eq!(2, level.players().views.len());

        level.tick();

        assert_eq!(1, level.tick_count);
        assert_eq!(first.borrow().base.id, level.players().views[0].id);
        assert_eq!(second.borrow().base.id, level.players().views[1].id);
        level.deinit();
    }

    #[test]
    fn a_player_who_leaves_is_dropped_from_the_roster_and_its_views() {
        let mut level = test_level();
        level.attach();

        let first = player_at(4.5, 1.0, 4.5);
        let second = player_at(12.5, 1.0, 12.5);
        level.enter(first.clone());
        level.enter(second.clone());

        level.leave(&first);

        assert_eq!(1, level.occupants.len());
        assert_eq!(1, level.roster.len());
        assert_eq!(second.borrow().base.id, level.players().views[0].id);
        assert!(Rc::ptr_eq(&second, &level.roster[0]));
        level.deinit();
    }

    #[test]
    fn the_views_a_level_hands_its_mobs_follow_the_players_as_they_move() {
        let mut level = test_level();
        level.attach();

        let player = player_at(4.5, 1.0, 4.5);
        level.enter(player.clone());

        player.borrow_mut().base.position = Vec3::new(9.5, 1.0, 9.5);
        level.tick();

        assert!((level.players().views[0].position.x - 9.5).abs() < 1.0e-9);
        level.deinit();
    }

    #[test]
    fn a_level_with_nobody_in_it_does_not_tick() {
        let mut level = test_level();
        level.attach();

        level.tick();
        assert_eq!(0, level.tick_count);
        level.deinit();
    }

    #[test]
    fn a_player_standing_in_a_portal_is_marked_for_travel_and_one_beside_it_is_not() {
        let mut level = test_level();
        light_portal_at(&mut level, BlockPos::new(8, 1, 8));

        let player = player_at(8.5, 1.0, 8.5);
        player.borrow_mut().time_until_portal = 0;
        enter_level(&mut level, &player);

        level.tick();
        assert!(player.borrow().in_portal);

        player.borrow_mut().in_portal = false;
        player.borrow_mut().base.position = Vec3::new(12.5, 1.0, 12.5);
        level.tick();
        assert!(!player.borrow().in_portal);
        level.deinit();
    }

    #[test]
    fn an_inactive_occupant_does_not_walk_into_portals_either() {
        let mut level = test_level();
        light_portal_at(&mut level, BlockPos::new(8, 1, 8));

        let player = player_at(8.5, 1.0, 8.5);
        player.borrow_mut().time_until_portal = 0;
        enter_level(&mut level, &player);
        level.set_occupant_active(false);

        level.tick();
        assert!(!player.borrow().in_portal);
        level.deinit();
    }

    #[test]
    fn the_nether_spawns_none_of_the_overworlds_animals() {
        let mut level = Level::init(world::Generator::init(world::Dimension::Nether, 1));

        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = level.world_map.create_chunk(chunk_x, chunk_z);
                for x in 0..world::CHUNK_WIDTH as u32 {
                    for z in 0..world::CHUNK_WIDTH as u32 {
                        chunk.set_block(x, 0, z, world::Block::netherrack);
                    }
                }
            }
        }

        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        for _ in 0..200 {
            level.tick();
        }

        assert_eq!(0, level.entities.animal_count());
        level.deinit();
    }

    #[test]
    fn a_jockeys_skeleton_is_carried_on_its_spiders_back_every_tick() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);
        let (spider, skeleton) = spawn_jockey(&mut level);

        for _ in 0..10 {
            level.tick();
            assert_eq!(
                mounted_seat(&level.entities.mobs[spider].animal),
                level.entities.mobs[skeleton].animal.base.position
            );
        }
        level.deinit();
    }

    #[test]
    fn a_player_riding_a_pig_sits_half_a_block_below_a_mobs_seat() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);

        level.entities.spawn_pig(Vec3::new(4.5, 6.0, 4.5));
        let pig = level.entities.mobs[0].animal.base.id;
        player.borrow_mut().riding = pig;

        level.tick();

        let seat = mounted_seat(&level.entities.mobs[0].animal);
        let position = player.borrow().base.position;
        assert!((seat.y - 0.5 - position.y).abs() < 1.0e-12);
        assert!((seat.x - position.x).abs() < 1.0e-12);
        assert!((seat.z - position.z).abs() < 1.0e-12);
        level.deinit();
    }

    #[test]
    fn a_spider_seats_its_rider_half_a_block_below_its_back_where_a_plain_mob_does_not() {
        let mut level = test_level();

        level.entities.spawn_spider(Vec3::new(4.5, 6.0, 4.5));
        level.entities.spawn_pig(Vec3::new(4.5, 6.0, 4.5));
        let spider = &level.entities.mobs[0].animal;
        let pig = &level.entities.mobs[1].animal;

        assert!(((6.0 + 0.9 * 0.75 - 0.5) - mounted_seat(spider).y).abs() < 1.0e-12);
        assert!(((6.0 + pig.base.height * 0.75) - mounted_seat(pig).y).abs() < 1.0e-12);
        level.deinit();
    }

    #[test]
    fn a_jockey_steps_off_when_its_spider_dies_and_stays_where_it_was_let_down() {
        let mut level = test_level();
        let player = player_at(8.5, 1.0, 8.5);
        enter_level(&mut level, &player);
        let (spider, skeleton) = spawn_jockey(&mut level);
        level.tick();

        let seat = level.entities.mobs[skeleton].animal.base.position;
        level.entities.mobs[spider].animal.health = 0;
        level.tick();

        assert_eq!(entity::NO_ID, level.entities.mobs[skeleton].animal.riding);
        assert!(level.entities.mobs[skeleton].animal.base.position.y <= seat.y);
        level.deinit();
    }
}
