//! PORT-STUB: minimal local stand-in for `src/game/Player.zig`, covering the
//! name storage and the damage entry points the wolf/monster shims call.

use crate::shim::animal::{EntityId, no_id};
use crate::shim::world::World;
use rosebed_core::math::{Aabb, Vec3};

pub const max_name: usize = 16;

#[derive(Clone, Copy, Debug, Default)]
pub struct Name {
    bytes: [u8; max_name],
    len: usize,
}

impl Name {
    pub fn set(&mut self, value: impl AsRef<[u8]>) {
        let value = value.as_ref();
        self.len = value.len().min(self.bytes.len());
        self.bytes[..self.len].copy_from_slice(&value[..self.len]);
    }

    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    pub fn eql(&self, other: &[u8]) -> bool {
        self.text() == other
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerBase {
    pub id: EntityId,
    pub position: Vec3,
}

impl PlayerBase {
    pub fn at(id: EntityId, position: Vec3) -> PlayerBase {
        PlayerBase { id, position }
    }

    pub fn bounding_box(&self) -> Aabb {
        let half = 0.3;
        Aabb::new(
            self.position.x - half,
            self.position.y,
            self.position.z - half,
            self.position.x + half,
            self.position.y + 1.8,
            self.position.z + half,
        )
    }
}

pub struct Player {
    pub base: PlayerBase,
    pub health: i32,
}

impl Player {
    pub fn new(id: EntityId, position: Vec3) -> Player {
        Player { base: PlayerBase::at(id, position), health: 20 }
    }

    pub fn absorbs_hit(&self, amount: i32) -> bool {
        if self.health <= 0 || amount == 0 {
            return true;
        }
        false
    }

    pub fn hurt_from(&mut self, _world_map: &World, amount: i32, _source: Vec3) {
        if self.health <= 0 || amount == 0 {
            return;
        }
        self.health -= amount;
    }

    pub fn hurt_by_hostile(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Vec3>,
    ) {
        match source {
            Some(at) => self.hurt_from(world_map, world_map.difficulty.scale_hostile_damage(amount), at),
            None => self.hurt_from(
                world_map,
                world_map.difficulty.scale_hostile_damage(amount),
                Vec3::ZERO,
            ),
        }
    }

    pub const no_id: EntityId = no_id;
}
