//! Port of `src/game/physics.zig`.

use rosebed_block::block::{self, Block, Bounds, Material, Shape};
use rosebed_chunk::chunk;
use rosebed_core::math::{Aabb, Vec3, util};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_fluid::fluid;
use rosebed_world::world::World;

const MAX_COLLIDING_BOXES: usize = 64;

/// Stand-in for Zig's `undefined` array slots of `math.Aabb`.
const EMPTY_AABB: Aabb = Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0);

fn offset_box(bounds: Bounds, pos: BlockPos) -> Aabb {
    let fx: f64 = pos.x as f64;
    let fy: f64 = pos.y as f64;
    let fz: f64 = pos.z as f64;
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
    if id == Block::cactus {
        out[0] = offset_box(block::cactus_collision_bounds, pos);
        return 1;
    }

    if id == Block::soul_sand {
        out[0] = offset_box(block::soul_sand_collision_bounds, pos);
        return 1;
    }

    if id == Block::fence {
        out[0] = offset_box(block::fence_collision_bounds, pos);
        return 1;
    }

    if id == Block::farmland {
        out[0] = offset_box(
            Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            },
            pos,
        );
        return 1;
    }

    let bounds = match id.shape() {
        Shape::Door => block::door_bounds(world_map.get_block_metadata(pos)),
        Shape::Trapdoor => block::trapdoor_bounds(world_map.get_block_metadata(pos)),
        Shape::Cake => block::cake_collision_bounds(world_map.get_block_metadata(pos)),
        Shape::Ladder => block::ladder_bounds(world_map.get_block_metadata(pos)),
        Shape::Bed => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, block::bed_height, 1.0],
        },
        Shape::Stairs => {
            let boxes = block::stairs_boxes(world_map.get_block_metadata(pos));
            for (bounds, out_box) in boxes.iter().zip(out.iter_mut()) {
                *out_box = offset_box(*bounds, pos);
            }
            return 2;
        }
        Shape::Piston => block::piston_base_bounds(world_map.get_block_metadata(pos)),
        Shape::PistonMoving => {
            let state = match world_map.pistons.get(&pos) {
                Some(state) => *state,
                None => return 0,
            };
            if state.stored == Block::air || state.stored == Block::piston_moving {
                return 0;
            }
            if !state.stored.has_collision() {
                return 0;
            }

            let shift = piston_displacement(state, 0.0);
            let bounds = state.stored.selection_bounds(state.stored_metadata);
            out[0] = offset_box(
                Bounds {
                    min: [
                        bounds.min[0] + shift[0],
                        bounds.min[1] + shift[1],
                        bounds.min[2] + shift[2],
                    ],
                    max: [
                        bounds.max[0] + shift[0],
                        bounds.max[1] + shift[1],
                        bounds.max[2] + shift[2],
                    ],
                },
                pos,
            );
            return 1;
        }
        Shape::PistonHead => {
            let metadata = world_map.get_block_metadata(pos);
            out[0] = offset_box(block::piston_head_plate_bounds(metadata), pos);
            out[1] = offset_box(block::piston_head_shaft_bounds(metadata), pos);
            return 2;
        }
        Shape::Partial(height) => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, height, 1.0],
        },
        _ => Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
    };
    out[0] = offset_box(bounds, pos);
    1
}

// PORT-STUB: `rosebed-fluid` implements its `BlockView` for its own
// `world_shim::World` wrapper and for `rosebed_chunk::Chunk`, but not for
// `rosebed_world::World`; the orphan rule forbids implementing the foreign
// trait for the foreign type here. This newtype forwards the two accessors.
struct FluidBlockView<'a>(&'a World);

impl fluid::BlockView for FluidBlockView<'_> {
    fn get_block(&self, pos: BlockPos) -> Block {
        self.0.get_block(pos)
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        self.0.get_block_metadata(pos)
    }
}

