//! PORT-STUB: minimal local stand-in for `src/game/physics.zig`.
//!
//! The AABB sweep and the stepping variant are kept operation for operation;
//! only collision shapes are reduced to full cubes and water flow is reduced
//! to a zero push, since the block shim has no partial shapes or fluid flow.

use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::math::util::floor_double;

use crate::shim::world::{Block, BlockPos, Material, World};

const max_colliding_boxes: usize = 64;

fn colliding_boxes(world_map: &World, query: Aabb, out: &mut [Aabb; max_colliding_boxes]) -> usize {
    let min_x = floor_double(query.min_x);
    let max_x = floor_double(query.max_x);
    let min_y = (floor_double(query.min_y) - 1).clamp(0, crate::shim::world::Chunk::height - 1);
    let max_y = floor_double(query.max_y).clamp(0, crate::shim::world::Chunk::height - 1);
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
                if count == max_colliding_boxes {
                    break;
                }
                out[count] = Aabb::new(
                    x as f64,
                    y as f64,
                    z as f64,
                    x as f64 + 1.0,
                    y as f64 + 1.0,
                    z as f64 + 1.0,
                );
                count += 1;
            }
        }
    }
    count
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
    let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); max_colliding_boxes];
    let broad = aabb.add_coord(dx, dy, dz);
    let count = colliding_boxes(world_map, broad, &mut box_buf);
    let boxes = &box_buf[..count];

    let mut result = aabb;

    let mut moved_y = dy;
    for block in boxes {
        moved_y = block.calculate_y_offset(result, moved_y);
    }
    for block in obstacles {
        if block.intersects(broad) {
            moved_y = block.calculate_y_offset(result, moved_y);
        }
    }
    result = result.offset(0.0, moved_y, 0.0);

    let mut moved_x = dx;
    for block in boxes {
        moved_x = block.calculate_x_offset(result, moved_x);
    }
    for block in obstacles {
        if block.intersects(broad) {
            moved_x = block.calculate_x_offset(result, moved_x);
        }
    }
    result = result.offset(moved_x, 0.0, 0.0);

    let mut moved_z = dz;
    for block in boxes {
        moved_z = block.calculate_z_offset(result, moved_z);
    }
    for block in obstacles {
        if block.intersects(broad) {
            moved_z = block.calculate_z_offset(result, moved_z);
        }
    }
    result = result.offset(0.0, 0.0, moved_z);

    MoveResult { aabb: result, dx: moved_x, dy: moved_y, dz: moved_z }
}

pub struct StepResult {
    pub aabb: Aabb,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub y_size: f64,
}

const step_lock: f64 = 0.05;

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
    let flat = StepResult { aabb: plain.aabb, dx: plain.dx, dy: plain.dy, dz: plain.dz, y_size };

    let landed = on_ground || (dy != plain.dy && dy < 0.0);
    let unlocked = sneaking || y_size < step_lock;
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

pub fn ground_friction(world_map: &World, bbox: Aabb, x: f64, z: f64, air_friction: f32) -> f32 {
    let below = world_map.get_block(BlockPos::new(
        floor_double(x),
        floor_double(bbox.min_y) - 1,
        floor_double(z),
    ));
    let slipperiness = if below == Block::air {
        crate::shim::world::block::default_slipperiness
    } else {
        below.slipperiness()
    };
    slipperiness * air_friction
}

pub fn walk_acceleration(friction: f32) -> f32 {
    0.1 * (0.16277136 / (friction * friction * friction))
}

pub fn handle_water_movement(world_map: &World, bbox: Aabb) -> Option<Vec3> {
    let query = bbox.contract(0.001, 0.001, 0.001);
    let min_x = floor_double(query.min_x);
    let max_x = floor_double(query.max_x + 1.0);
    let min_y = floor_double(query.min_y);
    let max_y = floor_double(query.max_y + 1.0);
    let min_z = floor_double(query.min_z);
    let max_z = floor_double(query.max_z + 1.0);

    if !world_map.chunks_exist(min_x, min_y, min_z, max_x, max_y, max_z) {
        return None;
    }

    let mut touching = false;
    for x in min_x..max_x {
        for y in min_y..max_y {
            for z in min_z..max_z {
                let id = world_map.get_block(BlockPos::new(x, y, z));
                if id.material() != Material::water {
                    continue;
                }
                touching = true;
            }
        }
    }

    // PORT-STUB: fluid flow vectors are not shimmed; still water pushes zero.
    if !touching { None } else { Some(Vec3::ZERO) }
}

