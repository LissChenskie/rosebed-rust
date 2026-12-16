//! Port of `src/world/map.zig`.
//!
//! A map is a 128x128 canvas of shaded palette bytes. Every byte packs a
//! `MapColor` tone in the upper six bits and a shade (0..2) in the low two:
//! `tone * 4 + shade`. Terrain columns are sampled around the holder, written
//! into the canvas and flagged per viewer so each client only receives the
//! column slices it still needs.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt;

pub const width: i32 = 128;
pub const height: i32 = 128;
pub const area: usize = (width * height) as usize;

pub const default_scale: u8 = 3;
pub const max_scale: u8 = 4;
pub const marker_reach: f32 = 64.0;
const marker_period: i32 = 4;
const columns_per_send: usize = 10;
const column_stride: i32 = 11;

/// `Payload` is an `enum(u8)` with a `_` fallback in Zig; anything that is not
/// a known kind is simply ignored by `apply_payload`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payload {
    Columns = 0,
    Markers = 1,
}

impl Payload {
    pub fn from_u8(value: u8) -> Option<Payload> {
        match value {
            0 => Some(Payload::Columns),
            1 => Some(Payload::Markers),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marker {
    pub icon: u8,
    pub x: i8,
    pub z: i8,
    pub rotation: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewerState {
    pub id: u32,
    pub x: f64,
    pub z: f64,
    pub dimension: Dimension,
    pub alive: bool,
    pub holding: bool,
}

#[derive(Clone, Debug)]
pub struct Viewer {
    pub id: u32,
    pub min_row: [i32; width as usize],
    pub max_row: [i32; width as usize],
    pub column_cursor: i32,
    pub marker_countdown: i32,
    pub last_markers: Vec<u8>,
}

impl Viewer {
    fn new(id: u32) -> Viewer {
        Viewer {
            id,
            min_row: [0; width as usize],
            max_row: [height - 1; width as usize],
            column_cursor: 0,
            marker_countdown: 0,
            last_markers: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct MapData {
    pub id: i16,
    pub center_x: i32,
    pub center_z: i32,
    pub dimension: Dimension,
    pub scale: u8,
    pub colors: [u8; area],
    pub stripe: i32,
    pub markers: Vec<Marker>,
    pub viewers: Vec<Viewer>,
    pub dirty: bool,
}

impl Default for MapData {
    fn default() -> MapData {
        MapData {
            id: 0,
            center_x: 0,
            center_z: 0,
            dimension: Dimension::default(),
            scale: default_scale,
            colors: [0; area],
            stripe: 0,
            markers: Vec::new(),
            viewers: Vec::new(),
            dirty: false,
        }
    }
}

impl MapData {
    pub fn new(id: i16) -> MapData {
        MapData {
            id,
            ..MapData::default()
        }
    }

    // Zig's `deinit` only releases the allocator-owned lists; Rust drops
    // those automatically, so there is nothing to port.

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    fn touch_column(&mut self, column: i32, first_row: i32, last_row: i32) {
        self.mark_dirty();
        let at = column as usize;
        for viewer in &mut self.viewers {
            if viewer.min_row[at] < 0 || viewer.min_row[at] > first_row {
                viewer.min_row[at] = first_row;
            }
            if viewer.max_row[at] < 0 || viewer.max_row[at] < last_row {
                viewer.max_row[at] = last_row;
            }
        }
    }

    pub fn update_colors(&mut self, world_map: &World, world_type: Dimension, at_x: f64, at_z: f64) {
        if world_type != self.dimension {
            return;
        }
        let has_sky = world_type.has_sky();

        let step: i32 = 1 << self.scale;
        let player_column = floor_double(at_x - self.center_x as f64) / step + width / 2;
        let player_row = floor_double(at_z - self.center_z as f64) / step + height / 2;
        let mut radius = width / step;
        if !has_sky {
            radius /= 2;
        }

        self.stripe += 1;

        for column in (player_column - radius + 1)..(player_column + radius) {
            if (column & 15) != (self.stripe & 15) {
                continue;
            }

            let mut first_row: i32 = 255;
            let mut last_row: i32 = 0;
            let mut previous_height: f64 = 0.0;

            for row in (player_row - radius - 1)..(player_row + radius) {
                if column < 0 || row < -1 || column >= width || row >= height {
                    continue;
                }

                let dx = column - player_column;
                let dz = row - player_row;
                let fringe = dx * dx + dz * dz > (radius - 2) * (radius - 2);
                let world_x = (self.center_x / step + column - width / 2) * step;
                let world_z = (self.center_z / step + row - height / 2) * step;

                let mut histogram = [0i32; 256];
                let mut depth: i32 = 0;
                let mut height_sum: f64 = 0.0;

                if !has_sky {
                    let mut hash: i32 = world_x.wrapping_add(world_z.wrapping_mul(231871));
                    hash = hash
                        .wrapping_mul(hash)
                        .wrapping_mul(31287121)
                        .wrapping_add(hash.wrapping_mul(11));
                    if (hash >> 20) & 1 == 0 {
                        histogram[Block::dirt.0 as usize] += 10;
                    } else {
                        histogram[Block::stone.0 as usize] += 10;
                    }
                    height_sum = 100.0;
                } else {
                    let samples: f64 = (step * step) as f64;
                    for sx in 0..step {
                        for sz in 0..step {
                            let sampled = sample_column(world_map, world_x + sx, world_z + sz, &mut depth);
                            height_sum += sampled.top as f64 / samples;
                            histogram[sampled.id.0 as usize] += 1;
                        }
                    }
                }

                depth /= step * step;

                let mut best_count: i32 = 0;
                let mut best_id: usize = 0;
                for (id, &count) in histogram.iter().enumerate() {
                    if count > best_count {
                        best_id = id;
                        best_count = count;
                    }
                }

                let checker = ((column + row) & 1) as f64;
                let mut relief =
                    (height_sum - previous_height) * 4.0 / (step + 4) as f64 + (checker - 0.5) * 0.4;
                let mut shade: u8 = 1;
                if relief > 0.6 {
                    shade = 2;
                }
                if relief < -0.6 {
                    shade = 0;
                }

                let mut tone: u8 = 0;
                if best_id > 0 {
                    let map_color = Block(best_id as u8).material().map_color();
                    if map_color == MapColor::Water {
                        relief = depth as f64 * 0.1 + checker * 0.2;
                        shade = 1;
                        if relief < 0.5 {
                            shade = 2;
                        }
                        if relief > 0.9 {
                            shade = 0;
                        }
                    }
                    tone = map_color as u8;
                }

                previous_height = height_sum;
                if row < 0 {
                    continue;
                }
                if dx * dx + dz * dz >= radius * radius {
                    continue;
                }
                if fringe && (column + row) & 1 == 0 {
                    continue;
                }

                let at = (column + row * width) as usize;
                let shaded = tone * 4 + shade;
                if self.colors[at] == shaded {
                    continue;
                }
                if first_row > row {
                    first_row = row;
                }
                if last_row < row {
                    last_row = row;
                }
                self.colors[at] = shaded;
            }

            if first_row <= last_row {
                self.touch_column(column, first_row, last_row);
            }
        }
    }

    pub fn update_markers(&mut self, holder_yaw: f32, states: &[ViewerState]) {
        for state in states {
            if self.viewer_for(state.id).is_some() {
                continue;
            }
            self.viewers.push(Viewer::new(state.id));
        }

        self.markers.clear();

        let mut index: usize = 0;
        while index < self.viewers.len() {
            let viewer_id = self.viewers[index].id;
            let Some(state) = state_for(states, viewer_id) else {
                self.viewers.remove(index);
                continue;
            };
            if !state.alive || !state.holding {
                self.viewers.remove(index);
                continue;
            }
            index += 1;

            let spread: f32 = (1i32 << self.scale) as f32;
            let from_x = ((state.x - self.center_x as f64) as f32) / spread;
            let from_z = ((state.z - self.center_z as f64) as f32) / spread;
            if from_x < -marker_reach
                || from_z < -marker_reach
                || from_x > marker_reach
                || from_z > marker_reach
            {
                continue;
            }

            // Zig casts the masked angle to `i8` with `@intCast` (which traps
            // above 127 in safe builds); yaw is expected to stay in 0..360, so
            // the port keeps the two's-complement truncation for every input.
            let mut rotation: i8 = ((((holder_yaw * 16.0 / 360.0) as f64) + 0.5) as i32 & 0xff) as i8;
            if self.dimension == Dimension::Nether {
                let spin: i32 = self.stripe / 10;
                let mixed = spin
                    .wrapping_mul(spin)
                    .wrapping_mul(34187121)
                    .wrapping_add(spin.wrapping_mul(121));
                rotation = ((mixed >> 15) & 15) as i8;
            }
            if state.dimension != self.dimension {
                continue;
            }

            self.markers.push(Marker {
                icon: 0,
                x: ((((from_x * 2.0) as f64) + 0.5) as i32) as i8,
                z: ((((from_z * 2.0) as f64) + 0.5) as i32) as i8,
                rotation: rotation as u8,
            });
        }
    }

    fn viewer_for(&mut self, id: u32) -> Option<&mut Viewer> {
        self.viewers.iter_mut().find(|viewer| viewer.id == id)
    }

    pub fn build_payload(&mut self, id: u32, out: &mut Vec<u8>) -> bool {
        let Some(index) = self.viewers.iter().position(|viewer| viewer.id == id) else {
            return false;
        };
        let viewer = &mut self.viewers[index];

        viewer.marker_countdown -= 1;
        if viewer.marker_countdown < 0 {
            viewer.marker_countdown = marker_period;
            out.clear();
            out.push(Payload::Markers as u8);
            for marker in &self.markers {
                out.push(marker.icon.wrapping_add((marker.rotation & 15).wrapping_mul(16)));
                out.push(marker.x as u8);
                out.push(marker.z as u8);
            }
            if out.as_slice() != viewer.last_markers.as_slice() {
                viewer.last_markers.clear();
                viewer.last_markers.extend_from_slice(out.as_slice());
                return true;
            }
        }

        for _ in 0..columns_per_send {
            let column = viewer.column_cursor.wrapping_mul(column_stride).rem_euclid(width);
            viewer.column_cursor = viewer.column_cursor.wrapping_add(1);
            let at = column as usize;
            if viewer.min_row[at] < 0 {
                continue;
            }

            let first = viewer.min_row[at];
            let rows: usize = (viewer.max_row[at] - first + 1) as usize;
            out.clear();
            out.push(Payload::Columns as u8);
            out.push(column as u8);
            out.push(first as u8);
            for offset in 0..rows {
                let row = (first + offset as i32) as usize;
                out.push(self.colors[row * width as usize + at]);
            }
            viewer.max_row[at] = -1;
            viewer.min_row[at] = -1;
            return true;
        }

        false
    }

    pub fn apply_payload(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        if Payload::from_u8(bytes[0]) == Some(Payload::Columns) {
            if bytes.len() < 3 {
                return;
            }
            let column = bytes[1] as usize;
            let first = bytes[2] as usize;
            for (offset, &value) in bytes[3..].iter().enumerate() {
                let row = first + offset;
                if row >= height as usize || column >= width as usize {
                    continue;
                }
                self.colors[row * width as usize + column] = value;
            }
            self.mark_dirty();
            return;
        }
        if Payload::from_u8(bytes[0]) != Some(Payload::Markers) {
            return;
        }

        self.markers.clear();
        let mut index: usize = 0;
        while index < (bytes.len() - 1) / 3 {
            let packed_rotation = bytes[index * 3 + 1] as i8;
            self.markers.push(Marker {
                icon: (packed_rotation % 16) as u8,
                x: bytes[index * 3 + 2] as i8,
                z: bytes[index * 3 + 3] as i8,
                rotation: (packed_rotation / 16) as u8,
            });
            index += 1;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sampled {
    top: i32,
    id: Block,
}

fn sample_column(world_map: &World, x: i32, z: i32, depth: &mut i32) -> Sampled {
    let Some(chunk) = world_map.get_chunk(x >> 4, z >> 4) else {
        return Sampled {
            top: 0,
            id: Block::air,
        };
    };
    let mut top: i32 = chunk.get_height_value((x & 15) as u32, (z & 15) as u32) as i32 + 1;
    let mut id = Block::air;
    if top <= 1 {
        return Sampled { top, id };
    }

    loop {
        id = world_map.get_block(BlockPos::new(x, top - 1, z));
        let mut covering = true;
        if id == Block::air {
            covering = false;
        } else if top > 0 && id.material().map_color() == MapColor::Air {
            covering = false;
        }

        if !covering {
            top -= 1;
            id = world_map.get_block(BlockPos::new(x, top - 1, z));
            if top <= 0 {
                return Sampled { top, id };
            }
            continue;
        }

        if !id.material().is_liquid() {
            return Sampled { top, id };
        }

        let mut below = top - 1;
        loop {
            let under = world_map.get_block(BlockPos::new(x, below, z));
            below -= 1;
            *depth += 1;
            if below <= 0 || under == Block::air || !under.material().is_liquid() {
                return Sampled { top, id };
            }
        }
    }
}

fn state_for(states: &[ViewerState], id: u32) -> Option<ViewerState> {
    states.iter().copied().find(|state| state.id == id)
}

fn floor_double(value: f64) -> i32 {
    let floored = value as i32;
    if value < floored as f64 {
        floored - 1
    } else {
        floored
    }
}

pub fn write_to_nbt(data: &MapData, compound: &mut nbt::Compound) {
    nbt::put_duped(compound, b"dimension", nbt::Tag::Byte(data.dimension as i8));
    nbt::put_duped(compound, b"xCenter", nbt::Tag::Int(data.center_x));
    nbt::put_duped(compound, b"zCenter", nbt::Tag::Int(data.center_z));
    nbt::put_duped(compound, b"scale", nbt::Tag::Byte(data.scale as i8));
    nbt::put_duped(compound, b"width", nbt::Tag::Short(width as i16));
    nbt::put_duped(compound, b"height", nbt::Tag::Short(height as i16));
    nbt::put_duped(compound, b"colors", nbt::Tag::ByteArray(data.colors.to_vec()));
}

pub fn read_from_nbt(data: &mut MapData, compound: &nbt::Compound) {
    data.dimension = Dimension::from_i8(byte_field(compound, b"dimension", 0))
        .unwrap_or(Dimension::Overworld);
    data.center_x = int_field(compound, b"xCenter", 0);
    data.center_z = int_field(compound, b"zCenter", 0);

    let stored_scale = byte_field(compound, b"scale", 0);
    data.scale = if stored_scale < 0 {
        0
    } else if stored_scale > max_scale as i8 {
        max_scale
    } else {
        stored_scale as u8
    };

    let stored_width = short_field(compound, b"width", 0) as i32;
    let stored_height = short_field(compound, b"height", 0) as i32;
    let Some(nbt::Tag::ByteArray(stored)) = compound.get(b"colors".as_slice()) else {
        return;
    };

    if stored_width == width && stored_height == height {
        let span = stored.len().min(data.colors.len());
        data.colors[..span].copy_from_slice(&stored[..span]);
        return;
    }

    data.colors = [0; area];
    let left = (width - stored_width) / 2;
    let top = (height - stored_height) / 2;
    let mut row: i32 = 0;
    while row < stored_height {
        let target_row = row + top;
        let mut column: i32 = 0;
        while column < stored_width {
            let target_column = column + left;
            if target_row < 0
                || target_row >= height
                || target_column < 0
                || target_column >= width
            {
                column += 1;
                continue;
            }
            let source = (column + row * stored_width) as usize;
            if source >= stored.len() {
                column += 1;
                continue;
            }
            data.colors[(target_column + target_row * width) as usize] = stored[source];
            column += 1;
        }
        row += 1;
    }
}

fn byte_field(compound: &nbt::Compound, key: &[u8], fallback: i8) -> i8 {
    match compound.get(key) {
        Some(nbt::Tag::Byte(value)) => *value,
        _ => fallback,
    }
}

fn short_field(compound: &nbt::Compound, key: &[u8], fallback: i16) -> i16 {
    match compound.get(key) {
        Some(nbt::Tag::Short(value)) => *value,
        _ => fallback,
    }
}

fn int_field(compound: &nbt::Compound, key: &[u8], fallback: i32) -> i32 {
    match compound.get(key) {
        Some(nbt::Tag::Int(value)) => *value,
        _ => fallback,
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB shims
//
// `block.zig`, `gen/generator.zig`, `World.zig` and `Chunk.zig` are being
// ported in parallel in other crates. Each stub below extracts only the
// surface `map.zig` touches, keeping the original behaviour so `map.rs` can
// later be pointed at the real types without changing the ported logic.
// ---------------------------------------------------------------------------

// PORT-STUB: `src/world/gen/generator.zig` `Dimension` - only the backing
// ids, `hasSky` and the integer conversion used by the map NBT form.
#[repr(i8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dimension {
    #[default]
    Overworld = 0,
    Nether = -1,
}

impl Dimension {
    pub fn has_sky(self) -> bool {
        self == Dimension::Overworld
    }

    pub fn from_i8(value: i8) -> Option<Dimension> {
        match value {
            0 => Some(Dimension::Overworld),
            -1 => Some(Dimension::Nether),
            _ => None,
        }
    }
}

// PORT-STUB: `src/world/block.zig` `Block`/`Material`/`MapColor` - only what
// `map.zig` reads: the backing id, `material()`, `mapColor()` and
// `isLiquid()`. The named ids and the material table are the vanilla ones.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Block(pub u8);

macro_rules! block_ids {
    ($($name:ident = $id:literal),* $(,)?) => {
        impl Block {
            $(
                pub const $name: Block = Block($id);
            )*
        }
    };
}

// Same names and ids as the Zig `enum(u8)`, in the same order.
block_ids! {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    pub fn is_liquid(self) -> bool {
        matches!(self, Material::Water | Material::Lava)
    }

    pub fn map_color(self) -> MapColor {
        match self {
            Material::Air
            | Material::Fire
            | Material::Circuits
            | Material::Glass
            | Material::Portal
            | Material::Cake => MapColor::Air,
            Material::Grass => MapColor::Grass,
            Material::Ground => MapColor::Dirt,
            Material::Wood => MapColor::Wood,
            Material::Rock | Material::Piston => MapColor::Stone,
            Material::Iron => MapColor::Iron,
            Material::Water => MapColor::Water,
            Material::Lava | Material::Tnt => MapColor::Tnt,
            Material::Leaves | Material::Plants | Material::Cactus | Material::Pumpkin => {
                MapColor::Foliage
            }
            Material::Sponge | Material::Cloth | Material::Web => MapColor::Cloth,
            Material::Sand => MapColor::Sand,
            Material::Ice => MapColor::Ice,
            Material::Snow | Material::BuiltSnow => MapColor::Snow,
            Material::Clay => MapColor::Clay,
        }
    }
}

// The Zig `MapColor` is an `enum(u4)`; the discriminants are the palette tones
// stored in the low six bits of every canvas byte.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapColor {
    Air = 0,
    Grass = 1,
    Sand = 2,
    Cloth = 3,
    Tnt = 4,
    Ice = 5,
    Iron = 6,
    Foliage = 7,
    Snow = 8,
    Clay = 9,
    Dirt = 10,
    Stone = 11,
    Water = 12,
    Wood = 13,
}

impl Block {
    // PORT-STUB: `Block.material()` reads the registry, which defaults to
    // `vanillaMaterial()`; only the default registry state is shimmed.
    pub fn material(self) -> Material {
        match self {
            Block::air => Material::Air,
            Block::stone
            | Block::cobblestone
            | Block::cobblestone_mossy
            | Block::bedrock
            | Block::mob_spawner
            | Block::stairs_cobblestone => Material::Rock,
            Block::ore_gold
            | Block::ore_iron
            | Block::ore_coal
            | Block::ore_lapis
            | Block::ore_diamond
            | Block::ore_redstone => Material::Rock,
            Block::ore_redstone_glowing | Block::pressure_plate_stone => Material::Rock,
            Block::block_lapis
            | Block::sandstone
            | Block::brick
            | Block::obsidian
            | Block::netherrack
            | Block::glowstone => Material::Rock,
            Block::slab | Block::slab_double => Material::Rock,
            Block::furnace | Block::burning_furnace | Block::dispenser => Material::Rock,
            Block::block_gold | Block::block_iron | Block::block_diamond | Block::door_iron => {
                Material::Iron
            }
            Block::grass => Material::Grass,
            Block::dirt => Material::Ground,
            Block::sand | Block::gravel | Block::soul_sand => Material::Sand,
            Block::planks
            | Block::log
            | Block::note_block
            | Block::bookshelf
            | Block::workbench
            | Block::jukebox
            | Block::chest
            | Block::door_wood
            | Block::trapdoor
            | Block::stairs_wood
            | Block::sign_post
            | Block::wall_sign => Material::Wood,
            Block::pressure_plate_planks => Material::Wood,
            Block::leaves => Material::Leaves,
            Block::sponge => Material::Sponge,
            Block::wool => Material::Cloth,
            Block::glass => Material::Glass,
            Block::tnt => Material::Tnt,
            Block::ice => Material::Ice,
            Block::snow_block => Material::BuiltSnow,
            Block::sapling
            | Block::tall_grass
            | Block::dead_bush
            | Block::dandelion
            | Block::rose
            | Block::mushroom_brown
            | Block::mushroom_red
            | Block::reed => Material::Plants,
            Block::flowing_water | Block::stationary_water => Material::Water,
            Block::flowing_lava | Block::stationary_lava => Material::Lava,
            Block::snow_layer => Material::Snow,
            Block::clay => Material::Clay,
            Block::cactus => Material::Cactus,
            Block::pumpkin | Block::jack_o_lantern => Material::Pumpkin,
            Block::bed => Material::Cloth,
            Block::cake => Material::Cake,
            Block::torch | Block::torch_redstone_off | Block::torch_redstone_on => {
                Material::Circuits
            }
            Block::redstone_wire
            | Block::lever
            | Block::button
            | Block::repeater_off
            | Block::repeater_on => Material::Circuits,
            Block::rail | Block::rail_powered | Block::rail_detector | Block::ladder => {
                Material::Circuits
            }
            Block::fence | Block::locked_chest => Material::Wood,
            Block::crops => Material::Plants,
            Block::farmland => Material::Ground,
            Block::fire => Material::Fire,
            Block::portal => Material::Portal,
            Block::piston
            | Block::piston_sticky
            | Block::piston_head
            | Block::piston_moving => Material::Piston,
            _ => Material::Rock,
        }
    }
}

// PORT-STUB: `src/world/Chunk.zig` - only the block grid and the height map
// that `map.zig` reads through `World.getChunk`/`getHeightValue`.

pub const chunk_width: u32 = 16;
pub const chunk_height: u32 = 128;
pub const chunk_volume: usize = (chunk_width * chunk_height * chunk_width) as usize;

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: Box<[Block; chunk_volume]>,
    pub height_map: [u8; (chunk_width * chunk_width) as usize],
}

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: Box::new([Block::air; chunk_volume]),
            height_map: [0; (chunk_width * chunk_width) as usize],
        }
    }

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
    }

    fn height_map_index(x: u32, z: u32) -> usize {
        ((z << 4) | x) as usize
    }

    pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
        self.height_map[Self::height_map_index(x, z)]
    }

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[Self::height_map_index(x, z)] = value;
    }
}

// PORT-STUB: `src/world/World.zig` - only `getChunk` and `getBlock`, with the
// same floor division/modulo and y bounds handling.

#[derive(Clone, Default)]
pub struct World {
    chunks: std::collections::HashMap<(i32, i32), Chunk>,
}

impl World {
    pub fn new() -> World {
        World::default()
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= chunk_height as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(
            floor_div(pos.x, chunk_width as i32),
            floor_div(pos.z, chunk_width as i32),
        ) else {
            return Block::air;
        };
        chunk.get_block(
            floor_mod(pos.x, chunk_width as i32) as u32,
            pos.y as u32,
            floor_mod(pos.z, chunk_width as i32) as u32,
        )
    }
}

fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_world(ground: u8, surface: Block, filler: Block) -> World {
        let mut world = World::new();
        for chunk_x in -10..=10 {
            for chunk_z in -10..=10 {
                let chunk = world.create_chunk(chunk_x, chunk_z);
                for z in 0..chunk_width {
                    for x in 0..chunk_width {
                        chunk.set_height_value(x, z, ground);
                        for y in 0..=ground as u32 {
                            chunk.set_block(x, y, z, if y == ground as u32 { surface } else { filler });
                        }
                    }
                }
            }
        }
        world
    }

    #[test]
    fn floor_double_steps_down_for_negative_values() {
        assert_eq!(floor_double(3.0), 3);
        assert_eq!(floor_double(3.9), 3);
        assert_eq!(floor_double(-3.0), -3);
        assert_eq!(floor_double(-3.1), -4);
        assert_eq!(floor_double(-0.5), -1);
    }

    #[test]
    fn a_new_map_starts_at_the_defaults() {
        let data = MapData::new(7);
        assert_eq!(data.id, 7);
        assert_eq!(data.center_x, 0);
        assert_eq!(data.center_z, 0);
        assert_eq!(data.dimension, Dimension::Overworld);
        assert_eq!(data.scale, default_scale);
        assert_eq!(data.colors, [0; area]);
        assert_eq!(data.colors.len(), (width * height) as usize);
        assert_eq!(data.stripe, 0);
        assert!(data.markers.is_empty());
        assert!(data.viewers.is_empty());
        assert!(!data.dirty);
    }

    #[test]
    fn palette_indices_match_the_vanilla_map_colors() {
        assert_eq!(Block::stone.material().map_color(), MapColor::Stone);
        assert_eq!(Block::dirt.material().map_color(), MapColor::Dirt);
        assert_eq!(Block::grass.material().map_color(), MapColor::Grass);
        assert_eq!(Block::sand.material().map_color(), MapColor::Sand);
        assert_eq!(Block::leaves.material().map_color(), MapColor::Foliage);
        assert_eq!(Block::log.material().map_color(), MapColor::Wood);
        assert_eq!(Block::glass.material().map_color(), MapColor::Air);
        assert_eq!(Block::flowing_water.material().map_color(), MapColor::Water);
        assert_eq!(Block::flowing_lava.material().map_color(), MapColor::Tnt);
        assert_eq!(Block::wool.material().map_color(), MapColor::Cloth);
        assert_eq!(Block::block_iron.material().map_color(), MapColor::Iron);
        assert_eq!(Block::snow_block.material().map_color(), MapColor::Snow);
        assert_eq!(Block::ice.material().map_color(), MapColor::Ice);
        assert_eq!(Block::clay.material().map_color(), MapColor::Clay);

        assert!(Block::flowing_water.material().is_liquid());
        assert!(Block::stationary_lava.material().is_liquid());
        assert!(!Block::stone.material().is_liquid());
        assert_eq!(MapColor::Water as u8, 12);
        assert_eq!(MapColor::Stone as u8, 11);
    }

    #[test]
    fn world_get_block_uses_floor_division_for_negative_coordinates() {
        let mut world = World::new();
        {
            let chunk = world.create_chunk(-1, -1);
            chunk.set_block(15, 5, 15, Block::stone);
        }
        assert_eq!(world.get_block(BlockPos::new(-1, 5, -1)), Block::stone);
        assert_eq!(world.get_block(BlockPos::new(-1, 128, -1)), Block::air);
        assert_eq!(world.get_block(BlockPos::new(-1, -1, -1)), Block::air);
        assert_eq!(world.get_block(BlockPos::new(0, 5, 0)), Block::air);
    }

    #[test]
    fn sample_column_walks_down_from_the_height_map() {
        let mut world = World::new();
        {
            let chunk = world.create_chunk(0, 0);
            chunk.set_height_value(0, 0, 4);
            chunk.set_block(0, 4, 0, Block::grass);
            chunk.set_block(0, 3, 0, Block::stone);
        }
        let mut depth = 0;
        assert_eq!(
            sample_column(&world, 0, 0, &mut depth),
            Sampled {
                top: 5,
                id: Block::grass
            }
        );
        assert_eq!(depth, 0);
    }

    #[test]
    fn sample_column_returns_air_for_a_missing_chunk_or_a_zero_height() {
        let world = World::new();
        let mut depth = 0;
        assert_eq!(
            sample_column(&world, 0, 0, &mut depth),
            Sampled {
                top: 0,
                id: Block::air
            }
        );

        let mut world = World::new();
        {
            let chunk = world.create_chunk(0, 0);
            chunk.set_height_value(2, 0, 0);
        }
        assert_eq!(
            sample_column(&world, 2, 0, &mut depth),
            Sampled {
                top: 1,
                id: Block::air
            }
        );
    }

    #[test]
    fn sample_column_skips_blocks_whose_map_color_is_air() {
        let mut world = World::new();
        {
            let chunk = world.create_chunk(0, 0);
            chunk.set_height_value(0, 0, 5);
            chunk.set_block(0, 5, 0, Block::glass);
            chunk.set_block(0, 4, 0, Block::glass);
            chunk.set_block(0, 3, 0, Block::stone);
        }
        let mut depth = 0;
        assert_eq!(
            sample_column(&world, 0, 0, &mut depth),
            Sampled {
                top: 4,
                id: Block::stone
            }
        );
    }

    #[test]
    fn sample_column_counts_liquid_depth_under_water() {
        let mut world = World::new();
        {
            let chunk = world.create_chunk(0, 0);
            chunk.set_height_value(1, 0, 4);
            chunk.set_block(1, 4, 0, Block::stationary_water);
            chunk.set_block(1, 3, 0, Block::stationary_water);
            chunk.set_block(1, 2, 0, Block::stone);
        }
        let mut depth = 0;
        assert_eq!(
            sample_column(&world, 1, 0, &mut depth),
            Sampled {
                top: 5,
                id: Block::stationary_water
            }
        );
        assert_eq!(depth, 3);
    }

    #[test]
    fn update_colors_shades_the_visible_disc_of_a_flat_world() {
        let world = flat_world(4, Block::grass, Block::stone);
        let mut data = MapData::new(0);
        data.scale = 3;
        data.viewers.push(Viewer::new(1));

        data.update_colors(&world, Dimension::Overworld, 0.0, 0.0);

        assert!(data.dirty);
        assert_eq!(data.stripe, 1);
        // Column 49 is the only stripe column on the left half; grass tone 1
        // with the flat shade gives 1 * 4 + 1.
        assert_eq!(data.colors[49 + 60 * 128], 5);
        assert_eq!(data.colors[49 + 62 * 128], 5);
        // Fringe rows are dithered away.
        assert_eq!(data.colors[49 + 61 * 128], 0);
        // Outside the radius nothing is written.
        assert_eq!(data.colors[49 + 58 * 128], 0);
        // Columns outside this stripe are untouched.
        assert_eq!(data.colors[64 + 64 * 128], 0);

        // A fresh viewer already covers every row, so the touched range does
        // not narrow it...
        assert_eq!(data.viewers[0].min_row[49], 0);
        assert_eq!(data.viewers[0].max_row[49], 127);

        // ...but a column that was already sent (-1/-1) is widened again.
        let mut drained = MapData::new(0);
        drained.scale = 3;
        drained.viewers.push(Viewer::new(1));
        drained.viewers[0].min_row[49] = -1;
        drained.viewers[0].max_row[49] = -1;
        drained.update_colors(&world, Dimension::Overworld, 0.0, 0.0);
        assert_eq!(drained.viewers[0].min_row[49], 60);
        assert_eq!(drained.viewers[0].max_row[49], 68);
    }

    #[test]
    fn update_colors_ignores_another_dimension() {
        let mut data = MapData::new(0);
        data.dimension = Dimension::Overworld;
        data.update_colors(&World::new(), Dimension::Nether, 0.0, 0.0);
        assert_eq!(data.stripe, 0);
        assert!(!data.dirty);
    }

    #[test]
    fn update_colors_without_sky_fakes_terrain_from_a_hash() {
        let mut data = MapData::new(0);
        data.dimension = Dimension::Nether;
        data.update_colors(&World::new(), Dimension::Nether, 0.0, 0.0);

        assert!(data.dirty);
        assert_eq!(data.stripe, 1);
        // Column 65 row 60: world_x 8, world_z -32; the wrapped hash lands on
        // the even branch, so the tone is dirt (10) with the flat shade.
        assert_eq!(data.colors[65 + 60 * 128], 10 * 4 + 1);
    }

    #[test]
    fn update_markers_tracks_viewers_and_packs_marker_positions() {
        let mut data = MapData::new(0);
        data.scale = 3;
        let states = [ViewerState {
            id: 5,
            x: 16.0,
            z: -16.0,
            dimension: Dimension::Overworld,
            alive: true,
            holding: true,
        }];

        data.update_markers(90.0, &states);
        assert_eq!(data.viewers.len(), 1);
        assert_eq!(data.viewers[0].id, 5);
        assert_eq!(
            data.markers,
            vec![Marker {
                icon: 0,
                x: 4,
                z: -3,
                rotation: 4,
            }]
        );

        // A second call reuses the viewer instead of appending another.
        data.update_markers(90.0, &states);
        assert_eq!(data.viewers.len(), 1);

        // Dropping the map (or dying) removes the viewer.
        let gone = [ViewerState {
            holding: false,
            ..states[0]
        }];
        data.update_markers(90.0, &gone);
        assert!(data.viewers.is_empty());
        assert!(data.markers.is_empty());
    }

    #[test]
    fn update_markers_skips_distant_or_other_dimension_viewers() {
        let base = ViewerState {
            id: 1,
            x: 0.0,
            z: 0.0,
            dimension: Dimension::Overworld,
            alive: true,
            holding: true,
        };
        let mut data = MapData::new(0);
        data.scale = 3;

        let far = [ViewerState {
            x: 8.0 * 65.0,
            ..base
        }];
        data.update_markers(0.0, &far);
        assert_eq!(data.viewers.len(), 1);
        assert!(data.markers.is_empty());

        let elsewhere = [ViewerState {
            dimension: Dimension::Nether,
            ..base
        }];
        data.update_markers(0.0, &elsewhere);
        assert!(data.markers.is_empty());
    }

    #[test]
    fn update_markers_spins_the_nether_rotation_from_the_stripe() {
        let mut data = MapData::new(0);
        data.dimension = Dimension::Nether;
        data.scale = 3;
        data.stripe = 35;
        let states = [ViewerState {
            id: 1,
            x: 0.0,
            z: 0.0,
            dimension: Dimension::Nether,
            alive: true,
            holding: true,
        }];
        data.update_markers(0.0, &states);
        assert_eq!(data.markers.len(), 1);
        assert_eq!(data.markers[0].rotation, 13);
    }

    #[test]
    fn build_payload_sends_markers_before_columns_and_then_each_column_once() {
        let mut data = MapData::new(0);
        data.viewers.push(Viewer::new(9));
        data.colors[0] = 5;
        let mut out = Vec::new();

        // First call flushes the (empty) marker list.
        assert!(data.build_payload(9, &mut out));
        assert_eq!(out, vec![Payload::Markers as u8]);
        assert_eq!(data.viewers[0].marker_countdown, marker_period);

        // The next call falls through to the first column.
        assert!(data.build_payload(9, &mut out));
        assert_eq!(out[0], Payload::Columns as u8);
        assert_eq!(out[1], 0);
        assert_eq!(out[2], 0);
        assert_eq!(out.len(), 3 + height as usize);
        assert_eq!(out[3], 5);
        assert_eq!(data.viewers[0].min_row[0], -1);
        assert_eq!(data.viewers[0].max_row[0], -1);

        // Cursor 1 * 11 mod 128.
        assert!(data.build_payload(9, &mut out));
        assert_eq!(out[1], 11);
    }

    #[test]
    fn build_payload_cycles_through_every_column_and_then_stops() {
        let mut data = MapData::new(0);
        data.viewers.push(Viewer::new(1));
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        while data.build_payload(1, &mut out) {
            if out[0] == Payload::Columns as u8 {
                seen.insert(out[1]);
            }
        }
        assert_eq!(seen.len(), width as usize);
        assert!(data.viewers[0].min_row.iter().all(|&row| row < 0));
        assert!(data.viewers[0].max_row.iter().all(|&row| row < 0));
    }

    #[test]
    fn build_payload_packs_markers_and_skips_unchanged_ones() {
        let mut data = MapData::new(0);
        data.viewers.push(Viewer::new(1));
        data.markers.push(Marker {
            icon: 2,
            x: -3,
            z: 4,
            rotation: 21,
        });
        let mut out = Vec::new();

        assert!(data.build_payload(1, &mut out));
        assert_eq!(
            out,
            vec![
                Payload::Markers as u8,
                2 + (21 & 15) * 16,
                (-3i8) as u8,
                4
            ]
        );

        // Identical markers are not resent; a column goes out instead.
        assert!(data.build_payload(1, &mut out));
        assert_eq!(out[0], Payload::Columns as u8);
    }

    #[test]
    fn build_payload_returns_false_for_an_unknown_viewer() {
        let mut data = MapData::new(0);
        let mut out = Vec::new();
        assert!(!data.build_payload(42, &mut out));
    }

    #[test]
    fn apply_payload_writes_column_slices() {
        let mut data = MapData::new(0);
        data.apply_payload(&[Payload::Columns as u8, 2, 5, 10, 11, 12]);
        assert!(data.dirty);
        assert_eq!(data.colors[5 * 128 + 2], 10);
        assert_eq!(data.colors[6 * 128 + 2], 11);
        assert_eq!(data.colors[7 * 128 + 2], 12);

        // Rows past the canvas are dropped.
        data.apply_payload(&[Payload::Columns as u8, 0, 127, 1, 2]);
        assert_eq!(data.colors[127 * 128], 1);

        // A truncated header is ignored, without marking the map dirty.
        let mut short = MapData::new(0);
        short.apply_payload(&[Payload::Columns as u8, 1]);
        assert!(!short.dirty);
    }

    #[test]
    fn apply_payload_overwrites_markers_from_the_wire() {
        let mut data = MapData::new(0);
        data.markers.push(Marker {
            icon: 9,
            x: 9,
            z: 9,
            rotation: 9,
        });
        data.apply_payload(&[Payload::Markers as u8, 37, 0xFF, 0x02, 5, 1, 3]);
        assert_eq!(
            data.markers,
            vec![
                Marker {
                    icon: 5,
                    x: -1,
                    z: 2,
                    rotation: 2
                },
                Marker {
                    icon: 5,
                    x: 1,
                    z: 3,
                    rotation: 0
                },
            ]
        );
        assert!(!data.dirty);

        // Negative packed rotations keep their two's-complement meaning.
        data.apply_payload(&[Payload::Markers as u8, 0xF0, 0, 0]);
        assert_eq!(
            data.markers,
            vec![Marker {
                icon: 0,
                x: 0,
                z: 0,
                rotation: 255
            }]
        );

        // Unknown payload kinds and empty payloads are ignored.
        let before = data.markers.clone();
        data.apply_payload(&[]);
        data.apply_payload(&[7, 1, 2]);
        assert_eq!(data.markers, before);
    }

    #[test]
    fn write_to_nbt_stores_the_map_fields() {
        let mut data = MapData::new(7);
        data.center_x = -12;
        data.center_z = 34;
        data.dimension = Dimension::Nether;
        data.scale = 4;
        data.colors[0] = 9;
        data.colors[area - 1] = 200;

        let mut compound = nbt::Compound::new();
        write_to_nbt(&data, &mut compound);

        assert_eq!(
            compound.get(b"dimension".as_slice()),
            Some(&nbt::Tag::Byte(-1))
        );
        assert_eq!(compound.get(b"xCenter".as_slice()), Some(&nbt::Tag::Int(-12)));
        assert_eq!(compound.get(b"zCenter".as_slice()), Some(&nbt::Tag::Int(34)));
        assert_eq!(compound.get(b"scale".as_slice()), Some(&nbt::Tag::Byte(4)));
        assert_eq!(
            compound.get(b"width".as_slice()),
            Some(&nbt::Tag::Short(128))
        );
        assert_eq!(
            compound.get(b"height".as_slice()),
            Some(&nbt::Tag::Short(128))
        );
        let Some(nbt::Tag::ByteArray(colors)) = compound.get(b"colors".as_slice()) else {
            panic!("colors must be stored as a byte array");
        };
        assert_eq!(colors.len(), area);
        assert_eq!(colors[0], 9);
        assert_eq!(colors[area - 1], 200);
    }

    #[test]
    fn nbt_round_trip_preserves_dimension_center_scale_and_colors() {
        let mut data = MapData::new(3);
        data.center_x = 100;
        data.center_z = -50;
        data.dimension = Dimension::Nether;
        data.scale = 2;
        for (index, color) in data.colors.iter_mut().enumerate() {
            *color = (index % 251) as u8;
        }

        let mut compound = nbt::Compound::new();
        write_to_nbt(&data, &mut compound);

        let mut loaded = MapData::new(3);
        read_from_nbt(&mut loaded, &compound);
        assert_eq!(loaded.dimension, Dimension::Nether);
        assert_eq!(loaded.center_x, 100);
        assert_eq!(loaded.center_z, -50);
        assert_eq!(loaded.scale, 2);
        assert_eq!(loaded.colors, data.colors);
    }

    #[test]
    fn read_from_nbt_clamps_the_scale_and_falls_back_on_unknown_dimensions() {
        let mut data = MapData::new(0);
        let mut compound = nbt::Compound::new();

        nbt::put_duped(&mut compound, b"dimension", nbt::Tag::Byte(-1));
        nbt::put_duped(&mut compound, b"scale", nbt::Tag::Byte(-5));
        read_from_nbt(&mut data, &compound);
        assert_eq!(data.dimension, Dimension::Nether);
        assert_eq!(data.scale, 0);

        nbt::put_duped(&mut compound, b"dimension", nbt::Tag::Byte(3));
        nbt::put_duped(&mut compound, b"scale", nbt::Tag::Byte(9));
        read_from_nbt(&mut data, &compound);
        assert_eq!(data.dimension, Dimension::Overworld);
        assert_eq!(data.scale, max_scale);

        nbt::put_duped(&mut compound, b"scale", nbt::Tag::Byte(2));
        read_from_nbt(&mut data, &compound);
        assert_eq!(data.scale, 2);
    }

    #[test]
    fn read_from_nbt_reads_typed_center_fields_and_ignores_bad_ones() {
        let mut data = MapData::new(0);
        let mut compound = nbt::Compound::new();
        nbt::put_duped(&mut compound, b"xCenter", nbt::Tag::Int(-7));
        nbt::put_duped(&mut compound, b"zCenter", nbt::Tag::Short(9));
        read_from_nbt(&mut data, &compound);
        assert_eq!(data.center_x, -7);
        assert_eq!(data.center_z, 0);
    }

    #[test]
    fn read_from_nbt_keeps_colors_when_the_tag_is_missing_or_mistyped() {
        let mut data = MapData::new(0);
        data.colors[5] = 42;
        data.center_x = 1;

        let mut compound = nbt::Compound::new();
        nbt::put_duped(&mut compound, b"xCenter", nbt::Tag::Int(3));
        read_from_nbt(&mut data, &compound);
        assert_eq!(data.center_x, 3);
        assert_eq!(data.colors[5], 42);

        nbt::put_duped(&mut compound, b"colors", nbt::Tag::Int(0));
        read_from_nbt(&mut data, &compound);
        assert_eq!(data.colors[5], 42);
    }

    #[test]
    fn read_from_nbt_copies_a_shorter_color_array_in_place() {
        let mut compound = nbt::Compound::new();
        nbt::put_duped(&mut compound, b"width", nbt::Tag::Short(128));
        nbt::put_duped(&mut compound, b"height", nbt::Tag::Short(128));
        nbt::put_duped(&mut compound, b"colors", nbt::Tag::ByteArray(vec![1, 2, 3]));

        let mut data = MapData::new(0);
        data.colors[100] = 9;
        read_from_nbt(&mut data, &compound);
        assert_eq!(&data.colors[..3], &[1, 2, 3]);
        assert_eq!(data.colors[3], 0);
        assert_eq!(data.colors[100], 9);
    }

    #[test]
    fn read_from_nbt_centers_a_smaller_stored_canvas() {
        let stored: Vec<u8> = (0..64 * 64).map(|index| (index % 251) as u8).collect();
        let mut compound = nbt::Compound::new();
        nbt::put_duped(&mut compound, b"width", nbt::Tag::Short(64));
        nbt::put_duped(&mut compound, b"height", nbt::Tag::Short(64));
        nbt::put_duped(&mut compound, b"colors", nbt::Tag::ByteArray(stored.clone()));

        let mut data = MapData::new(0);
        data.colors = [7; area];
        read_from_nbt(&mut data, &compound);

        let left = (width - 64) / 2;
        let top = (height - 64) / 2;
        assert_eq!(data.colors[(top * width + left) as usize], stored[0]);
        assert_eq!(
            data.colors[((top + 63) * width + left + 63) as usize],
            stored[63 * 64 + 63]
        );
        // The rest of the canvas is cleared, not left at the old value.
        assert_eq!(data.colors[0], 0);
    }
}
