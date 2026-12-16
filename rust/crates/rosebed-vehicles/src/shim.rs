//! PORT-STUB shims for the not-yet-ported dependencies of `Boat.zig` and
//! `Minecart.zig`.
//!
//! Only `rosebed-core` is ported for these vehicles to build on, so this
//! module extracts the smallest stand-ins for the pieces the two Zig files
//! reach: `src/game/Entity.zig`, `src/game/physics.zig`, `src/game/Player.zig`,
//! `src/world/World.zig`, `src/world/Chunk.zig`, `src/world/testing.zig`,
//! `src/world/block.zig`, `src/world/item.zig` and `src/world/entity_nbt.zig`.
//! Function names and behavior follow the Zig originals for everything the
//! vehicle code touches; anything else is left out on purpose.
//!
//! Known reductions:
//! - `World.set_block_with_notify` re-derives a rail's shape from its direct
//!   neighbours (straight/curve only, no slopes or redstone), which is all the
//!   ported tests observe. `set_block_metadata_with_notify` just writes the
//!   metadata.
//! - The world has no block-entity, fluid, light or entity bookkeeping and
//!   playback sinks are absent, so `play_sound_effect` is a no-op (as it is in
//!   the original when no sink is installed).

pub mod block {
    //! PORT-STUB: minimal stand-in for `src/world/block.zig`.

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Block {
        #[default]
        Air = 0,
        Stone = 1,
        FlowingWater = 8,
        StationaryWater = 9,
        RailPowered = 27,
        RailDetector = 28,
        Web = 30,
        Chest = 54,
        Farmland = 60,
        Furnace = 61,
        Ladder = 65,
        Rail = 66,
        SnowLayer = 78,
        Fence = 85,
        SoulSand = 88,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Material {
        Air,
        Rock,
        Ground,
        Sand,
        Wood,
        Plants,
        Snow,
        Circuits,
        Water,
        Web,
    }

    impl Material {
        pub fn blocks_grass(self) -> bool {
            !matches!(
                self,
                Material::Air | Material::Plants | Material::Snow | Material::Circuits
            )
        }

        pub fn is_liquid(self) -> bool {
            matches!(self, Material::Water)
        }

        pub fn is_solid(self) -> bool {
            self.blocks_grass() && !self.is_liquid()
        }

        pub fn builds_normal_cube(self) -> bool {
            !matches!(
                self,
                Material::Air
                    | Material::Plants
                    | Material::Circuits
                    | Material::Snow
                    | Material::Water
            )
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum Shape {
        Cube,
        Cross,
        Ladder,
        Rail,
        Partial(f32),
    }

    // PORT-STUB: stand-in for `assets.Sound`; only the key survives.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sound {
        pub key: &'static str,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum StepSound {
        Powder,
        Wood,
        Gravel,
        Grass,
        Stone,
        Metal,
        Glass,
        Cloth,
        Sand,
    }

    impl StepSound {
        pub fn walk(self) -> Sound {
            let key = match self {
                StepSound::Powder
                | StepSound::Stone
                | StepSound::Metal
                | StepSound::Glass => "step.stone",
                StepSound::Wood => "step.wood",
                StepSound::Gravel => "step.gravel",
                StepSound::Grass => "step.grass",
                StepSound::Cloth => "step.cloth",
                StepSound::Sand => "step.sand",
            };
            Sound { key }
        }

        pub fn volume(self) -> f32 {
            1.0
        }

        pub fn pitch(self) -> f32 {
            match self {
                StepSound::Metal => 1.5,
                _ => 1.0,
            }
        }
    }

    impl Block {
        pub fn material(self) -> Material {
            match self {
                Block::Air => Material::Air,
                Block::Stone | Block::Furnace => Material::Rock,
                Block::FlowingWater | Block::StationaryWater => Material::Water,
                Block::RailPowered | Block::RailDetector | Block::Rail | Block::Ladder => {
                    Material::Circuits
                }
                Block::Web => Material::Web,
                Block::Chest | Block::Fence => Material::Wood,
                Block::Farmland => Material::Ground,
                Block::SnowLayer => Material::Snow,
                Block::SoulSand => Material::Sand,
            }
        }

        pub fn step_sound(self) -> StepSound {
            match self {
                Block::Stone => StepSound::Stone,
                Block::Ladder | Block::Fence => StepSound::Wood,
                Block::Farmland => StepSound::Gravel,
                Block::SnowLayer => StepSound::Cloth,
                Block::SoulSand => StepSound::Sand,
                _ => StepSound::Powder,
            }
        }

        pub fn shape(self) -> Shape {
            match self {
                Block::Web => Shape::Cross,
                Block::Ladder => Shape::Ladder,
                Block::Rail | Block::RailPowered | Block::RailDetector => Shape::Rail,
                Block::Farmland => Shape::Partial(15.0 / 16.0),
                Block::SnowLayer => Shape::Partial(0.125),
                _ => Shape::Cube,
            }
        }

        pub fn is_liquid(self) -> bool {
            self.material().is_liquid()
        }

        pub fn is_solid(self) -> bool {
            self.material().is_solid()
        }

        pub fn is_normal_cube(self) -> bool {
            self.material().builds_normal_cube() && self.shape() == Shape::Cube
        }

        pub fn has_collision(self) -> bool {
            if self == Block::Web {
                return false;
            }
            if self == Block::Ladder {
                return true;
            }
            self.is_solid()
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Bounds {
        pub min: [f32; 3],
        pub max: [f32; 3],
    }

    pub const FULL_CUBE: Bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    };

    pub const SOUL_SAND_SINK: f32 = 2.0 / 16.0;

    pub const SOUL_SAND_COLLISION_BOUNDS: Bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0 - SOUL_SAND_SINK, 1.0],
    };

    pub const FENCE_COLLISION_BOUNDS: Bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.5, 1.0],
    };

    pub const LADDER_THICKNESS: f32 = 2.0 / 16.0;

    pub fn ladder_bounds(metadata: u8) -> Bounds {
        match metadata {
            2 => Bounds {
                min: [0.0, 0.0, 1.0 - LADDER_THICKNESS],
                max: [1.0, 1.0, 1.0],
            },
            3 => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, LADDER_THICKNESS],
            },
            4 => Bounds {
                min: [1.0 - LADDER_THICKNESS, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            },
            5 => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [LADDER_THICKNESS, 1.0, 1.0],
            },
            _ => FULL_CUBE,
        }
    }

    pub const SOUL_SAND_DRAG: f64 = 0.4;

    pub const WEB_DRAG: f64 = 0.25;
    pub const WEB_VERTICAL_DRAG: f64 = 0.05_f32 as f64;

    pub const RAIL_FLAG_BIT: u8 = 8;
    pub const RAIL_SHAPE_MASK: u8 = 7;

    pub fn is_rail(id: Block) -> bool {
        id == Block::Rail || id == Block::RailPowered || id == Block::RailDetector
    }

    pub fn rail_is_flagged(id: Block) -> bool {
        id == Block::RailPowered || id == Block::RailDetector
    }

    pub fn rail_shape(id: Block, metadata: u8) -> u8 {
        if rail_is_flagged(id) {
            metadata & RAIL_SHAPE_MASK
        } else {
            metadata
        }
    }

    pub fn rail_is_sloped(shape: u8) -> bool {
        (2..=5).contains(&shape)
    }
}

