//! Port of `src/game/crafting.zig`.
//!
//! The recipe tables are built with the same helpers as the Zig original
//! (`shaped`, `shaped_meta`, `storage_block`, `family`, `shapeless`,
//! `dye_from`), and `find_match` tries shaped recipes first (mirrored before
//! unmirrored, for every offset the grid allows) and then shapeless ones, in
//! exactly the order the Zig source declares them.

#![allow(non_upper_case_globals)]

use std::sync::LazyLock;

use rosebed_block::block::{self, Block};
use rosebed_item::item::Item;

use crate::inventory::{Id, ItemStack};

const dye_blue: u16 = rosebed_item::item::DYE_META_LAPIS;

pub const player_grid_size: u8 = 2;
pub const workbench_grid_size: u8 = 3;

const max_pattern: usize = (workbench_grid_size * workbench_grid_size) as usize;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ingredient {
    pub id: Id,
    pub meta: Option<u16>,
}

impl Ingredient {
    const fn new(id: Id) -> Ingredient {
        Ingredient { id, meta: None }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub width: u8,
    pub height: u8,
    pub pattern: [Option<Ingredient>; max_pattern],
    pub output_id: Id,
    pub output_count: u8,
    pub output_meta: u16,
}

fn b(id: Block) -> Option<Ingredient> {
    Some(Ingredient::new(Id::block(id)))
}

fn i(id: Item) -> Option<Ingredient> {
    Some(Ingredient::new(Id::item(id)))
}

fn dye(meta: u16) -> Option<Ingredient> {
    Some(Ingredient {
        id: Id::item(Item::dye),
        meta: Some(meta),
    })
}

fn shaped(
    width: u8,
    height: u8,
    cells: &[Option<Ingredient>],
    output: Id,
    count: u8,
) -> Recipe {
    let mut pattern: [Option<Ingredient>; max_pattern] = [None; max_pattern];
    for (index, cell) in cells.iter().enumerate() {
        pattern[index] = *cell;
    }
    Recipe {
        width,
        height,
        pattern,
        output_id: output,
        output_count: count,
        output_meta: 0,
    }
}

fn shaped_meta(
    width: u8,
    height: u8,
    cells: &[Option<Ingredient>],
    output: Id,
    count: u8,
    meta: u16,
) -> Recipe {
    let mut recipe = shaped(width, height, cells, output, count);
    recipe.output_meta = meta;
    recipe
}

fn storage_block(ingredient: Option<Ingredient>, output: Block) -> Recipe {
    shaped(3, 3, &[ingredient; 9], Id::block(output), 1)
}

/// `family` from `crafting.zig`, with the flat pattern string split back into
/// its rows (the Zig callers concatenate exactly these rows with `++`).
fn family(
    width: u8,
    height: u8,
    rows: &[&[u8]],
    heads: &[Option<Ingredient>],
    outputs: &[Item],
) -> Vec<Recipe> {
    let mut list = Vec::with_capacity(outputs.len());
    for (&head, &output) in heads.iter().zip(outputs) {
        let mut cells: [Option<Ingredient>; max_pattern] = [None; max_pattern];
        for (y, row) in rows.iter().enumerate() {
            for (x, &symbol) in row.iter().enumerate() {
                cells[y * usize::from(width) + x] = match symbol {
                    b'X' => head,
                    b'#' => i(Item::stick),
                    _ => None,
                };
            }
        }
        list.push(Recipe {
            width,
            height,
            pattern: cells,
            output_id: Id::item(output),
            output_count: 1,
            output_meta: 0,
        });
    }
    list
}

fn tool_recipes() -> Vec<Recipe> {
    let heads = [
        b(Block::planks),
        b(Block::cobblestone),
        i(Item::ingot_iron),
        i(Item::diamond),
        i(Item::ingot_gold),
    ];

    let mut list = family(
        1,
        3,
        &[b"X", b"X", b"#"],
        &heads,
        &[
            Item::sword_wood,
            Item::sword_stone,
            Item::sword_iron,
            Item::sword_diamond,
            Item::sword_gold,
        ],
    );
    list.extend(family(
        3,
        3,
        &[b"XXX", b" # ", b" # "],
        &heads,
        &[
            Item::pickaxe_wood,
            Item::pickaxe_stone,
            Item::pickaxe_iron,
            Item::pickaxe_diamond,
            Item::pickaxe_gold,
        ],
    ));
    list.extend(family(
        1,
        3,
        &[b"X", b"#", b"#"],
        &heads,
        &[
            Item::shovel_wood,
            Item::shovel_stone,
            Item::shovel_iron,
            Item::shovel_diamond,
            Item::shovel_gold,
        ],
    ));
    list.extend(family(
        2,
        3,
        &[b"XX", b"X#", b" #"],
        &heads,
        &[
            Item::axe_wood,
            Item::axe_stone,
            Item::axe_iron,
            Item::axe_diamond,
            Item::axe_gold,
        ],
    ));
    list.extend(family(
        2,
        3,
        &[b"XX", b" #", b" #"],
        &heads,
        &[
            Item::hoe_wood,
            Item::hoe_stone,
            Item::hoe_iron,
            Item::hoe_diamond,
            Item::hoe_gold,
        ],
    ));
    list
}

fn armor_recipes() -> Vec<Recipe> {
    let heads = [
        i(Item::leather),
        i(Item::ingot_iron),
        i(Item::diamond),
        i(Item::ingot_gold),
    ];

    let mut list = family(
        3,
        2,
        &[b"XXX", b"X X"],
        &heads,
        &[
            Item::helmet_leather,
            Item::helmet_iron,
            Item::helmet_diamond,
            Item::helmet_gold,
        ],
    );
    list.extend(family(
        3,
        3,
        &[b"X X", b"XXX", b"XXX"],
        &heads,
        &[
            Item::chestplate_leather,
            Item::chestplate_iron,
            Item::chestplate_diamond,
            Item::chestplate_gold,
        ],
    ));
    list.extend(family(
        3,
        3,
        &[b"XXX", b"X X", b"X X"],
        &heads,
        &[
            Item::leggings_leather,
            Item::leggings_iron,
            Item::leggings_diamond,
            Item::leggings_gold,
        ],
    ));
    list.extend(family(
        3,
        2,
        &[b"X X", b"X X"],
        &heads,
        &[
            Item::boots_leather,
            Item::boots_iron,
            Item::boots_diamond,
            Item::boots_gold,
        ],
    ));
    list
}

fn recipes() -> Vec<Recipe> {
    let mut list = tool_recipes();
    list.extend(armor_recipes());
    list.extend([
        shaped(1, 1, &[b(Block::log)], Id::block(Block::planks), 4),
        shaped(
            1,
            2,
            &[b(Block::planks), b(Block::planks)],
            Id::item(Item::stick),
            4,
        ),
        shaped(
            2,
            2,
            &[i(Item::clay_ball); 4],
            Id::block(Block::clay),
            1,
        ),
        shaped(
            2,
            2,
            &[b(Block::planks); 4],
            Id::block(Block::workbench),
            1,
        ),
        shaped(
            2,
            2,
            &[i(Item::snowball); 4],
            Id::block(Block::snow_block),
            1,
        ),
        shaped(
            2,
            2,
            &[b(Block::sand); 4],
            Id::block(Block::sandstone),
            1,
        ),
        shaped(2, 2, &[i(Item::brick); 4], Id::block(Block::brick), 1),
        shaped(2, 2, &[i(Item::string); 4], Id::block(Block::wool), 1),
        shaped(
            2,
            2,
            &[i(Item::glowstone_dust); 4],
            Id::block(Block::glowstone),
            1,
        ),
        shaped(
            1,
            2,
            &[i(Item::coal), i(Item::stick)],
            Id::block(Block::torch),
            4,
        ),
        shaped(
            1,
            2,
            &[i(Item::redstone), i(Item::stick)],
            Id::block(Block::torch_redstone_on),
            1,
        ),
        shaped(
            1,
            2,
            &[i(Item::stick), b(Block::cobblestone)],
            Id::block(Block::lever),
            1,
        ),
        shaped(
            1,
            2,
            &[b(Block::pumpkin), b(Block::torch)],
            Id::block(Block::jack_o_lantern),
            1,
        ),
        shaped(
            1,
            2,
            &[b(Block::stone), b(Block::stone)],
            Id::block(Block::button),
            1,
        ),
        shaped(
            2,
            1,
            &[b(Block::stone), b(Block::stone)],
            Id::block(Block::pressure_plate_stone),
            1,
        ),
        shaped(
            2,
            1,
            &[b(Block::planks), b(Block::planks)],
            Id::block(Block::pressure_plate_planks),
            1,
        ),
        shaped(
            3,
            2,
            &[
                b(Block::torch_redstone_on),
                i(Item::redstone),
                b(Block::torch_redstone_on),
                b(Block::stone),
                b(Block::stone),
                b(Block::stone),
            ],
            Id::item(Item::repeater),
            1,
        ),
        shaped(
            3,
            3,
            &[
                None,
                i(Item::stick),
                i(Item::string),
                i(Item::stick),
                None,
                i(Item::string),
                None,
                i(Item::stick),
                i(Item::string),
            ],
            Id::item(Item::bow),
            1,
        ),
        shaped(
            1,
            3,
            &[i(Item::flint), i(Item::stick), i(Item::feather)],
            Id::item(Item::arrow),
            4,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                None,
                i(Item::stick),
                None,
            ],
            Id::item(Item::sign),
            1,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                b(Block::wool),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
            ],
            Id::item(Item::painting),
            1,
        ),
        shaped(1, 1, &[i(Item::reed)], Id::item(Item::sugar), 1),
        shaped(
            3,
            1,
            &[i(Item::reed), i(Item::reed), i(Item::reed)],
            Id::item(Item::paper),
            3,
        ),
        shaped(
            1,
            3,
            &[i(Item::paper), i(Item::paper), i(Item::paper)],
            Id::item(Item::book),
            1,
        ),
        shaped(
            3,
            1,
            &[i(Item::wheat), i(Item::wheat), i(Item::wheat)],
            Id::item(Item::bread),
            1,
        ),
        shaped(
            3,
            1,
            &[i(Item::wheat), dye(dye_cocoa), i(Item::wheat)],
            Id::item(Item::cookie),
            8,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::bucket_milk),
                i(Item::bucket_milk),
                i(Item::bucket_milk),
                i(Item::sugar),
                i(Item::egg),
                i(Item::sugar),
                i(Item::wheat),
                i(Item::wheat),
                i(Item::wheat),
            ],
            Id::item(Item::cake),
            1,
        ),
        shaped(
            3,
            2,
            &[
                b(Block::wool),
                b(Block::wool),
                b(Block::wool),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::item(Item::bed),
            1,
        ),
        shaped(
            3,
            2,
            &[
                b(Block::planks),
                None,
                b(Block::planks),
                None,
                b(Block::planks),
                None,
            ],
            Id::item(Item::bowl),
            4,
        ),
        shaped(
            2,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::item(Item::door_wood),
            1,
        ),
        shaped(
            2,
            3,
            &[
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
            ],
            Id::item(Item::door_iron),
            1,
        ),
        shaped(
            3,
            2,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::block(Block::trapdoor),
            2,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::stick),
                None,
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                None,
                i(Item::stick),
            ],
            Id::block(Block::ladder),
            2,
        ),
        shaped(
            3,
            2,
            &[
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
                i(Item::stick),
            ],
            Id::block(Block::fence),
            2,
        ),
        shaped(
            3,
            2,
            &[
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                None,
            ],
            Id::item(Item::bucket),
            1,
        ),
        shaped(
            2,
            2,
            &[
                None,
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                None,
            ],
            Id::item(Item::shears),
            1,
        ),
        shaped(
            2,
            2,
            &[i(Item::ingot_iron), None, None, i(Item::flint)],
            Id::item(Item::flint_and_steel),
            1,
        ),
        shaped_meta(
            3,
            1,
            &[
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
            ],
            Id::block(Block::slab),
            3,
            u16::from(block::slab_cobblestone),
        ),
        shaped_meta(
            3,
            1,
            &[b(Block::stone), b(Block::stone), b(Block::stone)],
            Id::block(Block::slab),
            3,
            u16::from(block::slab_stone),
        ),
        shaped_meta(
            3,
            1,
            &[
                b(Block::sandstone),
                b(Block::sandstone),
                b(Block::sandstone),
            ],
            Id::block(Block::slab),
            3,
            u16::from(block::slab_sandstone),
        ),
        shaped_meta(
            3,
            1,
            &[b(Block::planks), b(Block::planks), b(Block::planks)],
            Id::block(Block::slab),
            3,
            u16::from(block::slab_wood),
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                None,
                None,
                b(Block::planks),
                b(Block::planks),
                None,
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::block(Block::stairs_wood),
            4,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::cobblestone),
                None,
                None,
                b(Block::cobblestone),
                b(Block::cobblestone),
                None,
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
            ],
            Id::block(Block::stairs_cobblestone),
            4,
        ),
        shaped(
            1,
            3,
            &[
                b(Block::mushroom_red),
                b(Block::mushroom_brown),
                i(Item::bowl),
            ],
            Id::item(Item::mushroom_stew),
            1,
        ),
        shaped(
            1,
            3,
            &[
                b(Block::mushroom_brown),
                b(Block::mushroom_red),
                i(Item::bowl),
            ],
            Id::item(Item::mushroom_stew),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
                None,
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
            ],
            Id::block(Block::furnace),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                None,
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::block(Block::chest),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                i(Item::diamond),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::block(Block::jukebox),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
                b(Block::cobblestone),
                i(Item::bow),
                b(Block::cobblestone),
                b(Block::cobblestone),
                i(Item::redstone),
                b(Block::cobblestone),
            ],
            Id::block(Block::dispenser),
            1,
        ),
        shaped(
            3,
            2,
            &[
                b(Block::planks),
                None,
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::item(Item::boat),
            1,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::stick),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
            ],
            Id::block(Block::rail),
            16,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::ingot_gold),
                None,
                i(Item::ingot_gold),
                i(Item::ingot_gold),
                i(Item::stick),
                i(Item::ingot_gold),
                i(Item::ingot_gold),
                i(Item::redstone),
                i(Item::ingot_gold),
            ],
            Id::block(Block::rail_powered),
            6,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                b(Block::pressure_plate_stone),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::redstone),
                i(Item::ingot_iron),
            ],
            Id::block(Block::rail_detector),
            6,
        ),
        shaped(
            3,
            2,
            &[
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
                i(Item::ingot_iron),
            ],
            Id::item(Item::minecart),
            1,
        ),
        shaped(
            3,
            3,
            &[
                None,
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                i(Item::redstone),
                i(Item::ingot_iron),
                None,
                i(Item::ingot_iron),
                None,
            ],
            Id::item(Item::compass),
            1,
        ),
        shaped(
            3,
            3,
            &[
                None,
                i(Item::ingot_gold),
                None,
                i(Item::ingot_gold),
                i(Item::redstone),
                i(Item::ingot_gold),
                None,
                i(Item::ingot_gold),
                None,
            ],
            Id::item(Item::clock),
            1,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::paper),
                i(Item::paper),
                i(Item::paper),
                i(Item::paper),
                i(Item::compass),
                i(Item::paper),
                i(Item::paper),
                i(Item::paper),
                i(Item::paper),
            ],
            Id::item(Item::map),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::block_gold),
                b(Block::block_gold),
                b(Block::block_gold),
                b(Block::block_gold),
                i(Item::apple),
                b(Block::block_gold),
                b(Block::block_gold),
                b(Block::block_gold),
                b(Block::block_gold),
            ],
            Id::item(Item::apple_gold),
            1,
        ),
        shaped(
            3,
            3,
            &[
                None,
                None,
                i(Item::stick),
                None,
                i(Item::stick),
                i(Item::string),
                i(Item::stick),
                None,
                i(Item::string),
            ],
            Id::item(Item::fishing_rod),
            1,
        ),
        shaped(
            1,
            2,
            &[b(Block::chest), i(Item::minecart)],
            Id::item(Item::minecart_chest),
            1,
        ),
        shaped(
            1,
            2,
            &[b(Block::furnace), i(Item::minecart)],
            Id::item(Item::minecart_furnace),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                i(Item::redstone),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::block(Block::note_block),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                b(Block::cobblestone),
                i(Item::ingot_iron),
                b(Block::cobblestone),
                b(Block::cobblestone),
                i(Item::redstone),
                b(Block::cobblestone),
            ],
            Id::block(Block::piston),
            1,
        ),
        shaped(
            1,
            2,
            &[i(Item::slime_ball), b(Block::piston)],
            Id::block(Block::piston_sticky),
            1,
        ),
        shaped(
            3,
            3,
            &[
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
                i(Item::book),
                i(Item::book),
                i(Item::book),
                b(Block::planks),
                b(Block::planks),
                b(Block::planks),
            ],
            Id::block(Block::bookshelf),
            1,
        ),
        shaped(
            3,
            3,
            &[
                i(Item::gunpowder),
                b(Block::sand),
                i(Item::gunpowder),
                b(Block::sand),
                i(Item::gunpowder),
                b(Block::sand),
                i(Item::gunpowder),
                b(Block::sand),
                i(Item::gunpowder),
            ],
            Id::block(Block::tnt),
            1,
        ),
        storage_block(i(Item::ingot_gold), Block::block_gold),
        storage_block(i(Item::ingot_iron), Block::block_iron),
        storage_block(i(Item::diamond), Block::block_diamond),
        storage_block(dye(rosebed_item::item::DYE_META_LAPIS), Block::block_lapis),
        shaped(
            1,
            1,
            &[b(Block::block_gold)],
            Id::item(Item::ingot_gold),
            9,
        ),
        shaped(
            1,
            1,
            &[b(Block::block_iron)],
            Id::item(Item::ingot_iron),
            9,
        ),
        shaped(
            1,
            1,
            &[b(Block::block_diamond)],
            Id::item(Item::diamond),
            9,
        ),
        shaped_meta(
            1,
            1,
            &[b(Block::block_lapis)],
            Id::item(Item::dye),
            9,
            rosebed_item::item::DYE_META_LAPIS,
        ),
    ]);
    list
}

