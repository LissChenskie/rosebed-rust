//! PORT-STUB: the subset of `src/world/block.zig` that `chunk_mesher.zig`
//! touches. Types, constants and functions keep the Zig names (in snake_case)
//! and the Zig behavior; registry/hook machinery (defs, drops, ticking,
//! sounds, hardness) is not reproduced because the mesher never asks for it.
//!
//! `Block` is a real Rust `enum` here (the Zig one has a `_` fallback, but
//! every id the shimmed code can produce is named), with the exact Zig
//! discriminants.

#![allow(non_camel_case_types)]
#![allow(non_upper_case_globals)]

pub use super::Bounds;

use Block::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Side {
    down = 0,
    up = 1,
    north = 2,
    south = 3,
    west = 4,
    east = 5,
}

impl Side {
    pub const ALL: [Side; 6] = [
        Side::down,
        Side::up,
        Side::north,
        Side::south,
        Side::west,
        Side::east,
    ];

    pub fn step(self) -> [i32; 3] {
        match self {
            Side::down => [0, -1, 0],
            Side::up => [0, 1, 0],
            Side::north => [0, 0, -1],
            Side::south => [0, 0, 1],
            Side::west => [-1, 0, 0],
            Side::east => [1, 0, 0],
        }
    }

    /// `@backingInt(side)`: the declaration index.
    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    Air,
    Fire,
    Portal,
    Rock,
    Iron,
    Grass,
    Ground,
    Sand,
    Wood,
    Leaves,
    Plants,
    Sponge,
    Cloth,
    Glass,
    Tnt,
    Water,
    Lava,
    Snow,
    BuiltSnow,
    Ice,
    Clay,
    Pumpkin,
    Cactus,
    Circuits,
    Cake,
    Piston,
    Web,
}

