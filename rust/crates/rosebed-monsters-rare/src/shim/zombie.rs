//! PORT-STUB: minimal local stand-in for `src/game/entity/Zombie.zig`.
//!
//! `rosebed-monsters` is a real port, but its `Zombie::burn_in_daylight` takes
//! `rosebed-monsters`' local `shims::animal::Animal` - a reduced adapter over
//! its own mob/entity surface - not the real `rosebed_animal::animal::Animal`
//! this crate runs on.
//!
//! Only the shared dimensions and `burnInDaylight` are extracted, because
//! `PigZombie` reuses them.

use crate::shim::animal::Animal;
use crate::shim::monster::{self, Monster};
use crate::shim::world::{JavaRandom, World};
use rosebed_core::math::util;

pub const max_health: i32 = monster::max_health;
pub const width: f64 = 0.6;
pub const height: f64 = 1.8;
pub const move_speed: f32 = 0.5;
pub const attack_strength: i32 = 5;
pub const daylight_fire_ticks: i32 = 300;

pub fn burn_in_daylight(animal: &mut Animal, world_map: &World, rand: &mut JavaRandom) {
    if !world_map.is_daytime() {
        return;
    }

    let brightness = Monster::brightness_of(world_map, animal);
    if brightness <= monster::bright_light {
        return;
    }

    let at = animal.base.position;
    if !world_map.can_block_see_the_sky(rosebed_core::world::block_pos::BlockPos::new(
        util::floor_double(at.x),
        util::floor_double(at.y),
        util::floor_double(at.z),
    )) {
        return;
    }

    if rand.next_float() * 30.0 >= (brightness - 0.4) * 2.0 {
        return;
    }
    animal.fire = daylight_fire_ticks;
}
