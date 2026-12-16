//! Port of `src/game/achievements.zig`: the Beta 1.7.3 achievement tree,
//! their stat ids and the text helpers the HUD and inventory screen use.

// PORT-STUB: `world` re-exports `Id`, `Block` and `Item` from
// `src/world/block.zig` and `src/world/item.zig` (via `src/world/root.zig`),
// which are being ported in parallel. This module extracts exactly the pieces
// achievements.zig touches, keeping the real Zig discriminants.
pub mod world {
    /// `block.Id`: a block or item id.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    /// The `Block` variants achievements.zig names.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Block {
        Log = 17,
        Workbench = 58,
        Furnace = 61,
        BurningFurnace = 62,
        Rail = 66,
    }

    /// The `Item` variants achievements.zig names.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u16)]
    pub enum Item {
        PickaxeIron = 257,
        IngotIron = 265,
        SwordWood = 268,
        PickaxeWood = 270,
        PickaxeStone = 274,
        HoeWood = 290,
        Bread = 297,
        Saddle = 329,
        Leather = 334,
        Book = 340,
        FishCooked = 350,
        Bone = 352,
        Cake = 354,
    }
}

/// `achievements.Id`: every achievement, in `AchievementList` order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Id {
    OpenInventory = 0,
    MineWood = 1,
    BuildWorkBench = 2,
    BuildPickaxe = 3,
    BuildFurnace = 4,
    AcquireIron = 5,
    BuildHoe = 6,
    MakeBread = 7,
    BakeCake = 8,
    BuildBetterPickaxe = 9,
    CookFish = 10,
    OnARail = 11,
    BuildSword = 12,
    KillEnemy = 13,
    KillCow = 14,
    FlyPig = 15,
}

impl Id {
    /// `std.enums.values(Id)`: every achievement in declaration order.
    pub const ALL: [Id; 16] = [
        Id::OpenInventory,
        Id::MineWood,
        Id::BuildWorkBench,
        Id::BuildPickaxe,
        Id::BuildFurnace,
        Id::AcquireIron,
        Id::BuildHoe,
        Id::MakeBread,
        Id::BakeCake,
        Id::BuildBetterPickaxe,
        Id::CookFish,
        Id::OnARail,
        Id::BuildSword,
        Id::KillEnemy,
        Id::KillCow,
        Id::FlyPig,
    ];

    pub fn def(self) -> Def {
        TABLE[self as usize]
    }

    pub fn stat_id(self) -> u32 {
        STAT_BASE + self as u32
    }

    pub fn descends_from(self, ancestor: Id) -> bool {
        let mut current = self.def().parent;
        while let Some(parent) = current {
            if parent == ancestor {
                return true;
            }
            current = parent.def().parent;
        }
        false
    }
}

/// `achievements.Def`: one achievement's display data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Def {
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub column: i32,
    pub row: i32,
    pub icon: world::Id,
    pub parent: Option<Id>,
    pub special: bool,
}

pub const STAT_BASE: u32 = 5_242_880;

const fn block(id: world::Block) -> world::Id {
    world::Id::Block(id)
}

const fn item(id: world::Item) -> world::Id {
    world::Id::Item(id)
}