impl Material {
    pub fn blocks_grass(self) -> bool {
        !matches!(
            self,
            Material::Air
                | Material::Fire
                | Material::Portal
                | Material::Plants
                | Material::Snow
                | Material::Circuits
        )
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    pub fn is_solid(self) -> bool {
        self.blocks_grass() && !self.is_liquid()
    }

    pub fn builds_normal_cube(self) -> bool {
        !matches!(
            self,
            Material::Air
                | Material::Fire
                | Material::Portal
                | Material::Plants
                | Material::Circuits
                | Material::Snow
                | Material::Water
                | Material::Lava
                | Material::Leaves
                | Material::Glass
                | Material::Tnt
                | Material::Ice
                | Material::Cactus
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cube,
    Cross,
    Fire,
    Portal,
    Torch,
    Door,
    Trapdoor,
    Stairs,
    Cake,
    Bed,
    Sign,
    Wire,
    Rail,
    Lever,
    Button,
    Ladder,
    Fence,
    Crops,
    Plate,
    Repeater,
    Piston,
    PistonHead,
    PistonMoving,
    Partial(f32),
}

impl Shape {
    pub fn height_scale(self) -> f32 {
        match self {
            Shape::Partial(height) => height,
            _ => 1.0,
        }
    }
}

/// `FaceTextures = std.EnumArray(Side, u8)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceTextures {
    tiles: [u8; 6],
}

impl FaceTextures {
    pub fn init_fill(tile: u8) -> FaceTextures {
        FaceTextures { tiles: [tile; 6] }
    }

    pub fn get(&self, side: Side) -> u8 {
        self.tiles[side.index()]
    }

    pub fn set(&mut self, side: Side, tile: u8) {
        self.tiles[side.index()] = tile;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileTurn {
    pub turns: u8,
    pub mirrored: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChestRing {
    pub north: Block,
    pub south: Block,
    pub west: Block,
    pub east: Block,
    pub north_west: Block,
    pub north_east: Block,
    pub south_west: Block,
    pub south_east: Block,
}

impl Default for Block {
    fn default() -> Block {
        Block::air
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Block {
    air = 0,
    stone = 1,
    grass = 2,
    dirt = 3,
    cobblestone = 4,
    planks = 5,
    sapling = 6,
    bedrock = 7,
    flowing_water = 8,
    stationary_water = 9,
    flowing_lava = 10,
    stationary_lava = 11,
    sand = 12,
    gravel = 13,
    ore_gold = 14,
    ore_iron = 15,
    ore_coal = 16,
    log = 17,
    leaves = 18,
    sponge = 19,
    glass = 20,
    ore_lapis = 21,
    block_lapis = 22,
    dispenser = 23,
    sandstone = 24,
    note_block = 25,
    bed = 26,
    rail_powered = 27,
    rail_detector = 28,
    piston_sticky = 29,
    web = 30,
    ladder = 65,
    tall_grass = 31,
    crops = 59,
    farmland = 60,
    fence = 85,
    locked_chest = 95,
    dead_bush = 32,
    piston = 33,
    piston_head = 34,
    wool = 35,
    piston_moving = 36,
    dandelion = 37,
    rose = 38,
    mushroom_brown = 39,
    mushroom_red = 40,
    block_gold = 41,
    block_iron = 42,
    slab_double = 43,
    slab = 44,
    brick = 45,
    tnt = 46,
    bookshelf = 47,
    cobblestone_mossy = 48,
    obsidian = 49,
    torch = 50,
    fire = 51,
    mob_spawner = 52,
    stairs_wood = 53,
    chest = 54,
    redstone_wire = 55,
    ore_diamond = 56,
    block_diamond = 57,
    workbench = 58,
    furnace = 61,
    burning_furnace = 62,
    sign_post = 63,
    door_wood = 64,
    rail = 66,
    stairs_cobblestone = 67,
    wall_sign = 68,
    lever = 69,
    pressure_plate_stone = 70,
    door_iron = 71,
    pressure_plate_planks = 72,
    ore_redstone = 73,
    ore_redstone_glowing = 74,
    torch_redstone_off = 75,
    torch_redstone_on = 76,
    button = 77,
    snow_layer = 78,
    ice = 79,
    snow_block = 80,
    cactus = 81,
    clay = 82,
    reed = 83,
    jukebox = 84,
    pumpkin = 86,
    netherrack = 87,
    soul_sand = 88,
    glowstone = 89,
    portal = 90,
    jack_o_lantern = 91,
    cake = 92,
    repeater_off = 93,
    repeater_on = 94,
    trapdoor = 96,
}

const full_cube_box: [Bounds; 1] = [Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 1.0, 1.0],
}];

impl Block {
    pub fn material(self) -> Material {
        match self {
            air => Material::Air,
            stone | cobblestone | cobblestone_mossy | bedrock | mob_spawner
            | stairs_cobblestone => Material::Rock,
            ore_gold | ore_iron | ore_coal | ore_lapis | ore_diamond | ore_redstone => {
                Material::Rock
            }
            ore_redstone_glowing | pressure_plate_stone => Material::Rock,
            block_lapis | sandstone | brick | obsidian | netherrack | glowstone => Material::Rock,
            slab | slab_double => Material::Rock,
            furnace | burning_furnace | dispenser => Material::Rock,
            block_gold | block_iron | block_diamond | door_iron => Material::Iron,
            grass => Material::Grass,
            dirt => Material::Ground,
            sand | gravel | soul_sand => Material::Sand,
            planks | log | note_block | bookshelf | workbench | jukebox | chest | door_wood
            | trapdoor | stairs_wood | sign_post | wall_sign => Material::Wood,
            pressure_plate_planks => Material::Wood,
            leaves => Material::Leaves,
            sponge => Material::Sponge,
            wool => Material::Cloth,
            glass => Material::Glass,
            tnt => Material::Tnt,
            ice => Material::Ice,
            snow_block => Material::BuiltSnow,
            sapling | tall_grass | dead_bush | dandelion | rose | mushroom_brown | mushroom_red
            | reed => Material::Plants,
            flowing_water | stationary_water => Material::Water,
            flowing_lava | stationary_lava => Material::Lava,
            snow_layer => Material::Snow,
            clay => Material::Clay,
            cactus => Material::Cactus,
            pumpkin | jack_o_lantern => Material::Pumpkin,
            bed => Material::Cloth,
            cake => Material::Cake,
            torch | torch_redstone_off | torch_redstone_on => Material::Circuits,
            redstone_wire | lever | button | repeater_off | repeater_on => Material::Circuits,
            rail | rail_powered | rail_detector | ladder => Material::Circuits,
            fence | locked_chest => Material::Wood,
            crops => Material::Plants,
            farmland => Material::Ground,
            fire => Material::Fire,
            portal => Material::Portal,
            piston | piston_sticky | piston_head | piston_moving => Material::Piston,
            _ => Material::Rock,
        }
    }

    pub fn shape(self) -> Shape {
        match self {
            sapling | tall_grass | dead_bush | dandelion | rose | mushroom_brown | mushroom_red
            | reed | web => Shape::Cross,
            fire => Shape::Fire,
            portal => Shape::Portal,
            torch | torch_redstone_off | torch_redstone_on => Shape::Torch,
            redstone_wire => Shape::Wire,
            rail | rail_powered | rail_detector => Shape::Rail,
            lever => Shape::Lever,
            button => Shape::Button,
            pressure_plate_stone | pressure_plate_planks => Shape::Plate,
            ladder => Shape::Ladder,
            fence => Shape::Fence,
            crops => Shape::Crops,
            farmland => Shape::Partial(15.0 / 16.0),
            repeater_off | repeater_on => Shape::Repeater,
            door_wood | door_iron => Shape::Door,
            trapdoor => Shape::Trapdoor,
            bed => Shape::Bed,
            sign_post | wall_sign => Shape::Sign,
            stairs_wood | stairs_cobblestone => Shape::Stairs,
            cake => Shape::Cake,
            snow_layer => Shape::Partial(0.125),
            slab => Shape::Partial(0.5),
            piston | piston_sticky => Shape::Piston,
            piston_head => Shape::PistonHead,
            piston_moving => Shape::PistonMoving,
            _ => Shape::Cube,
        }
    }

    pub fn is_cross(self) -> bool {
        self.shape() == Shape::Cross
    }

    pub fn is_door(self) -> bool {
        self.shape() == Shape::Door
    }

    pub fn is_trapdoor(self) -> bool {
        self.shape() == Shape::Trapdoor
    }

    pub fn is_sign(self) -> bool {
        self.shape() == Shape::Sign
    }

    pub fn is_repeater(self) -> bool {
        self.shape() == Shape::Repeater
    }

    pub fn is_cake(self) -> bool {
        self.shape() == Shape::Cake
    }

    pub fn is_stairs(self) -> bool {
        self.shape() == Shape::Stairs
    }

    pub fn height_scale(self) -> f32 {
        self.shape().height_scale()
    }

    pub fn side_inset(self) -> f32 {
        match self {
            cactus => 1.0 / 16.0,
            _ => 0.0,
        }
    }

    pub fn is_opaque(self) -> bool {
        self.material().blocks_grass()
    }

    pub fn is_liquid(self) -> bool {
        self.material().is_liquid()
    }

    pub fn is_solid(self) -> bool {
        self.material().is_solid()
    }

    pub fn is_opaque_cube(self) -> bool {
        match self {
            leaves | glass | ice | cactus | door_wood | door_iron | trapdoor | cake | bed => false,
            mob_spawner => false,
            sign_post | wall_sign => false,
            web | ladder | fence | crops | farmland => false,
            stairs_wood | stairs_cobblestone => false,
            slab => false,
            pressure_plate_stone | pressure_plate_planks => false,
            piston | piston_sticky | piston_head | piston_moving => false,
            _ => self.material().blocks_grass() && !self.material().is_liquid(),
        }
    }

    pub fn is_normal_cube(self) -> bool {
        if !self.material().builds_normal_cube() {
            return false;
        }
        self.shape() == Shape::Cube
    }

    pub fn is_breakable(self) -> bool {
        self == glass || self == ice
    }

    pub fn is_translucent(self) -> bool {
        self.material() == Material::Water || self == ice || self == portal
    }

    pub fn is_flammable(self) -> bool {
        matches!(
            self,
            planks | stairs_wood | log | leaves | bookshelf | tnt | tall_grass | wool | fence
        )
    }

    pub fn should_render_face(self, neighbor: Block, side: Side, fancy: bool) -> bool {
        if self.is_liquid() {
            if neighbor.material() == self.material() {
                return false;
            }
            if neighbor.material() == Material::Ice {
                return false;
            }
            if side == Side::up {
                return true;
            }
        }
        if self == leaves && !fancy && neighbor == leaves {
            return false;
        }
        if self.is_breakable() && neighbor == self {
            return false;
        }
        if self == slab || self == slab_double {
            if side == Side::up {
                return true;
            }
            if !neighbor.is_opaque_cube() {
                return side == Side::down || neighbor != self;
            }
            return false;
        }
        !neighbor.is_opaque_cube()
    }

    pub fn item_render_boxes(self) -> &'static [Bounds] {
        match self {
            cake => &cake_item_boxes,
            trapdoor => &trapdoor_item_boxes,
            slab => &slab_item_boxes,
            button => &button_item_boxes,
            pressure_plate_stone | pressure_plate_planks => &plate_item_boxes,
            stairs_wood | stairs_cobblestone => &stairs_item_boxes,
            fence => &fence_item_boxes,
            _ => &full_cube_box,
        }
    }

    pub fn face_textures(self) -> FaceTextures {
        match self {
            stone => uniform(1),
            grass => top_and_side(0, 2, 3),
            dirt => uniform(dirt_tile),
            planks => uniform(4),
            bedrock => uniform(17),
            flowing_water | stationary_water => top_and_side(205, 205, 206),
            flowing_lava | stationary_lava => top_and_side(237, 237, 238),
            sand => uniform(18),
            gravel => uniform(19),
            ore_gold => uniform(32),
            ore_iron => uniform(33),
            ore_coal => uniform(34),
            log => top_and_side(21, 21, 20),
            leaves => uniform(52),
            ore_lapis => uniform(160),
            ore_diamond => uniform(50),
            ore_redstone => uniform(51),
            clay => uniform(72),
            cactus => top_and_side(69, 71, 70),
            pumpkin => pumpkin_textures(self, pumpkin_default_facing),
            snow_layer => uniform(66),
            cobblestone => uniform(16),
            cobblestone_mossy => uniform(36),
            mob_spawner => uniform(65),
            sponge => uniform(48),
            glass => uniform(49),
            block_lapis => uniform(144),
            sandstone => top_and_side(176, 208, 192),
            note_block => uniform(74),
            wool => uniform(wool_tile(0)),
            block_gold => uniform(23),
            block_iron => uniform(22),
            brick => uniform(7),
            tnt => top_and_side(9, 10, 8),
            bookshelf => top_and_side(4, 4, 35),
            obsidian => uniform(37),
            torch => uniform(80),
            fire => uniform(31),
            ore_redstone_glowing => uniform(51),
            redstone_wire => uniform(wire_cross_tile),
            rail => uniform(rail_straight_tile),
            rail_powered => uniform(rail_powered_off_tile),
            rail_detector => uniform(rail_detector_tile),
            lever => uniform(lever_tile),
            button | pressure_plate_stone => uniform(1),
            pressure_plate_planks => uniform(4),
            torch_redstone_off => uniform(torch_redstone_off_tile),
            torch_redstone_on => uniform(torch_redstone_on_tile),
            repeater_off | repeater_on => repeater_textures(self),
            block_diamond => uniform(24),
            workbench => {
                let mut textures = FaceTextures::init_fill(0);
                textures.set(Side::down, 4);
                textures.set(Side::up, 43);
                textures.set(Side::north, 60);
                textures.set(Side::south, 59);
                textures.set(Side::west, 60);
                textures.set(Side::east, 59);
                textures
            }
            furnace | burning_furnace => furnace_textures(self, furnace_default_facing),
            dispenser => dispenser_textures(dispenser_default_facing),
            chest | locked_chest => chest_item_textures(),
            door_wood => uniform(door_bottom_tile),
            door_iron => uniform(door_bottom_tile + 1),
            trapdoor => uniform(trapdoor_tile),
            slab | slab_double => slab_textures(0),
            stairs_wood => uniform(4),
            stairs_cobblestone => uniform(16),
            ice => uniform(67),
            snow_block => uniform(66),
            jukebox => top_and_side(75, 74, 74),
            netherrack => uniform(103),
            ladder => uniform(83),
            fence => uniform(4),
            crops => uniform(crops_base_tile),
            farmland => farmland_textures(0),
            soul_sand => uniform(104),
            glowstone => uniform(105),
            portal => uniform(14),
            cake => cake_textures(0),
            bed => bed_textures(0),
            sign_post | wall_sign => uniform(sign_particle_tile),
            jack_o_lantern => pumpkin_textures(self, pumpkin_default_facing),
            piston | piston_sticky => piston_base_textures(self, piston_item_metadata),
            piston_head => piston_head_textures(piston_item_metadata),
            piston_moving => uniform(piston_side_tile),
            _ => uniform(0),
        }
    }

    pub fn cross_tile(self, metadata: u8) -> u8 {
        match self {
            sapling => match metadata & 3 {
                1 => 63,
                2 => 79,
                _ => 15,
            },
            tall_grass => {
                if metadata == 2 {
                    56
                } else {
                    39
                }
            }
            web => 11,
            dead_bush => 55,
            dandelion => 13,
            rose => 12,
            mushroom_brown => 29,
            mushroom_red => 28,
            reed => 73,
            _ => 0,
        }
    }
}

fn uniform(tile: u8) -> FaceTextures {
    FaceTextures::init_fill(tile)
}

fn top_and_side(top: u8, bottom: u8, side: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(0);
    textures.set(Side::down, bottom);
    textures.set(Side::up, top);
    textures.set(Side::north, side);
    textures.set(Side::south, side);
    textures.set(Side::west, side);
    textures.set(Side::east, side);
    textures
}

// ---------------------------------------------------------------------------
// Bounds and geometry helpers
// ---------------------------------------------------------------------------

pub const cactus_inset: f32 = 1.0 / 16.0;

pub const dirt_tile: u8 = 2;

pub const crops_base_tile: u8 = 88;
pub const crops_ripe: u8 = 7;

pub fn crops_tile(metadata: u8) -> u8 {
    crops_base_tile + metadata
}

pub const farmland_dry_tile: u8 = 87;
pub const farmland_wet_tile: u8 = 86;

pub fn farmland_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(dirt_tile);
    textures.set(
        Side::up,
        if metadata > 0 {
            farmland_wet_tile
        } else {
            farmland_dry_tile
        },
    );
    textures
}

pub const fence_post_bounds: Bounds = Bounds {
    min: [6.0 / 16.0, 0.0, 6.0 / 16.0],
    max: [10.0 / 16.0, 1.0, 10.0 / 16.0],
};

pub fn fence_rail_bounds(upper: bool, along_x: bool, links_low: bool, links_high: bool) -> Bounds {
    let bottom: f32 = if upper { 12.0 / 16.0 } else { 6.0 / 16.0 };
    let top = bottom + 3.0 / 16.0;
    let low: f32 = if links_low { 0.0 } else { 7.0 / 16.0 };
    let high: f32 = if links_high { 1.0 } else { 9.0 / 16.0 };
    if along_x {
        Bounds {
            min: [low, bottom, 7.0 / 16.0],
            max: [high, top, 9.0 / 16.0],
        }
    } else {
        Bounds {
            min: [7.0 / 16.0, bottom, low],
            max: [9.0 / 16.0, top, high],
        }
    }
}

pub const portal_thickness: f32 = 2.0 / 16.0;

pub fn portal_bounds(spans_x: bool) -> Bounds {
    if spans_x {
        Bounds {
            min: [0.0, 0.0, 0.5 - portal_thickness],
            max: [1.0, 1.0, 0.5 + portal_thickness],
        }
    } else {
        Bounds {
            min: [0.5 - portal_thickness, 0.0, 0.0],
            max: [0.5 + portal_thickness, 1.0, 1.0],
        }
    }
}

// ---------------------------------------------------------------------------
// Doors
// ---------------------------------------------------------------------------

pub const door_open_bit: u8 = 4;
pub const door_top_bit: u8 = 8;
pub const door_thickness: f32 = 3.0 / 16.0;
const door_bottom_tile: u8 = 97;
const door_tile_row: u8 = 16;

pub fn door_state(metadata: u8) -> u8 {
    if metadata & door_open_bit == 0 {
        metadata.wrapping_sub(1) & 0xF & 3
    } else {
        metadata & 3
    }
}

pub fn door_is_top(metadata: u8) -> bool {
    metadata & door_top_bit != 0
}

pub fn door_is_open(metadata: u8) -> bool {
    metadata & door_open_bit != 0
}

pub fn door_bounds(metadata: u8) -> Bounds {
    match door_state(metadata) {
        0 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, door_thickness],
        },
        1 => Bounds {
            min: [1.0 - door_thickness, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        2 => Bounds {
            min: [0.0, 0.0, 1.0 - door_thickness],
            max: [1.0, 1.0, 1.0],
        },
        _ => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [door_thickness, 1.0, 1.0],
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorFace {
    pub tile: u8,
    pub mirrored: bool,
}

pub fn door_face_tile(id: Block, side: Side, metadata: u8) -> DoorFace {
    let bottom: u8 = if id == door_iron {
        door_bottom_tile + 1
    } else {
        door_bottom_tile
    };
    if side == Side::down || side == Side::up {
        return DoorFace {
            tile: bottom,
            mirrored: false,
        };
    }

    let state = door_state(metadata);
    let index = side.index() as u8;
    if (state == 0 || state == 2) != (index <= Side::south.index() as u8) {
        return DoorFace {
            tile: bottom,
            mirrored: false,
        };
    }

    let opened: u8 = if door_is_open(metadata) { 1 } else { 0 };
    let turned = state / 2 + ((index & 1) ^ state) + opened;
    DoorFace {
        tile: if door_is_top(metadata) {
            bottom - door_tile_row
        } else {
            bottom
        },
        mirrored: turned & 1 != 0,
    }
}

// ---------------------------------------------------------------------------
// Trapdoors
// ---------------------------------------------------------------------------

pub const trapdoor_open_bit: u8 = 4;
pub const trapdoor_thickness: f32 = 3.0 / 16.0;
const trapdoor_tile: u8 = 84;

const trapdoor_item_boxes: [Bounds; 1] = [Bounds {
    min: [0.0, 0.5 - trapdoor_thickness / 2.0, 0.0],
    max: [1.0, 0.5 + trapdoor_thickness / 2.0, 1.0],
}];

pub fn trapdoor_is_open(metadata: u8) -> bool {
    metadata & trapdoor_open_bit != 0
}

pub fn trapdoor_bounds(metadata: u8) -> Bounds {
    if !trapdoor_is_open(metadata) {
        return Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, trapdoor_thickness, 1.0],
        };
    }
    match metadata & 3 {
        0 => Bounds {
            min: [0.0, 0.0, 1.0 - trapdoor_thickness],
            max: [1.0, 1.0, 1.0],
        },
        1 => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, trapdoor_thickness],
        },
        2 => Bounds {
            min: [1.0 - trapdoor_thickness, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        _ => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [trapdoor_thickness, 1.0, 1.0],
        },
    }
}

// ---------------------------------------------------------------------------
// Stairs
// ---------------------------------------------------------------------------

const stairs_item_boxes: [Bounds; 2] = [
    Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 0.5],
    },
    Bounds {
        min: [0.0, 0.0, 0.5],
        max: [1.0, 0.5, 1.0],
    },
];

