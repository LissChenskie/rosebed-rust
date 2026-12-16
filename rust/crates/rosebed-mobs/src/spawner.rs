//! Port of `src/game/spawner.zig`: natural mob spawning, the jockey roll and
//! the night-time bed spawns.
//!
//! Rust adaptations:
//! - `std.mem.Allocator` is the zero-sized [`Gpa`].
//! - slices that Zig keeps as `[]const T` are `&[T]`; the eligible-chunk list is
//!   a `Vec`.
//! - `std.enums.values(E)` is an explicit `VALUES` array on each enum.
//! - `performSleepSpawning` takes the sleeping players as `&mut [Player]`
//!   instead of Zig's `[]const *Player`.

use std::collections::HashSet;

use rosebed_core::math::util::floor_double;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::mob;
use crate::shim::animal::{Animal, PlayerView};
use crate::shim::entities::Entities;
use crate::shim::mobs::{
    Chicken, Cow, Creeper, Ghast, Pig, PigZombie, Sheep, Skeleton, Slime, Spider, Squid, Wolf,
    Zombie,
};
use crate::shim::player::Player;
use crate::shim::world::pathfinder;
use crate::shim::world::{
    self, block_update, Chunk, ChunkCoord, Dimension, Difficulty, Material, World,
};
use crate::shim::{Gpa, MobResult};

#[cfg(test)]
use crate::shim::world::Block;

pub const ELIGIBLE_RADIUS: i32 = 8;
pub const MAX_CREATURES: i32 = 15;
pub const MAX_MONSTERS: i32 = 70;
pub const MAX_WATER_CREATURES: i32 = 5;
pub const CHUNKS_PER_CAP: i32 = 256;
pub const MAX_PER_CHUNK: u32 = 4;
pub const PLAYER_CLEARANCE: f64 = 24.0;
pub const SPAWN_CLEARANCE_SQUARED: f32 = 576.0;

const PACK_ATTEMPTS: usize = 3;
const PLACEMENT_ATTEMPTS: usize = 4;
const PACK_SPREAD: i32 = 6;
const JOCKEY_ODDS: i32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Monster,
    Creature,
    WaterCreature,
}

impl Category {
    /// `std.enums.values(Category)`.
    pub const VALUES: [Category; 3] = [
        Category::Monster,
        Category::Creature,
        Category::WaterCreature,
    ];

    pub fn allowance_per_chunk(self) -> i32 {
        match self {
            Category::Monster => MAX_MONSTERS,
            Category::Creature => MAX_CREATURES,
            Category::WaterCreature => MAX_WATER_CREATURES,
        }
    }

    pub fn material(self) -> Material {
        match self {
            Category::Monster | Category::Creature => Material::Air,
            Category::WaterCreature => Material::Water,
        }
    }

    pub fn spawns_under(self, difficulty: Difficulty) -> bool {
        self != Category::Monster || difficulty.at_least(Difficulty::Easy)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sheep,
    Pig,
    Chicken,
    Cow,
    Wolf,
}

impl Kind {
    /// `std.enums.values(Kind)`.
    pub const VALUES: [Kind; 5] = [
        Kind::Sheep,
        Kind::Pig,
        Kind::Chicken,
        Kind::Cow,
        Kind::Wolf,
    ];