// PORT-STUB: `rosebed-world`'s piston tile shim `Moving` is the type
// `World.pistons` actually stores, and it has no `displacement`. The real port
// in `rosebed-piston-rail` cannot stand in for it here: its `Moving.stored` is
// `rosebed_piston_rail::block_shim::Block`, a lossy 18-id enum, so it cannot
// represent a moving piston carrying any other block. This reproduces the
// four-line `displacement` from `offset` and `facing`.
fn piston_displacement(
    state: rosebed_world::tile_shims::piston::Moving,
    partial_ticks: f32,
) -> [f32; 3] {
    let along = state.offset(partial_ticks);
    let delta = state.facing.step();
    [
        along * delta[0] as f32,
        along * delta[1] as f32,
        along * delta[2] as f32,
    ]
}

fn colliding_boxes(world_map: &World, query: Aabb, out: &mut [Aabb; MAX_COLLIDING_BOXES]) -> usize {
    let min_x = util::floor_double(query.min_x);
    let max_x = util::floor_double(query.max_x);
    let min_y = (util::floor_double(query.min_y) - 1).clamp(0, chunk::HEIGHT as i32 - 1);
    let max_y = util::floor_double(query.max_y).clamp(0, chunk::HEIGHT as i32 - 1);
    let min_z = util::floor_double(query.min_z);
    let max_z = util::floor_double(query.max_z);

    let mut count: usize = 0;
    let mut x = min_x;
    while x <= max_x {
        let mut y = min_y;
        while y <= max_y {
            let mut z = min_z;
            while z <= max_z {
                let id = world_map.get_block(BlockPos::new(x, y, z));
                if id.has_collision() {
                    let mut boxes = [EMPTY_AABB; 2];
                    let emitted = block_boxes(world_map, id, BlockPos::new(x, y, z), &mut boxes);
                    for candidate in &boxes[..emitted] {
                        if count == MAX_COLLIDING_BOXES {
                            break;
                        }
                        out[count] = *candidate;
                        count += 1;
                    }
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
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
    let mut box_buf = [EMPTY_AABB; MAX_COLLIDING_BOXES];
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

pub struct MoveResult {
    pub aabb: Aabb,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
}

pub fn move_entity(world_map: &World, aabb: Aabb, dx: f64, dy: f64, dz: f64) -> MoveResult {
    move_entity_among(world_map, aabb, dx, dy, dz, &[])
}

pub fn move_entity_among(
    world_map: &World,
    aabb: Aabb,
    dx: f64,
    dy: f64,
    dz: f64,
    obstacles: &[Aabb],
) -> MoveResult {
    let mut box_buf = [EMPTY_AABB; MAX_COLLIDING_BOXES];
    let broad = aabb.add_coord(dx, dy, dz);
    let count = colliding_boxes(world_map, broad, &mut box_buf);
    let boxes = &box_buf[..count];

    let mut result = aabb;

    let mut moved_y = dy;
    for candidate in boxes {
        moved_y = candidate.calculate_y_offset(result, moved_y);
    }
    for candidate in obstacles {
        if candidate.intersects(broad) {
            moved_y = candidate.calculate_y_offset(result, moved_y);
        }
    }
    result = result.offset(0.0, moved_y, 0.0);

    let mut moved_x = dx;
    for candidate in boxes {
        moved_x = candidate.calculate_x_offset(result, moved_x);
    }
    for candidate in obstacles {
        if candidate.intersects(broad) {
            moved_x = candidate.calculate_x_offset(result, moved_x);
        }
    }
    result = result.offset(moved_x, 0.0, 0.0);

    let mut moved_z = dz;
    for candidate in boxes {
        moved_z = candidate.calculate_z_offset(result, moved_z);
    }
    for candidate in obstacles {
        if candidate.intersects(broad) {
            moved_z = candidate.calculate_z_offset(result, moved_z);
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

const FLOW_ACCELERATION: f64 = 0.014;

pub fn ground_friction(world_map: &World, bx: Aabb, x: f64, z: f64, air_friction: f32) -> f32 {
    let below = world_map.get_block(BlockPos::new(
        util::floor_double(x),
        util::floor_double(bx.min_y) - 1,
        util::floor_double(z),
    ));
    let slipperiness = if below == Block::air {
        block::default_slipperiness
    } else {
        below.slipperiness()
    };
    slipperiness * air_friction
}

pub fn walk_acceleration(friction: f32) -> f32 {
    0.1 * (0.16277136 / (friction * friction * friction))
}

pub fn fluid_surface(world_map: &World, pos: BlockPos) -> f64 {
    let air = fluid::percent_air(world_map.get_block_metadata(pos));
    (pos.y + 1) as f64 - air as f64
}

pub fn handle_water_movement(world_map: &World, bx: Aabb) -> Option<Vec3> {
    let query = bx.contract(0.001, 0.001, 0.001);
    let min_x = util::floor_double(query.min_x);
    let max_x = util::floor_double(query.max_x + 1.0);
    let min_y = util::floor_double(query.min_y);
    let max_y = util::floor_double(query.max_y + 1.0);
    let min_z = util::floor_double(query.min_z);
    let max_z = util::floor_double(query.max_z + 1.0);

    if !world_map.chunks_exist(min_x, min_y, min_z, max_x, max_y, max_z) {
        return None;
    }

    let mut touching = false;
    let mut flow = Vec3::new(0.0, 0.0, 0.0);

    let mut x = min_x;
    while x < max_x {
        let mut y = min_y;
        while y < max_y {
            let mut z = min_z;
            while z < max_z {
                if world_map.get_block(BlockPos::new(x, y, z)).material() != Material::Water {
                    z += 1;
                    continue;
                }
                if (max_y as f64) < fluid_surface(world_map, BlockPos::new(x, y, z)) {
                    z += 1;
                    continue;
                }
                touching = true;
                flow = flow.add(fluid::flow_vector(
                    &FluidBlockView(world_map),
                    BlockPos::new(x, y, z),
                ));
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }

    if !touching {
        return None;
    }
    if flow.length() <= 0.0 {
        return Some(Vec3::new(0.0, 0.0, 0.0));
    }
    Some(flow.normalize().scale(FLOW_ACCELERATION))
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

pub fn touched_cells(bx: Aabb) -> TouchedCells {
    let min: [i32; 3] = [
        util::floor_double(bx.min_x + COLLIDED_INSET),
        util::floor_double(bx.min_y + COLLIDED_INSET),
        util::floor_double(bx.min_z + COLLIDED_INSET),
    ];
    let max: [i32; 3] = [
        util::floor_double(bx.max_x - COLLIDED_INSET),
        util::floor_double(bx.max_y - COLLIDED_INSET),
        util::floor_double(bx.max_z - COLLIDED_INSET),
    ];
    TouchedCells {
        min,
        max,
        cursor: min,
        exhausted: min[0] > max[0] || min[1] > max[1] || min[2] > max[2],
    }
}

pub fn count_touched_blocks(world_map: &World, bx: Aabb, id: Block) -> u32 {
    let mut cells = touched_cells(bx);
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

    let mut count: u32 = 0;
    while let Some(cell) = cells.next() {
        if world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) == id {
            count += 1;
        }
    }
    count
}

pub fn touches_block(world_map: &World, bx: Aabb, id: Block) -> bool {
    count_touched_blocks(world_map, bx, id) > 0
}

pub fn is_bounding_box_burning(world_map: &World, bx: Aabb) -> bool {
    let mut cells = touched_cells(bx);
    if !world_map.chunks_exist(
        cells.min[0],
        cells.min[1],
        cells.min[2],
        cells.max[0],
        cells.max[1],
        cells.max[2],
    ) {
        return false;
    }

    while let Some(cell) = cells.next() {
        match world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) {
            Block::fire | Block::flowing_lava | Block::stationary_lava => return true,
            _ => {}
        }
    }
    false
}

pub fn is_box_in_material(world_map: &World, bx: Aabb, material: Material) -> bool {
    let min_x = util::floor_double(bx.min_x);
    let max_x = util::floor_double(bx.max_x + 1.0);
    let min_y = util::floor_double(bx.min_y);
    let max_y = util::floor_double(bx.max_y + 1.0);
    let min_z = util::floor_double(bx.min_z);
    let max_z = util::floor_double(bx.max_z + 1.0);

    let mut x = min_x;
    while x < max_x {
        let mut y = min_y;
        while y < max_y {
            let mut z = min_z;
            while z < max_z {
                if world_map.get_block(BlockPos::new(x, y, z)).material() != material {
                    z += 1;
                    continue;
                }
                let meta = world_map.get_block_metadata(BlockPos::new(x, y, z));
                let top: f64 = (y + 1) as f64;
                let surface = if meta < 8 {
                    top - meta as f64 / 8.0
                } else {
                    top
                };
                if surface >= bx.min_y {
                    return true;
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
    false
}

pub const AUTO_JUMP_REACH: f64 = 0.35;

pub fn step_is_jumpable(world_map: &World, bx: Aabb, direction: [f32; 3]) -> bool {
    let ahead = bx.offset(
        direction[0] as f64 * AUTO_JUMP_REACH,
        0.0,
        direction[2] as f64 * AUTO_JUMP_REACH,
    );
    if !is_box_obstructed(world_map, ahead) {
        return false;
    }
    !is_box_obstructed(world_map, ahead.offset(0.0, 1.0, 0.0))
}

pub fn is_box_obstructed(world_map: &World, bx: Aabb) -> bool {
    let mut box_buf = [EMPTY_AABB; MAX_COLLIDING_BOXES];
    let count = colliding_boxes(world_map, bx, &mut box_buf);
    for candidate in &box_buf[..count] {
        if candidate.intersects(bx) {
            return true;
        }
    }
    false
}

pub fn is_any_liquid(world_map: &World, bx: Aabb) -> bool {
    let mut min_x = util::floor_double(bx.min_x);
    let mut min_y = util::floor_double(bx.min_y);
    let mut min_z = util::floor_double(bx.min_z);
    let max_x = util::floor_double(bx.max_x + 1.0);
    let max_y = util::floor_double(bx.max_y + 1.0);
    let max_z = util::floor_double(bx.max_z + 1.0);

    if bx.min_x < 0.0 {
        min_x -= 1;
    }
    if bx.min_y < 0.0 {
        min_y -= 1;
    }
    if bx.min_z < 0.0 {
        min_z -= 1;
    }

    let mut x = min_x;
    while x < max_x {
        let mut y = min_y;
        while y < max_y {
            let mut z = min_z;
            while z < max_z {
                if world_map.get_block(BlockPos::new(x, y, z)).is_liquid() {
                    return true;
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
    false
}

pub fn is_in_lava(world_map: &World, bx: Aabb) -> bool {
    let query = bx.expand(-0.1, -0.4, -0.1);
    let min_x = util::floor_double(query.min_x);
    let min_y = util::floor_double(query.min_y);
    let min_z = util::floor_double(query.min_z);
    let max_x = util::floor_double(query.max_x + 1.0);
    let max_y = util::floor_double(query.max_y + 1.0);
    let max_z = util::floor_double(query.max_z + 1.0);

    let mut x = min_x;
    while x < max_x {
        let mut y = min_y;
        while y < max_y {
            let mut z = min_z;
            while z < max_z {
                if world_map.get_block(BlockPos::new(x, y, z)).material() == Material::Lava {
                    return true;
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
    false
}

pub fn is_offset_position_in_liquid(
    world_map: &World,
    bx: Aabb,
    dx: f64,
    dy: f64,
    dz: f64,
) -> bool {
    let mut box_buf = [EMPTY_AABB; MAX_COLLIDING_BOXES];
    let offset = bx.offset(dx, dy, dz);
    let count = colliding_boxes(world_map, offset, &mut box_buf);
    for candidate in &box_buf[..count] {
        if candidate.intersects(offset) {
            return false;
        }
    }
    !is_any_liquid(world_map, offset)
}

pub fn is_inside_water(world_map: &World, eye_x: f64, eye_y: f64, eye_z: f64) -> bool {
    is_inside_material(world_map, Material::Water, eye_x, eye_y, eye_z)
}

pub fn is_inside_material(
    world_map: &World,
    material: Material,
    eye_x: f64,
    eye_y: f64,
    eye_z: f64,
) -> bool {
    let x = util::floor_double(eye_x);
    let y = util::floor_double(eye_y);
    let z = util::floor_double(eye_z);
    if world_map.get_block(BlockPos::new(x, y, z)).material() != material {
        return false;
    }

    let air = fluid::percent_air(world_map.get_block_metadata(BlockPos::new(x, y, z))) - 1.0 / 9.0;
    let surface: f32 = (y + 1) as f32 - air;
    eye_y < surface as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64) {
        assert!(
            (expected - actual).abs() < 1.0e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn test_world_with_floor(floor_top_y: u32) -> World {
        let mut w = World::new();
        let column = w.create_chunk(0, 0);
        for x in 0..chunk::WIDTH as u32 {
            for z in 0..chunk::WIDTH as u32 {
                let mut y: u32 = 0;
                while y < floor_top_y {
                    column.set_block(x, y, z, Block::stone);
                    y += 1;
                }
            }
        }
        w
    }

    #[test]
    fn a_single_slab_is_half_a_block_tall_to_walk_onto_a_double_slab_a_whole_one() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(2, 1, 0), Block::slab);

        let aabb = Aabb::new(1.2, 1.5, -0.3, 1.8, 2.4, 0.3);
        let onto_slab =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.5, true, false, 0.0, &[]);
        approx(0.4, onto_slab.dx);
        approx(1.5, onto_slab.aabb.min_y);

        w.set_block(BlockPos::new(2, 1, 0), Block::slab_double);
        let onto_double =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.5, true, false, 0.0, &[]);
        approx(0.4, onto_double.dx);
        approx(2.0, onto_double.aabb.min_y);
    }

    #[test]
    fn a_stairs_tread_is_walked_onto_while_its_tall_half_blocks_the_way() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(2, 1, 0), Block::stairs_cobblestone);
        w.set_block_metadata(BlockPos::new(2, 1, 0), 0);

        let aabb = Aabb::new(1.2, 1.5, -0.3, 1.8, 2.4, 0.3);
        let onto_tread =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.5, true, false, 0.0, &[]);
        approx(0.4, onto_tread.dx);
        approx(1.5, onto_tread.aabb.min_y);

        let into_back = move_entity(&w, onto_tread.aabb, 0.4, 0.0, 0.0);
        approx(0.3, into_back.dx);
        approx(2.5, into_back.aabb.max_x);
    }

    #[test]
    fn a_rise_of_half_a_block_is_stepped_over_when_the_entity_has_step_height() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(2, 1, 0), Block::stone);

        let aabb = Aabb::new(1.2, 1.5, -0.3, 1.8, 2.4, 0.3);
        let stepped =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.5, true, false, 0.0, &[]);

        approx(0.4, stepped.dx);
        approx(2.0, stepped.aabb.min_y);
    }

    #[test]
    fn the_same_rise_stops_an_entity_that_cannot_step() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(2, 1, 0), Block::stone);

        let aabb = Aabb::new(1.2, 1.5, -0.3, 1.8, 2.4, 0.3);
        let blocked =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.0, true, false, 0.0, &[]);

        approx(0.2, blocked.dx);
        approx(1.42, blocked.aabb.min_y);
    }

    #[test]
    fn a_step_that_lands_mid_block_locks_out_stepping_until_the_offset_decays() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(2, 1, 0), Block::stone);

        let aabb = Aabb::new(1.2, 1.5, -0.3, 1.8, 2.4, 0.3);
        let stepped =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.5, true, false, 0.0, &[]);
        approx(0.0, stepped.y_size);

        let locked =
            move_entity_stepping(&w, aabb, 0.4, -0.08, 0.0, 0.5, true, false, 0.2, &[]);
        approx(0.2, locked.dx);
    }

    #[test]
    fn a_cactus_is_a_sixteenth_narrower_and_shorter_than_the_cell_it_sits_in() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(9, 1, 8), Block::cactus);

        let walking = Aabb::new(7.7, 1.0, 7.7, 8.3, 2.8, 8.3);
        let into = move_entity(&w, walking, 1.0, 0.0, 0.0);
        approx(9.0 + 1.0 / 16.0, into.aabb.max_x);

        let falling = Aabb::new(8.7, 3.0, 7.7, 9.3, 4.8, 8.3);
        let landed = move_entity(&w, falling, 0.0, -2.0, 0.0);
        approx(2.0 - 1.0 / 16.0, landed.aabb.min_y);
    }

    #[test]
    fn a_ladder_is_a_two_sixteenth_panel_that_only_blocks_the_wall_it_hangs_on() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(9, 1, 8), Block::stone);
        w.set_block(BlockPos::new(8, 1, 8), Block::ladder);
        w.set_block_metadata(BlockPos::new(8, 1, 8), 4);

        let walking = Aabb::new(7.2, 1.0, 7.7, 7.8, 2.8, 8.3);
        let into = move_entity(&w, walking, 1.5, 0.0, 0.0);
        approx(9.0 - 2.0 / 16.0, into.aabb.max_x);
    }

    #[test]
    fn a_box_counts_as_touching_the_cell_it_barely_overlaps_but_not_the_one_it_only_abuts() {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(9, 1, 8), Block::cactus);

        let brushing = Aabb::new(8.2, 1.0, 7.7, 9.05, 2.8, 8.3);
        assert!(touches_block(&w, brushing, Block::cactus));

        let flush = Aabb::new(8.2, 1.0, 7.7, 9.0, 2.8, 8.3);
        assert!(!touches_block(&w, flush, Block::cactus));

        let standing_on_top = Aabb::new(8.7, 1.9375, 7.7, 9.3, 3.7375, 8.3);
        assert!(touches_block(&w, standing_on_top, Block::cactus));

        assert!(!touches_block(&w, brushing, Block::sand));
    }

    fn trapdoor_world(metadata: u8) -> World {
        let mut w = test_world_with_floor(1);
        w.set_block(BlockPos::new(8, 1, 9), Block::stone);
        w.set_block_and_metadata_with_notify(BlockPos::new(8, 1, 8), Block::trapdoor, metadata);
        w
    }

    #[test]
    fn an_open_trapdoor_drops_an_entity_through_and_bars_the_way_instead() {
        let w = trapdoor_world(block::trapdoor_open_bit);

        let above = Aabb::new(8.2, 2.0, 7.9, 8.8, 3.8, 8.5);
        let fell = move_entity(&w, above, 0.0, -1.0, 0.0);
        approx(1.0, fell.aabb.min_y);

        let beside = Aabb::new(8.2, 1.0, 6.7, 8.8, 2.8, 7.3);
        let blocked = move_entity(&w, beside, 0.0, 0.0, 2.0);
        let bounds = block::trapdoor_bounds(block::trapdoor_open_bit);
        approx(8.0 + bounds.min[2] as f64, blocked.aabb.max_z);
    }

    #[test]
    fn a_one_block_rise_is_jumpable_open_air_and_a_taller_wall_are_not() {
        let mut w = test_world_with_floor(0);
        let bx = Aabb::new(1.2, 0.0, -0.3, 1.8, 1.8, 0.3);
        let east = [1.0f32, 0.0, 0.0];

        assert!(!step_is_jumpable(&w, bx, east));

        w.set_block(BlockPos::new(2, 0, 0), Block::stone);
        assert!(step_is_jumpable(&w, bx, east));

        w.set_block(BlockPos::new(2, 1, 0), Block::stone);
        assert!(!step_is_jumpable(&w, bx, east));
    }
}