const TABLE: [Def; 16] = [
    Def {
        key: "openInventory",
        title: "Taking Inventory",
        description: "Press '%1$s' to open your inventory.",
        column: 0,
        row: 0,
        icon: item(world::Item::Book),
        parent: None,
        special: false,
    },
    Def {
        key: "mineWood",
        title: "Getting Wood",
        description: "Attack a tree until a block of wood pops out",
        column: 2,
        row: 1,
        icon: block(world::Block::Log),
        parent: Some(Id::OpenInventory),
        special: false,
    },
    Def {
        key: "buildWorkBench",
        title: "Benchmarking",
        description: "Craft a workbench with four blocks of planks",
        column: 4,
        row: -1,
        icon: block(world::Block::Workbench),
        parent: Some(Id::MineWood),
        special: false,
    },
    Def {
        key: "buildPickaxe",
        title: "Time to Mine!",
        description: "Use planks and sticks to make a pickaxe",
        column: 4,
        row: 2,
        icon: item(world::Item::PickaxeWood),
        parent: Some(Id::BuildWorkBench),
        special: false,
    },
    Def {
        key: "buildFurnace",
        title: "Hot Topic",
        description: "Construct a furnace out of eight stone blocks",
        column: 3,
        row: 4,
        icon: block(world::Block::BurningFurnace),
        parent: Some(Id::BuildPickaxe),
        special: false,
    },
    Def {
        key: "acquireIron",
        title: "Acquire Hardware",
        description: "Smelt an iron ingot",
        column: 1,
        row: 4,
        icon: item(world::Item::IngotIron),
        parent: Some(Id::BuildFurnace),
        special: false,
    },
    Def {
        key: "buildHoe",
        title: "Time to Farm!",
        description: "Use planks and sticks to make a hoe",
        column: 2,
        row: -3,
        icon: item(world::Item::HoeWood),
        parent: Some(Id::BuildWorkBench),
        special: false,
    },
    Def {
        key: "makeBread",
        title: "Bake Bread",
        description: "Turn wheat into bread",
        column: -1,
        row: -3,
        icon: item(world::Item::Bread),
        parent: Some(Id::BuildHoe),
        special: false,
    },
    Def {
        key: "bakeCake",
        title: "The Lie",
        description: "Wheat, sugar, milk and eggs!",
        column: 0,
        row: -5,
        icon: item(world::Item::Cake),
        parent: Some(Id::BuildHoe),
        special: false,
    },
    Def {
        key: "buildBetterPickaxe",
        title: "Getting an Upgrade",
        description: "Construct a better pickaxe",
        column: 6,
        row: 2,
        icon: item(world::Item::PickaxeStone),
        parent: Some(Id::BuildPickaxe),
        special: false,
    },
    Def {
        key: "cookFish",
        title: "Delicious Fish",
        description: "Catch and cook fish!",
        column: 2,
        row: 6,
        icon: item(world::Item::FishCooked),
        parent: Some(Id::BuildFurnace),
        special: false,
    },
    Def {
        key: "onARail",
        title: "On A Rail",
        description: "Travel by minecart at least 1 km from where you started ",
        column: 2,
        row: 3,
        icon: block(world::Block::Rail),
        parent: Some(Id::AcquireIron),
        special: true,
    },
    Def {
        key: "buildSword",
        title: "Time to Strike!",
        description: "Use planks and sticks to make a sword",
        column: 6,
        row: -1,
        icon: item(world::Item::SwordWood),
        parent: Some(Id::BuildWorkBench),
        special: false,
    },
    Def {
        key: "killEnemy",
        title: "Monster Hunter",
        description: "Attack and destroy a monster",
        column: 8,
        row: -1,
        icon: item(world::Item::Bone),
        parent: Some(Id::BuildSword),
        special: false,
    },
    Def {
        key: "killCow",
        title: "Cow Tipper",
        description: "Harvest some leather",
        column: 7,
        row: -3,
        icon: item(world::Item::Leather),
        parent: Some(Id::BuildSword),
        special: false,
    },
    Def {
        key: "flyPig",
        title: "When Pigs Fly",
        description: "Fly a pig off a cliff",
        column: 8,
        row: -4,
        icon: item(world::Item::Saddle),
        parent: Some(Id::KillCow),
        special: true,
    },
];

pub fn for_crafted(id: world::Id) -> Option<Id> {
    match id {
        world::Id::Block(value) => match value {
            world::Block::Workbench => Some(Id::BuildWorkBench),
            world::Block::Furnace => Some(Id::BuildFurnace),
            _ => None,
        },
        world::Id::Item(value) => match value {
            world::Item::PickaxeWood => Some(Id::BuildPickaxe),
            world::Item::HoeWood => Some(Id::BuildHoe),
            world::Item::Bread => Some(Id::MakeBread),
            world::Item::Cake => Some(Id::BakeCake),
            world::Item::PickaxeStone => Some(Id::BuildBetterPickaxe),
            world::Item::SwordWood => Some(Id::BuildSword),
            _ => None,
        },
    }
}

pub fn for_smelted(id: world::Id) -> Option<Id> {
    let smelted = match id {
        world::Id::Block(_) => return None,
        world::Id::Item(value) => value,
    };
    match smelted {
        world::Item::IngotIron => Some(Id::AcquireIron),
        world::Item::FishCooked => Some(Id::CookFish),
        _ => None,
    }
}

pub const KEY_PLACEHOLDER: &str = "%1$s";

pub fn describe<'a>(buffer: &'a mut [u8], id: Id, inventory_key: &str) -> &'a str {
    use std::io::Write as _;

    let raw = id.def().description;
    let Some(at) = raw.find(KEY_PLACEHOLDER) else {
        return raw;
    };
    let written = {
        let mut cursor = std::io::Cursor::new(&mut *buffer);
        if write!(
            cursor,
            "{}{}{}",
            &raw[..at],
            inventory_key,
            &raw[at + KEY_PLACEHOLDER.len()..],
        )
        .is_err()
        {
            return raw;
        }
        cursor.position() as usize
    };
    std::str::from_utf8(&buffer[..written]).unwrap_or(raw)
}

pub const GET_BANNER: &str = "Achievement get!";
pub const TAKEN_BANNER: &str = "Taken!";

pub fn requires_text<'a>(buffer: &'a mut [u8], parent: Id) -> &'a str {
    use std::io::Write as _;

    let written = {
        let mut cursor = std::io::Cursor::new(&mut *buffer);
        if write!(cursor, "Requires '{}'", parent.def().title).is_err() {
            return "";
        }
        cursor.position() as usize
    };
    std::str::from_utf8(&buffer[..written]).unwrap_or("")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub min_column: i32,
    pub min_row: i32,
    pub max_column: i32,
    pub max_row: i32,
}

