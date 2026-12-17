//! PORT-STUB: render snapshots standing in for `src/game/` (Entity, Animal,
//! Player and every mob struct `entity_render.zig` names).
//!
//! Every one of those bodies now has a real workspace port: `rosebed-entity`
//! (Entity), `rosebed-animal` / `rosebed-animals` (Animal and the passive
//! mobs), `rosebed-monster` / `rosebed-monsters` / `rosebed-monsters-rare`
//! (the hostile mobs), `rosebed-player` (Player), `rosebed-projectiles`
//! (arrow, fireball, thrown), `rosebed-vehicles` (boat, minecart),
//! `rosebed-entities-misc` (painting, item entity, falling block, primed TNT)
//! and `rosebed-entity-fx` (particles, fish hook). They are simulation types,
//! though: none is `Copy`, and their constructors and tick methods are
//! simulation entry points that work on the live `&World`. This renderer
//! consumes Copy render snapshots - entities are passed by value and copied
//! freely in tests - so adopting the real types would change every signature
//! in the 4.6k-line renderer and its tests. The structs here carry only the
//! fields the renderer reads, and the small interpolation helpers
//! (`renderYaw`, `headYaw`, `limbSwingPhase`, ...) are faithful copies of the
//! original.
//!
//! Where a real port covers a lookup, it is called instead of duplicated: the
//! minecart rail shape comes from `rosebed-vehicles`, and the fishing-rod tip
//! and `Angler` from `rosebed-entity-fx`. Simulation, spawning rules, AI and
//! drops are still omitted.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use rosebed_core::math::{util, Vec3};

use super::world::{self, block::Block, BlockPos, JavaRandom};

pub type EntityId = u32;

pub mod mob {
    pub type Id = u16;

    pub const pig: Id = 0;
    pub const sheep: Id = 1;
    pub const cow: Id = 2;
    pub const chicken: Id = 3;
    pub const slime: Id = 4;
    pub const wolf: Id = 5;
    pub const ghast: Id = 6;
    pub const creeper: Id = 7;
    pub const skeleton: Id = 8;
    pub const spider: Id = 9;
    pub const zombie: Id = 10;
    pub const pig_zombie: Id = 11;
    pub const squid: Id = 12;
    pub const giant: Id = 13;
}

// ---------------------------------------------------------------------------
// Entity
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Entity {
    pub id: EntityId,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub motion: Vec3,
    pub on_ground: bool,
    pub sneaking: bool,
    pub triggers_walking: bool,
    pub distance_walked: f32,
    pub width: f64,
    pub height: f64,
    pub step_height: f64,
    pub y_size: f64,
}

impl Default for Entity {
    fn default() -> Self {
        Entity {
            id: Entity::no_id,
            position: Vec3::ZERO,
            prev_position: Vec3::ZERO,
            motion: Vec3::ZERO,
            on_ground: false,
            sneaking: false,
            triggers_walking: true,
            distance_walked: 0.0,
            width: 0.0,
            height: 0.0,
            step_height: 0.0,
            y_size: 0.0,
        }
    }
}

impl Entity {
    pub const no_id: EntityId = 0;

    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            position,
            prev_position: position,
            width,
            height,
            ..Entity::default()
        }
    }

    pub fn light_sample_position(&self) -> [i32; 3] {
        [
            util::floor_double(self.position.x),
            util::floor_double(self.position.y + self.height * 0.66),
            util::floor_double(self.position.z),
        ]
    }

    pub fn render_position(&self, partial_ticks: f32) -> Vec3 {
        self.prev_position.lerp(self.position, partial_ticks as f64)
    }

    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
    }
}

// ---------------------------------------------------------------------------
// Animal
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Animal {
    pub base: Entity,
    pub riding: EntityId,
    pub hurt_time: i32,
    pub death_time: i32,
    pub death_max_rotation: f32,
    pub health: i32,
    pub max_health: i32,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub prev_limb_swing_amount: f32,
}

impl Animal {
    pub const death_ticks: i32 = 20;
    pub const default_death_max_rotation: f32 = 90.0;

