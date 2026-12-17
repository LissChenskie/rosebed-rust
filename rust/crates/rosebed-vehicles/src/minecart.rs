//! Port of `src/game/entity/Minecart.zig`.
//!
//! The minecart's own logic (rail riding, furnace drive, collisions, records)
//! is ported operation for operation, on top of the real `rosebed-entity`,
//! `rosebed-world`, `rosebed-block` and `rosebed-item` ports.

use std::f64::consts::PI;

use rosebed_block::block::{self, Block, Id, Stack};
use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_entity::entity::{Entity, Id as EntityId, NO_ID};
use rosebed_entity_nbt::entity_nbt;
use rosebed_item::item::{Item, MinecartKind};
use rosebed_player::player;
use rosebed_world::world::World;

pub type Kind = MinecartKind;

#[derive(Clone)]
pub struct Minecart {
    pub base: Entity,
    pub kind: Kind,
    pub yaw: f32,
    pub pitch: f32,
    pub prev_yaw: f32,
    pub prev_pitch: f32,
    pub damage: i32,
    pub time_since_hit: i32,
    pub rock_direction: i32,
    pub flipped: bool,
    pub rider: EntityId,
    pub push: Vec3,
    pub fuel: i32,
    pub items: [Option<Stack>; CHEST_SLOTS],
    pub dead: bool,
}

pub const WIDTH: f64 = 0.98;
pub const HEIGHT: f64 = 0.7;
pub const Y_OFFSET: f64 = HEIGHT / 2.0;
pub const MOUNTED_OFFSET: f64 = -0.3;
pub const CHEST_SLOTS: usize = 27;
pub const INVENTORY_NAME: &str = "Minecart";
pub const CHEST_ROWS: usize = 3;

pub const DAMAGE_PER_HIT: i32 = 10;
pub const BREAK_DAMAGE: i32 = 40;
pub const HIT_TICKS: i32 = 10;
pub const COAL_FUEL: i32 = 1200;
pub const SPEED_CAP: f64 = 0.4;

const GRAVITY: f64 = 0.04;
const SLOPE_PULL: f64 = 1.0 / 128.0;
const RIDER_DRAG: f64 = 0.997;
const ROLLING_DRAG: f64 = 0.96;
const AIR_DRAG: f64 = 0.95;
const GROUND_DRAG: f64 = 0.5;
const FURNACE_PUSH: f64 = 0.04;
const FURNACE_DRAG: f64 = 0.8;
const FURNACE_IDLE_DRAG: f64 = 0.9;
const BOOST: f64 = 0.06;
const BRAKE_SPEED: f64 = 0.03;
const NUDGE: f64 = 0.02;
const RIDER_SCALE: f64 = 0.75;
const SLOPE_ENERGY: f64 = 0.05;
const TURN_THRESHOLD: f64 = 0.001;

pub const TRACK: [[[i32; 3]; 2]; 10] = [
    [[0, 0, -1], [0, 0, 1]],
    [[-1, 0, 0], [1, 0, 0]],
    [[-1, -1, 0], [1, 0, 0]],
    [[-1, 0, 0], [1, -1, 0]],
    [[0, 0, -1], [0, -1, 1]],
    [[0, -1, -1], [0, 0, 1]],
    [[0, 0, 1], [1, 0, 0]],
    [[0, 0, 1], [-1, 0, 0]],
    [[0, 0, -1], [-1, 0, 0]],
    [[0, 0, -1], [1, 0, 0]],
];

pub fn spawn(position: Vec3, kind: Kind) -> Minecart {
    let mut base = Entity::init(position, WIDTH, HEIGHT);
    base.triggers_walking = false;
    Minecart {
        base,
        kind,
        yaw: 0.0,
        pitch: 0.0,
        prev_yaw: 0.0,
        prev_pitch: 0.0,
        damage: 0,
        time_since_hit: 0,
        rock_direction: 1,
        flipped: false,
        rider: NO_ID,
        push: Vec3::ZERO,
        fuel: 0,
        items: [None; CHEST_SLOTS],
        dead: false,
    }
}

impl Minecart {
    fn centre(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + Y_OFFSET,
            self.base.position.z,
        )
    }
}

