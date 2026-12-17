//! Port of `src/game/explosion.zig`.

use std::collections::HashSet;

use rosebed_core::math::{Aabb, Vec3, util};
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::assets;
use crate::shim::entities::Entities;
use crate::shim::entity::Entity;
use crate::shim::mobs::Particle;
use crate::shim::player::Player;
use crate::shim::raycast;
use crate::shim::world::{self, Block, Id, Stack, World};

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

pub fn blast_pitch(rand: &mut JavaRandom) -> f32 {
    (1.0 + (rand.next_float() - rand.next_float()) * BLAST_PITCH_SPREAD) * BLAST_PITCH_SCALE
}

pub type Destroyed = Vec<BlockPos>;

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
        assets::sounds::random::explode,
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

                let mut strength =
                    size * (STRENGTH_SPREAD_LOW + rand.next_float() * STRENGTH_SPREAD_HIGH);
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
        let Some(impact) = impact_on(world_map, at, reach, entry.animal.base) else {
            continue;
        };
        entry
            .animal
            .hurt(world_map, impact_damage(impact.strength, reach), None, rand);
        push_back(&mut entry.animal.base, impact);
    }

    for player in roster {
        // SAFETY: roster entries come from `Level::enter`, which keeps the
        // players alive for the level's lifetime (the original holds a
        // non-owning `*Player` slice the same way).
        let player = unsafe { &mut **player };
        let Some(impact) = impact_on(world_map, at, reach, player.base) else {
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

fn impact_on(world_map: &World, at: Vec3, reach: f64, base: Entity) -> Option<Impact> {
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

        entities.particles.push(Particle::spawn_explode(
            Vec3::new(
                (puff_x + at.x) / 2.0,
                (puff_y + at.y) / 2.0,
                (puff_z + at.z) / 2.0,
            ),
            drift,
            rand,
        ));
        entities.particles.push(Particle::spawn_smoke(
            Vec3::new(puff_x, puff_y, puff_z),
            drift,
            rand,
        ));

        if id == Block::air {
            continue;
        }

        if id == Block::tnt {
            world_map.set_block_with_notify(cell, Block::air);
            world::tnt::prime_by_explosion(world_map, cell, rand);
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
                world_map.dropped.push(world::DroppedBlock {
                    pos: cell,
                    stack: Stack {
                        id: Id::from_numeric(stack.id.numeric()),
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