    pub fn spawn(position: Vec3, spec: Spec) -> Animal {
        Animal {
            base: Entity::init(position, spec.width, spec.height),
            riding: Entity::no_id,
            hurt_time: 0,
            death_time: 0,
            death_max_rotation: Animal::default_death_max_rotation,
            health: 10,
            max_health: 10,
            yaw: 0.0,
            prev_yaw: 0.0,
            render_yaw: 0.0,
            prev_render_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            limb_swing: 0.0,
            limb_swing_amount: 0.0,
            prev_limb_swing_amount: 0.0,
        }
    }

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_render_yaw + (self.render_yaw - self.prev_render_yaw) * partial_ticks
    }

    pub fn head_yaw(&self, partial_ticks: f32) -> f32 {
        let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks;
        yaw - self.render_yaw(partial_ticks)
    }

    pub fn head_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }

    pub fn limb_swing_amount(&self, partial_ticks: f32) -> f32 {
        let amount = self.prev_limb_swing_amount
            + (self.limb_swing_amount - self.prev_limb_swing_amount) * partial_ticks;
        amount.min(1.0)
    }

    pub fn limb_swing_phase(&self, partial_ticks: f32) -> f32 {
        self.limb_swing - self.limb_swing_amount * (1.0 - partial_ticks)
    }

    pub fn death_tilt(&self, partial_ticks: f32) -> f32 {
        if self.death_time == 0 {
            return 0.0;
        }
        let progress = (self.death_time as f32 + partial_ticks - 1.0) / 20.0 * 1.6;
        progress.sqrt().min(1.0) * self.death_max_rotation
    }
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub base: Entity,
    pub riding: EntityId,
    pub sleeping: bool,
    pub bed: Option<[i32; 3]>,
    pub bed_offset: [f32; 2],
    pub health: i32,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub prev_limb_swing_amount: f32,
    pub swing_progress: f32,
    pub prev_swing_progress: f32,
}

impl Player {
    pub const width: f64 = 0.6;
    pub const height: f64 = 1.8;
    pub const eye_height: f64 = 1.62;
    pub const step_height: f64 = 0.5;
    const bed_body_reach: f32 = 1.8;
    const bed_pillow_height: f64 = 0.5625;
    const sleep_eye_height: f64 = 0.54;
    const sleep_size: f64 = 0.2;

    pub fn spawn(position: Vec3) -> Player {
        Player {
            base: Entity::init(position, Player::width, Player::height),
            riding: Entity::no_id,
            sleeping: false,
            bed: None,
            bed_offset: [0.0, 0.0],

            health: 20,
            yaw: 0.0,
            prev_yaw: 0.0,
            render_yaw: 0.0,
            prev_render_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            limb_swing: 0.0,
            limb_swing_amount: 0.0,
            prev_limb_swing_amount: 0.0,
            swing_progress: 0.0,
            prev_swing_progress: 0.0,
        }
    }