pub fn rail_at(world_map: &World, x: f64, y: f64, z: f64) -> Option<Vec3> {
    let cx = floor_double(x);
    let mut cy = floor_double(y);
    let cz = floor_double(z);
    if block::is_rail(world_map.get_block(BlockPos::new(cx, cy - 1, cz))) {
        cy -= 1;
    }

    let id = world_map.get_block(BlockPos::new(cx, cy, cz));
    if !block::is_rail(id) {
        return None;
    }

    let shape = block::rail_shape(id, world_map.get_block_metadata(BlockPos::new(cx, cy, cz)));
    if shape > 9 {
        return None;
    }

    let rails = TRACK[shape as usize];
    let fx = cx as f64;
    let fy = cy as f64;
    let fz = cz as f64;

    let ax = fx + 0.5 + rails[0][0] as f64 * 0.5;
    let ay = fy + 0.5 + rails[0][1] as f64 * 0.5;
    let az = fz + 0.5 + rails[0][2] as f64 * 0.5;
    let bx = fx + 0.5 + rails[1][0] as f64 * 0.5;
    let by = fy + 0.5 + rails[1][1] as f64 * 0.5;
    let bz = fz + 0.5 + rails[1][2] as f64 * 0.5;

    let dx = bx - ax;
    let dy = (by - ay) * 2.0;
    let dz = bz - az;

    let along: f64 = if dx == 0.0 {
        z - fz
    } else if dz == 0.0 {
        x - fx
    } else {
        ((x - ax) * dx + (z - az) * dz) * 2.0
    };

    let mut out_y = ay + dy * along;
    if dy < 0.0 {
        out_y += 1.0;
    }
    if dy > 0.0 {
        out_y += 0.5;
    }

    Some(Vec3::new(ax + dx * along, out_y, az + dz * along))
}

pub fn rail_ahead(world_map: &World, x: f64, y: f64, z: f64, offset: f64) -> Option<Vec3> {
    let cx = floor_double(x);
    let mut cy = floor_double(y);
    let cz = floor_double(z);
    if block::is_rail(world_map.get_block(BlockPos::new(cx, cy - 1, cz))) {
        cy -= 1;
    }

    let id = world_map.get_block(BlockPos::new(cx, cy, cz));
    if !block::is_rail(id) {
        return None;
    }

    let shape = block::rail_shape(id, world_map.get_block_metadata(BlockPos::new(cx, cy, cz)));
    if shape > 9 {
        return None;
    }

    let rails = TRACK[shape as usize];
    let mut dx = (rails[1][0] - rails[0][0]) as f64;
    let mut dz = (rails[1][2] - rails[0][2]) as f64;
    let span = (dx * dx + dz * dz).sqrt();
    dx /= span;
    dz /= span;

    let ax = x + dx * offset;
    let az = z + dz * offset;
    let mut ay = cy as f64;
    if block::rail_is_sloped(shape) {
        ay += 1.0;
    }

    if rails[0][1] != 0
        && floor_double(ax) - cx == rails[0][0]
        && floor_double(az) - cz == rails[0][2]
    {
        ay += rails[0][1] as f64;
    } else if rails[1][1] != 0
        && floor_double(ax) - cx == rails[1][0]
        && floor_double(az) - cz == rails[1][2]
    {
        ay += rails[1][1] as f64;
    }

    rail_at(world_map, ax, ay, az)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub smoking: bool,
}

impl Minecart {
    pub fn tick(
        &mut self,
        world_map: &World,
        obstacles: &[Aabb],
        has_rider: bool,
    ) -> Step {
        if self.time_since_hit > 0 {
            self.time_since_hit -= 1;
        }
        if self.damage > 0 {
            self.damage -= 1;
        }

        self.base.begin_tick();
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        self.base.motion.y -= GRAVITY;

        let mut step = Step::default();
        let start = self.centre();
        let cx = floor_double(start.x);
        let mut cy = floor_double(start.y);
        let cz = floor_double(start.z);
        if block::is_rail(world_map.get_block(BlockPos::new(cx, cy - 1, cz))) {
            cy -= 1;
        }

        let id = world_map.get_block(BlockPos::new(cx, cy, cz));
        if block::is_rail(id) {
            self.ride_rail(world_map, obstacles, id, cx, cy, cz, has_rider, &mut step);
        } else {
            self.roll_free(world_map, obstacles);
        }

        self.pitch = 0.0;
        self.settle_yaw();
        step
    }

