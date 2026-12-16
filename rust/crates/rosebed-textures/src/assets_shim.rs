//! PORT-STUB: stands in for the generated `assets` module (`src/assets/root.zig`,
//! produced by `tools/fetch_assets.zig`) that `src/render/Textures.zig` imports.
//!
//! Only the asset names `Textures.zig` reads are declared, with the same
//! `path`/`bytes` shape the generator emits. The asset pipeline is not ported,
//! so every `bytes` slice is empty; the paths are the ones the original reads.

#![allow(non_upper_case_globals)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asset {
    pub path: &'static str,
    pub bytes: &'static [u8],
}

const fn asset(path: &'static str) -> Asset {
    Asset { path, bytes: &[] }
}

pub const terrain_png: Asset = asset("terrain.png");
pub const particles_png: Asset = asset("particles.png");

pub mod gui {
    use super::{Asset, asset};

    pub const gui_png: Asset = asset("gui/gui.png");
    pub const icons_png: Asset = asset("gui/icons.png");
    pub const items_png: Asset = asset("gui/items.png");
    pub const inventory_png: Asset = asset("gui/inventory.png");
    pub const crafting_png: Asset = asset("gui/crafting.png");
    pub const furnace_png: Asset = asset("gui/furnace.png");
    pub const container_png: Asset = asset("gui/container.png");
    pub const trap_png: Asset = asset("gui/trap.png");
    pub const slot_png: Asset = asset("gui/slot.png");
    pub const background_png: Asset = asset("gui/background.png");
}

pub mod title {
    use super::{Asset, asset};

    pub const mclogo_png: Asset = asset("title/mclogo.png");
    pub const mojang_png: Asset = asset("title/mojang.png");
}

pub mod art {
    use super::{Asset, asset};

    pub const kz_png: Asset = asset("art/kz.png");
}

pub mod achievement {
    use super::{Asset, asset};

    pub const bg_png: Asset = asset("achievement/bg.png");
}

pub mod item {
    use super::{Asset, asset};

    pub const arrows_png: Asset = asset("item/arrows.png");
    pub const boat_png: Asset = asset("item/boat.png");
    pub const cart_png: Asset = asset("item/cart.png");
    pub const sign_png: Asset = asset("item/sign.png");
}

pub mod mob {
    use super::{Asset, asset};

    pub const pig_png: Asset = asset("mob/pig.png");
    pub const saddle_png: Asset = asset("mob/saddle.png");
    pub const sheep_png: Asset = asset("mob/sheep.png");
    pub const sheep_fur_png: Asset = asset("mob/sheep_fur.png");
    pub const cow_png: Asset = asset("mob/cow.png");
    pub const chicken_png: Asset = asset("mob/chicken.png");
    pub const slime_png: Asset = asset("mob/slime.png");
    pub const squid_png: Asset = asset("mob/squid.png");
    pub const ghast_png: Asset = asset("mob/ghast.png");
    pub const ghast_fire_png: Asset = asset("mob/ghast_fire.png");
    pub const wolf_png: Asset = asset("mob/wolf.png");
    pub const wolf_tame_png: Asset = asset("mob/wolf_tame.png");
    pub const wolf_angry_png: Asset = asset("mob/wolf_angry.png");
    pub const creeper_png: Asset = asset("mob/creeper.png");
    pub const skeleton_png: Asset = asset("mob/skeleton.png");
    pub const spider_png: Asset = asset("mob/spider.png");
    pub const spider_eyes_png: Asset = asset("mob/spider_eyes.png");
    pub const zombie_png: Asset = asset("mob/zombie.png");
    pub const pigzombie_png: Asset = asset("mob/pigzombie.png");
    pub const char_png: Asset = asset("mob/char.png");
}

pub mod armor {
    use super::{Asset, asset};

    pub const cloth_1_png: Asset = asset("armor/cloth_1.png");
    pub const cloth_2_png: Asset = asset("armor/cloth_2.png");
    pub const chain_1_png: Asset = asset("armor/chain_1.png");
    pub const chain_2_png: Asset = asset("armor/chain_2.png");
    pub const iron_1_png: Asset = asset("armor/iron_1.png");
    pub const iron_2_png: Asset = asset("armor/iron_2.png");
    pub const diamond_1_png: Asset = asset("armor/diamond_1.png");
    pub const diamond_2_png: Asset = asset("armor/diamond_2.png");
    pub const gold_1_png: Asset = asset("armor/gold_1.png");
    pub const gold_2_png: Asset = asset("armor/gold_2.png");
}

pub mod terrain {
    use super::{Asset, asset};

    pub const sun_png: Asset = asset("terrain/sun.png");
    pub const moon_png: Asset = asset("terrain/moon.png");
}

pub mod environment {
    use super::{Asset, asset};

    pub const clouds_png: Asset = asset("environment/clouds.png");
    pub const rain_png: Asset = asset("environment/rain.png");
    pub const snow_png: Asset = asset("environment/snow.png");
}

pub mod misc {
    use super::{Asset, asset};

    pub const water_png: Asset = asset("misc/water.png");
    pub const mapbg_png: Asset = asset("misc/mapbg.png");
    pub const mapicons_png: Asset = asset("misc/mapicons.png");
    pub const pumpkinblur_png: Asset = asset("misc/pumpkinblur.png");
    pub const shadow_png: Asset = asset("misc/shadow.png");
}