static RECIPES: LazyLock<Vec<Recipe>> = LazyLock::new(recipes);

const max_shapeless: usize = 4;

#[derive(Clone, Copy, Debug)]
pub struct ShapelessRecipe {
    pub ingredients: [Option<Ingredient>; max_shapeless],
    pub output_id: Id,
    pub output_count: u8,
    pub output_meta: u16,
}

fn shapeless(ingredients: &[Option<Ingredient>], output: Id, count: u8, meta: u16) -> ShapelessRecipe {
    let mut list: [Option<Ingredient>; max_shapeless] = [None; max_shapeless];
    for (index, ingredient) in ingredients.iter().enumerate() {
        list[index] = *ingredient;
    }
    ShapelessRecipe {
        ingredients: list,
        output_id: output,
        output_count: count,
        output_meta: meta,
    }
}

fn dye_from(ingredients: &[Option<Ingredient>], count: u8, meta: u16) -> ShapelessRecipe {
    shapeless(ingredients, Id::item(Item::dye), count, meta)
}

const dye_black: u16 = 0;
const dye_red: u16 = 1;
const dye_green: u16 = 2;
const dye_cocoa: u16 = 3;
const dye_purple: u16 = 5;
const dye_cyan: u16 = 6;
const dye_light_gray: u16 = 7;
const dye_gray: u16 = 8;
const dye_pink: u16 = 9;
const dye_lime: u16 = 10;
const dye_yellow: u16 = 11;
const dye_light_blue: u16 = 12;
const dye_magenta: u16 = 13;
const dye_orange: u16 = 14;
const dye_white: u16 = 15;