pub fn stairs_boxes(metadata: u8) -> [Bounds; 2] {
    match metadata & 3 {
        0 => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [0.5, 0.5, 1.0],
            },
            Bounds {
                min: [0.5, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            },
        ],
        1 => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [0.5, 1.0, 1.0],
            },
            Bounds {
                min: [0.5, 0.0, 0.0],
                max: [1.0, 0.5, 1.0],
            },
        ],
        2 => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 0.5, 0.5],
            },
            Bounds {
                min: [0.0, 0.0, 0.5],
                max: [1.0, 1.0, 1.0],
            },
        ],
        _ => [
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, 0.5],
            },
            Bounds {
                min: [0.0, 0.0, 0.5],
                max: [1.0, 0.5, 1.0],
            },
        ],
    }
}

const fence_item_boxes: [Bounds; 4] = [
    Bounds {
        min: [0.5 - 2.0 / 16.0, 0.0, 0.0],
        max: [0.5 + 2.0 / 16.0, 1.0, 4.0 / 16.0],
    },
    Bounds {
        min: [0.5 - 2.0 / 16.0, 0.0, 1.0 - 4.0 / 16.0],
        max: [0.5 + 2.0 / 16.0, 1.0, 1.0],
    },
    Bounds {
        min: [0.5 - 1.0 / 16.0, 1.0 - 3.0 / 16.0, -2.0 / 16.0],
        max: [0.5 + 1.0 / 16.0, 1.0 - 1.0 / 16.0, 1.0 + 2.0 / 16.0],
    },
    Bounds {
        min: [0.5 - 1.0 / 16.0, 0.5 - 3.0 / 16.0, -2.0 / 16.0],
        max: [0.5 + 1.0 / 16.0, 0.5 - 1.0 / 16.0, 1.0 + 2.0 / 16.0],
    },
];

