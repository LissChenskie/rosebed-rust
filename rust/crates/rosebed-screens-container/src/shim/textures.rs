//! PORT-STUB: stands in for `src/render/Textures.zig`.
//!
//! Only the atlas fields the container screens name are declared. The real
//! `Textures` loads PNGs through SDL and the GL backend; here the fields are
//! inert handles and `armor` keeps the original's material/second-texture
//! selection.

use crate::shim::atlas::Atlas;
use crate::shim::world::item::ArmorMaterial;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Textures {
    pub terrain: Atlas,
    pub gui: Atlas,
    pub items: Atlas,
    pub inventory: Atlas,
    pub crafting: Atlas,
    pub furnace: Atlas,
    pub container: Atlas,
    pub trap: Atlas,
    pub char: Atlas,
    pub armor_cloth_1: Atlas,
    pub armor_cloth_2: Atlas,
    pub armor_chain_1: Atlas,
    pub armor_chain_2: Atlas,
    pub armor_iron_1: Atlas,
    pub armor_iron_2: Atlas,
    pub armor_diamond_1: Atlas,
    pub armor_diamond_2: Atlas,
    pub armor_gold_1: Atlas,
    pub armor_gold_2: Atlas,
}

impl Textures {
    pub fn armor(&self, material: ArmorMaterial, second_texture: bool) -> Atlas {
        match material {
            ArmorMaterial::Leather => {
                if second_texture {
                    self.armor_cloth_2
                } else {
                    self.armor_cloth_1
                }
            }
            ArmorMaterial::Chain => {
                if second_texture {
                    self.armor_chain_2
                } else {
                    self.armor_chain_1
                }
            }
            ArmorMaterial::Iron => {
                if second_texture {
                    self.armor_iron_2
                } else {
                    self.armor_iron_1
                }
            }
            ArmorMaterial::Diamond => {
                if second_texture {
                    self.armor_diamond_2
                } else {
                    self.armor_diamond_1
                }
            }
            ArmorMaterial::Gold => {
                if second_texture {
                    self.armor_gold_2
                } else {
                    self.armor_gold_1
                }
            }
        }
    }
}