pub mod item {
    //! PORT-STUB: the bits of `src/world/item.zig` the vehicles use.

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum MinecartKind {
        #[default]
        Empty,
        Chest,
        Furnace,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Item {
        Diamond,
        Minecart,
    }
}

pub mod stack {
    //! PORT-STUB: `block.Stack` and `block.Id` from `src/world/block.zig`.

    use super::block::Block;
    use super::item::Item;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Id {
        Block(Block),
        Item(Item),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }
}

pub mod entity_nbt {
    //! PORT-STUB: the record shapes from `src/world/entity_nbt.zig` that the
    //! vehicle (de)serialization uses.

    use rosebed_core::math::Vec3;

    use super::item::MinecartKind;
    use super::stack::Stack;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Base {
        pub position: Vec3,
        pub motion: Vec3,
        pub yaw: f32,
        pub pitch: f32,
        pub on_ground: bool,
    }

    impl Default for Base {
        fn default() -> Base {
            Base {
                position: Vec3::ZERO,
                motion: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                on_ground: false,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Boat {
        pub base: Base,
    }

    // PORT-STUB: `minecart_slots` in the original.
    pub const MINECART_SLOTS: usize = 27;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Minecart {
        pub base: Base,
        pub kind: MinecartKind,
        pub fuel: i32,
        pub push: [f64; 2],
        pub items: [Option<Stack>; MINECART_SLOTS],
    }

    impl Default for Minecart {
        fn default() -> Minecart {
            Minecart {
                base: Base::default(),
                kind: MinecartKind::Empty,
                fuel: 0,
                push: [0.0, 0.0],
                items: [None; MINECART_SLOTS],
            }
        }
    }
}

pub mod player {
    //! PORT-STUB: `rider_y_offset` from `src/game/Player.zig`.

    pub const RIDER_Y_OFFSET: f64 = -0.5;
}

pub mod entity {
    //! PORT-STUB: minimal stand-in for `src/game/Entity.zig`.
    //!
    //! Only the fields and methods `Boat.zig`/`Minecart.zig` reach are kept:
    //! `init`, `beginTick`, `boundingBox`, `move` and `moveAmong`, with the
    //! movement bookkeeping ported faithfully.

    use rosebed_core::math::util::floor_double;
    use rosebed_core::math::{Aabb, Vec3};
    use rosebed_core::world::block_pos::BlockPos;

    use super::block::{self, Block};
    use super::physics;
    use super::world::World;

    pub type Id = u32;
    pub const NO_ID: Id = 0;

    #[derive(Clone, Debug)]
    pub struct Entity {
        pub id: Id,
        pub position: Vec3,
        pub prev_position: Vec3,
        pub motion: Vec3,
        pub on_ground: bool,
        pub blocked_horizontally: bool,
        pub in_web: bool,
        pub sneaking: bool,
        pub triggers_walking: bool,
        pub distance_walked: f32,
        pub prev_distance_walked: f32,
        pub next_step_distance: i32,
        pub stepped_on: Option<[i32; 3]>,
        pub width: f64,
        pub height: f64,
        pub step_height: f64,
        pub y_size: f64,
    }

    impl Entity {
        pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
            Entity {
                id: NO_ID,
                position,
                prev_position: position,
                motion: Vec3::ZERO,
                on_ground: false,
                blocked_horizontally: false,
                in_web: false,
                sneaking: false,
                triggers_walking: true,
                distance_walked: 0.0,
                prev_distance_walked: 0.0,
                next_step_distance: 1,
                stepped_on: None,
                width,
                height,
                step_height: 0.0,
                y_size: 0.0,
            }
        }

        pub fn begin_tick(&mut self) {
            self.prev_position = self.position;
        }

        pub fn bounding_box(&self) -> Aabb {
            let half = self.width / 2.0;
            Aabb::new(
                self.position.x - half,
                self.position.y,
                self.position.z - half,
                self.position.x + half,
                self.position.y + self.height,
                self.position.z + half,
            )
        }

        /// `move` is a Rust keyword, so the original name is kept as a raw
        /// identifier.
        pub fn r#move(&mut self, world_map: &World) -> Moved {
            self.move_among(world_map, &[])
        }

        pub fn move_among(&mut self, world_map: &World, obstacles: &[Aabb]) -> Moved {
            let before_x = self.position.x;
            let before_z = self.position.z;
            let mut dx = self.motion.x;
            let mut dy = self.motion.y;
            let mut dz = self.motion.z;
            if self.in_web {
                self.in_web = false;
                dx *= block::WEB_DRAG;
                dy *= block::WEB_VERTICAL_DRAG;
                dz *= block::WEB_DRAG;
                self.motion = Vec3::ZERO;
            }

            let sneak_stepping = self.sneaking && self.on_ground;
            if sneak_stepping {
                let clamped = physics::clamp_to_ledge(world_map, self.bounding_box(), dx, dz);
                dx = clamped[0];
                dz = clamped[1];
            }

            self.y_size *= 0.4;
            let result = physics::move_entity_stepping(
                world_map,
                self.bounding_box(),
                dx,
                dy,
                dz,
                self.step_height,
                self.on_ground,
                sneak_stepping,
                self.y_size,
                obstacles,
            );
            self.y_size = result.y_size;

            self.position = Vec3::new(
                (result.aabb.min_x + result.aabb.max_x) / 2.0,
                result.aabb.min_y,
                (result.aabb.min_z + result.aabb.max_z) / 2.0,
            );

            let moved = Moved {
                dx: result.dx,
                dy: result.dy,
                dz: result.dz,
                blocked_x: dx != result.dx,
                blocked_y: dy != result.dy,
                blocked_z: dz != result.dz,
            };

            self.on_ground = moved.blocked_y && dy < 0.0;
            self.blocked_horizontally = moved.blocked_x || moved.blocked_z;
            if moved.blocked_x {
                self.motion.x = 0.0;
            }
            if moved.blocked_y {
                self.motion.y = 0.0;
            }
            if moved.blocked_z {
                self.motion.z = 0.0;
            }

            if self.triggers_walking && !sneak_stepping {
                self.track_walking(world_map, self.position.x - before_x, self.position.z - before_z);
            }

            if physics::touches_block(world_map, self.bounding_box(), Block::Web) {
                self.in_web = true;
            }

            let mut soul_sand =
                physics::count_touched_blocks(world_map, self.bounding_box(), Block::SoulSand);
            while soul_sand > 0 {
                self.motion.x *= block::SOUL_SAND_DRAG;
                self.motion.z *= block::SOUL_SAND_DRAG;
                soul_sand -= 1;
            }

            moved
        }

        fn track_walking(&mut self, world_map: &World, dx: f64, dz: f64) {
            self.distance_walked += ((dx * dx + dz * dz).sqrt() * 0.6) as f32;

            let x = floor_double(self.position.x);
            let y = floor_double(self.position.y - 0.2);
            let z = floor_double(self.position.z);
            let under = if world_map.get_block(BlockPos::new(x, y - 1, z)) == Block::Fence {
                Block::Fence
            } else {
                world_map.get_block(BlockPos::new(x, y, z))
            };
            if self.distance_walked <= self.next_step_distance as f32 || under == Block::Air {
                return;
            }

            self.next_step_distance += 1;
            self.stepped_on = Some([x, y, z]);

            let covered = world_map.get_block(BlockPos::new(x, y + 1, z)) == Block::SnowLayer;
            if !covered && under.material().is_liquid() {
                return;
            }

            let step_sound = if covered {
                Block::SnowLayer.step_sound()
            } else {
                under.step_sound()
            };
            world_map.play_sound_effect(
                self.position,
                step_sound.walk(),
                step_sound.volume() * 0.15,
                step_sound.pitch(),
            );
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Moved {
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub blocked_x: bool,
        pub blocked_y: bool,
        pub blocked_z: bool,
    }
}

pub mod physics {
    //! PORT-STUB: minimal stand-in for `src/game/physics.zig`. Only the
    //! functions the vehicle code reaches are ported: collision gathering,
    //! entity movement (y, then x, then z; step retry after a plain move),
    //! ledge clamping, touched-cell scans and material box tests.

    use rosebed_core::math::util::floor_double;
    use rosebed_core::math::Aabb;
    use rosebed_core::world::block_pos::BlockPos;

    use super::block::{self, Block, Bounds, Material, Shape};
    use super::world::{Chunk, World};

    const MAX_COLLIDING_BOXES: usize = 64;

    fn empty_box() -> Aabb {
        Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
    }

    fn offset_box(bounds: Bounds, pos: BlockPos) -> Aabb {
        let fx = pos.x as f64;
        let fy = pos.y as f64;
        let fz = pos.z as f64;
        Aabb::new(
            fx + bounds.min[0] as f64,
            fy + bounds.min[1] as f64,
            fz + bounds.min[2] as f64,
            fx + bounds.max[0] as f64,
            fy + bounds.max[1] as f64,
            fz + bounds.max[2] as f64,
        )
    }

    fn block_boxes(world_map: &World, id: Block, pos: BlockPos, out: &mut [Aabb; 2]) -> usize {
        if id == Block::SoulSand {
            out[0] = offset_box(block::SOUL_SAND_COLLISION_BOUNDS, pos);
            return 1;
        }

        if id == Block::Fence {
            out[0] = offset_box(block::FENCE_COLLISION_BOUNDS, pos);
            return 1;
        }

        if id == Block::Farmland {
            out[0] = offset_box(block::FULL_CUBE, pos);
            return 1;
        }

        let bounds = match id.shape() {
            Shape::Ladder => block::ladder_bounds(world_map.get_block_metadata(pos)),
            Shape::Partial(height) => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, height, 1.0],
            },
            _ => block::FULL_CUBE,
        };
        out[0] = offset_box(bounds, pos);
        1
    }

