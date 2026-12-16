// PORT-STUB: subset of `src/game/stats.zig`, covering the counters
// `interact.zig` records item uses and depletions into.

use std::collections::HashMap;

use crate::shim::world::{Block, Id};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Used(Id),
    Depleted(Id),
}

#[derive(Default, Debug)]
pub struct Stats {
    pub counts: HashMap<Key, i32>,
    pub dirty: bool,
}

impl Stats {
    pub fn get(&self, stat: Key) -> i32 {
        self.counts.get(&stat).copied().unwrap_or(0)
    }

    pub fn add(&mut self, stat: Key, amount: i32) {
        if amount == 0 {
            return;
        }
        let entry = self.counts.entry(stat).or_insert(0);
        *entry = entry.saturating_add(amount);
        self.dirty = true;
    }

    pub fn r#use(&mut self, id: Id) {
        self.add(Key::Used(canonical(id)), 1);
    }

    pub fn deplete(&mut self, id: Id) {
        self.add(Key::Depleted(canonical(id)), 1);
    }
}

pub fn canonical(id: Id) -> Id {
    match id {
        Id::Item(_) => id,
        Id::Block(block) => Id::Block(match block {
            Block(2) => Block(3),   // grass -> dirt
            Block(40) => Block(39), // mushroom_red -> mushroom_brown
            Block(91) => Block(86), // jack_o_lantern -> pumpkin
            other => other,
        }),
    }
}