fn wool_dye_recipes() -> [ShapelessRecipe; 16] {
    std::array::from_fn(|index| {
        let meta = index as u16;
        shapeless(
            &[
                dye(meta),
                Some(Ingredient {
                    id: Id::block(Block::wool),
                    meta: Some(0),
                }),
            ],
            Id::block(Block::wool),
            1,
            (!(meta as u8) & 0xf) as u16,
        )
    })
}

fn shapeless_recipes() -> Vec<ShapelessRecipe> {
    let mut list = wool_dye_recipes().to_vec();
    list.extend([
        dye_from(&[b(Block::dandelion)], 2, dye_yellow),
        dye_from(&[b(Block::rose)], 2, dye_red),
        dye_from(&[i(Item::bone)], 3, dye_white),
        dye_from(&[dye(dye_red), dye(dye_white)], 2, dye_pink),
        dye_from(&[dye(dye_red), dye(dye_yellow)], 2, dye_orange),
        dye_from(&[dye(dye_green), dye(dye_white)], 2, dye_lime),
        dye_from(&[dye(dye_black), dye(dye_white)], 2, dye_gray),
        dye_from(&[dye(dye_gray), dye(dye_white)], 2, dye_light_gray),
        dye_from(
            &[dye(dye_black), dye(dye_white), dye(dye_white)],
            3,
            dye_light_gray,
        ),
        dye_from(&[dye(dye_blue), dye(dye_white)], 2, dye_light_blue),
        dye_from(&[dye(dye_blue), dye(dye_green)], 2, dye_cyan),
        dye_from(&[dye(dye_blue), dye(dye_red)], 2, dye_purple),
        dye_from(&[dye(dye_purple), dye(dye_pink)], 2, dye_magenta),
        dye_from(&[dye(dye_blue), dye(dye_red), dye(dye_pink)], 3, dye_magenta),
        dye_from(
            &[dye(dye_blue), dye(dye_red), dye(dye_red), dye(dye_white)],
            4,
            dye_magenta,
        ),
    ]);
    list
}