    fn colliding_boxes(world_map: &World, query: Aabb, out: &mut [Aabb; MAX_COLLIDING_BOXES]) -> usize {
        let min_x = floor_double(query.min_x);
        let max_x = floor_double(query.max_x);
        let min_y = (floor_double(query.min_y) - 1).clamp(0, Chunk::HEIGHT - 1);
        let max_y = floor_double(query.max_y).clamp(0, Chunk::HEIGHT - 1);
        let min_z = floor_double(query.min_z);
        let max_z = floor_double(query.max_z);

        let mut count = 0usize;
        for x in min_x..=max_x {
            for y in min_y..=max_y {
                for z in min_z..=max_z {
                    let id = world_map.get_block(BlockPos::new(x, y, z));
                    if !id.has_collision() {
                        continue;
                    }
                    let mut boxes = [empty_box(); 2];
                    let emitted = block_boxes(world_map, id, BlockPos::new(x, y, z), &mut boxes);
                    for b in &boxes[..emitted] {
                        if count == MAX_COLLIDING_BOXES {
                            break;
                        }
                        out[count] = *b;
                        count += 1;
                    }
                }
            }
        }
        count
    }

    const LEDGE_STEP: f64 = 0.05;

    fn shave_toward_ledge(
        world_map: &World,
        aabb: Aabb,
        axis_dx: f64,
        axis_dz: f64,
        amount_in: f64,
    ) -> f64 {
        let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
        let mut amount = amount_in;
        while amount != 0.0 {
            let probe = aabb.offset(axis_dx * amount, -1.0, axis_dz * amount);
            if colliding_boxes(world_map, probe, &mut box_buf) != 0 {
                break;
            }
            if amount < LEDGE_STEP && amount >= -LEDGE_STEP {
                amount = 0.0;
            } else if amount > 0.0 {
                amount -= LEDGE_STEP;
            } else {
                amount += LEDGE_STEP;
            }
        }
        amount
    }

