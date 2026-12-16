//! PORT-STUB: minimal stand-in for `src/game/stats.zig`.
//!
//! Only the achievement tally the achievements screen reads is modelled:
//! `hasAchievement` and `canUnlock`. The block/item statistics are not.

use std::collections::HashMap;

use super::achievements::Id;

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub counts: HashMap<Id, i32>,
}

impl Stats {
    pub fn get(&self, id: Id) -> i32 {
        self.counts.get(&id).copied().unwrap_or(0)
    }

    pub fn has_achievement(&self, id: Id) -> bool {
        self.get(id) > 0
    }

    pub fn can_unlock(&self, id: Id) -> bool {
        let Some(parent) = id.def().parent else {
            return true;
        };
        self.has_achievement(parent)
    }

    pub fn add(&mut self, id: Id, amount: i32) {
        if amount == 0 {
            return;
        }
        let entry = self.counts.entry(id).or_insert(0);
        *entry = entry.saturating_add(amount);
    }
}