    pub fn max_per_chunk(self) -> u32 {
        match self {
            Kind::Wolf => Wolf::MAX_SPAWNED_IN_CHUNK,
            _ => MAX_PER_CHUNK,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Monster {
    Slime,
    Creeper,
    Skeleton,
    Spider,
    Zombie,
    Ghast,
    PigZombie,
}

impl Monster {
    pub fn max_per_chunk(self) -> u32 {
        match self {
            Monster::Ghast => Ghast::MAX_SPAWNED_IN_CHUNK,
            Monster::Slime
            | Monster::Creeper
            | Monster::Skeleton
            | Monster::Spider
            | Monster::Zombie
            | Monster::PigZombie => MAX_PER_CHUNK,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Swimmer {
    Squid,
}

impl Swimmer {
    pub fn max_per_chunk(self) -> u32 {
        MAX_PER_CHUNK
    }
}

#[derive(Clone, Copy)]
pub struct Creature {
    weight: i32,
    kind: Kind,
}

#[derive(Clone, Copy)]
pub struct Horror {
    weight: i32,
    monster: Monster,
}

#[derive(Clone, Copy)]
pub struct Shoal {
    weight: i32,
    swimmer: Swimmer,
}

#[derive(Clone, Copy)]
enum Chosen {
    Monster(Monster),
    Creature(Kind),
    WaterCreature(Swimmer),
}

trait Weighted: Copy {
    fn weight(self) -> i32;
}

impl Weighted for Creature {
    fn weight(self) -> i32 {
        self.weight
    }
}

impl Weighted for Horror {
    fn weight(self) -> i32 {
        self.weight
    }
}

impl Weighted for Shoal {
    fn weight(self) -> i32 {
        self.weight
    }
}

const BASE_CREATURES: [Creature; 4] = [
    Creature { weight: 12, kind: Kind::Sheep },
    Creature { weight: 10, kind: Kind::Pig },
    Creature { weight: 10, kind: Kind::Chicken },
    Creature { weight: 8, kind: Kind::Cow },
];

const WOODED_CREATURES: [Creature; 5] = [
    Creature { weight: 12, kind: Kind::Sheep },
    Creature { weight: 10, kind: Kind::Pig },
    Creature { weight: 10, kind: Kind::Chicken },
    Creature { weight: 8, kind: Kind::Cow },
    Creature { weight: 2, kind: Kind::Wolf },
];

const OVERWORLD_MONSTERS: [Horror; 5] = [
    Horror { weight: 10, monster: Monster::Spider },
    Horror { weight: 10, monster: Monster::Zombie },
    Horror { weight: 10, monster: Monster::Skeleton },
    Horror { weight: 10, monster: Monster::Creeper },
    Horror { weight: 10, monster: Monster::Slime },
];

const WATER_CREATURES: [Shoal; 1] = [Shoal {
    weight: 10,
    swimmer: Swimmer::Squid,
}];

const NETHER_MONSTERS: [Horror; 2] = [
    Horror { weight: 10, monster: Monster::Ghast },
    Horror { weight: 10, monster: Monster::PigZombie },
];

pub fn creature_list(in_biome: world::Biome) -> &'static [Creature] {
    match in_biome {
        world::Biome::Forest | world::Biome::Taiga => &WOODED_CREATURES,
        _ => &BASE_CREATURES,
    }
}

pub fn monster_list(dimension: Dimension) -> &'static [Horror] {
    match dimension {
        Dimension::Overworld => &OVERWORLD_MONSTERS,
        Dimension::Nether => &NETHER_MONSTERS,
    }
}

fn mount_jockey(
    gpa: Gpa,
    entities: &mut Entities,
    rand: &mut JavaRandom,
    mount: crate::shim::entity::Id,
    at: Vec3,
    yaw: f32,
) -> MobResult<()> {
    if rand.next_int_bound(JOCKEY_ODDS) != 0 {
        return Ok(());
    }

    let mut skeleton = Skeleton::spawn(at);
    skeleton.animal.face_yaw(yaw);
    skeleton.animal.riding = mount;
    entities.adopt(gpa, mob::SKELETON, skeleton)
}

fn pick_weighted<T: Weighted>(list: &[T], rand: &mut JavaRandom) -> T {
    let mut total: i32 = 0;
    for entry in list {
        total += entry.weight();
    }

    let mut roll = rand.next_int_bound(total);
    for entry in list {
        roll -= entry.weight();
        if roll < 0 {
            return *entry;
        }
    }
    list[0]
}

pub fn population_cap(category: Category, eligible_chunks: usize) -> i32 {
    category.allowance_per_chunk() * eligible_chunks as i32 / CHUNKS_PER_CAP
}

pub fn chunks_around_one_player() -> usize {
    ((ELIGIBLE_RADIUS * 2 + 1) * (ELIGIBLE_RADIUS * 2 + 1)) as usize
}

fn live_count(entities: &Entities, category: Category) -> i32 {
    match category {
        Category::Monster => (entities.count_of(mob::SLIME)
            + entities.count_of(mob::GHAST)
            + entities.count_of(mob::CREEPER)
            + entities.count_of(mob::SKELETON)
            + entities.count_of(mob::SPIDER)
            + entities.count_of(mob::ZOMBIE)
            + entities.count_of(mob::PIG_ZOMBIE)) as i32,
        Category::Creature => entities.animal_count() as i32,
        Category::WaterCreature => entities.count_of(mob::SQUID) as i32,
    }
}

fn can_spawn_at_location(category: Category, world_map: &World, pos: BlockPos) -> bool {
    if category.material() == Material::Water {
        return world_map.get_block(pos).material().is_liquid()
            && !world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube();
    }
    world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube()
        && !world_map.get_block(pos).is_opaque_cube()
        && !world_map.get_block(pos).material().is_liquid()
        && !world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube()
}

fn any_player_within(players: &[PlayerView], x: f64, y: f64, z: f64, range: f64) -> bool {
    for view in players {
        let dx = view.position.x - x;
        let dy = view.position.y - y;
        let dz = view.position.z - z;
        if dx * dx + dy * dy + dz * dz < range * range {
            return true;
        }
    }
    false
}

fn collect_eligible_chunks(
    _gpa: Gpa,
    players: &[PlayerView],
    out: &mut Vec<ChunkCoord>,
) -> MobResult<()> {
    let mut seen: HashSet<ChunkCoord> = HashSet::new();

    for view in players {
        let center_x = floor_double(view.position.x / 16.0);
        let center_z = floor_double(view.position.z / 16.0);

        for offset_x in -ELIGIBLE_RADIUS..=ELIGIBLE_RADIUS {
            for offset_z in -ELIGIBLE_RADIUS..=ELIGIBLE_RADIUS {
                let coord = ChunkCoord {
                    x: center_x + offset_x,
                    z: center_z + offset_z,
                };
                if !seen.insert(coord) {
                    continue;
                }
                out.push(coord);
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn perform_spawning(
    gpa: Gpa,
    entities: &mut Entities,
    world_map: &World,
    players: &[PlayerView],
    spawn_point: [i32; 3],
    dimension: Dimension,
    world_seed: i64,
    rand: &mut JavaRandom,
) -> MobResult<u32> {
    if players.is_empty() {
        return Ok(0);
    }

    let mut eligible: Vec<ChunkCoord> = Vec::new();
    collect_eligible_chunks(gpa, players, &mut eligible)?;

    let mut spawned: u32 = 0;
    for category in Category::VALUES {
        if !category.spawns_under(world_map.difficulty) {
            continue;
        }
        if live_count(entities, category) > population_cap(category, eligible.len()) {
            continue;
        }

        for coord in &eligible {
            spawned += spawn_in_chunk(
                gpa,
                entities,
                world_map,
                players,
                spawn_point,
                dimension,
                world_seed,
                rand,
                category,
                coord.x,
                coord.z,
            )?;
        }
    }
    Ok(spawned)
}

#[allow(clippy::too_many_arguments)]
fn spawn_in_chunk(
    gpa: Gpa,
    entities: &mut Entities,
    world_map: &World,
    players: &[PlayerView],
    spawn_point: [i32; 3],
    dimension: Dimension,
    world_seed: i64,
    rand: &mut JavaRandom,
    category: Category,
    chunk_x: i32,
    chunk_z: i32,
) -> MobResult<u32> {
    let chosen: Chosen = match category {
        Category::Creature => Chosen::Creature(
            pick_weighted(
                creature_list(
                    world_map.biome_at(
                        chunk_x * Chunk::WIDTH as i32,
                        chunk_z * Chunk::WIDTH as i32,
                    ),
                ),
                rand,
            )
            .kind,
        ),
        Category::Monster => Chosen::Monster(pick_weighted(monster_list(dimension), rand).monster),
        Category::WaterCreature => {
            Chosen::WaterCreature(pick_weighted(&WATER_CREATURES, rand).swimmer)
        }
    };

    let origin_x = chunk_x * Chunk::WIDTH as i32 + rand.next_int_bound(Chunk::WIDTH as i32);
    let origin_y = rand.next_int_bound(Chunk::HEIGHT as i32);
    let origin_z = chunk_z * Chunk::WIDTH as i32 + rand.next_int_bound(Chunk::WIDTH as i32);

    if world_map
        .get_block(BlockPos::new(origin_x, origin_y, origin_z))
        .is_opaque_cube()
    {
        return Ok(0);
    }
    if world_map
        .get_block(BlockPos::new(origin_x, origin_y, origin_z))
        .material()
        != category.material()
    {
        return Ok(0);
    }

    let mut spawned: u32 = 0;
    for _ in 0..PACK_ATTEMPTS {
        let mut x = origin_x;
        let mut y = origin_y;
        let mut z = origin_z;

        for _ in 0..PLACEMENT_ATTEMPTS {
            x += rand.next_int_bound(PACK_SPREAD) - rand.next_int_bound(PACK_SPREAD);
            y += rand.next_int_bound(1) - rand.next_int_bound(1);
            z += rand.next_int_bound(PACK_SPREAD) - rand.next_int_bound(PACK_SPREAD);
            if !can_spawn_at_location(category, world_map, BlockPos::new(x, y, z)) {
                continue;
            }

            let at_x: f64 = x as f64 + 0.5;
            let at_y: f64 = y as f64;
            let at_z: f64 = z as f64 + 0.5;
            if any_player_within(players, at_x, at_y, at_z, PLAYER_CLEARANCE) {
                continue;
            }

            let from_spawn_x: f32 = (at_x - spawn_point[0] as f64) as f32;
            let from_spawn_y: f32 = (at_y - spawn_point[1] as f64) as f32;
            let from_spawn_z: f32 = (at_z - spawn_point[2] as f64) as f32;
            let from_spawn = from_spawn_x * from_spawn_x
                + from_spawn_y * from_spawn_y
                + from_spawn_z * from_spawn_z;
            if from_spawn < SPAWN_CLEARANCE_SQUARED {
                continue;
            }

            let position = Vec3::new(at_x, at_y, at_z);
            match chosen {
                Chosen::Monster(monster) => {
                    match monster {
                        Monster::Slime => {
                            let mut slime = Slime::spawn(position, rand);
                            slime.animal.face_yaw(rand.next_float() * 360.0);
                            if !slime.can_spawn_here(world_map, world_seed, rand) {
                                continue;
                            }
                            entities.adopt(gpa, mob::SLIME, slime)?;
                        }
                        Monster::Spider => {
                            let mut spider = Spider::spawn(position);
                            spider.animal.face_yaw(rand.next_float() * 360.0);
                            if !spider.can_spawn_here(world_map, rand) {
                                continue;
                            }
                            let mount = entities.take_id();
                            let yaw = spider.animal.yaw;
                            entities.adopt_as(gpa, mob::SPIDER, spider, mount)?;
                            mount_jockey(gpa, entities, rand, mount, position, yaw)?;
                        }
                        Monster::Skeleton => {
                            let mut skeleton = Skeleton::spawn(position);
                            skeleton.animal.face_yaw(rand.next_float() * 360.0);
                            if !skeleton.can_spawn_here(world_map, rand) {
                                continue;
                            }
                            entities.adopt(gpa, mob::SKELETON, skeleton)?;
                        }
                        Monster::Creeper => {
                            let mut creeper = Creeper::spawn(position);
                            creeper.animal.face_yaw(rand.next_float() * 360.0);
                            if !creeper.can_spawn_here(world_map, rand) {
                                continue;
                            }
                            entities.adopt(gpa, mob::CREEPER, creeper)?;
                        }
                        Monster::Zombie => {
                            let mut zombie = Zombie::spawn(position);
                            zombie.animal.face_yaw(rand.next_float() * 360.0);
                            if !zombie.can_spawn_here(world_map, rand) {
                                continue;
                            }
                            entities.adopt(gpa, mob::ZOMBIE, zombie)?;
                        }
                        Monster::Ghast => {
                            let mut ghast = Ghast::spawn(position);
                            ghast.animal.face_yaw(rand.next_float() * 360.0);
                            if !ghast.can_spawn_here(world_map, rand) {
                                continue;
                            }
                            entities.adopt(gpa, mob::GHAST, ghast)?;
                        }
                        Monster::PigZombie => {
                            let mut pig_zombie = PigZombie::spawn(position);
                            pig_zombie.animal.face_yaw(rand.next_float() * 360.0);
                            if !pig_zombie.can_spawn_here(world_map) {
                                continue;
                            }
                            entities.adopt(gpa, mob::PIG_ZOMBIE, pig_zombie)?;
                        }
                    }

                    spawned += 1;
                    if spawned >= monster.max_per_chunk() {
                        return Ok(spawned);
                    }
                }
                Chosen::Creature(kind) => {
                    match kind {
                        Kind::Pig => {
                            let mut pig = Pig::spawn(position);
                            pig.animal.face_yaw(rand.next_float() * 360.0);
                            if !pig.animal.can_spawn_here(world_map) {
                                continue;
                            }
                            entities.adopt(gpa, mob::PIG, pig)?;
                        }
                        Kind::Sheep => {
                            let mut sheep = Sheep::init(position);
                            sheep.animal.face_yaw(rand.next_float() * 360.0);
                            if !sheep.animal.can_spawn_here(world_map) {
                                continue;
                            }
                            sheep.fleece_color = Sheep::random_fleece_color(rand);
                            entities.adopt(gpa, mob::SHEEP, sheep)?;
                        }
                        Kind::Cow => {
                            let mut cow = Cow::spawn(position);
                            cow.animal.face_yaw(rand.next_float() * 360.0);
                            if !cow.animal.can_spawn_here(world_map) {
                                continue;
                            }
                            entities.adopt(gpa, mob::COW, cow)?;
                        }
                        Kind::Chicken => {
                            let mut chicken = Chicken::spawn(position, rand);
                            chicken.animal.face_yaw(rand.next_float() * 360.0);
                            if !chicken.animal.can_spawn_here(world_map) {
                                continue;
                            }
                            entities.adopt(gpa, mob::CHICKEN, chicken)?;
                        }
                        Kind::Wolf => {
                            let mut wolf = Wolf::spawn(position);
                            wolf.animal.face_yaw(rand.next_float() * 360.0);
                            if !wolf.animal.can_spawn_here(world_map) {
                                continue;
                            }
                            entities.adopt(gpa, mob::WOLF, wolf)?;
                        }
                    }

                    spawned += 1;
                    if spawned >= kind.max_per_chunk() {
                        return Ok(spawned);
                    }
                }
                Chosen::WaterCreature(swimmer) => {
                    match swimmer {
                        Swimmer::Squid => {
                            let mut squid = Squid::spawn(position, rand);
                            squid.animal.face_yaw(rand.next_float() * 360.0);
                            if !squid.can_spawn_here(world_map) {
                                continue;
                            }
                            entities.adopt(gpa, mob::SQUID, squid)?;
                        }
                    }

                    spawned += 1;
                    if spawned >= swimmer.max_per_chunk() {
                        return Ok(spawned);
                    }
                }
            }
        }
    }

    Ok(spawned)
}

// =====================================================================
// Test worlds
// =====================================================================

#[cfg(test)]
fn grass_plateau(
    _gpa: Gpa,
    from_chunk_x: i32,
    to_chunk_x: i32,
    surface_y: u32,
) -> MobResult<World> {
    let mut w = World::init();

    let mut chunk_x = from_chunk_x;
    while chunk_x <= to_chunk_x {
        let chunk = w.create_chunk(chunk_x, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                let mut y: u32 = 0;
                while y <= surface_y {
                    chunk.set_block(x, y as usize, z, Block::Stone);
                    y += 1;
                }
                chunk.set_block(x, surface_y as usize, z, Block::Grass);
                chunk.set_sky_light(x, (surface_y + 1) as usize, z, 15);
            }
        }
        chunk_x += 1;
    }
    Ok(w)
}

#[cfg(test)]
fn stone_cavern(
    _gpa: Gpa,
    from_chunk_x: i32,
    to_chunk_x: i32,
    cavern_y: u32,
) -> MobResult<World> {
    let mut w = World::init();

    let mut chunk_x = from_chunk_x;
    while chunk_x <= to_chunk_x {
        let chunk = w.create_chunk(chunk_x, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                let mut y: u32 = 0;
                while y <= cavern_y + 4 {
                    let solid = y < cavern_y || y > cavern_y + 1;
                    if solid {
                        chunk.set_block(x, y as usize, z, Block::Stone);
                    }
                    y += 1;
                }
            }
        }
        chunk_x += 1;
    }
    Ok(w)
}

#[cfg(test)]
fn open_sea(gpa: Gpa, from_chunk_x: i32, to_chunk_x: i32, sea_level: u32) -> MobResult<World> {
    let _ = gpa;
    let mut w = World::init();

    let mut chunk_x = from_chunk_x;
    while chunk_x <= to_chunk_x {
        let chunk = w.create_chunk(chunk_x, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                chunk.set_block(x, 0, z, Block::Stone);
                let mut y: u32 = 1;
                while y <= sea_level {
                    chunk.set_block(x, y as usize, z, Block::StationaryWater);
                    y += 1;
                }
            }
        }
        chunk_x += 1;
    }
    Ok(w)
}

#[cfg(test)]
fn stamp_climate(w: &mut World, from_chunk_x: i32, to_chunk_x: i32, temperature: f32, humidity: f32) {
    let mut chunk_x = from_chunk_x;
    while chunk_x <= to_chunk_x {
        let chunk = w.get_chunk_mut(chunk_x, 0).unwrap();
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                chunk.set_climate(x, z, temperature, humidity);
            }
        }
        chunk_x += 1;
    }
}

#[cfg(test)]
fn solo_view(position: Vec3) -> [PlayerView; 1] {
    [PlayerView {
        id: 1,
        position,
        eye_height: 1.62,
        alive: true,
    }]
}

#[cfg(test)]
const SURFACE: u32 = 63;
#[cfg(test)]
const CAVERN: u32 = 8;
#[cfg(test)]
const TEST_SEED: i64 = 9;

#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn spawn_until_first_animal(
    gpa: Gpa,
    entities: &mut Entities,
    world_map: &World,
    player_position: Vec3,
    spawn_point: [i32; 3],
    rand: &mut JavaRandom,
    rounds: usize,
) -> MobResult<u32> {
    let mut total: u32 = 0;
    for _ in 0..rounds {
        total += perform_spawning(
            gpa,
            entities,
            world_map,
            &solo_view(player_position),
            spawn_point,
            Dimension::Overworld,
            TEST_SEED,
            rand,
        )?;
        if total > 0 {
            break;
        }
    }
    Ok(total)
}

#[cfg(test)]
fn expect_standing_on_grass(world_map: &World, animal: &Animal) -> MobResult<()> {
    assert!(((SURFACE + 1) as f64 - animal.base.position.y).abs() < 1.0e-9);
    assert_eq!(
        Block::Grass,
        world_map.get_block(BlockPos::new(
            floor_double(animal.base.position.x),
            SURFACE as i32,
            floor_double(animal.base.position.z),
        ))
    );
    Ok(())
}

#[cfg(test)]
fn expect_clear_of(spawn_point: [i32; 3], animal: &Animal) {
    let dx = animal.base.position.x - spawn_point[0] as f64;
    let dy = animal.base.position.y - spawn_point[1] as f64;
    let dz = animal.base.position.z - spawn_point[2] as f64;
    assert!(dx * dx + dy * dy + dz * dz >= SPAWN_CLEARANCE_SQUARED as f64);
}

// =====================================================================
// Night spawning
// =====================================================================

pub const NIGHT_SPAWN_ATTEMPTS: usize = 20;
pub const NIGHT_SPAWN_SPREAD: i32 = 32;
pub const NIGHT_SPAWN_LIFT: i32 = 16;
pub const NIGHT_SPAWN_CEILING: i32 = 128;
pub const NIGHT_SPAWN_PATH_REACH: f32 = 32.0;
const NIGHT_BEDSIDE_REACH: f64 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NightSpawn {
    Spider,
    Zombie,
    Skeleton,
}

impl NightSpawn {
    const VALUES: [NightSpawn; 3] = [
        NightSpawn::Spider,
        NightSpawn::Zombie,
        NightSpawn::Skeleton,
    ];
}

fn reaches_sleeper(
    gpa: Gpa,
    world_map: &World,
    animal: &Animal,
    sleeper: Vec3,
) -> MobResult<bool> {
    let Some(mut path) = pathfinder::to_position(
        gpa,
        world_map,
        animal.path_mob(),
        sleeper.x,
        sleeper.y,
        sleeper.z,
        NIGHT_SPAWN_PATH_REACH,
    )?
    else {
        return Ok(false);
    };

    let reached = if path.points.len() <= 1 {
        false
    } else if let Some(last) = path.destination() {
        (last.x as f64 - sleeper.x).abs() < NIGHT_BEDSIDE_REACH
            && (last.z as f64 - sleeper.z).abs() < NIGHT_BEDSIDE_REACH
            && (last.y as f64 - sleeper.y).abs() < NIGHT_BEDSIDE_REACH
    } else {
        false
    };
    path.deinit(gpa);
    Ok(reached)
}

#[allow(clippy::too_many_arguments)]
fn place_night_spawn(
    gpa: Gpa,
    entities: &mut Entities,
    world_map: &World,
    rand: &mut JavaRandom,
    kind: NightSpawn,
    at: Vec3,
    bedside: [i32; 3],
    sleeper: Vec3,
) -> MobResult<bool> {
    let yaw = rand.next_float() * 360.0;
    let landing = Vec3::new(
        ((bedside[0] as f32) + 0.5) as f64,
        bedside[1] as f64,
        ((bedside[2] as f32) + 0.5) as f64,
    );

    match kind {
        NightSpawn::Spider => {
            let mut spawned = Spider::spawn(at);
            spawned.animal.face_yaw(yaw);
            if !spawned.can_spawn_here(world_map, rand) {
                return Ok(false);
            }
            if !reaches_sleeper(gpa, world_map, &spawned.animal, sleeper)? {
                return Ok(false);
            }
            spawned.animal.face_yaw(0.0);
            spawned.animal.base.position = landing;
            spawned.animal.base.prev_position = landing;

            // Zig copies the mob into the entity list and still has the local
            // afterwards; Rust moved it, so the living sound works on a clone.
            let mut sound = spawned.animal.clone();
            let mount = entities.take_id();
            entities.adopt_as(gpa, mob::SPIDER, spawned, mount)?;
            mount_jockey(gpa, entities, rand, mount, landing, 0.0)?;
            sound.play_living_sound(world_map, rand);
        }
        NightSpawn::Zombie => {
            let mut spawned = Zombie::spawn(at);
            spawned.animal.face_yaw(yaw);
            if !spawned.can_spawn_here(world_map, rand) {
                return Ok(false);
            }
            if !reaches_sleeper(gpa, world_map, &spawned.animal, sleeper)? {
                return Ok(false);
            }
            spawned.animal.face_yaw(0.0);
            spawned.animal.base.position = landing;
            spawned.animal.base.prev_position = landing;

            let mut sound = spawned.animal.clone();
            let mount = entities.take_id();
            entities.adopt_as(gpa, mob::ZOMBIE, spawned, mount)?;
            sound.play_living_sound(world_map, rand);
        }
        NightSpawn::Skeleton => {
            let mut spawned = Skeleton::spawn(at);
            spawned.animal.face_yaw(yaw);
            if !spawned.can_spawn_here(world_map, rand) {
                return Ok(false);
            }
            if !reaches_sleeper(gpa, world_map, &spawned.animal, sleeper)? {
                return Ok(false);
            }
            spawned.animal.face_yaw(0.0);
            spawned.animal.base.position = landing;
            spawned.animal.base.prev_position = landing;

            let mut sound = spawned.animal.clone();
            let mount = entities.take_id();
            entities.adopt_as(gpa, mob::SKELETON, spawned, mount)?;
            sound.play_living_sound(world_map, rand);
        }
    }
    Ok(true)
}

pub fn perform_sleep_spawning(
    gpa: Gpa,
    entities: &mut Entities,
    world_map: &mut World,
    sleepers: &mut [Player],
    rand: &mut JavaRandom,
) -> MobResult<bool> {
    let kinds = NightSpawn::VALUES;
    let mut spawned_any = false;

    for player in sleepers.iter_mut() {
        let mut placed = false;
        let mut attempt: usize = 0;
        while attempt < NIGHT_SPAWN_ATTEMPTS && !placed {
            let anchor = Vec3::new(
                player.base.position.x,
                player.anchor_y(),
                player.base.position.z,
            );
            let x = floor_double(anchor.x) + rand.next_int_bound(NIGHT_SPAWN_SPREAD)
                - rand.next_int_bound(NIGHT_SPAWN_SPREAD);
            let z = floor_double(anchor.z) + rand.next_int_bound(NIGHT_SPAWN_SPREAD)
                - rand.next_int_bound(NIGHT_SPAWN_SPREAD);
            let mut start_y = floor_double(anchor.y) + rand.next_int_bound(NIGHT_SPAWN_LIFT)
                - rand.next_int_bound(NIGHT_SPAWN_LIFT);
            if start_y < 1 {
                start_y = 1;
            } else if start_y > NIGHT_SPAWN_CEILING {
                start_y = NIGHT_SPAWN_CEILING;
            }

            let kind = kinds[rand.next_int_bound(kinds.len() as i32) as usize];

            let mut y = start_y;
            while y > 2 && !world_map.get_block(BlockPos::new(x, y - 1, z)).is_opaque_cube() {
                y -= 1;
            }
            while !can_spawn_at_location(Category::Monster, world_map, BlockPos::new(x, y, z))
                && y < start_y + NIGHT_SPAWN_LIFT
                && y < NIGHT_SPAWN_CEILING
            {
                y += 1;
            }
            if y >= start_y + NIGHT_SPAWN_LIFT || y >= NIGHT_SPAWN_CEILING {
                attempt += 1;
                continue;
            }

            let at = Vec3::new(
                ((x as f32) + 0.5) as f64,
                y as f64,
                ((z as f32) + 0.5) as f64,
            );
            let bedside = block_update::bed_respawn_spot(
                world_map,
                BlockPos::new(
                    floor_double(anchor.x),
                    floor_double(anchor.y),
                    floor_double(anchor.z),
                ),
                1,
            )
            .unwrap_or([x, y + 1, z]);

            if !place_night_spawn(gpa, entities, world_map, rand, kind, at, bedside, anchor)? {
                attempt += 1;
                continue;
            }

            player.wake_up(world_map, true, false)?;
            placed = true;
            spawned_any = true;
            attempt += 1;
        }
    }

    Ok(spawned_any)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shim::animal::NO_ID;
    use crate::shim::GPA;

    #[test]
    fn animals_spawn_onto_lit_grass_away_from_the_player() {
        let gpa = GPA;
        let w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        let total = spawn_until_first_animal(
            gpa,
            &mut entities,
            &w,
            player,
            [0, 64, 0],
            &mut rand,
            4000,
        )
        .unwrap();

        assert!(total > 0);
        for pig in entities.of::<Pig>(mob::PIG) {
            expect_standing_on_grass(&w, &pig.animal).unwrap();
        }
        for sheep in entities.of::<Sheep>(mob::SHEEP) {
            expect_standing_on_grass(&w, &sheep.animal).unwrap();
        }
        for cow in entities.of::<Cow>(mob::COW) {
            expect_standing_on_grass(&w, &cow.animal).unwrap();
        }
        for chicken in entities.of::<Chicken>(mob::CHICKEN) {
            expect_standing_on_grass(&w, &chicken.animal).unwrap();
        }
        entities.deinit(gpa);
    }

    #[test]
    fn every_kind_we_can_make_finds_its_way_into_a_grassy_world() {
        let gpa = GPA;
        let mut w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();
        stamp_climate(&mut w, 3, 5, 0.4, 0.9);
        assert_eq!(
            world::Biome::Taiga,
            w.biome_at(3 * Chunk::WIDTH as i32, 0)
        );

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        let mut seen = [false; Kind::VALUES.len()];

        for _ in 0..4000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();

            for (type_id, kind) in [
                (mob::SHEEP, Kind::Sheep),
                (mob::PIG, Kind::Pig),
                (mob::CHICKEN, Kind::Chicken),
                (mob::COW, Kind::Cow),
                (mob::WOLF, Kind::Wolf),
            ] {
                if entities.count_of(type_id) > 0 {
                    seen[kind as usize] = true;
                }
            }
            for entry in &entities.mobs {
                (mob::get(entry.type_id).destroy)(entry.animal, gpa);
            }
            entities.mobs.clear();

            if seen.iter().all(|kind_seen| *kind_seen) {
                break;
            }
        }

        for kind_seen in seen {
            assert!(kind_seen);
        }
        entities.deinit(gpa);
    }

    #[test]
    fn nothing_spawns_on_bare_stone() {
        let gpa = GPA;
        let mut w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        for chunk_x in 3..6 {
            let chunk = w.get_chunk_mut(chunk_x, 0).unwrap();
            for x in 0..Chunk::WIDTH {
                for z in 0..Chunk::WIDTH {
                    chunk.set_block(x, SURFACE as usize, z, Block::Stone);
                }
            }
        }

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        let total = spawn_until_first_animal(
            gpa,
            &mut entities,
            &w,
            player,
            [0, 64, 0],
            &mut rand,
            4000,
        )
        .unwrap();

        assert_eq!(0, total);
        entities.deinit(gpa);
    }

    #[test]
    fn nothing_spawns_in_the_dark() {
        let gpa = GPA;
        let mut w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        for chunk_x in 3..6 {
            let chunk = w.get_chunk_mut(chunk_x, 0).unwrap();
            for x in 0..Chunk::WIDTH {
                for z in 0..Chunk::WIDTH {
                    chunk.set_sky_light(x, (SURFACE + 1) as usize, z, 0);
                }
            }
        }

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        let _ = spawn_until_first_animal(
            gpa,
            &mut entities,
            &w,
            player,
            [0, 64, 0],
            &mut rand,
            4000,
        )
        .unwrap();

        assert_eq!(0, entities.animal_count());
        entities.deinit(gpa);
    }

    #[test]
    fn nothing_spawns_within_twenty_four_blocks_of_the_player() {
        let gpa = GPA;
        let w = grass_plateau(gpa, 0, 0, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(8.0, (SURFACE + 1) as f64, 8.0);
        let total = spawn_until_first_animal(
            gpa,
            &mut entities,
            &w,
            player,
            [0, 0, 0],
            &mut rand,
            4000,
        )
        .unwrap();

        assert_eq!(0, total);
        entities.deinit(gpa);
    }

    #[test]
    fn nothing_spawns_within_twenty_four_blocks_of_the_world_spawn_point() {
        let gpa = GPA;
        let w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        let spawn_point = [64, (SURFACE + 1) as i32, 8];
        let _ = spawn_until_first_animal(
            gpa,
            &mut entities,
            &w,
            player,
            spawn_point,
            &mut rand,
            4000,
        )
        .unwrap();

        for pig in entities.of::<Pig>(mob::PIG) {
            expect_clear_of(spawn_point, &pig.animal);
        }
        for sheep in entities.of::<Sheep>(mob::SHEEP) {
            expect_clear_of(spawn_point, &sheep.animal);
        }
        for cow in entities.of::<Cow>(mob::COW) {
            expect_clear_of(spawn_point, &cow.animal);
        }
        for chicken in entities.of::<Chicken>(mob::CHICKEN) {
            expect_clear_of(spawn_point, &chicken.animal);
        }
        entities.deinit(gpa);
    }

    #[test]
    fn spawning_stops_once_the_population_cap_is_reached() {
        let gpa = GPA;
        let w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        for _ in 0..(population_cap(Category::Creature, chunks_around_one_player()) + 1) {
            entities
                .spawn_pig(gpa, Vec3::new(64.0, (SURFACE + 1) as f64, 8.0))
                .unwrap();
        }

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        let before = entities.count_of(mob::PIG);
        let total = spawn_until_first_animal(
            gpa,
            &mut entities,
            &w,
            player,
            [0, 64, 0],
            &mut rand,
            500,
        )
        .unwrap();

        assert_eq!(0, total);
        assert_eq!(before, entities.count_of(mob::PIG));
        entities.deinit(gpa);
    }

    #[test]
    fn squid_spawn_into_water_and_only_into_water() {
        let gpa = GPA;
        let w = open_sea(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);

        for _ in 0..4000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
            if entities.count_of(mob::SQUID) > 0 {
                break;
            }
        }

        assert!(entities.count_of(mob::SQUID) > 0);
        for squid in entities.of::<Squid>(mob::SQUID) {
            let at = squid.animal.base.position;
            assert_eq!(
                Block::StationaryWater,
                w.get_block(BlockPos::new(
                    floor_double(at.x),
                    floor_double(at.y),
                    floor_double(at.z),
                ))
            );
        }
        entities.deinit(gpa);
    }

    #[test]
    fn the_water_creature_cap_is_its_own_not_the_land_animals() {
        let gpa = GPA;
        let w = open_sea(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(1);
        for _ in 0..(population_cap(Category::WaterCreature, chunks_around_one_player()) + 1) {
            entities
                .spawn_squid(gpa, Vec3::new(64.0, SURFACE as f64, 8.0), &mut rand)
                .unwrap();
        }

        let before = entities.count_of(mob::SQUID);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        for _ in 0..200 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
        }

        assert_eq!(before, entities.count_of(mob::SQUID));
        entities.deinit(gpa);
    }

    #[test]
    fn slimes_spawn_in_caverns_down_in_the_bottom_sixteen_layers() {
        let gpa = GPA;
        let w = stone_cavern(gpa, 2, 5, CAVERN).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, CAVERN as f64, 0.0);

        for _ in 0..8000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
            if entities.count_of(mob::SLIME) > 0 {
                break;
            }
            while !entities.mobs.is_empty() {
                let id = unsafe { (*entities.mobs[0].animal).base.id };
                let _ = entities.remove_mob(gpa, id);
            }
        }