    pub fn clamp_to_ledge(world_map: &World, aabb: Aabb, dx: f64, dz: f64) -> [f64; 2] {
        [
            shave_toward_ledge(world_map, aabb, 1.0, 0.0, dx),
            shave_toward_ledge(world_map, aabb, 0.0, 1.0, dz),
        ]
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct MoveResult {
        pub aabb: Aabb,
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
    }

    pub fn move_entity_among(
        world_map: &World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
        obstacles: &[Aabb],
    ) -> MoveResult {
        let mut box_buf = [empty_box(); MAX_COLLIDING_BOXES];
        let broad = aabb.add_coord(dx, dy, dz);
        let count = colliding_boxes(world_map, broad, &mut box_buf);
        let boxes = &box_buf[..count];

        let mut result = aabb;

        let mut moved_y = dy;
        for b in boxes {
            moved_y = b.calculate_y_offset(result, moved_y);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_y = b.calculate_y_offset(result, moved_y);
            }
        }
        result = result.offset(0.0, moved_y, 0.0);

        let mut moved_x = dx;
        for b in boxes {
            moved_x = b.calculate_x_offset(result, moved_x);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_x = b.calculate_x_offset(result, moved_x);
            }
        }
        result = result.offset(moved_x, 0.0, 0.0);