    #[allow(clippy::too_many_arguments)]
    fn ride_rail(
        &mut self,
        world_map: &World,
        obstacles: &[Aabb],
        id: Block,
        cx: i32,
        cy: i32,
        cz: i32,
        has_rider: bool,
        step: &mut Step,
    ) {
        let centre = self.centre();
        let before = rail_at(world_map, centre.x, centre.y, centre.z);
        let metadata = world_map.get_block_metadata(BlockPos::new(cx, cy, cz));
        let shape = block::rail_shape(id, metadata);
        if shape > 9 {
            return;
        }

        let boosting =
            id == Block::rail_powered && (metadata & block::rail_flag_bit) != 0;
        let braking = id == Block::rail_powered && !boosting;

        let mut floor_y: f64 = cy as f64;
        if block::rail_is_sloped(shape) {
            floor_y = (cy + 1) as f64;
        }
        let mut pos = self.centre();

        match shape {
            2 => self.base.motion.x -= SLOPE_PULL,
            3 => self.base.motion.x += SLOPE_PULL,
            4 => self.base.motion.z += SLOPE_PULL,
            5 => self.base.motion.z -= SLOPE_PULL,
            _ => {}
        }

        let rails = TRACK[shape as usize];
        let mut dx = (rails[1][0] - rails[0][0]) as f64;
        let mut dz = (rails[1][2] - rails[0][2]) as f64;
        let span = (dx * dx + dz * dz).sqrt();
        if self.base.motion.x * dx + self.base.motion.z * dz < 0.0 {
            dx = -dx;
            dz = -dz;
        }

        let mut speed =
            (self.base.motion.x * self.base.motion.x + self.base.motion.z * self.base.motion.z)
                .sqrt();
        self.base.motion.x = speed * dx / span;
        self.base.motion.z = speed * dz / span;

        if braking {
            let rolling =
                (self.base.motion.x * self.base.motion.x + self.base.motion.z * self.base.motion.z)
                    .sqrt();
            if rolling < BRAKE_SPEED {
                self.base.motion = Vec3::ZERO;
            } else {
                self.base.motion.x *= 0.5;
                self.base.motion.y = 0.0;
                self.base.motion.z *= 0.5;
            }
        }

        let fx = cx as f64;
        let fz = cz as f64;
        let ax = fx + 0.5 + rails[0][0] as f64 * 0.5;
        let az = fz + 0.5 + rails[0][2] as f64 * 0.5;
        let bx = fx + 0.5 + rails[1][0] as f64 * 0.5;
        let bz = fz + 0.5 + rails[1][2] as f64 * 0.5;
        let run_x = bx - ax;
        let run_z = bz - az;

        let along: f64;
        if run_x == 0.0 {
            pos.x = fx + 0.5;
            along = pos.z - fz;
        } else if run_z == 0.0 {
            pos.z = fz + 0.5;
            along = pos.x - fx;
        } else {
            along = ((pos.x - ax) * run_x + (pos.z - az) * run_z) * 2.0;
        }

        pos.x = ax + run_x * along;
        pos.z = az + run_z * along;
        self.base.position = Vec3::new(pos.x, floor_y, pos.z);

        let mut travel_x = self.base.motion.x;
        let mut travel_z = self.base.motion.z;
        if has_rider {
            travel_x *= RIDER_SCALE;
            travel_z *= RIDER_SCALE;
        }
        travel_x = travel_x.clamp(-SPEED_CAP, SPEED_CAP);
        travel_z = travel_z.clamp(-SPEED_CAP, SPEED_CAP);

        let carried = self.base.motion;
        self.base.motion = Vec3::new(travel_x, 0.0, travel_z);
        let moved = self.base.move_among(world_map, obstacles);
        self.base.motion = Vec3::new(
            if moved.blocked_x { 0.0 } else { carried.x },
            carried.y,
            if moved.blocked_z { 0.0 } else { carried.z },
        );

        let now = self.base.position;
        if rails[0][1] != 0
            && floor_double(now.x) - cx == rails[0][0]
            && floor_double(now.z) - cz == rails[0][2]
        {
            self.base.position.y = now.y + rails[0][1] as f64;
        } else if rails[1][1] != 0
            && floor_double(now.x) - cx == rails[1][0]
            && floor_double(now.z) - cz == rails[1][2]
        {
            self.base.position.y = now.y + rails[1][1] as f64;
        }

        if has_rider {
            self.base.motion.x *= RIDER_DRAG;
            self.base.motion.y = 0.0;
            self.base.motion.z *= RIDER_DRAG;
        } else {
            if self.kind == Kind::Furnace {
                let drive = (self.push.x * self.push.x + self.push.z * self.push.z).sqrt();
                if drive > 0.01 {
                    step.smoking = true;
                    self.push.x /= drive;
                    self.push.z /= drive;
                    self.base.motion.x *= FURNACE_DRAG;
                    self.base.motion.y = 0.0;
                    self.base.motion.z *= FURNACE_DRAG;
                    self.base.motion.x += self.push.x * FURNACE_PUSH;
                    self.base.motion.z += self.push.z * FURNACE_PUSH;
                } else {
                    self.base.motion.x *= FURNACE_IDLE_DRAG;
                    self.base.motion.y = 0.0;
                    self.base.motion.z *= FURNACE_IDLE_DRAG;
                }
            }
            self.base.motion.x *= ROLLING_DRAG;
            self.base.motion.y = 0.0;
            self.base.motion.z *= ROLLING_DRAG;
        }

        let here = self.centre();
        if let Some(after) = rail_at(world_map, here.x, here.y, here.z) {
            if let Some(was) = before {
                let lift = (was.y - after.y) * SLOPE_ENERGY;
                speed = (self.base.motion.x * self.base.motion.x
                    + self.base.motion.z * self.base.motion.z)
                    .sqrt();
                if speed > 0.0 {
                    self.base.motion.x = self.base.motion.x / speed * (speed + lift);
                    self.base.motion.z = self.base.motion.z / speed * (speed + lift);
                }
                self.base.position.y = after.y - Y_OFFSET;
            }
        }

        let settled = self.centre();
        let moved_x = floor_double(settled.x);
        let moved_z = floor_double(settled.z);
        if moved_x != cx || moved_z != cz {
            speed = (self.base.motion.x * self.base.motion.x
                + self.base.motion.z * self.base.motion.z)
                .sqrt();
            self.base.motion.x = speed * (moved_x - cx) as f64;
            self.base.motion.z = speed * (moved_z - cz) as f64;
        }

        if self.kind == Kind::Furnace {
            let drive = (self.push.x * self.push.x + self.push.z * self.push.z).sqrt();
            if drive > 0.01
                && self.base.motion.x * self.base.motion.x
                    + self.base.motion.z * self.base.motion.z
                    > 0.001
            {
                self.push.x /= drive;
                self.push.z /= drive;
                if self.push.x * self.base.motion.x + self.push.z * self.base.motion.z < 0.0 {
                    self.push = Vec3::ZERO;
                } else {
                    self.push = Vec3::new(self.base.motion.x, 0.0, self.base.motion.z);
                }
            }
        }

        if !boosting {
            return;
        }

        let rolling =
            (self.base.motion.x * self.base.motion.x + self.base.motion.z * self.base.motion.z)
                .sqrt();
        if rolling > 0.01 {
            self.base.motion.x += self.base.motion.x / rolling * BOOST;
            self.base.motion.z += self.base.motion.z / rolling * BOOST;
        } else if shape == 1 {
            if world_map.get_block(BlockPos::new(cx - 1, cy, cz)).is_normal_cube() {
                self.base.motion.x = NUDGE;
            } else if world_map.get_block(BlockPos::new(cx + 1, cy, cz)).is_normal_cube() {
                self.base.motion.x = -NUDGE;
            }
        } else if shape == 0 {
            if world_map.get_block(BlockPos::new(cx, cy, cz - 1)).is_normal_cube() {
                self.base.motion.z = NUDGE;
            } else if world_map.get_block(BlockPos::new(cx, cy, cz + 1)).is_normal_cube() {
                self.base.motion.z = -NUDGE;
            }
        }
    }

