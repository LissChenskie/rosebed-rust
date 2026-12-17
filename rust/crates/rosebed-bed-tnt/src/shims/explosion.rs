//! Partial port of `src/game/explosion.zig`.
//!
//! The parts that only need the world are ported: the shell ray-cast that
//! collects the destroyed cells, fire ignition and the blast sound, and the
//! rubble pass that removes the blocks and chains into primed TNT.
//!
//! PORT-STUB: entity damage/knockback (`throwEntities`) and the blast record
//! stay unported because the `Entities`/`Player` types here are empty shims;
//! particles and item drops in `scatterRubble` need the real entity and
//! dropped-item systems. `rosebed-gameplay` has the full port, but its
//! `detonate` is typed over that crate's own private `shim::*` types, so it
//! cannot be called with this crate's `World`. `rosebed-entities` also has a
//! full explosion port over the real world and entity manager, but it depends
//! on `rosebed-entities-misc`, which depends on this crate, so it cannot be a
//! dependency here either. The Zig signature is also adapted: the
//! allocator is gone, and `rand` is not a separate parameter because Rust
//! cannot borrow `world_map` and `world_map.rand` mutably at the same time -
//! `detonate` temporarily takes `world_map.rand` out and puts it back.

use rosebed_core::math::{Vec3, util};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::assets;
use crate::shims::block::Block;
use crate::shims::level::{Entities, Player};
use crate::shims::world::World;
use crate::tnt;

pub const SHELL_RESOLUTION: usize = 16;
pub const RAY_STEP: f32 = 0.3;
pub const RAY_FALLOFF: f32 = 12.0 / 16.0;
pub const STRENGTH_SPREAD_LOW: f32 = 0.7;
pub const STRENGTH_SPREAD_HIGH: f32 = 0.6;
pub const FIRE_CHANCE: i32 = 3;
pub const BLAST_VOLUME: f32 = 4.0;
pub const BLAST_PITCH_SPREAD: f32 = 0.2;
pub const BLAST_PITCH_SCALE: f32 = 0.7;

pub fn blast_pitch(rand: &mut JavaRandom) -> f32 {
    (1.0 + (rand.next_float() - rand.next_float()) * BLAST_PITCH_SPREAD) * BLAST_PITCH_SCALE
}

pub fn detonate(
    _entities: &mut Entities,
    world_map: &mut World,
    _roster: &[*mut Player],
    at: Vec3,
    size: f32,
    flaming: bool,
) {
    // `world_map.rand` is borrowed out so the ray-cast can read the world and
    // draw random numbers at the same time; it is restored before returning.
    let mut rand = std::mem::replace(&mut world_map.rand, JavaRandom::new(0));

    let mut destroyed: Vec<BlockPos> = Vec::new();
    carve_blocks(world_map, at, size, &mut rand, &mut destroyed);
    if flaming {
        light_fires(world_map, &destroyed, &mut rand);
    }
    world_map.play_sound_effect(
        at,
        assets::sounds::random::explode,
        BLAST_VOLUME,
        blast_pitch(&mut rand),
    );
    scatter_rubble(world_map, &destroyed, &mut rand);

    world_map.rand = rand;
}

fn carve_blocks(
    world_map: &World,
    at: Vec3,
    size: f32,
    rand: &mut JavaRandom,
    destroyed: &mut Vec<BlockPos>,
) {
    let mut seen: std::collections::HashSet<BlockPos> = std::collections::HashSet::new();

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

fn scatter_rubble(world_map: &mut World, destroyed: &[BlockPos], rand: &mut JavaRandom) {
    let mut index = destroyed.len();
    while index > 0 {
        index -= 1;
        let cell = destroyed[index];
        let id = world_map.get_block(cell);

        if id == Block::air {
            continue;
        }

        if id == Block::tnt {
            world_map.set_block_with_notify(cell, Block::air);
            tnt::prime_by_explosion(world_map, cell, rand);
            continue;
        }

        // PORT-STUB: item drops (`id.drop`), the dropped-item list, particles
        // and sign removal are not ported: this World has no dropped-item,
        // particle or sign container, and the hubs that would consume them
        // (`rosebed-level`, `rosebed-entities`) depend on this crate, so they
        // cannot be wired in here (see the module docs).
        world_map.set_block_with_notify(cell, Block::air);
    }
}
