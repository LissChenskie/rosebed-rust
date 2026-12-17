//! Adapter over the real `rosebed-monster` port of `src/game/entity/Monster.zig`.
//!
//! `rosebed-monster` is the real port and operates on the real
//! `rosebed-animal::animal::Animal` and `rosebed-world::World` this crate uses,
//! so its `Monster` and AI methods are re-exported as-is. Only the attack
//! delivery is bridged here: the Zig original resolves the attacker through
//! `Entities.quarryOf` and alerts the wolf pack through `Wolf.defendOwner`,
//! which live in this crate's entity-list shim, not in `rosebed-monster`'s
//! self-contained `Tick`/`Entities` stubs.

use crate::shim::animal::{Animal, Attacker};
use crate::shim::mob;

pub use rosebed_monster::monster::{
    ATTACK_COOLDOWN as attack_cooldown, ATTACK_REACH as attack_reach,
    BLOCK_SPAWN_ROLL as block_spawn_roll, BRIGHT_LIGHT as bright_light, MAX_HEALTH as max_health,
    Monster, SIGHT_RANGE as sight_range, SKY_SPAWN_ROLL as sky_spawn_roll,
};

/// `Monster{ .attack_strength = n }`: the port keeps the struct fields public,
/// so this is the same default-plus-strength construction.
pub fn with_attack_strength(attack_strength: i32) -> Monster {
    Monster { attack_strength, ..Monster::default() }
}

/// `Monster.deliverAttack` over this crate's entity list.
///
/// `rosebed-monster`'s own `deliver_attack` takes its reduced `Tick`/`Entities`
/// adapter, whose quarry lookup and wolf defence are no-ops; the real
/// `Wolf.defendOwner` lives in [`crate::wolf`], so the Zig body is kept here
/// with the real entity list.
pub fn deliver_attack(monster: &mut Monster, animal: &mut Animal, context: mob::Tick<'_>) {
    if !monster.pending_attack {
        return;
    }
    monster.pending_attack = false;

    let Some(target) = monster.target else { return };
    let Some(player) = context.player_by_id(target) else { return };
    let player = unsafe { &mut *player };
    if player.health <= 0 {
        return;
    }
    if context.world_map.difficulty.scale_hostile_damage(monster.attack_strength) != 0 {
        let entities = unsafe { &mut *context.entities };
        if let Some(from) = entities.quarry_of(Some(Attacker {
            position: animal.base.position,
            mob: animal.base.id,
            ..Attacker::default()
        })) {
            crate::wolf::defend_owner(entities, player, from, context.world_map.pvp);
        }
    }
    player.hurt_by_hostile(
        context.world_map,
        monster.attack_strength,
        Some(animal.base.position),
    );
}
