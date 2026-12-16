// The achievement ids are the real `rosebed-achievements` port.
pub use rosebed_achievements::achievements::Id;

// PORT-STUB: `std.EnumSet(achievements.Id)` has no equivalent in the
// `rosebed-achievements` port (it only exports `Id` and its tree data), so the
// player keeps this fixed bit-set adapter for the earned set it moves in and
// out. It carries no achievement data of its own.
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