static SHAPELESS_RECIPES: LazyLock<Vec<ShapelessRecipe>> = LazyLock::new(shapeless_recipes);

fn matches_at(
    grid: &[Option<ItemStack>],
    size: u8,
    recipe: &Recipe,
    offset_x: u8,
    offset_y: u8,
    mirrored: bool,
) -> bool {
    for y in 0..size {
        for x in 0..size {
            let rx = i32::from(x) - i32::from(offset_x);
            let ry = i32::from(y) - i32::from(offset_y);
            let mut want: Option<Ingredient> = None;
            if rx >= 0
                && ry >= 0
                && rx < i32::from(recipe.width)
                && ry < i32::from(recipe.height)
            {
                let px: u8 = if mirrored {
                    recipe.width - 1 - rx as u8
                } else {
                    rx as u8
                };

                want = recipe.pattern[usize::from(px + ry as u8 * recipe.width)];
            }
            let have = grid[usize::from(x + y * size)];
            if have.is_none() && want.is_none() {
                continue;
            }
            let (Some(have), Some(want)) = (have, want) else {
                return false;
            };
            if have.id != want.id {
                return false;
            }
            if let Some(meta) = want.meta {
                if have.meta != meta {
                    return false;
                }
            }
        }
    }
    true
}

fn matches_shapeless(grid: &[Option<ItemStack>], recipe: &ShapelessRecipe) -> bool {
    let mut used: [bool; max_shapeless] = [false; max_shapeless];
    let wanted = recipe.ingredients.iter().flatten().count();

    let mut matched: usize = 0;
    for maybe_stack in grid {
        let Some(stack) = maybe_stack else { continue };
        let mut found = false;
        for (index, maybe_ingredient) in recipe.ingredients.iter().enumerate() {
            let Some(ingredient) = maybe_ingredient else { continue };
            if used[index] {
                continue;
            }
            if stack.id != ingredient.id {
                continue;
            }
            if let Some(meta) = ingredient.meta {
                if stack.meta != meta {
                    continue;
                }
            }
            used[index] = true;
            matched += 1;
            found = true;
            break;
        }
        if !found {
            return false;
        }
    }
    matched == wanted
}