        let mut moved_z = dz;
        for b in boxes {
            moved_z = b.calculate_z_offset(result, moved_z);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_z = b.calculate_z_offset(result, moved_z);
            }
        }
        result = result.offset(0.0, 0.0, moved_z);

        MoveResult {
            aabb: result,
            dx: moved_x,
            dy: moved_y,
            dz: moved_z,
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct StepResult {
        pub aabb: Aabb,
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub y_size: f64,
    }

    const STEP_LOCK: f64 = 0.05;

    #[allow(clippy::too_many_arguments)]
    pub fn move_entity_stepping(
        world_map: &World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
        step_height: f64,
        on_ground: bool,
        sneaking: bool,
        y_size: f64,
        obstacles: &[Aabb],
    ) -> StepResult {
        let plain = move_entity_among(world_map, aabb, dx, dy, dz, obstacles);
        let flat = StepResult {
            aabb: plain.aabb,
            dx: plain.dx,
            dy: plain.dy,
            dz: plain.dz,
            y_size,
        };

        let landed = on_ground || (dy != plain.dy && dy < 0.0);
        let unlocked = sneaking || y_size < STEP_LOCK;
        let obstructed = dx != plain.dx || dz != plain.dz;
        if step_height <= 0.0 || !landed || !unlocked || !obstructed {
            return flat;
        }

        let raised = move_entity_among(world_map, aabb, dx, step_height, dz, obstacles);
        let settled = move_entity_among(world_map, raised.aabb, 0.0, -step_height, 0.0, obstacles);

        if plain.dx * plain.dx + plain.dz * plain.dz
            >= raised.dx * raised.dx + raised.dz * raised.dz
        {
            return flat;
        }

        let mut stepped_y_size = y_size;
        let overhang = settled.aabb.min_y - settled.aabb.min_y.trunc();
        if overhang > 0.0 {
            stepped_y_size += overhang + 0.01;
        }

        StepResult {
            aabb: settled.aabb,
            dx: raised.dx,
            dy: settled.dy,
            dz: raised.dz,
            y_size: stepped_y_size,
        }
    }

    pub const COLLIDED_INSET: f64 = 0.001;

    pub struct TouchedCells {
        pub min: [i32; 3],
        pub max: [i32; 3],
        pub cursor: [i32; 3],
        pub exhausted: bool,
    }

    impl TouchedCells {
        pub fn next(&mut self) -> Option<[i32; 3]> {
            if self.exhausted {
                return None;
            }
            let cell = self.cursor;
            self.cursor[2] += 1;
            if self.cursor[2] > self.max[2] {
                self.cursor[2] = self.min[2];
                self.cursor[1] += 1;
                if self.cursor[1] > self.max[1] {
                    self.cursor[1] = self.min[1];
                    self.cursor[0] += 1;
                    if self.cursor[0] > self.max[0] {
                        self.exhausted = true;
                    }
                }
            }
            Some(cell)
        }
    }

    pub fn touched_cells(box_: Aabb) -> TouchedCells {
        let min: [i32; 3] = [
            floor_double(box_.min_x + COLLIDED_INSET),
            floor_double(box_.min_y + COLLIDED_INSET),
            floor_double(box_.min_z + COLLIDED_INSET),
        ];
        let max: [i32; 3] = [
            floor_double(box_.max_x - COLLIDED_INSET),
            floor_double(box_.max_y - COLLIDED_INSET),
            floor_double(box_.max_z - COLLIDED_INSET),
        ];
        TouchedCells {
            min,
            max,
            cursor: min,
            exhausted: min[0] > max[0] || min[1] > max[1] || min[2] > max[2],
        }
    }

    pub fn count_touched_blocks(world_map: &World, box_: Aabb, id: Block) -> u32 {
        let mut cells = touched_cells(box_);
        if !world_map.chunks_exist(
            cells.min[0],
            cells.min[1],
            cells.min[2],
            cells.max[0],
            cells.max[1],
            cells.max[2],
        ) {
            return 0;
        }

        let mut count = 0u32;
        while let Some(cell) = cells.next() {
            if world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) == id {
                count += 1;
            }
        }
        count
    }

