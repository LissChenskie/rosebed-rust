//! The real `game` and `world` ports the three renderers reach.
//!
//! `Inventory`/`Stack`/`Id` are `rosebed-inventory`'s port of
//! `src/game/Inventory.zig` over the real `rosebed-block`/`rosebed-item`
//! registries, `Player` is `rosebed-player`'s port of `src/game/Player.zig`
//! and `achievements` is `rosebed-achievements`' port of
//! `src/game/achievements.zig`. The module only re-exports them under the
//! names the renderers use, so nothing here is a stand-in.

pub use rosebed_achievements::achievements;
pub use rosebed_inventory::inventory::{hotbar_size, Id, Inventory, Stack};
pub use rosebed_player::player::Player;
