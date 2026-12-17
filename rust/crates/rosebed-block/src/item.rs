//! PORT-STUB (kept): stands in for `src/world/item.zig`.
//!
//! `block.zig` and `item.zig` are mutually recursive in the Zig tree. A Rust
//! workspace cannot have two crates depend on each other, so one direction
//! stays a shim: `rosebed-item` holds the real item port (and can use the real
//! `Block` from this crate), while this module keeps only the handful of item
//! ids and methods `block.zig` itself needs (the drops, the shears, the
//! pickaxes used by tests, plus `displayName`, `maxDamage`, `maxStackSize`,
//! `def`, `isVanilla`, `fromKey`, `canHarvestBlock` and `strVsBlock`).
//! Depending on `rosebed-item` from here would close the cycle.
//!
//! The tool hierarchy (`ToolMaterial`/`ToolKind`/`Tool`) is ported faithfully
//! because `canHarvestBlock`/`strVsBlock` depend on it. The full `enum(u16)`
//! item space with its `_` fallback, its 2048-entry `defs` registry, armor,
//! food, buckets and records lives in `rosebed-item::item`; only the subset
//! above is repeated here.

#![allow(non_upper_case_globals)]

use crate::block::Block;

/// `item.dye_meta_lapis` from `item.zig`.
pub const dye_meta_lapis: u16 = 4;

/// Stub of `Item`: a numeric item id. Only the items `block.zig` names are
/// given constants; every other id is still representable.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Item(u16);

macro_rules! item_ids {
    ($($name:ident = $id:expr),* $(,)?) => {
        impl Item {
            $(
                #[allow(non_upper_case_globals)]
                pub const $name: Item = Item($id);
            )*
        }

        const NAMED_ITEMS: &[(u16, &str)] = &[$(($id, stringify!($name))),*];
    };
}

// The items `block.zig` refers to, with the ids `item.zig` gives them.
item_ids! {
    pickaxe_iron = 257,
    axe_iron = 258,
    coal = 263,
    diamond = 264,
    pickaxe_wood = 270,
    pickaxe_stone = 274,
    pickaxe_diamond = 278,
    string = 287,
    seeds = 295,
    wheat = 296,
    flint = 318,
    sign = 323,
    door_wood = 324,
    door_iron = 330,
    redstone = 331,
    snowball = 332,
    clay_ball = 337,
    reed = 338,
    glowstone_dust = 348,
    dye = 351,
    bed = 355,
    repeater = 356,
    shears = 359,
}

/// Minimal stand-in for `item.Def`: only the key is used by `block.zig`
/// (`Id.key`).
#[derive(Clone, Copy, Debug)]
pub struct ItemDef {
    pub key: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolMaterial {
    Wood,
    Stone,
    Iron,
    Diamond,
    Gold,
}

impl ToolMaterial {
    pub fn harvest_level(self) -> u8 {
        match self {
            ToolMaterial::Wood | ToolMaterial::Gold => 0,
            ToolMaterial::Stone => 1,
            ToolMaterial::Iron => 2,
            ToolMaterial::Diamond => 3,
        }
    }

    pub fn max_uses(self) -> u16 {
        match self {
            ToolMaterial::Wood => 59,
            ToolMaterial::Stone => 131,
            ToolMaterial::Iron => 250,
            ToolMaterial::Diamond => 1561,
            ToolMaterial::Gold => 32,
        }
    }

    pub fn efficiency(self) -> f32 {
        match self {
            ToolMaterial::Wood => 2.0,
            ToolMaterial::Stone => 4.0,
            ToolMaterial::Iron => 6.0,
            ToolMaterial::Diamond => 8.0,
            ToolMaterial::Gold => 12.0,
        }
    }

