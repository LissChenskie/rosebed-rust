//! Port of `src/render/Textures.zig`: the whole set of texture atlases the
//! game loads, each paired with the asset it comes from and the wrap/filter
//! mode it is uploaded with.
//!
//! The Zig version builds the field list from `@typeInfo` and indexes a
//! `comptime` switch with `@field`; Rust has no equivalent reflection, so the
//! [`textures!`] macro takes the field/resource table once and expands it into
//! the struct, the loader and `resourceFor`.

use rosebed_atlas::atlas::{self, Atlas, AtlasError};
use rosebed_gl::Gl;
use rosebed_item::item::ArmorMaterial;

use crate::assets_shim as assets;
use crate::texture_pack;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wrap {
    #[default]
    Clamp,
    Repeat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    Nearest,
    Blur,
    Mipmap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resource {
    pub path: &'static str,
    pub bytes: &'static [u8],
    pub wrap: Wrap,
    pub filter: Filter,
}

fn resource(path: &'static str, bytes: &'static [u8]) -> Resource {
    Resource {
        path,
        bytes,
        wrap: Wrap::Clamp,
        filter: Filter::Nearest,
    }
}

fn clamped(asset: assets::Asset) -> Resource {
    resource(asset.path, asset.bytes)
}

fn repeated(asset: assets::Asset) -> Resource {
    Resource {
        wrap: Wrap::Repeat,
        ..resource(asset.path, asset.bytes)
    }
}

fn mipmapped(asset: assets::Asset) -> Resource {
    Resource {
        filter: Filter::Mipmap,
        ..resource(asset.path, asset.bytes)
    }
}

fn blurred(asset: assets::Asset) -> Resource {
    Resource {
        filter: Filter::Blur,
        ..resource(asset.path, asset.bytes)
    }
}

macro_rules! textures {
    ($($field:ident: $resource:expr),* $(,)?) => {
        #[derive(Clone, Copy, Debug)]
        pub struct Textures {
            $(pub $field: Atlas,)*
        }

        impl Textures {
            pub const FIELD_NAMES: &'static [&'static str] = &[$(stringify!($field)),*];

            pub fn field_names() -> &'static [&'static str] {
                Self::FIELD_NAMES
            }

            /// `resourceFor`.
            pub fn resource_for(field: &str) -> Resource {
                match field {
                    $(stringify!($field) => $resource,)*
                    _ => panic!("unknown texture field: {field}"),
                }
            }

            /// `Textures.load`.
            pub fn load(
                gl: &mut dyn Gl,
                archive: Option<&[u8]>,
                desaturate: bool,
            ) -> Result<Textures, AtlasError> {
                Ok(Textures {
                    $($field: load_one(&mut *gl, archive, $resource, desaturate)?,)*
                })
            }

            /// `Textures.deinit`.
            pub fn deinit(self, gl: &mut dyn Gl) {
                $(self.$field.deinit(&mut *gl);)*
            }
        }
    };
}

textures! {
    terrain: mipmapped(assets::terrain_png),
    gui: clamped(assets::gui::gui_png),
    icons: clamped(assets::gui::icons_png),
    items: clamped(assets::gui::items_png),
    inventory: clamped(assets::gui::inventory_png),
    crafting: clamped(assets::gui::crafting_png),
    furnace: clamped(assets::gui::furnace_png),
    container: clamped(assets::gui::container_png),
    trap: clamped(assets::gui::trap_png),
    slot: clamped(assets::gui::slot_png),
    dirt: repeated(assets::gui::background_png),
    logo: clamped(assets::title::mclogo_png),
    mojang: clamped(assets::title::mojang_png),
    particles: clamped(assets::particles_png),
    art: clamped(assets::art::kz_png),
    achievement: clamped(assets::achievement::bg_png),
    arrows: clamped(assets::item::arrows_png),
    boat: clamped(assets::item::boat_png),
    cart: clamped(assets::item::cart_png),
    sign: clamped(assets::item::sign_png),
    pig: clamped(assets::mob::pig_png),
    saddle: clamped(assets::mob::saddle_png),
    sheep: clamped(assets::mob::sheep_png),
    sheep_fur: clamped(assets::mob::sheep_fur_png),
    cow: clamped(assets::mob::cow_png),
    chicken: clamped(assets::mob::chicken_png),
    slime: clamped(assets::mob::slime_png),
    squid: clamped(assets::mob::squid_png),
    ghast: clamped(assets::mob::ghast_png),
    ghast_fire: clamped(assets::mob::ghast_fire_png),
    wolf: clamped(assets::mob::wolf_png),
    wolf_tame: clamped(assets::mob::wolf_tame_png),
    wolf_angry: clamped(assets::mob::wolf_angry_png),
    creeper: clamped(assets::mob::creeper_png),
    skeleton: clamped(assets::mob::skeleton_png),
    spider: clamped(assets::mob::spider_png),
    spider_eyes: clamped(assets::mob::spider_eyes_png),
    zombie: clamped(assets::mob::zombie_png),
    pig_zombie: clamped(assets::mob::pigzombie_png),
    char: clamped(assets::mob::char_png),
    armor_cloth_1: clamped(assets::armor::cloth_1_png),
    armor_cloth_2: clamped(assets::armor::cloth_2_png),
    armor_chain_1: clamped(assets::armor::chain_1_png),
    armor_chain_2: clamped(assets::armor::chain_2_png),
    armor_iron_1: clamped(assets::armor::iron_1_png),
    armor_iron_2: clamped(assets::armor::iron_2_png),
    armor_diamond_1: clamped(assets::armor::diamond_1_png),
    armor_diamond_2: clamped(assets::armor::diamond_2_png),
    armor_gold_1: clamped(assets::armor::gold_1_png),
    armor_gold_2: clamped(assets::armor::gold_2_png),
    sun: clamped(assets::terrain::sun_png),
    moon: clamped(assets::terrain::moon_png),
    clouds: repeated(assets::environment::clouds_png),
    rain: repeated(assets::environment::rain_png),
    snow: repeated(assets::environment::snow_png),
    water: repeated(assets::misc::water_png),
    map_background: clamped(assets::misc::mapbg_png),
    map_icons: clamped(assets::misc::mapicons_png),
    pumpkin_blur: blurred(assets::misc::pumpkinblur_png),
    shadow: clamped(assets::misc::shadow_png),
}