    fn roll_free(&mut self, world_map: &World, obstacles: &[Aabb]) {
        self.base.motion.x = self.base.motion.x.clamp(-SPEED_CAP, SPEED_CAP);
        self.base.motion.z = self.base.motion.z.clamp(-SPEED_CAP, SPEED_CAP);

        if self.base.on_ground {
            self.base.motion.x *= GROUND_DRAG;
            self.base.motion.y *= GROUND_DRAG;
            self.base.motion.z *= GROUND_DRAG;
        }

        let _ = self.base.move_among(world_map, obstacles);

        if !self.base.on_ground {
            self.base.motion.x *= AIR_DRAG;
            self.base.motion.y *= AIR_DRAG;
            self.base.motion.z *= AIR_DRAG;
        }
    }

    fn settle_yaw(&mut self) {
        let back_x = self.base.prev_position.x - self.base.position.x;
        let back_z = self.base.prev_position.z - self.base.position.z;
        if back_x * back_x + back_z * back_z > TURN_THRESHOLD {
            self.yaw = (back_z.atan2(back_x) * 180.0 / PI) as f32;
            if self.flipped {
                self.yaw += 180.0;
            }
        }

        let mut delta: f64 = self.yaw as f64 - self.prev_yaw as f64;
        while delta >= 180.0 {
            delta -= 360.0;
        }
        while delta < -180.0 {
            delta += 360.0;
        }
        if delta < -170.0 || delta >= 170.0 {
            self.yaw += 180.0;
            self.flipped = !self.flipped;
        }
    }