    pub fn touches_block(world_map: &World, box_: Aabb, id: Block) -> bool {
        count_touched_blocks(world_map, box_, id) > 0
    }

    pub fn is_box_in_material(world_map: &World, box_: Aabb, material: Material) -> bool {
        let min_x = floor_double(box_.min_x);
        let max_x = floor_double(box_.max_x + 1.0);
        let min_y = floor_double(box_.min_y);
        let max_y = floor_double(box_.max_y + 1.0);
        let min_z = floor_double(box_.min_z);
        let max_z = floor_double(box_.max_z + 1.0);

        for x in min_x..max_x {
            for y in min_y..max_y {
                for z in min_z..max_z {
                    if world_map.get_block(BlockPos::new(x, y, z)).material() != material {
                        continue;
                    }
                    let meta = world_map.get_block_metadata(BlockPos::new(x, y, z));
                    let top = (y + 1) as f64;
                    let surface = if meta < 8 {
                        top - meta as f64 / 8.0
                    } else {
                        top
                    };
                    if surface >= box_.min_y {
                        return true;
                    }
                }
            }
        }
        false
    }
}

pub mod world {
    //! PORT-STUB: minimal stand-in for `src/world/World.zig`,
    //! `src/world/Chunk.zig` and `src/world/testing.zig`.

