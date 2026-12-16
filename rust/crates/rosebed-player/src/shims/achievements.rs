// PORT-STUB: minimal stand-in for `src/game/achievements.zig`.
//!
//! Player.zig only stores an `std.EnumSet(achievements.Id)` and moves it in
//! and out, so the id list and a small fixed bit set are all that is kept.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Id {
    OpenInventory,
    MineWood,
    BuildWorkBench,
    BuildPickaxe,
    BuildFurnace,
    AcquireIron,
    BuildHoe,
    MakeBread,
    BakeCake,
    BuildBetterPickaxe,
    CookFish,
    OnARail,
    BuildSword,
    KillEnemy,
    KillCow,
    FlyPig,
}

/// Rust stand-in for `std.EnumSet(achievements.Id)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AchievementSet(u16);

impl AchievementSet {
    pub const EMPTY: AchievementSet = AchievementSet(0);

    pub fn empty() -> AchievementSet {
        AchievementSet::EMPTY
    }

    pub fn insert(&mut self, id: Id) {
        self.0 |= 1 << id as u16;
    }

    pub fn contains(self, id: Id) -> bool {
        self.0 & (1 << id as u16) != 0
    }
}