const slab_item_boxes: [Bounds; 1] = [Bounds {
    min: [0.0, 0.0, 0.0],
    max: [1.0, 0.5, 1.0],
}];

// ---------------------------------------------------------------------------
// Cake
// ---------------------------------------------------------------------------

pub const cake_margin: f32 = 1.0 / 16.0;
pub const cake_height: f32 = 0.5;
pub const cake_slices: usize = 6;

pub fn cake_eaten(metadata: u8) -> f32 {
    (1.0 + f32::from(metadata) * 2.0) / 16.0
}

pub fn cake_bounds(metadata: u8) -> Bounds {
    Bounds {
        min: [cake_eaten(metadata), 0.0, cake_margin],
        max: [1.0 - cake_margin, cake_height, 1.0 - cake_margin],
    }
}

const cake_item_boxes: [Bounds; 1] = [Bounds {
    min: [cake_margin, 0.0, cake_margin],
    max: [1.0 - cake_margin, cake_height, 1.0 - cake_margin],
}];

const cake_tile: u8 = 121;

pub fn cake_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(0);
    textures.set(Side::down, cake_tile + 3);
    textures.set(Side::up, cake_tile);
    textures.set(Side::north, cake_tile + 1);
    textures.set(Side::south, cake_tile + 1);
    textures.set(Side::west, cake_tile + 1);
    textures.set(Side::east, cake_tile + 1);
    if metadata > 0 {
        textures.set(Side::west, cake_tile + 2);
    }
    textures
}