fn atlas_from(
    gl: &mut dyn Gl,
    bytes: &[u8],
    resource: Resource,
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    let mut surfaces = atlas::Sdl3SurfaceSource;
    if resource.filter == Filter::Blur {
        return atlas::load_blurred(gl, &mut surfaces, bytes, desaturate);
    }
    if resource.filter == Filter::Mipmap {
        return atlas::load_mipmapped(gl, &mut surfaces, bytes, desaturate);
    }
    match resource.wrap {
        Wrap::Clamp => atlas::load(gl, &mut surfaces, bytes, desaturate),
        Wrap::Repeat => atlas::load_repeat(gl, &mut surfaces, bytes, desaturate),
    }
}

fn load_one(
    gl: &mut dyn Gl,
    archive: Option<&[u8]>,
    resource: Resource,
    desaturate: bool,
) -> Result<Atlas, AtlasError> {
    let Some(bytes) = archive else {
        return atlas_from(gl, resource.bytes, resource, desaturate);
    };

    let overridden = texture_pack::read_archive_entry(
        bytes,
        resource.path.as_bytes(),
        texture_pack::MAX_RESOURCE_BYTES,
    )
    .unwrap_or(None);
    let Some(replacement) = overridden else {
        return atlas_from(gl, resource.bytes, resource, desaturate);
    };

    atlas_from(&mut *gl, &replacement, resource, desaturate)
        .or_else(|_| atlas_from(gl, resource.bytes, resource, desaturate))
}

impl Textures {
    /// `Textures.openArchive`: the startup pack bytes, if a non-default pack
    /// name was chosen and its archive could be read.
    pub fn open_archive(dir: &std::path::Path, pack_name: &str) -> Option<Vec<u8>> {
        if pack_name == texture_pack::DEFAULT_NAME {
            return None;
        }
        texture_pack::read_archive(dir, pack_name).ok()
    }

    /// `Textures.armor`.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_paths_are_the_ones_the_original_reads_and_none_is_claimed_twice() {
        let names = Textures::field_names();
        for (index, name) in names.iter().enumerate() {
            for (other_index, other) in names.iter().enumerate() {
                if index != other_index {
                    assert_ne!(
                        Textures::resource_for(name).path,
                        Textures::resource_for(other).path
                    );
                }
            }
        }

        assert_eq!("terrain.png", Textures::resource_for("terrain").path);
        assert_eq!("particles.png", Textures::resource_for("particles").path);
        assert_eq!("gui/items.png", Textures::resource_for("items").path);
        assert_eq!("mob/char.png", Textures::resource_for("char").path);
    }

    #[test]
    fn the_pumpkin_overlay_is_the_one_texture_the_original_smooths() {
        let mut blurring: usize = 0;
        for name in Textures::field_names() {
            if Textures::resource_for(name).filter == Filter::Blur {
                blurring += 1;
                assert_eq!("misc/pumpkinblur.png", Textures::resource_for(name).path);
            }
        }
        assert_eq!(1, blurring);
    }
}