    pub fn is_dead(&self) -> bool {
        self.health <= 0
    }

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_render_yaw + (self.render_yaw - self.prev_render_yaw) * partial_ticks
    }

    pub fn head_yaw(&self, partial_ticks: f32) -> f32 {
        let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks;
        yaw - self.render_yaw(partial_ticks)
    }

    pub fn head_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }

    pub fn limb_swing_amount(&self, partial_ticks: f32) -> f32 {
        let amount = self.prev_limb_swing_amount
            + (self.limb_swing_amount - self.prev_limb_swing_amount) * partial_ticks;
        amount.min(1.0)
    }

    pub fn limb_swing_phase(&self, partial_ticks: f32) -> f32 {
        self.limb_swing - self.limb_swing_amount * (1.0 - partial_ticks)
    }

    pub fn swing_progress(&self, partial_ticks: f32) -> f32 {
        let mut delta = self.swing_progress - self.prev_swing_progress;
        if delta < 0.0 {
            delta += 1.0;
        }
        self.prev_swing_progress + delta * partial_ticks
    }

    pub fn lay_in_bed(&mut self, world_map: &world::World, pos: BlockPos) {
        self.base.width = Player::sleep_size;
        self.base.height = Player::sleep_size;

        let mut toward_x: f64 = 0.5;
        let mut toward_z: f64 = 0.5;
        self.bed_offset = [0.0, 0.0];
        if world_map.get_chunk(pos.x >> 4, pos.z >> 4).is_some() {
            match world::block::bed_facing(world_map.get_block_metadata(pos)) {
                0 => {
                    toward_z = 0.9;
                    self.bed_offset[1] = -Player::bed_body_reach;
                }
                1 => {
                    toward_x = 0.1;
                    self.bed_offset[0] = Player::bed_body_reach;
                }
                2 => {
                    toward_z = 0.1;
                    self.bed_offset[1] = Player::bed_body_reach;
                }
                _ => {
                    toward_x = 0.9;
                    self.bed_offset[0] = -Player::bed_body_reach;
                }
            }
        }

        self.base.position = Vec3::new(
            pos.x as f64 + toward_x,
            pos.y as f64 + Player::bed_pillow_height - Player::sleep_eye_height,
            pos.z as f64 + toward_z,
        );
        self.base.prev_position = self.base.position;
        self.sleeping = true;
        self.bed = Some([pos.x, pos.y, pos.z]);
    }

    pub fn bed_orientation_degrees(&self, world_map: &world::World) -> f32 {
        let spot = match self.bed {
            Some(spot) => spot,
            None => return 0.0,
        };
        match world::block::bed_facing(
            world_map.get_block_metadata(BlockPos::new(spot[0], spot[1], spot[2])),
        ) {
            0 => 90.0,
            1 => 0.0,
            2 => 270.0,
            _ => 180.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Inventory
// ---------------------------------------------------------------------------

pub mod inventory {
    use super::world::item::Item;
    use super::world::Block;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum ItemId {
        Block(Block),
        Item(Item),
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct ItemStack {
        pub id: ItemId,
        pub count: u8,
        pub meta: u16,
    }

    impl ItemStack {
        pub fn block_meta(&self) -> u8 {
            self.meta as u8
        }
    }
}

pub use inventory::{ItemId, ItemStack};

// ---------------------------------------------------------------------------
// Boat / Minecart
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Boat {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub damage: i32,
    pub time_since_hit: i32,
    pub rock_direction: i32,
}

impl Boat {
    pub const width: f64 = 1.5;
    pub const height: f64 = 0.6;
    pub const y_offset: f64 = Boat::height / 2.0;

    pub fn spawn(position: Vec3) -> Boat {
        Boat {
            base: Entity::init(position, Boat::width, Boat::height),
            yaw: 0.0,
            pitch: 0.0,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            damage: 0,
            time_since_hit: 0,
            rock_direction: 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MinecartKind {
    Empty,
    Chest,
    Furnace,
}

#[derive(Clone, Copy, Debug)]
pub struct Minecart {
    pub base: Entity,
    pub kind: MinecartKind,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub time_since_hit: i32,
    pub damage: i32,
    pub rock_direction: i32,
}

impl Minecart {
    pub const width: f64 = 0.98;
    pub const height: f64 = 0.7;
    pub const y_offset: f64 = Minecart::height / 2.0;

    pub fn spawn(position: Vec3, kind: MinecartKind) -> Minecart {
        let mut base = Entity::init(position, Minecart::width, Minecart::height);
        base.triggers_walking = false;
        Minecart {
            base,
            kind,
            yaw: 0.0,
            prev_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
            time_since_hit: 0,
            damage: 0,
            rock_direction: 1,
        }
    }

    /// The rail under the cart, from the real `rosebed-vehicles` port.
    pub fn rail_at(world_map: &world::World, x: f64, y: f64, z: f64) -> Option<Vec3> {
        rosebed_vehicles::minecart::rail_at(world_map, x, y, z)
    }

    /// The rail point `distance` along the track, from the real port.
    pub fn rail_ahead(
        world_map: &world::World,
        x: f64,
        y: f64,
        z: f64,
        distance: f64,
    ) -> Option<Vec3> {
        rosebed_vehicles::minecart::rail_ahead(world_map, x, y, z, distance)
    }
}

// ---------------------------------------------------------------------------
// FishHook
// ---------------------------------------------------------------------------

pub use rosebed_entity_fx::fish_hook::Angler;

#[derive(Clone, Copy, Debug)]
pub struct FishHook {
    pub base: Entity,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub shake: i32,
}

impl FishHook {
    pub const line_segments: usize = 16;
    pub const line_lift: f64 = 0.25;

    /// The rod tip, from the real `rosebed-entity-fx` port.
    pub fn rod_tip(angler: Angler) -> Vec3 {
        rosebed_entity_fx::fish_hook::rod_tip(angler)
    }

    pub fn line_point(&self, tip: Vec3, step: usize, partial_ticks: f32) -> Vec3 {
        let at = self.base.render_position(partial_ticks);
        let from = Vec3::new(at.x, at.y + FishHook::line_lift, at.z);
        let run = Vec3::new(tip.x - from.x, tip.y - from.y, tip.z - from.z);

        let t: f64 = step as f64 / FishHook::line_segments as f64;
        Vec3::new(
            at.x + run.x * t,
            at.y + run.y * (t * t + t) * 0.5 + FishHook::line_lift,
            at.z + run.z * t,
        )
    }
}

// ---------------------------------------------------------------------------
// Fireball / Thrown / Arrow / Painting
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Fireball {
    pub base: Entity,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThrownKind {
    Egg,
    Snowball,
}

impl ThrownKind {
    pub fn item(self) -> world::item::Item {
        match self {
            ThrownKind::Egg => world::item::Item::egg,
            ThrownKind::Snowball => world::item::Item::snowball,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Thrown {
    pub base: Entity,
    pub kind: ThrownKind,
}

#[derive(Clone, Copy, Debug)]
pub struct Arrow {
    pub base: Entity,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub shake: i32,
}

impl Arrow {
    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
    }

    pub fn render_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ArtInfo {
    pub size_x: u8,
    pub size_y: u8,
    pub offset_x: u16,
    pub offset_y: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PaintingArt;

impl PaintingArt {
    pub fn info(&self) -> ArtInfo {
        ArtInfo {
            size_x: 16,
            size_y: 16,
            offset_x: 0,
            offset_y: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Painting {
    pub position: Vec3,
    pub direction: u8,
    pub art: PaintingArt,
}

impl Painting {
    pub fn yaw(&self) -> f32 {
        self.direction as f32 * 90.0
    }
}

// ---------------------------------------------------------------------------
// ItemEntity
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct ItemEntity {
    pub base: Entity,
    pub stack: ItemStack,
    pub age: u32,
    pub hover: f32,
    pub health: i32,
    pub pickup_delay: u16,
}

impl ItemEntity {
    pub const width: f64 = 0.25;
    pub const height: f64 = 0.25;

    pub fn spawn(position: Vec3, stack: ItemStack, rand: &mut JavaRandom) -> ItemEntity {
        let mut base = Entity::init(position, ItemEntity::width, ItemEntity::height);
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
            hover: (rand.next_double() * std::f64::consts::PI * 2.0) as f32,
            health: 5,
            pickup_delay: 10,
        }
    }
}

// ---------------------------------------------------------------------------
// FallingBlock / PrimedTnt
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct FallingBlock {
    pub base: Entity,
    pub block_id: Block,
    pub fall_time: u32,
}

impl FallingBlock {
    pub const size: f64 = 0.98;

    pub fn spawn(position: Vec3, block_id: Block) -> FallingBlock {
        FallingBlock {
            base: Entity::init(position, FallingBlock::size, FallingBlock::size),
            block_id,
            fall_time: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PrimedTnt {
    pub base: Entity,
    pub fuse: i32,
}

impl PrimedTnt {
    pub const size: f64 = 0.98;
    pub const swell_ticks: f32 = 10.0;
    pub const swell_amount: f32 = 0.3;
    pub const flash_fade_ticks: f32 = 100.0;
    pub const flash_alpha: f32 = 0.8;
    pub const flash_period: i32 = 5;
    const spawn_lift: f64 = 0.2;
    const spawn_drift: f64 = 0.02;

    pub fn spawn_in_block(pos: BlockPos, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
        PrimedTnt::spawn(
            Vec3::new(
                pos.x as f64 + 0.5,
                pos.y as f64 + 0.5 - PrimedTnt::size / 2.0,
                pos.z as f64 + 0.5,
            ),
            fuse,
            rand,
        )
    }

    pub fn spawn(position: Vec3, fuse: i32, rand: &mut JavaRandom) -> PrimedTnt {
        let mut base = Entity::init(position, PrimedTnt::size, PrimedTnt::size);
        base.triggers_walking = false;
        let angle = rand.next_float() as f64 * std::f64::consts::PI * 2.0;
        base.motion = Vec3::new(
            -(angle * std::f64::consts::PI / 180.0).sin() * PrimedTnt::spawn_drift,
            PrimedTnt::spawn_lift,
            -(angle * std::f64::consts::PI / 180.0).cos() * PrimedTnt::spawn_drift,
        );
        PrimedTnt { base, fuse }
    }

    pub fn center(&self, partial_ticks: f32) -> Vec3 {
        let pos = self.base.render_position(partial_ticks);
        Vec3::new(pos.x, pos.y + PrimedTnt::size / 2.0, pos.z)
    }

    fn fuse_left(&self, partial_ticks: f32) -> f32 {
        self.fuse as f32 - partial_ticks + 1.0
    }

    pub fn swell_scale(&self, partial_ticks: f32) -> f32 {
        let remaining = self.fuse_left(partial_ticks);
        if remaining >= PrimedTnt::swell_ticks {
            return 1.0;
        }

        let mut swell = (1.0 - remaining / PrimedTnt::swell_ticks).clamp(0.0, 1.0);
        swell *= swell;
        swell *= swell;
        1.0 + swell * PrimedTnt::swell_amount
    }

    pub fn flashing(&self) -> bool {
        (self.fuse / PrimedTnt::flash_period) & 1 == 0
    }

    pub fn flash_whitening(&self, partial_ticks: f32) -> f32 {
        if !self.flashing() {
            return 0.0;
        }
        ((1.0 - self.fuse_left(partial_ticks) / PrimedTnt::flash_fade_ticks)
            * PrimedTnt::flash_alpha)
            .clamp(0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------
// Particle
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ParticleKind {
    #[default]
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
    pub kind: ParticleKind,
    pub age: i32,
    pub max_age: i32,
    pub scale: f32,
    pub jitter_u: f32,
    pub jitter_v: f32,
    pub tile: u8,
    pub color: [f32; 3],
    pub tint: [u8; 3],
}

impl Particle {
    pub const size: f64 = 0.2;
    pub const digging_shade: f32 = 0.6;
    pub const lava_tile: u8 = 49;
    pub const flame_tile: u8 = 48;
    pub const flame_drift: f64 = 0.01;

    fn spawn_base(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        let mut base = Entity::init(position, Particle::size, Particle::size);
        base.triggers_walking = false;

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
            kind: ParticleKind::Digging,
            age: 0,
            max_age: (4.0 / (rand.next_float() * 0.9 + 0.1)) as i32,
            scale: (spread * 0.5 + 0.5) * 2.0,
            jitter_u,
            jitter_v,
            tile: 0,
            color: [1.0, 1.0, 1.0],
            tint: [255, 255, 255],
        }
    }

    pub fn spawn(position: Vec3, drift: Vec3, tile: u8, rand: &mut JavaRandom) -> Particle {
        let mut particle = Particle::spawn_base(position, drift, rand);
        particle.scale /= 2.0;
        particle.tile = tile;
        particle.color = [
            Particle::digging_shade,
            Particle::digging_shade,
            Particle::digging_shade,
        ];
        particle
    }

    pub fn spawn_lava(position: Vec3, rand: &mut JavaRandom) -> Particle {
        let mut particle = Particle::spawn_base(position, Vec3::ZERO, rand);
        particle.kind = ParticleKind::Lava;
        particle.base.motion.x *= 0.8;
        particle.base.motion.y = rand.next_float() as f64 * 0.4 + 0.05;
        particle.base.motion.z *= 0.8;
        particle.scale *= rand.next_float() * 2.0 + 0.2;
        particle.max_age = (16.0 / (rand.next_double() * 0.8 + 0.2)) as i32;
        particle.tile = Particle::lava_tile;
        particle
    }

    pub fn spawn_flame(position: Vec3, drift: Vec3, rand: &mut JavaRandom) -> Particle {
        let mut particle = Particle::spawn_base(position, drift, rand);
        particle.kind = ParticleKind::Flame;
        particle.base.motion = Vec3::new(
            particle.base.motion.x * Particle::flame_drift + drift.x,
            particle.base.motion.y * Particle::flame_drift + drift.y,
            particle.base.motion.z * Particle::flame_drift + drift.z,
        );
        particle.color = [1.0, 1.0, 1.0];
        particle.max_age = (8.0 / (rand.next_double() * 0.8 + 0.2)) as i32 + 4;
        particle.tile = Particle::flame_tile;
        particle
    }

    pub fn life_progress(&self, partial_ticks: f32) -> f32 {
        (self.age as f32 + partial_ticks) / self.max_age as f32
    }

    pub fn half_size(&self, partial_ticks: f32) -> f32 {
        let factor: f32 = match self.kind {
            ParticleKind::Digging
            | ParticleKind::Splash
            | ParticleKind::Bubble
            | ParticleKind::Slime
            | ParticleKind::Explode
            | ParticleKind::Rain => 1.0,
            ParticleKind::Smoke
            | ParticleKind::Reddust
            | ParticleKind::Heart
            | ParticleKind::Note => (self.life_progress(partial_ticks) * 32.0).clamp(0.0, 1.0),
            ParticleKind::Lava => {
                let progress = self.life_progress(partial_ticks);
                (1.0 - progress * progress).max(0.0)
            }
            ParticleKind::Flame => {
                let progress = self.life_progress(partial_ticks);
                1.0 - progress * progress * 0.5
            }
            ParticleKind::Portal => {
                let remaining = 1.0 - self.life_progress(partial_ticks);
                1.0 - remaining * remaining
            }
        };
        0.1 * self.scale * factor
    }

    pub fn brightness(&self, ambient: f32, partial_ticks: f32) -> f32 {
        match self.kind {
            ParticleKind::Lava => 1.0,
            ParticleKind::Flame => {
                let progress = self.life_progress(partial_ticks).clamp(0.0, 1.0);
                ambient * progress + (1.0 - progress)
            }
            ParticleKind::Portal => {
                let mut faded = self.age as f32 / self.max_age as f32;
                faded *= faded;
                faded *= faded;
                ambient * (1.0 - faded) + faded
            }
            _ => ambient,
        }
    }
}

// ---------------------------------------------------------------------------
// Mob wrappers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Pig {
    pub animal: Animal,
    pub saddled: bool,
}

impl Pig {
    pub const width: f64 = 0.9;
    pub const height: f64 = 0.9;

    pub fn spawn(position: Vec3) -> Pig {
        Pig {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Pig::width,
                    height: Pig::height,
                },
            ),
            saddled: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sheep {
    pub animal: Animal,
    pub fleece_color: u8,
    pub sheared: bool,
}

impl Sheep {
    pub const width: f64 = 0.9;
    pub const height: f64 = 1.3;

    pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Sheep {
        Sheep {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Sheep::width,
                    height: Sheep::height,
                },
            ),
            fleece_color: random_fleece_color(rand),
            sheared: false,
        }
    }
}

pub fn random_fleece_color(rand: &mut JavaRandom) -> u8 {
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

#[derive(Clone, Copy, Debug)]
pub struct Cow {
    pub animal: Animal,
}

impl Cow {
    pub const width: f64 = 0.9;
    pub const height: f64 = 1.3;

    pub fn spawn(position: Vec3) -> Cow {
        Cow {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Cow::width,
                    height: Cow::height,
                },
            ),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Chicken {
    pub animal: Animal,
    pub wing_rotation: f32,
    pub prev_wing_rotation: f32,
    pub wing_reach: f32,
    pub prev_wing_reach: f32,
    pub wing_speed: f32,
}

impl Chicken {
    pub const width: f64 = 0.3;
    pub const height: f64 = 0.4;

    pub fn spawn(position: Vec3, _rand: &mut JavaRandom) -> Chicken {
        Chicken {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Chicken::width,
                    height: Chicken::height,
                },
            ),
            wing_rotation: 0.0,
            prev_wing_rotation: 0.0,
            wing_reach: 0.0,
            prev_wing_reach: 0.0,
            wing_speed: 1.0,
        }
    }

    pub fn wing_flap(&self, partial_ticks: f32) -> f32 {
        let rotation =
            self.prev_wing_rotation + (self.wing_rotation - self.prev_wing_rotation) * partial_ticks;
        let reach = self.prev_wing_reach + (self.wing_reach - self.prev_wing_reach) * partial_ticks;
        (util::sin(rotation) + 1.0) * reach
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Slime {
    pub animal: Animal,
    pub size: u8,
    pub squish: f32,
    pub prev_squish: f32,
    pub jump_delay: i32,
}

impl Slime {
    pub const size_scale: f64 = 0.6;

    pub fn spec_for(size: u8) -> Spec {
        let extent = Slime::size_scale * size as f64;
        Spec {
            width: extent,
            height: extent,
        }
    }

    pub fn spawn(position: Vec3, rand: &mut JavaRandom) -> Slime {
        let rolled = 1u8 << rand.next_int_bound(3);
        let delay = rand.next_int_bound(20) + 10;
        Slime {
            animal: Animal::spawn(position, Slime::spec_for(rolled)),
            size: rolled,
            squish: 0.0,
            prev_squish: 0.0,
            jump_delay: delay,
        }
    }

    pub fn set_size(&mut self, size: u8) {
        let spec = Slime::spec_for(size);
        self.size = size;
        self.animal.base.width = spec.width;
        self.animal.base.height = spec.height;
        self.animal.max_health = size as i32 * size as i32;
        self.animal.health = self.animal.max_health;
    }

    pub fn render_squish(&self, partial_ticks: f32) -> f32 {
        self.prev_squish + (self.squish - self.prev_squish) * partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Squid {
    pub animal: Animal,
    pub tentacle_angle: f32,
    pub prev_tentacle_angle: f32,
    pub tilt: f32,
    pub prev_tilt: f32,
    pub spin: f32,
    pub prev_spin: f32,
}

impl Squid {
    pub const width: f64 = 0.95;
    pub const height: f64 = 0.95;

    pub fn spawn(position: Vec3) -> Squid {
        Squid {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Squid::width,
                    height: Squid::height,
                },
            ),
            tentacle_angle: 0.0,
            prev_tentacle_angle: 0.0,
            tilt: 0.0,
            prev_tilt: 0.0,
            spin: 0.0,
            prev_spin: 0.0,
        }
    }

    pub fn render_tilt(&self, partial_ticks: f32) -> f32 {
        self.prev_tilt + (self.tilt - self.prev_tilt) * partial_ticks
    }

    pub fn render_spin(&self, partial_ticks: f32) -> f32 {
        self.prev_spin + (self.spin - self.prev_spin) * partial_ticks
    }

    pub fn render_tentacle_angle(&self, partial_ticks: f32) -> f32 {
        self.prev_tentacle_angle
            + (self.tentacle_angle - self.prev_tentacle_angle) * partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ghast {
    pub animal: Animal,
    pub attack_counter: i32,
    pub prev_attack_counter: i32,
    pub ticks_existed: i32,
}

impl Ghast {
    pub const width: f64 = 4.0;
    pub const height: f64 = 4.0;
    pub const charge_at: i32 = 10;
    pub const fire_at: i32 = 20;
    pub const reload_at: i32 = -40;

    pub fn spawn(position: Vec3) -> Ghast {
        Ghast {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Ghast::width,
                    height: Ghast::height,
                },
            ),
            attack_counter: 0,
            prev_attack_counter: 0,
            ticks_existed: 0,
        }
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }

    pub fn render_attack_counter(&self, partial_ticks: f32) -> f32 {
        let prev: f32 = self.prev_attack_counter as f32;
        let now: f32 = self.attack_counter as f32;
        prev + (now - prev) * partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Spider {
    pub animal: Animal,
}

impl Spider {
    pub const width: f64 = 1.4;
    pub const height: f64 = 0.9;

    pub fn spawn(position: Vec3) -> Spider {
        Spider {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Spider::width,
                    height: Spider::height,
                },
            ),
        }
    }

    pub fn eye_glow(&self, world_map: &world::World) -> f32 {
        let sample = self.animal.base.light_sample_position();
        let brightness = world::light::brightness_at(
            world_map,
            BlockPos::new(sample[0], sample[1], sample[2]),
            0,
        );
        (1.0 - brightness) * 0.5
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Creeper {
    pub animal: Animal,
    pub fuse: i32,
    pub prev_fuse: i32,
}

impl Creeper {
    pub const width: f64 = 0.6;
    pub const height: f64 = 1.8;
    pub const fuse_ticks: i32 = 30;
    const flash_ticks: f32 = 28.0;

    pub fn spawn(position: Vec3) -> Creeper {
        Creeper {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Creeper::width,
                    height: Creeper::height,
                },
            ),
            fuse: 0,
            prev_fuse: 0,
        }
    }

    pub fn flash_time(&self, partial_ticks: f32) -> f32 {
        let prev: f32 = self.prev_fuse as f32;
        let now: f32 = self.fuse as f32;
        (prev + (now - prev) * partial_ticks) / Creeper::flash_ticks
    }

    pub fn swell_scale(&self, partial_ticks: f32) -> [f32; 3] {
        let flash = self.flash_time(partial_ticks);
        let wobble = 1.0 + util::sin(flash * 100.0) * flash * 0.01;

        let mut swell = flash.clamp(0.0, 1.0);
        swell *= swell;
        swell *= swell;

        let wide = (1.0 + swell * 0.4) * wobble;
        let tall = (1.0 + swell * 0.1) / wobble;
        [wide, tall, wide]
    }

    pub fn flash_whitening(&self, partial_ticks: f32) -> f32 {
        let flash = self.flash_time(partial_ticks);
        if ((flash * 10.0) as i32 % 2) == 0 {
            return 0.0;
        }
        (flash * 0.2).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Skeleton {
    pub animal: Animal,
    pub ticks_existed: i32,
}

impl Skeleton {
    pub const width: f64 = 0.6;
    pub const height: f64 = 1.8;

    pub fn spawn(position: Vec3) -> Skeleton {
        Skeleton {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Skeleton::width,
                    height: Skeleton::height,
                },
            ),
            ticks_existed: 0,
        }
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Zombie {
    pub animal: Animal,
    pub ticks_existed: i32,
}

impl Zombie {
    pub const width: f64 = 0.6;
    pub const height: f64 = 1.8;

    pub fn spawn(position: Vec3) -> Zombie {
        Zombie {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Zombie::width,
                    height: Zombie::height,
                },
            ),
            ticks_existed: 0,
        }
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Giant {
    pub animal: Animal,
    pub ticks_existed: i32,
}

impl Giant {
    pub const width: f64 = 3.6;
    pub const height: f64 = 10.8;
    pub const scale: f64 = 6.0;

    pub fn spawn(position: Vec3) -> Giant {
        Giant {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Giant::width,
                    height: Giant::height,
                },
            ),
            ticks_existed: 0,
        }
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PigZombie {
    pub animal: Animal,
    pub ticks_existed: i32,
}

impl PigZombie {
    pub const width: f64 = 0.6;
    pub const height: f64 = 1.8;

    pub fn spawn(position: Vec3) -> PigZombie {
        PigZombie {
            animal: Animal::spawn(
                position,
                Spec {
                    width: PigZombie::width,
                    height: PigZombie::height,
                },
            ),
            ticks_existed: 0,
        }
    }

    pub fn render_age(&self, partial_ticks: f32) -> f32 {
        self.ticks_existed as f32 + partial_ticks
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Wolf {
    pub animal: Animal,
    pub sitting: bool,
    pub angry: bool,
    pub shaking: bool,
    pub tamed: bool,
    pub interest: f32,
    pub prev_interest: f32,
    pub shake_time: f32,
    pub prev_shake_time: f32,
}

impl Wolf {
    pub const width: f64 = 0.6;
    pub const height: f64 = 0.8;
    const tamed_health: i32 = 20;

    pub fn spawn(position: Vec3) -> Wolf {
        Wolf {
            animal: Animal::spawn(
                position,
                Spec {
                    width: Wolf::width,
                    height: Wolf::height,
                },
            ),
            sitting: false,
            angry: false,
            shaking: false,
            tamed: false,
            interest: 0.0,
            prev_interest: 0.0,
            shake_time: 0.0,
            prev_shake_time: 0.0,
        }
    }

    pub fn tail_rotation(&self) -> f32 {
        if self.angry {
            return std::f32::consts::PI * 0.49;
        }
        if !self.tamed {
            return std::f32::consts::PI * 0.2;
        }

        let missing: f32 = (Wolf::tamed_health - self.animal.health.clamp(0, Wolf::tamed_health)) as f32;
        (0.55 - missing * 0.02) * std::f32::consts::PI
    }

    pub fn shake_angle(&self, partial_ticks: f32, offset: f32) -> f32 {
        let eased = ((self.prev_shake_time
            + (self.shake_time - self.prev_shake_time) * partial_ticks
            + offset)
            / 1.8)
            .clamp(0.0, 1.0);
        util::sin(eased * std::f32::consts::PI)
            * util::sin(eased * std::f32::consts::PI * 11.0)
            * 0.15
            * std::f32::consts::PI
    }

    pub fn interested_angle(&self, partial_ticks: f32) -> f32 {
        (self.prev_interest + (self.interest - self.prev_interest) * partial_ticks)
            * 0.15
            * std::f32::consts::PI
    }

    pub fn shading_while_shaking(&self, partial_ticks: f32) -> f32 {
        let shaken = self.prev_shake_time + (self.shake_time - self.prev_shake_time) * partial_ticks;
        12.0 / 16.0 + shaken / 2.0 * 0.25
    }
}