// ---------------------------------------------------------------------------
// Beds
// ---------------------------------------------------------------------------

pub const bed_facing_mask: u8 = 3;
pub const bed_occupied_bit: u8 = 4;
pub const bed_pillow_bit: u8 = 8;

pub const bed_height: f32 = 9.0 / 16.0;
pub const bed_leg_height: f32 = 3.0 / 16.0;

pub fn bed_facing(metadata: u8) -> u8 {
    metadata & bed_facing_mask
}

pub fn bed_is_pillow(metadata: u8) -> bool {
    metadata & bed_pillow_bit != 0
}

pub fn bed_step(facing: u8) -> [i32; 2] {
    match facing {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

const bed_side_lookup: [[u8; 6]; 4] = [
    [1, 0, 3, 2, 5, 4],
    [1, 0, 5, 4, 2, 3],
    [1, 0, 2, 3, 4, 5],
    [1, 0, 4, 5, 3, 2],
];

const bed_tile: u8 = 134;

pub fn bed_tile_for_side(side: Side, metadata: u8) -> u8 {
    if side == Side::down {
        return 4;
    }

    let turned = bed_side_lookup[bed_facing(metadata) as usize][side.index()];
    if bed_is_pillow(metadata) {
        if turned == 2 {
            return bed_tile + 2 + 16;
        }
        if turned == 5 || turned == 4 {
            return bed_tile + 1 + 16;
        }
        return bed_tile + 1;
    }
    if turned == 3 {
        return bed_tile - 1 + 16;
    }
    if turned == 5 || turned == 4 {
        return bed_tile + 16;
    }
    bed_tile
}

pub fn bed_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(0);
    for side in Side::ALL {
        textures.set(side, bed_tile_for_side(side, metadata));
    }
    textures
}

// ---------------------------------------------------------------------------
// Slabs
// ---------------------------------------------------------------------------

pub const slab_stone: u8 = 0;
pub const slab_sandstone: u8 = 1;
pub const slab_wood: u8 = 2;
pub const slab_cobblestone: u8 = 3;

pub fn slab_textures(metadata: u8) -> FaceTextures {
    match metadata {
        slab_sandstone => top_and_side(176, 208, 192),
        slab_wood => uniform(4),
        slab_cobblestone => uniform(16),
        _ => top_and_side(6, 6, 5),
    }
}

// ---------------------------------------------------------------------------
// Pistons
// ---------------------------------------------------------------------------

pub const piston_item_metadata: u8 = 1;
pub const piston_top_sticky_tile: u8 = 106;
pub const piston_top_tile: u8 = 107;
pub const piston_side_tile: u8 = 108;
pub const piston_back_tile: u8 = 109;
pub const piston_inner_tile: u8 = 110;

pub const piston_facing_mask: u8 = 7;
pub const piston_flag: u8 = 8;
pub const piston_head_depth: f32 = 4.0 / 16.0;
pub const piston_shaft_half: f32 = 2.0 / 16.0;

fn opposite_side(side: Side) -> Side {
    match side {
        Side::down => Side::up,
        Side::up => Side::down,
        Side::north => Side::south,
        Side::south => Side::north,
        Side::west => Side::east,
        Side::east => Side::west,
    }
}

pub fn piston_facing(metadata: u8) -> Side {
    match metadata & piston_facing_mask {
        0 => Side::down,
        1 => Side::up,
        2 => Side::north,
        3 => Side::south,
        4 => Side::west,
        _ => Side::east,
    }
}

pub fn piston_facing_value(side: Side) -> u8 {
    match side {
        Side::down => 0,
        Side::up => 1,
        Side::north => 2,
        Side::south => 3,
        Side::west => 4,
        Side::east => 5,
    }
}

pub fn piston_extended(metadata: u8) -> bool {
    metadata & piston_flag != 0
}

fn shrunk_towards(side: Side, depth: f32) -> Bounds {
    match side {
        Side::down => Bounds {
            min: [0.0, depth, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        Side::up => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0 - depth, 1.0],
        },
        Side::north => Bounds {
            min: [0.0, 0.0, depth],
            max: [1.0, 1.0, 1.0],
        },
        Side::south => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0 - depth],
        },
        Side::west => Bounds {
            min: [depth, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
        Side::east => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0 - depth, 1.0, 1.0],
        },
    }
}