    fn add_velocity(&mut self, dx: f64, dz: f64) {
        self.base.motion.x += dx;
        self.base.motion.z += dz;
    }

    pub fn collide_with(&mut self, other: &mut Minecart) {
        let mut dx = other.base.position.x - self.base.position.x;
        let mut dz = other.base.position.z - self.base.position.z;
        let square = dx * dx + dz * dz;
        if square < 1.0e-4 {
            return;
        }

        let distance = square.sqrt();
        dx /= distance;
        dz /= distance;
        let scale = (1.0 / distance).min(1.0);
        dx *= scale * SHOVE * SHOVE_HALF;
        dz *= scale * SHOVE * SHOVE_HALF;

        // EntityMinecart multiplies the z gap by the other cart's prevPosX where it means
        // motionX. Kept: the squared result trips the > 5 bail-out for any pair of carts a
        // little way from x = 0, so far from spawn they roll through each other in vanilla.
        let gap_x = other.base.position.x - self.base.position.x;
        let gap_z = other.base.position.z - self.base.position.z;
        let skew = gap_x * other.base.motion.z + gap_z * other.base.prev_position.x;
        if skew * skew > PASS_THROUGH_LIMIT {
            return;
        }

        let mut shared_x = other.base.motion.x + self.base.motion.x;
        let mut shared_z = other.base.motion.z + self.base.motion.z;

        if other.kind == Kind::Furnace && self.kind != Kind::Furnace {
            self.base.motion.x *= SHOVE_DAMP;
            self.base.motion.z *= SHOVE_DAMP;
            self.add_velocity(other.base.motion.x - dx, other.base.motion.z - dz);
            other.base.motion.x *= SHOVE_CARRY;
            other.base.motion.z *= SHOVE_CARRY;
            return;
        }

        if other.kind != Kind::Furnace && self.kind == Kind::Furnace {
            other.base.motion.x *= SHOVE_DAMP;
            other.base.motion.z *= SHOVE_DAMP;
            other.add_velocity(self.base.motion.x + dx, self.base.motion.z + dz);
            self.base.motion.x *= SHOVE_CARRY;
            self.base.motion.z *= SHOVE_CARRY;
            return;
        }

        shared_x /= 2.0;
        shared_z /= 2.0;
        self.base.motion.x *= SHOVE_DAMP;
        self.base.motion.z *= SHOVE_DAMP;
        self.add_velocity(shared_x - dx, shared_z - dz);
        other.base.motion.x *= SHOVE_DAMP;
        other.base.motion.z *= SHOVE_DAMP;
        other.add_velocity(shared_x + dx, shared_z + dz);
    }

    pub fn hurt(&mut self, amount: i32) -> bool {
        if self.dead {
            return true;
        }
        self.rock_direction = -self.rock_direction;
        self.time_since_hit = HIT_TICKS;
        self.damage += amount * DAMAGE_PER_HIT;
        if self.damage > BREAK_DAMAGE {
            self.dead = true;
        }
        true
    }