    pub fn damage_vs_entity(self) -> i32 {
        match self {
            ToolMaterial::Wood | ToolMaterial::Gold => 0,
            ToolMaterial::Stone => 1,
            ToolMaterial::Iron => 2,
            ToolMaterial::Diamond => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    Sword,
    Shovel,
    Pickaxe,
    Axe,
    Hoe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tool {
    pub kind: ToolKind,
    pub material: ToolMaterial,
}

impl Tool {
    /// Ported in full from `item.zig`; it only depends on `Block`.
    fn is_effective_against(self, target: Block) -> bool {
        match self.kind {
            ToolKind::Pickaxe => matches!(
                target,
                Block::cobblestone
                    | Block::stone
                    | Block::sandstone
                    | Block::cobblestone_mossy
                    | Block::ore_iron
                    | Block::block_iron
                    | Block::ore_coal
                    | Block::block_gold
                    | Block::ore_gold
                    | Block::ore_diamond
                    | Block::block_diamond
                    | Block::ice
                    | Block::netherrack
                    | Block::ore_lapis
                    | Block::block_lapis
            ),
            ToolKind::Axe => {
                matches!(target, Block::planks | Block::bookshelf | Block::log | Block::chest)
            }
            ToolKind::Shovel => matches!(
                target,
                Block::grass
                    | Block::dirt
                    | Block::sand
                    | Block::gravel
                    | Block::snow_layer
                    | Block::snow_block
                    | Block::clay
            ),
            ToolKind::Sword | ToolKind::Hoe => false,
        }
    }

    pub fn str_vs_block(self, target: Block) -> f32 {
        match self.kind {
            ToolKind::Sword => 1.5,
            ToolKind::Hoe => 1.0,
            _ => {
                if self.is_effective_against(target) {
                    self.material.efficiency()
                } else {
                    1.0
                }
            }
        }
    }

    /// Ported in full from `item.zig`; it only depends on `Block`.
    pub fn can_harvest_block(self, target: Block) -> bool {
        let level = self.material.harvest_level();
        match self.kind {
            ToolKind::Pickaxe => match target {
                Block::obsidian => level == 3,
                Block::block_diamond
                | Block::ore_diamond
                | Block::block_gold
                | Block::ore_gold
                | Block::ore_redstone
                | Block::ore_redstone_glowing => level >= 2,
                Block::block_iron | Block::ore_iron | Block::block_lapis | Block::ore_lapis => {
                    level >= 1
                }
                _ => matches!(target.material(), crate::block::Material::Rock | crate::block::Material::Iron),
            },
            ToolKind::Shovel => target == Block::snow_layer || target == Block::snow_block,
            _ => false,
        }
    }

    pub fn block_destroyed_cost(self) -> u16 {
        match self.kind {
            ToolKind::Sword => 2,
            ToolKind::Hoe => 0,
            _ => 1,
        }
    }
}

impl Item {
    pub const fn numeric(self) -> u16 {
        self.0
    }

    pub const fn from_numeric(raw: u16) -> Item {
        Item(raw)
    }

    pub fn def(self) -> ItemDef {
        for &(id, key) in NAMED_ITEMS {
            if id == self.0 {
                return ItemDef { key };
            }
        }
        ItemDef { key: "" }
    }

    pub fn is_vanilla(self) -> bool {
        !self.def().key.is_empty()
    }

    pub fn from_key(key: &str) -> Option<Item> {
        if key.is_empty() {
            return None;
        }
        for &(id, name) in NAMED_ITEMS {
            if name == key {
                return Some(Item(id));
            }
        }
        None
    }

    pub fn tool(self) -> Option<Tool> {
        let pickaxe = |material| Tool { kind: ToolKind::Pickaxe, material };
        Some(match self {
            Item::pickaxe_wood => pickaxe(ToolMaterial::Wood),
            Item::pickaxe_stone => pickaxe(ToolMaterial::Stone),
            Item::pickaxe_iron => pickaxe(ToolMaterial::Iron),
            Item::pickaxe_diamond => pickaxe(ToolMaterial::Diamond),
            Item::axe_iron => Tool { kind: ToolKind::Axe, material: ToolMaterial::Iron },
            _ => return None,
        })
    }

    pub fn max_damage(self) -> u16 {
        if self == Item::shears {
            return 238;
        }
        if let Some(tool) = self.tool() {
            return tool.material.max_uses();
        }
        0
    }

    pub fn max_stack_size(self) -> u8 {
        match self {
            Item::door_wood | Item::door_iron | Item::bed | Item::sign => 1,
            Item::snowball => 16,
            _ => {
                if self.max_damage() > 0 {
                    1
                } else {
                    64
                }
            }
        }
    }

    pub fn str_vs_block(self, target: Block) -> f32 {
        if self == Item::shears {
            return match target {
                Block::leaves | Block::web => 15.0,
                Block::wool => 5.0,
                _ => 1.0,
            };
        }
        match self.tool() {
            Some(tool) => tool.str_vs_block(target),
            None => 1.0,
        }
    }

    pub fn can_harvest_block(self, target: Block) -> bool {
        if self == Item::shears {
            return target == Block::web;
        }
        match self.tool() {
            Some(tool) => tool.can_harvest_block(target),
            None => false,
        }
    }

    pub fn block_destroyed_cost(self, target: Block) -> u16 {
        if self == Item::shears {
            // `item.zig`: shears only wear on leaves and cobwebs.
            return if target == Block::leaves || target == Block::web { 1 } else { 0 };
        }
        match self.tool() {
            Some(tool) => tool.block_destroyed_cost(),
            None => 0,
        }
    }

    pub fn display_name(self, _metadata: u16) -> &'static str {
        match self {
            Item::pickaxe_iron => "Iron Pickaxe",
            Item::axe_iron => "Iron Axe",
            Item::coal => "Coal",
            Item::diamond => "Diamond",
            Item::pickaxe_wood => "Wooden Pickaxe",
            Item::pickaxe_stone => "Stone Pickaxe",
            Item::pickaxe_diamond => "Diamond Pickaxe",
            Item::string => "String",
            Item::seeds => "Seeds",
            Item::wheat => "Wheat",
            Item::flint => "Flint",
            Item::sign => "Sign",
            Item::door_wood => "Wooden Door",
            Item::door_iron => "Iron Door",
            Item::redstone => "Redstone",
            Item::snowball => "Snowball",
            Item::clay_ball => "Clay",
            Item::reed => "Sugar Cane",
            Item::glowstone_dust => "Glowstone Dust",
            Item::dye => "Dye",
            Item::bed => "Bed",
            Item::repeater => "Redstone Repeater",
            Item::shears => "Shears",
            _ => self.def().key,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shears_only_wear_on_leaves_and_cobwebs() {
        assert_eq!(1, Item::shears.block_destroyed_cost(Block::leaves));
        assert_eq!(1, Item::shears.block_destroyed_cost(Block::web));
        assert_eq!(0, Item::shears.block_destroyed_cost(Block::stone));
        assert_eq!(1, Item::pickaxe_iron.block_destroyed_cost(Block::stone));
    }

    #[test]
    fn the_ported_subset_matches_item_zig() {
        assert_eq!("Iron Pickaxe", Item::pickaxe_iron.display_name(0));
        assert_eq!(250, Item::pickaxe_iron.max_damage());
        assert_eq!(16, Item::snowball.max_stack_size());
        assert!(Item::pickaxe_diamond.can_harvest_block(Block::obsidian));
        assert!(!Item::pickaxe_iron.can_harvest_block(Block::obsidian));
    }
}