    use std::collections::HashMap;

    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;

    pub use rosebed_core::world::JavaRandom;

    pub use super::block;
    pub use super::entity_nbt;
    pub use super::item;
    pub use super::stack::{Id, Stack};

    use super::block::{Block, Sound};

    #[derive(Clone)]
    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        blocks: Vec<Block>,
        metadata: Vec<u8>,
        pub modified: bool,
    }

    impl Chunk {
        pub const WIDTH: i32 = 16;
        pub const HEIGHT: i32 = 128;
        pub const VOLUME: usize = (Self::WIDTH * Self::HEIGHT * Self::WIDTH) as usize;

        pub fn new(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: vec![Block::Air; Self::VOLUME],
                metadata: vec![0; Self::VOLUME],
                modified: false,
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
            self.modified = true;
        }

        pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
            self.metadata[Self::block_index(x, y, z)]
        }

        pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
            self.metadata[Self::block_index(x, y, z)] = value & 0x0F;
            self.modified = true;
        }
    }

    pub struct World {
        chunks: HashMap<(i32, i32), Chunk>,
    }

    impl Default for World {
        fn default() -> World {
            World::init()
        }
    }

    impl World {
        pub fn init() -> World {
            World {
                chunks: HashMap::new(),
            }
        }

        pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            self.chunks.get(&(chunk_x, chunk_z))
        }

        pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
            self.chunks.get_mut(&(chunk_x, chunk_z))
        }

        pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
            self.chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
        }

        pub fn get_block(&self, pos: BlockPos) -> Block {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return Block::Air;
            }
            let chunk = match self.get_chunk(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            ) {
                Some(chunk) => chunk,
                None => return Block::Air,
            };
            chunk.get_block(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
            )
        }

        pub fn set_block(&mut self, pos: BlockPos, id: Block) {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return;
            }
            let chunk = match self.chunks.get_mut(&(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            )) {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_block(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
                id,
            );
        }

        pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return 0;
            }
            let chunk = match self.get_chunk(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            ) {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_block_metadata(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
            )
        }

        pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return;
            }
            let chunk = match self.chunks.get_mut(&(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            )) {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_block_metadata(
                pos.x.rem_euclid(Chunk::WIDTH) as u32,
                pos.y as u32,
                pos.z.rem_euclid(Chunk::WIDTH) as u32,
                value,
            );
        }

        pub fn chunks_exist(
            &self,
            min_x: i32,
            min_y: i32,
            min_z: i32,
            max_x: i32,
            max_y: i32,
            max_z: i32,
        ) -> bool {
            if max_y < 0 || min_y >= Chunk::HEIGHT {
                return false;
            }
            let width = Chunk::WIDTH;
            let mut chunk_x = min_x.div_euclid(width);
            while chunk_x <= max_x.div_euclid(width) {
                let mut chunk_z = min_z.div_euclid(width);
                while chunk_z <= max_z.div_euclid(width) {
                    if self.get_chunk(chunk_x, chunk_z).is_none() {
                        return false;
                    }
                    chunk_z += 1;
                }
                chunk_x += 1;
            }
            true
        }

        /// PORT-STUB: `World.playSoundEffect` forwards to an optional sound
        /// sink. The shim world has no sink, so the call is a no-op, exactly
        /// as in the original when none is installed.
        pub fn play_sound_effect(&self, _at: Vec3, _sound: Sound, _volume: f32, _pitch: f32) {}

        /// PORT-STUB: the `!void` of the original cannot fail here, so the
        /// shim returns nothing. Rail shapes are re-derived from the direct
        /// neighbours (straight/curve only; no slopes or redstone).
        pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return;
            }
            self.set_block(pos, id);
            self.set_block_metadata(pos, 0);
            if block::is_rail(id) {
                let shape = self.rail_placement_shape(pos);
                self.set_block_metadata(pos, shape);
            }
        }

        pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
            if pos.y < 0 || pos.y >= Chunk::HEIGHT {
                return;
            }
            if self.get_chunk(
                pos.x.div_euclid(Chunk::WIDTH),
                pos.z.div_euclid(Chunk::WIDTH),
            ).is_none() {
                return;
            }
            self.set_block_metadata(pos, meta);
        }

        fn rail_placement_shape(&self, pos: BlockPos) -> u8 {
            let track = |p: BlockPos| block::is_rail(self.get_block(p));
            let north = track(pos.offset(0, 0, -1));
            let south = track(pos.offset(0, 0, 1));
            let west = track(pos.offset(-1, 0, 0));
            let east = track(pos.offset(1, 0, 0));

            let mut shape: i8 = -1;
            if (north || south) && !west && !east {
                shape = 0;
            }
            if (west || east) && !north && !south {
                shape = 1;
            }
            if south && east && !north && !west {
                shape = 6;
            }
            if south && west && !north && !east {
                shape = 7;
            }
            if north && west && !south && !east {
                shape = 8;
            }
            if north && east && !south && !west {
                shape = 9;
            }
            if shape == -1 {
                if north || south {
                    shape = 0;
                }
                if west || east {
                    shape = 1;
                }
            }
            if shape < 0 { 0 } else { shape as u8 }
        }
    }

    pub mod testing {
        //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

        use super::{Chunk, World};
        use crate::shim::block::Block;

        pub fn flat_world(floor_height: u32) -> World {
            let mut w = World::init();
            let chunk = w.create_chunk(0, 0);
            for x in 0..(Chunk::WIDTH as u32) {
                for z in 0..(Chunk::WIDTH as u32) {
                    let mut y = 0u32;
                    while y < floor_height {
                        chunk.set_block(x, y, z, Block::Stone);
                        y += 1;
                    }
                }
            }
            w
        }
    }
}