    pub fn rider_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + Y_OFFSET + MOUNTED_OFFSET,
            self.base.position.z,
        )
    }

    pub fn player_position(&self) -> Vec3 {
        let seat = self.rider_position();
        Vec3::new(
            seat.x,
            seat.y + player::RIDER_Y_OFFSET,
            seat.z,
        )
    }

    pub fn would_scoop(&self) -> bool {
        if self.kind != Kind::Empty {
            return false;
        }
        if self.rider != NO_ID {
            return false;
        }
        let speed = self.base.motion.x * self.base.motion.x
            + self.base.motion.z * self.base.motion.z;
        speed > SCOOP_SPEED_SQUARED
    }

    pub fn shove_off(&mut self, other: &mut Entity) {
        let mut dx = other.position.x - self.base.position.x;
        let mut dz = other.position.z - self.base.position.z;
        let square = dx * dx + dz * dz;
        if square < 1.0e-4 {
            return;
        }

        let distance = square.sqrt();
        dx /= distance;
        dz /= distance;
        let scale = (1.0 / distance).min(1.0);
        dx *= scale * SHOVE * SHOVE_HALF;
        dz *= scale * SHOVE * SHOVE_HALF;

        self.base.motion.x -= dx;
        self.base.motion.z -= dz;
        other.motion.x += dx / BYSTANDER_SHARE;
        other.motion.z += dz / BYSTANDER_SHARE;
    }

    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        &mut self.items[index]
    }

    pub fn is_empty(&self) -> bool {
        for maybe in &self.items {
            if maybe.is_some() {
                return false;
            }
        }
        true
    }

    pub fn dropped_item(kind: Kind) -> Id {
        match kind {
            Kind::Empty => Id::Item(rosebed_block::item::Item::from_numeric(
                Item::minecart.raw(),
            )),
            Kind::Chest => Id::Block(Block::chest),
            Kind::Furnace => Id::Block(Block::furnace),
        }
    }

    pub fn to_record(&self) -> entity_nbt::Minecart {
        entity_nbt::Minecart {
            base: entity_nbt::Base {
                position: self.base.position,
                motion: self.base.motion,
                yaw: self.yaw,
                pitch: self.pitch,
                on_ground: self.base.on_ground,
                ..entity_nbt::Base::default()
            },
            kind: record_kind(self.kind),
            fuel: self.fuel,
            push: [self.push.x, self.push.z],
            items: std::array::from_fn(|index| self.items[index].map(record_stack)),
        }
    }

    pub fn from_record(record: entity_nbt::Minecart) -> Minecart {
        let mut this = spawn(record.base.position, kind_from_record(record.kind));
        this.base.motion = record.base.motion;
        this.base.on_ground = record.base.on_ground;
        this.yaw = record.base.yaw;
        this.pitch = record.base.pitch;
        this.prev_yaw = record.base.yaw;
        this.prev_pitch = record.base.pitch;
        this.fuel = record.fuel;
        this.push = Vec3::new(record.push[0], 0.0, record.push[1]);
        this.items = std::array::from_fn(|index| record.items[index].map(stack_from_record));
        this
    }
}

/// The vehicle kind is `item.MinecartKind`; the NBT crate keeps its own copy.
fn record_kind(kind: Kind) -> entity_nbt::MinecartKind {
    match kind {
        Kind::Empty => entity_nbt::MinecartKind::Empty,
        Kind::Chest => entity_nbt::MinecartKind::Chest,
        Kind::Furnace => entity_nbt::MinecartKind::Furnace,
    }
}

fn kind_from_record(kind: entity_nbt::MinecartKind) -> Kind {
    match kind {
        entity_nbt::MinecartKind::Empty => Kind::Empty,
        entity_nbt::MinecartKind::Chest => Kind::Chest,
        entity_nbt::MinecartKind::Furnace => Kind::Furnace,
    }
}

fn record_stack(stack: Stack) -> entity_nbt::Stack {
    let id = match stack.id {
        Id::Block(block) => entity_nbt::Id::Block(entity_nbt::Block::from_backing_int(block.id())),
        Id::Item(item) => entity_nbt::Id::Item(entity_nbt::ItemId::from_backing_int(item.numeric())),
    };
    entity_nbt::Stack {
        id,
        count: stack.count,
        meta: stack.meta,
    }
}

fn stack_from_record(stack: entity_nbt::Stack) -> Stack {
    let id = match stack.id {
        entity_nbt::Id::Block(block) => Id::Block(Block::from_id(block.backing_int())),
        entity_nbt::Id::Item(item) => {
            Id::Item(rosebed_block::item::Item::from_numeric(item.backing_int()))
        }
    };
    Stack {
        id,
        count: stack.count,
        meta: stack.meta,
    }
}

pub const COLLISION_REACH: f64 = 0.2;
const SHOVE: f64 = 0.1;
const SHOVE_HALF: f64 = 0.5;
const SHOVE_DAMP: f64 = 0.2;
const SHOVE_CARRY: f64 = 0.7;
const PASS_THROUGH_LIMIT: f64 = 5.0;
const BYSTANDER_SHARE: f64 = 4.0;