pub const BOUNDS: Bounds = {
    let mut found = Bounds {
        min_column: 0,
        min_row: 0,
        max_column: 0,
        max_row: 0,
    };
    let mut index = 0;
    while index < TABLE.len() {
        let entry = TABLE[index];
        if entry.column < found.min_column {
            found.min_column = entry.column;
        }
        if entry.row < found.min_row {
            found.min_row = entry.row;
        }
        if entry.column > found.max_column {
            found.max_column = entry.column;
        }
        if entry.row > found.max_row {
            found.max_row = entry.row;
        }
        index += 1;
    }
    found
};

pub fn from_stat_id(id: u32) -> Option<Id> {
    if id < STAT_BASE {
        return None;
    }
    let offset = id - STAT_BASE;
    if offset as usize >= TABLE.len() {
        return None;
    }
    Some(Id::ALL[offset as usize])
}

pub fn find(key: &str) -> Option<Id> {
    TABLE
        .iter()
        .position(|entry| entry.key == key)
        .map(|index| Id::ALL[index])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang_value(key: &str) -> Option<&'static str> {
        // The Zig test reads `assets.lang.stats_US_lang.bytes`, which is the
        // real b1.7.3 `lang/stats_US.lang` extracted from the client jar by
        // tools/fetch_assets.zig. `src/assets` is gitignored, so the same file
        // is vendored under `lang/` next to this module.
        let lang = include_str!("lang/stats_US.lang");
        for line in lang.split(|c| c == '\r' || c == '\n').filter(|l| !l.is_empty()) {
            let Some(split) = line.find('=') else {
                continue;
            };
            if &line[..split] == key {
                return Some(&line[split + 1..]);
            }
        }
        None
    }

    #[test]
    fn every_achievements_title_and_description_come_from_the_real_stats_us_lang_keys() {
        for id in Id::ALL {
            let entry = id.def();
            let title_key = format!("achievement.{}", entry.key);
            assert_eq!(lang_value(&title_key).unwrap(), entry.title);
        }

        for id in Id::ALL {
            let entry = id.def();
            let desc_key = format!("achievement.{}.desc", entry.key);
            assert_eq!(lang_value(&desc_key).unwrap(), entry.description);
        }

        assert_eq!(lang_value("achievement.get").unwrap(), GET_BANNER);
        assert_eq!(lang_value("achievement.taken").unwrap(), TAKEN_BANNER);
    }

    #[test]
    fn the_inventory_hint_fills_the_key_placeholder_the_way_stat_string_format_key_inv_does() {
        let mut buffer = [0u8; 64];
        let text = describe(&mut buffer, Id::OpenInventory, "E");
        assert_eq!("Press 'E' to open your inventory.", text);
        let text = describe(&mut buffer, Id::MineWood, "E");
        assert_eq!("Attack a tree until a block of wood pops out", text);
    }

    #[test]
    fn achievement_stat_ids_run_from_achievement_lists_base_in_declaration_order() {
        assert_eq!(5_242_880, Id::OpenInventory.stat_id());
        assert_eq!(5_242_880 + 11, Id::OnARail.stat_id());
        assert_eq!(5_242_880 + 15, Id::FlyPig.stat_id());

        for id in Id::ALL {
            assert_eq!(id, from_stat_id(id.stat_id()).unwrap());
        }
        assert_eq!(None, from_stat_id(STAT_BASE + 16));
        assert_eq!(None, from_stat_id(2000));
    }

    #[test]
    fn the_tree_hangs_off_taking_inventory_the_way_achievement_list_builds_it() {
        assert_eq!(None, Id::OpenInventory.def().parent);

        for id in Id::ALL {
            if id == Id::OpenInventory {
                continue;
            }
            let mut walk = id;
            let mut steps: usize = 0;
            while let Some(parent) = walk.def().parent {
                assert!(steps < TABLE.len());
                steps += 1;
                walk = parent;
            }
            assert_eq!(Id::OpenInventory, walk);
        }
    }

    #[test]
    fn the_crafting_bench_hands_out_the_achievements_slot_crafting_checks_for() {
        assert_eq!(
            Some(Id::BuildWorkBench),
            for_crafted(block(world::Block::Workbench))
        );
        assert_eq!(
            Some(Id::BuildFurnace),
            for_crafted(block(world::Block::Furnace))
        );
        assert_eq!(
            Some(Id::BuildPickaxe),
            for_crafted(item(world::Item::PickaxeWood))
        );
        assert_eq!(
            Some(Id::BuildHoe),
            for_crafted(item(world::Item::HoeWood))
        );
        assert_eq!(Some(Id::MakeBread), for_crafted(item(world::Item::Bread)));
        assert_eq!(Some(Id::BakeCake), for_crafted(item(world::Item::Cake)));
        assert_eq!(
            Some(Id::BuildBetterPickaxe),
            for_crafted(item(world::Item::PickaxeStone))
        );
        assert_eq!(
            Some(Id::BuildSword),
            for_crafted(item(world::Item::SwordWood))
        );

        assert_eq!(
            None,
            for_crafted(block(world::Block::BurningFurnace))
        );
        assert_eq!(None, for_crafted(item(world::Item::PickaxeIron)));
        assert_eq!(None, for_crafted(item(world::Item::IngotIron)));
    }
}