pub fn find_match(grid: &[Option<ItemStack>], size: u8) -> Option<ItemStack> {
    for recipe in RECIPES.iter() {
        if recipe.width > size || recipe.height > size {
            continue;
        }
        for offset_y in 0..size + 1 - recipe.height {
            for offset_x in 0..size + 1 - recipe.width {
                if matches_at(grid, size, recipe, offset_x, offset_y, true)
                    || matches_at(grid, size, recipe, offset_x, offset_y, false)
                {
                    return Some(ItemStack {
                        id: recipe.output_id,
                        count: recipe.output_count,
                        meta: recipe.output_meta,
                    });
                }
            }
        }
    }

    for recipe in SHAPELESS_RECIPES.iter() {
        if matches_shapeless(grid, recipe) {
            return Some(ItemStack {
                id: recipe.output_id,
                count: recipe.output_count,
                meta: recipe.output_meta,
            });
        }
    }
    None
}

pub fn is_craftable(id: Id) -> bool {
    for recipe in RECIPES.iter() {
        if recipe.output_id.eql(id) {
            return true;
        }
    }
    for recipe in SHAPELESS_RECIPES.iter() {
        if recipe.output_id.eql(id) {
            return true;
        }
    }
    false
}

pub fn consume(grid: &mut [Option<ItemStack>]) {
    for slot in grid {
        if let Some(stack) = slot {
            stack.count -= 1;
            if stack.count == 0 {
                *slot = None;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests (ported from `crafting.zig`)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(id: Id) -> ItemStack {
        ItemStack {
            id,
            count: 1,
            meta: 0,
        }
    }

    fn craft_on_workbench(cells: &[Option<Id>]) -> Option<ItemStack> {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        for (index, cell) in cells.iter().enumerate() {
            grid[index] = match cell {
                Some(id) => Some(stack(*id)),
                None => None,
            };
        }
        find_match(&grid, workbench_grid_size)
    }

    #[test]
    fn the_other_filled_grid_recipes_each_craft_their_block() {
        let cases = [
            (Id::item(Item::snowball), Id::block(Block::snow_block)),
            (Id::item(Item::brick), Id::block(Block::brick)),
            (Id::item(Item::string), Id::block(Block::wool)),
            (Id::item(Item::glowstone_dust), Id::block(Block::glowstone)),
        ];
        for (ingredient, output) in cases {
            let mut grid: [Option<ItemStack>; 4] = [None; 4];
            for slot in &mut grid {
                *slot = Some(stack(ingredient));
            }
            assert_eq!(output, find_match(&grid, player_grid_size).unwrap().id);
        }
    }

    #[test]
    fn a_three_wide_recipe_cannot_be_crafted_in_the_players_2x2_grid() {
        let mut small: [Option<ItemStack>; 4] = [None; 4];
        for slot in &mut small {
            *slot = Some(stack(Id::item(Item::reed)));
        }
        assert!(find_match(&small, player_grid_size).is_none());

        let mut large: [Option<ItemStack>; 9] = [None; 9];
        for cell in 0..3 {
            large[cell] = Some(stack(Id::item(Item::reed)));
        }
        let result = find_match(&large, workbench_grid_size).unwrap();
        assert_eq!(Id::item(Item::paper), result.id);
        assert_eq!(3, result.count);
    }

    #[test]
    fn the_bookshelf_needs_its_planks_and_books_in_the_right_rows() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        for col in 0..3 {
            grid[col] = Some(stack(Id::block(Block::planks)));
            grid[col + 3] = Some(stack(Id::item(Item::book)));
            grid[col + 6] = Some(stack(Id::block(Block::planks)));
        }
        assert_eq!(
            Id::block(Block::bookshelf),
            find_match(&grid, workbench_grid_size).unwrap().id
        );

        grid[0] = Some(stack(Id::item(Item::book)));
        assert!(find_match(&grid, workbench_grid_size).is_none());
    }

    #[test]
    fn mushroom_stew_accepts_either_mushroom_on_top() {
        for order in [
            [Block::mushroom_red, Block::mushroom_brown],
            [Block::mushroom_brown, Block::mushroom_red],
        ] {
            let mut grid: [Option<ItemStack>; 9] = [None; 9];
            grid[0] = Some(stack(Id::block(order[0])));
            grid[3] = Some(stack(Id::block(order[1])));
            grid[6] = Some(stack(Id::item(Item::bowl)));
            assert_eq!(
                Id::item(Item::mushroom_stew),
                find_match(&grid, workbench_grid_size).unwrap().id
            );
        }
    }

    #[test]
    fn storage_blocks_round_trip_back_into_nine_items() {
        let mut packed_grid: [Option<ItemStack>; 9] = [None; 9];
        for slot in &mut packed_grid {
            *slot = Some(stack(Id::item(Item::diamond)));
        }
        assert_eq!(
            Id::block(Block::block_diamond),
            find_match(&packed_grid, workbench_grid_size).unwrap().id
        );

        let mut single: [Option<ItemStack>; 4] = [None; 4];
        single[0] = Some(stack(Id::block(Block::block_diamond)));
        let unpacked = find_match(&single, player_grid_size).unwrap();
        assert_eq!(Id::item(Item::diamond), unpacked.id);
        assert_eq!(9, unpacked.count);
    }

    #[test]
    fn the_lapis_block_recipe_rejects_other_dye_colours_and_keeps_lapis_metadata() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        for slot in &mut grid {
            *slot = Some(ItemStack {
                id: Id::item(Item::dye),
                count: 1,
                meta: rosebed_item::item::DYE_META_LAPIS,
            });
        }
        assert_eq!(
            Id::block(Block::block_lapis),
            find_match(&grid, workbench_grid_size).unwrap().id
        );

        for slot in &mut grid {
            *slot = Some(ItemStack {
                id: Id::item(Item::dye),
                count: 1,
                meta: 0,
            });
        }
        assert!(find_match(&grid, workbench_grid_size).is_none());

        let mut single: [Option<ItemStack>; 4] = [None; 4];
        single[0] = Some(stack(Id::block(Block::block_lapis)));
        let unpacked = find_match(&single, player_grid_size).unwrap();
        assert_eq!(rosebed_item::item::DYE_META_LAPIS, unpacked.meta);
        assert_eq!(9, unpacked.count);
    }

    #[test]
    fn a_flower_dyes_into_two_of_its_colour_anywhere_in_the_grid() {
        let cases = [
            (Block::dandelion, dye_yellow),
            (Block::rose, dye_red),
        ];
        for (flower, meta) in cases {
            let mut grid: [Option<ItemStack>; 9] = [None; 9];
            grid[4] = Some(stack(Id::block(flower)));
            let result = find_match(&grid, workbench_grid_size).unwrap();
            assert_eq!(Id::item(Item::dye), result.id);
            assert_eq!(meta, result.meta);
            assert_eq!(2, result.count);
        }
    }

    #[test]
    fn a_shapeless_recipe_needs_its_exact_ingredients_no_more_and_no_fewer() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        grid[0] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_blue,
        });
        assert!(find_match(&grid, workbench_grid_size).is_none());

        grid[1] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_red,
        });
        assert_eq!(
            dye_purple,
            find_match(&grid, workbench_grid_size).unwrap().meta
        );

        grid[2] = Some(stack(Id::block(Block::dirt)));
        assert!(find_match(&grid, workbench_grid_size).is_none());
    }

    #[test]
    fn the_three_dye_and_four_dye_magenta_recipes_both_match_their_own_multiset() {
        let mut three: [Option<ItemStack>; 9] = [None; 9];
        three[0] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_blue,
        });
        three[1] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_red,
        });
        three[2] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_pink,
        });
        let from_three = find_match(&three, workbench_grid_size).unwrap();
        assert_eq!(dye_magenta, from_three.meta);
        assert_eq!(3, from_three.count);

        let mut four: [Option<ItemStack>; 9] = [None; 9];
        four[0] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_blue,
        });
        four[1] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_red,
        });
        four[2] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_red,
        });
        four[3] = Some(ItemStack {
            id: Id::item(Item::dye),
            count: 1,
            meta: dye_white,
        });
        let from_four = find_match(&four, workbench_grid_size).unwrap();
        assert_eq!(dye_magenta, from_four.meta);
        assert_eq!(4, from_four.count);
    }

    #[test]
    fn dyeing_white_wool_inverts_the_dyes_metadata_like_block_cloth_does() {
        for index in 0..16u16 {
            let meta = index;
            let mut grid: [Option<ItemStack>; 4] = [None; 4];
            grid[0] = Some(ItemStack {
                id: Id::item(Item::dye),
                count: 1,
                meta,
            });
            grid[1] = Some(ItemStack {
                id: Id::block(Block::wool),
                count: 1,
                meta: 0,
            });
            let result = find_match(&grid, player_grid_size).unwrap();
            assert_eq!(Id::block(Block::wool), result.id);
            assert_eq!((!(meta as u8) & 0xf) as u16, result.meta);
        }
    }

    #[test]
    fn each_tool_layout_crafts_its_own_head_shifted_anywhere_it_fits() {
        let wood = Id::block(Block::planks);
        let stick = Id::item(Item::stick);

        assert_eq!(
            Id::item(Item::sword_wood),
            craft_on_workbench(&[
                Some(wood),
                None,
                None,
                Some(wood),
                None,
                None,
                Some(stick),
                None,
                None,
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::shovel_wood),
            craft_on_workbench(&[
                None,
                Some(wood),
                None,
                None,
                Some(stick),
                None,
                None,
                Some(stick),
                None,
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::pickaxe_wood),
            craft_on_workbench(&[
                Some(wood),
                Some(wood),
                Some(wood),
                None,
                Some(stick),
                None,
                None,
                Some(stick),
                None,
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::axe_wood),
            craft_on_workbench(&[
                Some(wood),
                Some(wood),
                None,
                Some(wood),
                Some(stick),
                None,
                None,
                Some(stick),
                None,
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::hoe_wood),
            craft_on_workbench(&[
                Some(wood),
                Some(wood),
                None,
                None,
                Some(stick),
                None,
                None,
                Some(stick),
                None,
            ])
            .unwrap()
            .id
        );
    }

    #[test]
    fn a_bow_is_strung_from_three_sticks_and_three_string_and_only_that_way_round() {
        let stick = Id::item(Item::stick);
        let string = Id::item(Item::string);

        let bow = craft_on_workbench(&[
            None,
            Some(stick),
            Some(string),
            Some(stick),
            None,
            Some(string),
            None,
            Some(stick),
            Some(string),
        ])
        .unwrap();
        assert_eq!(Id::item(Item::bow), bow.id);
        assert_eq!(1, bow.count);

        assert!(
            craft_on_workbench(&[
                None,
                Some(string),
                Some(stick),
                Some(string),
                None,
                Some(stick),
                None,
                Some(string),
                Some(stick),
            ])
            .is_none()
        );
    }

    #[test]
    fn the_head_material_picks_which_tier_of_tool_comes_out() {
        let stick = Id::item(Item::stick);
        let heads = [
            Id::block(Block::cobblestone),
            Id::item(Item::ingot_iron),
            Id::item(Item::diamond),
            Id::item(Item::ingot_gold),
        ];
        let swords = [
            Item::sword_stone,
            Item::sword_iron,
            Item::sword_diamond,
            Item::sword_gold,
        ];

        for (head, sword) in heads.into_iter().zip(swords) {
            assert_eq!(
                Id::item(sword),
                craft_on_workbench(&[
                    Some(head),
                    None,
                    None,
                    Some(head),
                    None,
                    None,
                    Some(stick),
                    None,
                    None,
                ])
                .unwrap()
                .id
            );
        }
    }

    #[test]
    fn each_armour_layout_crafts_its_own_piece() {
        let iron = Id::item(Item::ingot_iron);

        assert_eq!(
            Id::item(Item::helmet_iron),
            craft_on_workbench(&[
                Some(iron),
                Some(iron),
                Some(iron),
                Some(iron),
                None,
                Some(iron),
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::chestplate_iron),
            craft_on_workbench(&[
                Some(iron),
                None,
                Some(iron),
                Some(iron),
                Some(iron),
                Some(iron),
                Some(iron),
                Some(iron),
                Some(iron),
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::leggings_iron),
            craft_on_workbench(&[
                Some(iron),
                Some(iron),
                Some(iron),
                Some(iron),
                None,
                Some(iron),
                Some(iron),
                None,
                Some(iron),
            ])
            .unwrap()
            .id
        );
        assert_eq!(
            Id::item(Item::boots_iron),
            craft_on_workbench(&[
                Some(iron),
                None,
                Some(iron),
                Some(iron),
                None,
                Some(iron),
            ])
            .unwrap()
            .id
        );
    }

    #[test]
    fn three_blocks_in_a_row_craft_three_slabs_tagged_with_which_block_they_came_from() {
        for (cut, meta) in [
            (Block::cobblestone, u16::from(block::slab_cobblestone)),
            (Block::stone, u16::from(block::slab_stone)),
            (Block::sandstone, u16::from(block::slab_sandstone)),
            (Block::planks, u16::from(block::slab_wood)),
        ] {
            let mut grid: [Option<ItemStack>; 9] = [None; 9];
            for cell in [3, 4, 5] {
                grid[cell] = Some(stack(Id::block(cut)));
            }
            let result = find_match(&grid, workbench_grid_size).unwrap();
            assert_eq!(Id::block(Block::slab), result.id);
            assert_eq!(3, result.count);
            assert_eq!(meta, result.meta);
        }
    }

    #[test]
    fn a_staircase_of_six_blocks_crafts_four_stairs_of_that_block() {
        for (cut, out) in [
            (Block::planks, Block::stairs_wood),
            (Block::cobblestone, Block::stairs_cobblestone),
        ] {
            let mut grid: [Option<ItemStack>; 9] = [None; 9];
            for cell in [0, 3, 4, 6, 7, 8] {
                grid[cell] = Some(stack(Id::block(cut)));
            }
            let result = find_match(&grid, workbench_grid_size).unwrap();
            assert_eq!(Id::block(out), result.id);
            assert_eq!(4, result.count);
        }
    }

    #[test]
    fn two_iron_on_a_diagonal_craft_shears_either_way_round() {
        let iron = stack(Id::item(Item::ingot_iron));

        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        grid[1] = Some(iron);
        grid[3] = Some(iron);
        let result = find_match(&grid, workbench_grid_size).unwrap();
        assert_eq!(Id::item(Item::shears), result.id);
        assert_eq!(1, result.count);

        let mut mirrored: [Option<ItemStack>; 9] = [None; 9];
        mirrored[0] = Some(iron);
        mirrored[4] = Some(iron);
        assert_eq!(
            Id::item(Item::shears),
            find_match(&mirrored, workbench_grid_size).unwrap().id
        );

        let mut stacked: [Option<ItemStack>; 9] = [None; 9];
        stacked[0] = Some(iron);
        stacked[3] = Some(iron);
        assert!(find_match(&stacked, workbench_grid_size).is_none());
    }

    #[test]
    fn planks_over_cobble_with_iron_and_redstone_craft_a_piston() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        for cell in 0..3 {
            grid[cell] = Some(stack(Id::block(Block::planks)));
        }
        for cell in [3, 5, 6, 8] {
            grid[cell] = Some(stack(Id::block(Block::cobblestone)));
        }
        grid[4] = Some(stack(Id::item(Item::ingot_iron)));
        grid[7] = Some(stack(Id::item(Item::redstone)));

        let result = find_match(&grid, workbench_grid_size).unwrap();
        assert_eq!(Id::block(Block::piston), result.id);
        assert_eq!(1, result.count);
    }

    #[test]
    fn the_pistons_iron_and_redstone_cannot_swap_places() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        for cell in 0..3 {
            grid[cell] = Some(stack(Id::block(Block::planks)));
        }
        for cell in [3, 5, 6, 8] {
            grid[cell] = Some(stack(Id::block(Block::cobblestone)));
        }
        grid[4] = Some(stack(Id::item(Item::redstone)));
        grid[7] = Some(stack(Id::item(Item::ingot_iron)));

        assert!(find_match(&grid, workbench_grid_size).is_none());
    }

    #[test]
    fn a_slimeball_on_top_of_a_piston_makes_it_sticky() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        grid[0] = Some(stack(Id::item(Item::slime_ball)));
        grid[3] = Some(stack(Id::block(Block::piston)));

        let result = find_match(&grid, workbench_grid_size).unwrap();
        assert_eq!(Id::block(Block::piston_sticky), result.id);

        let mut upside_down: [Option<ItemStack>; 9] = [None; 9];
        upside_down[0] = Some(stack(Id::block(Block::piston)));
        upside_down[3] = Some(stack(Id::item(Item::slime_ball)));
        assert!(find_match(&upside_down, workbench_grid_size).is_none());
    }

    #[test]
    fn milk_sugar_egg_and_wheat_craft_one_cake() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        for cell in 0..3 {
            grid[cell] = Some(stack(Id::item(Item::bucket_milk)));
        }
        grid[3] = Some(stack(Id::item(Item::sugar)));
        grid[4] = Some(stack(Id::item(Item::egg)));
        grid[5] = Some(stack(Id::item(Item::sugar)));
        for cell in 6..9 {
            grid[cell] = Some(stack(Id::item(Item::wheat)));
        }

        let result = find_match(&grid, workbench_grid_size).unwrap();
        assert_eq!(Id::item(Item::cake), result.id);
        assert_eq!(1, result.count);
    }

    #[test]
    fn an_ingot_over_flint_strikes_flint_and_steel() {
        let mut grid: [Option<ItemStack>; 9] = [None; 9];
        grid[0] = Some(stack(Id::item(Item::ingot_iron)));
        grid[4] = Some(stack(Id::item(Item::flint)));

        let result = find_match(&grid, workbench_grid_size).unwrap();
        assert_eq!(Id::item(Item::flint_and_steel), result.id);
        assert_eq!(1, result.count);

        let mut swapped: [Option<ItemStack>; 9] = [None; 9];
        swapped[0] = Some(stack(Id::item(Item::flint)));
        swapped[4] = Some(stack(Id::item(Item::ingot_iron)));
        assert!(find_match(&swapped, workbench_grid_size).is_none());
    }

    #[test]
    fn a_pumpkin_over_a_torch_crafts_a_jack_olantern() {
        let mut grid: [Option<ItemStack>; 4] = [None; 4];
        grid[0] = Some(stack(Id::block(Block::pumpkin)));
        grid[2] = Some(stack(Id::block(Block::torch)));

        let result = find_match(&grid, player_grid_size).unwrap();
        assert_eq!(Id::block(Block::jack_o_lantern), result.id);
        assert_eq!(1, result.count);

        let mut swapped: [Option<ItemStack>; 4] = [None; 4];
        swapped[0] = Some(stack(Id::block(Block::torch)));
        swapped[2] = Some(stack(Id::block(Block::pumpkin)));
        assert!(find_match(&swapped, player_grid_size).is_none());
    }
}