pub const SCOOP_SPEED_SQUARED: f64 = 0.01;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::flat_world;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn rail_world(shape_along_x: bool) -> World {
        let mut w = flat_world(12);

        // `rosebed-world`'s rail hook is a PORT-STUB no-op: the real rail port
        // lives in `rosebed-piston-rail`, but it drives its own `World` shim
        // rather than this `World`, so placing a rail here does not derive its
        // shape from its neighbours. Give each straight rail the shape the
        // cart expects.
        let shape = if shape_along_x { 1 } else { 0 };
        let mut step: i32 = 4;
        while step <= 12 {
            let pos = if shape_along_x {
                BlockPos::new(step, 12, 8)
            } else {
                BlockPos::new(8, 12, step)
            };
            w.set_block_with_notify(pos, Block::rail);
            w.set_block_metadata_with_notify(pos, shape);
            step += 1;
        }
        w
    }

    #[test]
    fn a_minecart_rolls_along_the_rail_it_was_pushed_down_and_stays_on_it() {
        let w = rail_world(true);

        let mut cart = spawn(Vec3::new(6.5, 12.0, 8.5), Kind::Empty);
        cart.base.motion = Vec3::new(0.3, 0.0, 0.0);

        for _ in 0..20 {
            let _ = cart.tick(&w, &[], false);
        }

        assert!(cart.base.position.x > 7.5);
        approx(8.5, cart.base.position.z, 1.0e-9);
        approx(12.15, cart.base.position.y, 1.0e-9);
    }

    #[test]
    fn a_minecart_driven_into_a_wall_on_the_rails_stops_dead() {
        let mut w = rail_world(true);
        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::stone);

        let mut cart = spawn(Vec3::new(6.5, 12.0, 8.5), Kind::Empty);
        cart.base.motion = Vec3::new(0.3, 0.0, 0.0);
        for _ in 0..20 {
            let _ = cart.tick(&w, &[], false);
        }

        assert!(cart.base.position.x < 9.0);
        assert_eq!(0.0, cart.base.motion.x);
    }

    #[test]
    fn the_rail_lookahead_reads_the_next_rails_height_sloped_or_not() {
        let mut w = rail_world(true);

        let level = rail_ahead(&w, 8.5, 12.5, 8.5, 0.3).unwrap();
        let flat = rail_at(&w, 8.5, 12.5, 8.5).unwrap();
        approx(flat.y, level.y, 1.0e-9);

        w.set_block_metadata_with_notify(BlockPos::new(9, 12, 8), 3);
        let climbing = rail_ahead(&w, 8.5, 12.5, 8.5, 0.6).unwrap();
        assert!(climbing.y > level.y);

        let behind = rail_ahead(&w, 8.5, 12.5, 8.5, -0.6).unwrap();
        approx(level.y, behind.y, 1.0e-9);
    }

    #[test]
    fn a_powered_rail_speeds_a_moving_cart_up_and_an_unpowered_one_brakes_it() {
        let mut boosted = rail_world(true);
        boosted.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail_powered);
        boosted.set_block_metadata_with_notify(
            BlockPos::new(8, 12, 8),
            1 | block::rail_flag_bit,
        );

        let mut fast = spawn(Vec3::new(8.5, 12.0, 8.5), Kind::Empty);
        fast.base.motion = Vec3::new(0.1, 0.0, 0.0);
        let before = fast.base.motion.x;
        let _ = fast.tick(&boosted, &[], false);
        assert!(fast.base.motion.x > before);

        let mut braked = rail_world(true);
        braked.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail_powered);
        braked.set_block_metadata_with_notify(BlockPos::new(8, 12, 8), 1);

        let mut slow = spawn(Vec3::new(8.5, 12.0, 8.5), Kind::Empty);
        slow.base.motion = Vec3::new(0.1, 0.0, 0.0);
        let _ = slow.tick(&braked, &[], false);
        assert!(slow.base.motion.x < 0.1);
    }

    #[test]
    fn a_minecart_off_the_rails_falls_and_drags_along_the_ground() {
        let w = flat_world(12);

        let mut cart = spawn(Vec3::new(8.5, 16.0, 8.5), Kind::Empty);
        let _ = cart.tick(&w, &[], false);
        assert!(cart.base.motion.y < 0.0);

        for _ in 0..40 {
            let _ = cart.tick(&w, &[], false);
        }
        approx(12.0, cart.base.position.y, 1.0e-6);
    }

    #[test]
    fn two_carts_meeting_head_on_trade_their_momentum() {
        let mut rolling = spawn(Vec3::new(8.0, 12.15, 8.5), Kind::Empty);
        rolling.base.motion = Vec3::new(0.3, 0.0, 0.0);
        let mut parked = spawn(Vec3::new(8.8, 12.15, 8.5), Kind::Empty);

        parked.collide_with(&mut rolling);

        assert!(parked.base.motion.x > 0.1);
        assert!(rolling.base.motion.x < 0.3);
        assert!(rolling.base.motion.x > 0.0);
    }

    #[test]
    fn far_from_the_origin_entityminecarts_skew_test_lets_carts_roll_through_each_other() {
        let mut near_a = spawn(Vec3::new(0.0, 12.15, 8.5), Kind::Empty);
        near_a.base.motion = Vec3::new(0.3, 0.0, 0.0);
        near_a.base.prev_position = near_a.base.position;
        let mut near_b = spawn(Vec3::new(0.6, 12.15, 8.8), Kind::Empty);
        near_b.collide_with(&mut near_a);
        assert!(near_b.base.motion.x != 0.0);

        let mut far_a = spawn(Vec3::new(400.0, 12.15, 8.5), Kind::Empty);
        far_a.base.motion = Vec3::new(0.3, 0.0, 0.0);
        far_a.base.prev_position = far_a.base.position;
        let mut far_b = spawn(Vec3::new(400.6, 12.15, 8.8), Kind::Empty);
        far_b.collide_with(&mut far_a);
        assert_eq!(0.0, far_b.base.motion.x);
        assert_eq!(0.3, far_a.base.motion.x);
    }

    #[test]
    fn a_cart_shoves_a_bystander_at_a_quarter_of_what_it_takes_itself() {
        let mut cart = spawn(Vec3::new(8.0, 12.15, 8.5), Kind::Empty);
        let mut bystander = Entity::init(Vec3::new(8.8, 12.15, 8.5), 0.6, 1.8);

        cart.shove_off(&mut bystander);

        assert!(cart.base.motion.x < 0.0);
        assert!(bystander.motion.x > 0.0);
        approx(-cart.base.motion.x / 4.0, bystander.motion.x, 1.0e-12);
        approx(0.0, bystander.motion.z, 1.0e-12);
    }

    #[test]
    fn only_a_moving_empty_riderless_cart_scoops_a_passenger_up() {
        let mut rolling = spawn(Vec3::new(0.0, 0.0, 0.0), Kind::Empty);
        rolling.base.motion = Vec3::new(0.2, 0.0, 0.0);
        assert!(rolling.would_scoop());

        let mut crawling = spawn(Vec3::new(0.0, 0.0, 0.0), Kind::Empty);
        crawling.base.motion = Vec3::new(0.05, 0.0, 0.0);
        assert!(!crawling.would_scoop());

        let mut occupied = spawn(Vec3::new(0.0, 0.0, 0.0), Kind::Empty);
        occupied.base.motion = Vec3::new(0.2, 0.0, 0.0);
        occupied.rider = 7;
        assert!(!occupied.would_scoop());

        for kind in [Kind::Chest, Kind::Furnace] {
            let mut cargo = spawn(Vec3::new(0.0, 0.0, 0.0), kind);
            cargo.base.motion = Vec3::new(0.2, 0.0, 0.0);
            assert!(!cargo.would_scoop());
        }
    }

    #[test]
    fn a_rider_sits_just_above_the_cart_floor_and_a_player_half_a_block_lower_still() {
        let cart = spawn(Vec3::new(8.5, 12.15, 8.5), Kind::Empty);
        let seat = cart.rider_position();
        approx(12.15 + 0.05, seat.y, 1.0e-12);
        approx(8.5, seat.x, 1.0e-12);

        let driver = cart.player_position();
        approx(12.15 + 0.05 - 0.5, driver.y, 1.0e-12);
        approx(seat.x, driver.x, 1.0e-12);
        approx(seat.z, driver.z, 1.0e-12);
    }

    #[test]
    fn a_minecarts_cargo_and_heading_survive_a_record_round_trip() {
        let mut cart = spawn(Vec3::new(-12.25, 63.5, 7.75), Kind::Chest);
        cart.base.motion = Vec3::new(0.1, -0.2, 0.3);
        cart.yaw = 42.5;
        cart.fuel = 600;
        *cart.slot(3) = Some(Stack {
            id: Id::Item(rosebed_block::item::Item::diamond),
            count: 5,
            meta: 0,
        });

        let restored = Minecart::from_record(cart.to_record());
        assert_eq!(cart.base.position, restored.base.position);
        assert_eq!(cart.base.motion, restored.base.motion);
        assert_eq!(cart.yaw, restored.yaw);
        assert_eq!(Kind::Chest, restored.kind);
        assert_eq!(600, restored.fuel);
        assert_eq!(cart.items[3], restored.items[3]);
    }
}
