//! The real `rosebed-gui` port of `gui.zig`.
//!
//! `Ui`, `Scaled`, the mesh appenders, the overlay helpers and the draw calls
//! are re-exported from [`rosebed_gui::gui`]. One bridge stays local:
//! [`append_stack_icon`], because chat-hud feeds it stacks from the local
//! `game_shim` (the `game`/`world` modules are not ported yet) while the real
//! appender takes `rosebed-inventory`'s `ItemStack`.

pub use rosebed_gui::gui::{
    append_rect, append_rect_color, append_text_color, begin_overlay, draw_color_mesh,
    draw_textured_mesh, end_overlay, pixel_uv, Scaled, Ui, GUI_TEXTURE_SIZE, OPAQUE_TEXEL,
};

use rosebed_font::font::Font;
use rosebed_inventory::inventory::{self, ItemStack};
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::game_shim::{self as game, Stack};

/// Maps `game_shim`'s extracted block/item ids onto the real
/// `rosebed-inventory` registry ids the GUI icon renderer uses.
fn inventory_id(id: game::world::Id) -> inventory::Id {
    match id {
        game::world::Id::Block(block) => inventory::Id::Block(match block {
            game::world::Block::Log => inventory::Block::log,
            game::world::Block::Workbench => inventory::Block::workbench,
            game::world::Block::BurningFurnace => inventory::Block::burning_furnace,
            game::world::Block::Rail => inventory::Block::rail,
        }),
        game::world::Id::Item(item) => inventory::Id::Item(match item {
            game::world::Item::Book => inventory::Item::book,
            game::world::Item::PickaxeWood => inventory::Item::pickaxe_wood,
            game::world::Item::IngotIron => inventory::Item::ingot_iron,
            game::world::Item::HoeWood => inventory::Item::hoe_wood,
            game::world::Item::Bread => inventory::Item::bread,
            game::world::Item::Cake => inventory::Item::cake,
            game::world::Item::PickaxeStone => inventory::Item::pickaxe_stone,
            game::world::Item::FishCooked => inventory::Item::fish_cooked,
            game::world::Item::SwordWood => inventory::Item::sword_wood,
            game::world::Item::Bone => inventory::Item::bone,
            game::world::Item::Leather => inventory::Item::leather,
            game::world::Item::Saddle => inventory::Item::saddle,
        }),
    }
}

/// `gui.appendStackIcon`, bridged from `game_shim`'s stack to the real
/// `rosebed-inventory` one.
#[allow(clippy::too_many_arguments)]
pub fn append_stack_icon(
    block_mesh: &mut MeshBuilder,
    item_mesh: &mut MeshBuilder,
    bar_mesh: &mut MeshBuilder,
    text_mesh: &mut MeshBuilder,
    font: &Font,
    stack: Stack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    rosebed_gui::gui::append_stack_icon(
        block_mesh,
        item_mesh,
        bar_mesh,
        text_mesh,
        font,
        ItemStack {
            id: inventory_id(stack.id),
            count: stack.count,
            meta: stack.meta,
        },
        x,
        y,
        res,
    );
}