pub fn piston_base_bounds(metadata: u8) -> Bounds {
    if !piston_extended(metadata) {
        return Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        };
    }
    shrunk_towards(piston_facing(metadata), piston_head_depth)
}

pub fn piston_head_plate_bounds(metadata: u8) -> Bounds {
    let facing = piston_facing(metadata);
    let opposite = opposite_side(facing);
    shrunk_towards(opposite, 1.0 - piston_head_depth)
}

pub fn piston_side_turn(facing: Side, face: Side) -> TileTurn {
    match facing {
        Side::up => TileTurn::default(),
        Side::down => match face {
            Side::down | Side::up => TileTurn::default(),
            _ => TileTurn {
                turns: 2,
                mirrored: false,
            },
        },
        Side::north => match face {
            Side::down | Side::up | Side::north | Side::south => TileTurn::default(),
            Side::west => TileTurn {
                turns: 3,
                mirrored: false,
            },
            Side::east => TileTurn {
                turns: 3,
                mirrored: true,
            },
        },
        Side::south => match face {
            Side::down | Side::up => TileTurn {
                turns: 2,
                mirrored: false,
            },
            Side::north | Side::south => TileTurn::default(),
            Side::west => TileTurn {
                turns: 1,
                mirrored: false,
            },
            Side::east => TileTurn {
                turns: 1,
                mirrored: true,
            },
        },
        Side::west => match face {
            Side::down | Side::up | Side::south => TileTurn {
                turns: 3,
                mirrored: false,
            },
            Side::north => TileTurn {
                turns: 3,
                mirrored: true,
            },
            Side::west | Side::east => TileTurn::default(),
        },
        Side::east => match face {
            Side::down | Side::up | Side::south => TileTurn {
                turns: 1,
                mirrored: false,
            },
            Side::north => TileTurn {
                turns: 1,
                mirrored: true,
            },
            Side::west | Side::east => TileTurn::default(),
        },
    }
}

pub fn piston_base_textures(id: Block, metadata: u8) -> FaceTextures {
    let facing = piston_facing(metadata);
    let mut textures = FaceTextures::init_fill(piston_side_tile);
    textures.set(opposite_side(facing), piston_back_tile);
    textures.set(
        facing,
        if piston_extended(metadata) {
            piston_inner_tile
        } else if id == piston_sticky {
            piston_top_sticky_tile
        } else {
            piston_top_tile
        },
    );
    textures
}

pub fn piston_head_textures(metadata: u8) -> FaceTextures {
    let facing = piston_facing(metadata);
    let mut textures = FaceTextures::init_fill(piston_side_tile);
    textures.set(opposite_side(facing), piston_top_tile);
    textures.set(
        facing,
        if metadata & piston_flag != 0 {
            piston_top_sticky_tile
        } else {
            piston_top_tile
        },
    );
    textures
}

// ---------------------------------------------------------------------------
// Rails
// ---------------------------------------------------------------------------

pub const rail_straight_tile: u8 = 128;
pub const rail_curved_tile: u8 = 112;
pub const rail_powered_off_tile: u8 = 163;
pub const rail_powered_on_tile: u8 = 179;
pub const rail_detector_tile: u8 = 195;
pub const rail_flag_bit: u8 = 8;
pub const rail_shape_mask: u8 = 7;

pub fn rail_shape(id: Block, metadata: u8) -> u8 {
    if id == rail_powered || id == rail_detector {
        metadata & rail_shape_mask
    } else {
        metadata
    }
}