        assert!(entities.count_of(mob::SLIME) > 0);
        for slime in entities.of::<Slime>(mob::SLIME) {
            let at = slime.animal.base.position;
            assert!(at.y < Slime::SPAWN_CEILING);
            assert_eq!(
                Block::Stone,
                w.get_block(BlockPos::new(
                    floor_double(at.x),
                    floor_double(at.y) - 1,
                    floor_double(at.z),
                ))
            );
            assert!(slime.size == 1 || slime.size == 2 || slime.size == 4);
        }
        assert_eq!(0, entities.animal_count());
        entities.deinit(gpa);
    }

    #[test]
    fn zombies_spawn_in_the_overworlds_dark_caverns_and_never_in_the_daylight() {
        let gpa = GPA;
        let w = stone_cavern(gpa, 2, 5, CAVERN).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, CAVERN as f64, 0.0);

        for _ in 0..8000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
            if entities.count_of(mob::ZOMBIE) > 0
                && entities.count_of(mob::CREEPER) > 0
                && entities.count_of(mob::SKELETON) > 0
                && entities.count_of(mob::SPIDER) > 0
            {
                break;
            }
        }

        assert!(entities.count_of(mob::ZOMBIE) > 0);
        assert!(entities.count_of(mob::CREEPER) > 0);
        assert!(entities.count_of(mob::SKELETON) > 0);
        assert!(entities.count_of(mob::SPIDER) > 0);
        assert_eq!(0, entities.count_of(mob::PIG_ZOMBIE));
        assert_eq!(0, entities.count_of(mob::GHAST));
        assert_eq!(0, entities.animal_count());

        for zombie in entities.of::<Zombie>(mob::ZOMBIE) {
            let at = zombie.animal.base.position;
            assert_eq!(
                Block::Stone,
                w.get_block(BlockPos::new(
                    floor_double(at.x),
                    floor_double(at.y) - 1,
                    floor_double(at.z),
                ))
            );
        }
        entities.deinit(gpa);
    }

    #[test]
    fn a_lit_overworld_surface_keeps_the_zombies_out() {
        let gpa = GPA;
        let w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);

        for _ in 0..4000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
        }

        assert_eq!(0, entities.count_of(mob::ZOMBIE));
        assert_eq!(0, entities.count_of(mob::CREEPER));
        assert_eq!(0, entities.count_of(mob::SKELETON));
        assert_eq!(0, entities.count_of(mob::SPIDER));
        entities.deinit(gpa);
    }

    #[test]
    fn the_nether_fills_its_caverns_with_pig_zombies_as_well_as_ghasts() {
        let gpa = GPA;
        let w = stone_cavern(gpa, 2, 5, CAVERN).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, CAVERN as f64, 0.0);

        for _ in 0..8000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Nether,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
            if entities.count_of(mob::PIG_ZOMBIE) > 0 && entities.count_of(mob::GHAST) > 0 {
                break;
            }
        }

        assert!(entities.count_of(mob::PIG_ZOMBIE) > 0);
        assert!(entities.count_of(mob::GHAST) > 0);
        assert_eq!(0, entities.count_of(mob::SLIME));
        assert_eq!(0, entities.animal_count());

        for pig_zombie in entities.of::<PigZombie>(mob::PIG_ZOMBIE) {
            let at = pig_zombie.animal.base.position;
            assert_eq!(
                Block::Stone,
                w.get_block(BlockPos::new(
                    floor_double(at.x),
                    floor_double(at.y) - 1,
                    floor_double(at.z),
                ))
            );
            assert_eq!(0, pig_zombie.anger_level);
        }
        entities.deinit(gpa);
    }

    #[test]
    fn the_overworlds_monster_list_never_rolls_a_nether_horror() {
        let mut rand = JavaRandom::new(4);
        for _ in 0..2000 {
            match pick_weighted(monster_list(Dimension::Overworld), &mut rand).monster {
                Monster::Slime
                | Monster::Creeper
                | Monster::Skeleton
                | Monster::Spider
                | Monster::Zombie => {}
                Monster::Ghast | Monster::PigZombie => panic!("unexpected nether horror"),
            }
        }

        let mut ghasts: u32 = 0;
        let mut pig_zombies: u32 = 0;
        let total: u32 = 4000;
        for _ in 0..total {
            match pick_weighted(monster_list(Dimension::Nether), &mut rand).monster {
                Monster::Ghast => ghasts += 1,
                Monster::PigZombie => pig_zombies += 1,
                _ => unreachable!(),
            }
        }

        assert!(ghasts * 100 / total > 45 && ghasts * 100 / total < 55);
        assert_eq!(total, ghasts + pig_zombies);
    }

    #[test]
    fn slimes_never_spawn_in_a_cavern_above_the_sixteenth_layer() {
        let gpa = GPA;
        let w = stone_cavern(gpa, 2, 5, 40).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, 40.0, 0.0);

        for _ in 0..8000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
        }

        assert_eq!(0, entities.count_of(mob::SLIME));
        entities.deinit(gpa);
    }

    #[test]
    fn the_monster_cap_is_counted_apart_from_the_animals() {
        let gpa = GPA;
        let w = stone_cavern(gpa, 2, 5, CAVERN).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        for _ in 0..(population_cap(Category::Monster, chunks_around_one_player()) + 1) {
            entities
                .spawn_slime(gpa, Vec3::new(64.0, CAVERN as f64, 8.0), &mut rand)
                .unwrap();
        }

        let before = entities.count_of(mob::SLIME);
        let player = Vec3::new(0.0, CAVERN as f64, 0.0);
        for _ in 0..500 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
        }

        assert_eq!(before, entities.count_of(mob::SLIME));
        entities.deinit(gpa);
    }

    #[test]
    fn the_biomes_creature_list_picks_each_kind_by_its_own_weight() {
        let mut rand = JavaRandom::new(4);
        let mut rolls = [0u32; Kind::VALUES.len()];
        let total: u32 = 4000;
        for _ in 0..total {
            rolls[pick_weighted(creature_list(world::Biome::Plains), &mut rand).kind as usize] += 1;
        }

        let expected = [30u32, 25, 25, 20];
        for (kind, percent) in expected.iter().enumerate() {
            let share = rolls[kind] * 100 / total;
            assert!(share > percent - 4 && share < percent + 4);
        }

        assert_eq!(0, rolls[Kind::Wolf as usize]);
        assert!(rolls[Kind::Sheep as usize] > rolls[Kind::Pig as usize]);
        assert!(rolls[Kind::Pig as usize] > rolls[Kind::Cow as usize]);
    }

    #[test]
    fn only_forest_and_taiga_put_a_wolf_on_the_list_at_one_part_in_twenty_one() {
        for in_biome in world::Biome::VALUES {
            let mut wolves: i32 = 0;
            for entry in creature_list(in_biome) {
                if entry.kind == Kind::Wolf {
                    wolves = entry.weight;
                }
            }

            let wooded = in_biome == world::Biome::Forest || in_biome == world::Biome::Taiga;
            assert_eq!(if wooded { 2 } else { 0 }, wolves);
        }

        let mut rand = JavaRandom::new(6);
        let mut rolled: u32 = 0;
        let total: u32 = 20000;
        for _ in 0..total {
            if pick_weighted(creature_list(world::Biome::Taiga), &mut rand).kind == Kind::Wolf {
                rolled += 1;
            }
        }

        let share = rolled * 1000 / total;
        assert!(share > 35 && share < 60);
    }

    #[test]
    fn two_distant_players_make_more_of_the_world_eligible_and_raise_the_cap_with_it() {
        let gpa = GPA;

        let alone = [PlayerView {
            id: 1,
            position: Vec3::new(0.0, 64.0, 0.0),
            eye_height: 1.62,
            alive: true,
        }];
        let mut solo: Vec<ChunkCoord> = Vec::new();
        collect_eligible_chunks(gpa, &alone, &mut solo).unwrap();
        assert_eq!(chunks_around_one_player(), solo.len());

        let apart = [
            alone[0],
            PlayerView {
                id: 2,
                position: Vec3::new(4000.0, 64.0, 4000.0),
                eye_height: 1.62,
                alive: true,
            },
        ];
        let mut pair: Vec<ChunkCoord> = Vec::new();
        collect_eligible_chunks(gpa, &apart, &mut pair).unwrap();

        assert_eq!(chunks_around_one_player() * 2, pair.len());
        assert!(
            population_cap(Category::Creature, pair.len())
                > population_cap(Category::Creature, solo.len())
        );
    }

    #[test]
    fn players_standing_together_do_not_count_the_same_chunk_twice() {
        let gpa = GPA;

        let together = [
            PlayerView {
                id: 1,
                position: Vec3::new(0.0, 64.0, 0.0),
                eye_height: 1.62,
                alive: true,
            },
            PlayerView {
                id: 2,
                position: Vec3::new(4.0, 64.0, 4.0),
                eye_height: 1.62,
                alive: true,
            },
        ];
        let mut eligible: Vec<ChunkCoord> = Vec::new();
        collect_eligible_chunks(gpa, &together, &mut eligible).unwrap();

        assert_eq!(chunks_around_one_player(), eligible.len());
    }

    #[test]
    fn one_spider_in_a_hundred_rides_out_of_the_spawner_carrying_a_skeleton() {
        let gpa = GPA;

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(11);
        let rolls: usize = 20_000;
        for _ in 0..rolls {
            mount_jockey(gpa, &mut entities, &mut rand, 1, Vec3::new(0.0, 0.0, 0.0), 0.0)
                .unwrap();
        }

        let jockeys = entities.count_of(mob::SKELETON);
        assert!(jockeys > rolls / JOCKEY_ODDS as usize * 9 / 10);
        assert!(jockeys < rolls / JOCKEY_ODDS as usize * 11 / 10);
        entities.deinit(gpa);
    }

    #[test]
    fn the_jockeys_skeleton_takes_the_spiders_own_bearing_and_rides_its_id() {
        let gpa = GPA;

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(11);
        let mount: crate::shim::entity::Id = 7;
        while entities.count_of(mob::SKELETON) == 0 {
            mount_jockey(
                gpa,
                &mut entities,
                &mut rand,
                mount,
                Vec3::new(4.5, 9.0, 2.5),
                131.0,
            )
            .unwrap();
        }

        {
            let jockey = entities.first::<Skeleton>(mob::SKELETON).unwrap();
            assert_eq!(mount, jockey.animal.riding);
            assert_eq!(131.0f32, jockey.animal.yaw);
            assert_eq!(Vec3::new(4.5, 9.0, 2.5), jockey.animal.base.position);
        }
        entities.deinit(gpa);
    }

    #[test]
    fn a_spider_the_spawner_rejects_never_rolls_for_a_jockey() {
        let gpa = GPA;
        let w = grass_plateau(gpa, 3, 5, SURFACE).unwrap();

        let mut entities = Entities::default();

        let mut rand = JavaRandom::new(9);
        let player = Vec3::new(0.0, (SURFACE + 1) as f64, 0.0);
        for _ in 0..4000 {
            let _ = perform_spawning(
                gpa,
                &mut entities,
                &w,
                &solo_view(player),
                [0, 64, 0],
                Dimension::Overworld,
                TEST_SEED,
                &mut rand,
            )
            .unwrap();
        }

        assert_eq!(0, entities.count_of(mob::SPIDER));
        for skeleton in entities.of::<Skeleton>(mob::SKELETON) {
            assert_eq!(NO_ID, skeleton.animal.riding);
        }
        entities.deinit(gpa);
    }
}