pub const collided_inset: f64 = 0.001;

pub struct TouchedCells {
    min: [i32; 3],
    max: [i32; 3],
    cursor: [i32; 3],
    exhausted: bool,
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

pub fn touched_cells(bbox: Aabb) -> TouchedCells {
    let min = [
        floor_double(bbox.min_x + collided_inset),
        floor_double(bbox.min_y + collided_inset),
        floor_double(bbox.min_z + collided_inset),
    ];
    let max = [
        floor_double(bbox.max_x - collided_inset),
        floor_double(bbox.max_y - collided_inset),
        floor_double(bbox.max_z - collided_inset),
    ];
    TouchedCells {
        min,
        max,
        cursor: min,
        exhausted: min[0] > max[0] || min[1] > max[1] || min[2] > max[2],
    }
}

pub fn count_touched_blocks(world_map: &World, bbox: Aabb, id: Block) -> u32 {
    let mut cells = touched_cells(bbox);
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

    let mut count = 0;
    while let Some(cell) = cells.next() {
        if world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) == id {
            count += 1;
        }
    }
    count
}

pub fn touches_block(world_map: &World, bbox: Aabb, id: Block) -> bool {
    count_touched_blocks(world_map, bbox, id) > 0
}

pub fn is_bounding_box_burning(world_map: &World, bbox: Aabb) -> bool {
    let mut cells = touched_cells(bbox);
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

pub fn is_box_obstructed(world_map: &World, bbox: Aabb) -> bool {
    let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); max_colliding_boxes];
    let count = colliding_boxes(world_map, bbox, &mut box_buf);
    box_buf[..count].iter().any(|candidate| candidate.intersects(bbox))
}

pub fn is_any_liquid(world_map: &World, bbox: Aabb) -> bool {
    let mut min_x = floor_double(bbox.min_x);
    let mut min_y = floor_double(bbox.min_y);
    let mut min_z = floor_double(bbox.min_z);
    let max_x = floor_double(bbox.max_x + 1.0);
    let max_y = floor_double(bbox.max_y + 1.0);
    let max_z = floor_double(bbox.max_z + 1.0);

    if bbox.min_x < 0.0 {
        min_x -= 1;
    }
    if bbox.min_y < 0.0 {
        min_y -= 1;
    }
    if bbox.min_z < 0.0 {
        min_z -= 1;
    }

    for x in min_x..max_x {
        for y in min_y..max_y {
            for z in min_z..max_z {
                if world_map.get_block(BlockPos::new(x, y, z)).is_liquid() {
                    return true;
                }
            }
        }
    }
    false
}

pub fn is_in_lava(world_map: &World, bbox: Aabb) -> bool {
    let query = bbox.expand(-0.1, -0.4, -0.1);
    let min_x = floor_double(query.min_x);
    let min_y = floor_double(query.min_y);
    let min_z = floor_double(query.min_z);
    let max_x = floor_double(query.max_x + 1.0);
    let max_y = floor_double(query.max_y + 1.0);
    let max_z = floor_double(query.max_z + 1.0);

    for x in min_x..max_x {
        for y in min_y..max_y {
            for z in min_z..max_z {
                if world_map.get_block(BlockPos::new(x, y, z)).material() == Material::lava {
                    return true;
                }
            }
        }
    }
    false
}

pub fn is_offset_position_in_liquid(
    world_map: &World,
    bbox: Aabb,
    dx: f64,
    dy: f64,
    dz: f64,
) -> bool {
    let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); max_colliding_boxes];
    let offset = bbox.offset(dx, dy, dz);
    let count = colliding_boxes(world_map, offset, &mut box_buf);
    for candidate in &box_buf[..count] {
        if candidate.intersects(offset) {
            return false;
        }
    }
    !is_any_liquid(world_map, offset)
}

pub fn is_inside_water(world_map: &World, eye_x: f64, eye_y: f64, eye_z: f64) -> bool {
    is_inside_material(world_map, Material::water, eye_x, eye_y, eye_z)
}

pub fn is_inside_material(
    world_map: &World,
    material: Material,
    eye_x: f64,
    eye_y: f64,
    eye_z: f64,
) -> bool {
    let x = floor_double(eye_x);
    let y = floor_double(eye_y);
    let z = floor_double(eye_z);
    if world_map.get_block(BlockPos::new(x, y, z)).material() != material {
        return false;
    }

    // PORT-STUB: fluid height metadata is not shimmed; a liquid block fills
    // its cell.
    let surface: f64 = (y + 1) as f64;
    eye_y < surface
}