pub fn rail_tile(id: Block, metadata: u8) -> u8 {
    match id {
        rail_powered => {
            if metadata & rail_flag_bit == 0 {
                rail_powered_off_tile
            } else {
                rail_powered_on_tile
            }
        }
        rail_detector => rail_detector_tile,
        _ => {
            if metadata >= 6 {
                rail_curved_tile
            } else {
                rail_straight_tile
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Furnaces, dispensers, pumpkins, chests
// ---------------------------------------------------------------------------

const furnace_side_tile: u8 = 45;
const furnace_top_tile: u8 = 62;
const furnace_front_tile: u8 = 44;
const furnace_front_lit_tile: u8 = 61;
pub const furnace_default_facing: u8 = Side::south.index() as u8;

pub fn furnace_facing(metadata: u8) -> Side {
    match metadata {
        m if m == Side::north.index() as u8
            || m == Side::west.index() as u8
            || m == Side::east.index() as u8 =>
        {
            Side::ALL[m as usize]
        }
        _ => Side::south,
    }
}

pub fn furnace_textures(id: Block, metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(furnace_side_tile);
    textures.set(Side::down, furnace_top_tile);
    textures.set(Side::up, furnace_top_tile);
    textures.set(
        furnace_facing(metadata),
        if id == burning_furnace {
            furnace_front_lit_tile
        } else {
            furnace_front_tile
        },
    );
    textures
}

const dispenser_side_tile: u8 = 45;
const dispenser_top_tile: u8 = 62;
const dispenser_front_tile: u8 = 46;
pub const dispenser_default_facing: u8 = Side::south.index() as u8;

pub fn dispenser_textures(metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(dispenser_side_tile);
    textures.set(Side::down, dispenser_top_tile);
    textures.set(Side::up, dispenser_top_tile);
    if metadata >= Side::north.index() as u8 && metadata <= Side::east.index() as u8 {
        textures.set(Side::ALL[metadata as usize], dispenser_front_tile);
    }
    textures
}

const pumpkin_top_tile: u8 = 102;
const pumpkin_side_tile: u8 = 118;
const pumpkin_face_tile: u8 = 119;
const pumpkin_face_lit_tile: u8 = 120;
pub const pumpkin_default_facing: u8 = 0;

pub fn pumpkin_facing(metadata: u8) -> Option<Side> {
    match metadata {
        0 => Some(Side::south),
        1 => Some(Side::west),
        2 => Some(Side::north),
        3 => Some(Side::east),
        _ => None,
    }
}

pub fn pumpkin_textures(id: Block, metadata: u8) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(pumpkin_side_tile);
    textures.set(Side::down, pumpkin_top_tile);
    textures.set(Side::up, pumpkin_top_tile);
    if let Some(facing) = pumpkin_facing(metadata) {
        textures.set(
            facing,
            if id == jack_o_lantern {
                pumpkin_face_lit_tile
            } else {
                pumpkin_face_tile
            },
        );
    }
    textures
}

const chest_top_tile: u8 = 25;
const chest_side_tile: u8 = 26;
const chest_front_tile: u8 = 27;
const chest_large_front_tile: u8 = 42;
const chest_large_back_tile: u8 = 58;

fn chest_item_textures() -> FaceTextures {
    let mut textures = FaceTextures::init_fill(chest_side_tile);
    textures.set(Side::down, chest_top_tile);
    textures.set(Side::up, chest_top_tile);
    textures.set(Side::south, chest_front_tile);
    textures
}

fn lone_chest_front(ring: ChestRing) -> Side {
    let mut front = Side::south;
    if ring.north.is_opaque_cube() && !ring.south.is_opaque_cube() {
        front = Side::south;
    }
    if ring.south.is_opaque_cube() && !ring.north.is_opaque_cube() {
        front = Side::north;
    }
    if ring.west.is_opaque_cube() && !ring.east.is_opaque_cube() {
        front = Side::east;
    }
    if ring.east.is_opaque_cube() && !ring.west.is_opaque_cube() {
        front = Side::west;
    }
    front
}

pub fn locked_chest_textures(ring: ChestRing) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(chest_side_tile);
    textures.set(Side::down, chest_top_tile);
    textures.set(Side::up, chest_top_tile);
    textures.set(lone_chest_front(ring), chest_front_tile);
    textures
}

fn chest_tile(ring: ChestRing, side: Side) -> u8 {
    if side == Side::up || side == Side::down {
        return chest_top_tile;
    }

    let paired_north = ring.north == chest;
    let paired_south = ring.south == chest;
    let paired_west = ring.west == chest;
    let paired_east = ring.east == chest;

    if !paired_north && !paired_south {
        if !paired_west && !paired_east {
            return if side == lone_chest_front(ring) {
                chest_front_tile
            } else {
                chest_side_tile
            };
        }

        if side != Side::west && side != Side::east {
            let behind_north = if paired_west {
                ring.north_west
            } else {
                ring.north_east
            };
            let behind_south = if paired_west {
                ring.south_west
            } else {
                ring.south_east
            };
            let mut half: u8 = if paired_west { 1 } else { 0 };
            if side == Side::south {
                half = 1 - half;
            }

            let mut front = Side::south;
            if (ring.north.is_opaque_cube() || behind_north.is_opaque_cube())
                && !ring.south.is_opaque_cube()
                && !behind_south.is_opaque_cube()
            {
                front = Side::south;
            }
            if (ring.south.is_opaque_cube() || behind_south.is_opaque_cube())
                && !ring.north.is_opaque_cube()
                && !behind_north.is_opaque_cube()
            {
                front = Side::north;
            }

            let base = if side == front {
                chest_large_front_tile
            } else {
                chest_large_back_tile
            };
            return base - half;
        }

        return chest_side_tile;
    }

    if side != Side::north && side != Side::south {
        let behind_west = if paired_north {
            ring.north_west
        } else {
            ring.south_west
        };
        let behind_east = if paired_north {
            ring.north_east
        } else {
            ring.south_east
        };
        let mut half: u8 = if paired_north { 1 } else { 0 };
        if side == Side::west {
            half = 1 - half;
        }

        let mut front = Side::east;
        if (ring.west.is_opaque_cube() || behind_west.is_opaque_cube())
            && !ring.east.is_opaque_cube()
            && !behind_east.is_opaque_cube()
        {
            front = Side::east;
        }
        if (ring.east.is_opaque_cube() || behind_east.is_opaque_cube())
            && !ring.west.is_opaque_cube()
            && !behind_west.is_opaque_cube()
        {
            front = Side::west;
        }

        let base = if side == front {
            chest_large_front_tile
        } else {
            chest_large_back_tile
        };
        return base - half;
    }

    chest_side_tile
}

pub fn chest_textures(ring: ChestRing) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(chest_side_tile);
    for side in Side::ALL {
        textures.set(side, chest_tile(ring, side));
    }
    textures
}

// ---------------------------------------------------------------------------
// Wire, lever, repeater
// ---------------------------------------------------------------------------

pub const wire_particle_tint: [u8; 3] = [128, 0, 0];
pub const wire_cross_tile: u8 = 164;
pub const wire_line_tile: u8 = 165;
pub const lever_tile: u8 = 96;
pub const cobblestone_tile: u8 = 16;
pub const torch_redstone_off_tile: u8 = 115;
pub const torch_redstone_on_tile: u8 = 99;
const repeater_top_off_tile: u8 = 131;
const repeater_top_on_tile: u8 = 147;
const repeater_side_tile: u8 = 5;

pub const power_bit: u8 = 8;
pub const facing_mask: u8 = 7;

pub fn is_powered(metadata: u8) -> bool {
    metadata & power_bit != 0
}

pub const repeater_height: f32 = 2.0 / 16.0;

pub fn repeater_textures(id: Block) -> FaceTextures {
    let mut textures = FaceTextures::init_fill(repeater_side_tile);
    let on = id == repeater_on;
    textures.set(
        Side::down,
        if on {
            torch_redstone_on_tile
        } else {
            torch_redstone_off_tile
        },
    );
    textures.set(
        Side::up,
        if on {
            repeater_top_on_tile
        } else {
            repeater_top_off_tile
        },
    );
    textures
}

pub fn repeater_facing(metadata: u8) -> u8 {
    metadata & 3
}

pub fn repeater_delay(metadata: u8) -> u8 {
    (metadata & 12) >> 2
}

pub const repeater_torch_offsets: [f32; 4] = [-1.0 / 16.0, 1.0 / 16.0, 3.0 / 16.0, 5.0 / 16.0];

pub fn lever_base_bounds(metadata: u8) -> Bounds {
    let half: f32 = 0.25;
    let side: f32 = 3.0 / 16.0;
    let depth: f32 = 3.0 / 16.0;
    match metadata & facing_mask {
        1 => Bounds {
            min: [0.0, 0.5 - half, 0.5 - side],
            max: [depth, 0.5 + half, 0.5 + side],
        },
        2 => Bounds {
            min: [1.0 - depth, 0.5 - half, 0.5 - side],
            max: [1.0, 0.5 + half, 0.5 + side],
        },
        3 => Bounds {
            min: [0.5 - side, 0.5 - half, 0.0],
            max: [0.5 + side, 0.5 + half, depth],
        },
        4 => Bounds {
            min: [0.5 - side, 0.5 - half, 1.0 - depth],
            max: [0.5 + side, 0.5 + half, 1.0],
        },
        6 => Bounds {
            min: [0.5 - half, 0.0, 0.5 - side],
            max: [0.5 + half, depth, 0.5 + side],
        },
        _ => Bounds {
            min: [0.5 - side, 0.0, 0.5 - half],
            max: [0.5 + side, depth, 0.5 + half],
        },
    }
}

pub fn button_bounds(metadata: u8) -> Bounds {
    let low: f32 = 6.0 / 16.0;
    let high: f32 = 10.0 / 16.0;
    let half: f32 = 3.0 / 16.0;
    let depth: f32 = if is_powered(metadata) {
        1.0 / 16.0
    } else {
        2.0 / 16.0
    };
    match metadata & facing_mask {
        1 => Bounds {
            min: [0.0, low, 0.5 - half],
            max: [depth, high, 0.5 + half],
        },
        2 => Bounds {
            min: [1.0 - depth, low, 0.5 - half],
            max: [1.0, high, 0.5 + half],
        },
        3 => Bounds {
            min: [0.5 - half, low, 0.0],
            max: [0.5 + half, high, depth],
        },
        _ => Bounds {
            min: [0.5 - half, low, 1.0 - depth],
            max: [0.5 + half, high, 1.0],
        },
    }
}

const button_item_boxes: [Bounds; 1] = [Bounds {
    min: [0.5 - 3.0 / 16.0, 0.5 - 2.0 / 16.0, 0.5 - 2.0 / 16.0],
    max: [0.5 + 3.0 / 16.0, 0.5 + 2.0 / 16.0, 0.5 + 2.0 / 16.0],
}];

const plate_item_boxes: [Bounds; 1] = [Bounds {
    min: [0.0, 0.5 - 2.0 / 16.0, 0.0],
    max: [1.0, 0.5 + 2.0 / 16.0, 1.0],
}];

pub fn plate_bounds(metadata: u8) -> Bounds {
    let margin: f32 = 1.0 / 16.0;
    let height: f32 = if metadata == 1 {
        1.0 / 32.0
    } else {
        1.0 / 16.0
    };
    Bounds {
        min: [margin, 0.0, margin],
        max: [1.0 - margin, height, 1.0 - margin],
    }
}

// ---------------------------------------------------------------------------
// Grass, leaves, wool, logs
// ---------------------------------------------------------------------------

pub fn leaf_tile(metadata: u8, fancy: bool) -> u8 {
    let base: u8 = if fancy { 52 } else { 53 };
    if metadata & 3 == 1 { base + 80 } else { base }
}

pub fn wool_tile(metadata: u8) -> u8 {
    if metadata == 0 {
        return 64;
    }
    let inverted: u8 = 15 - (metadata & 0xF);
    113 + ((inverted & 8) >> 3) + (inverted & 7) * 16
}

pub const grass_side_tile: u8 = 3;
pub const grass_side_overlay_tile: u8 = 38;
const snow_side_tile: u8 = 68;

pub fn grass_side_tile_for(above: Block) -> u8 {
    match above.material() {
        Material::Snow | Material::BuiltSnow => snow_side_tile,
        _ => grass_side_tile,
    }
}

pub fn log_side_tile(metadata: u8) -> u8 {
    match metadata {
        1 => 116,
        2 => 117,
        _ => 20,
    }
}

pub const sign_particle_tile: u8 = 4;
