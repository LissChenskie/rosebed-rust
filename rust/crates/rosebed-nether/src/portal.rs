//! Port of `src/world/portal.zig`.

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shim::block::{self, Block, Side};
use crate::shim::world::World;

pub const FRAME_WIDTH: i32 = 2;
pub const FRAME_HEIGHT: i32 = 3;

fn block_at(world: &World, pos: BlockPos) -> Block {
    world.get_block(pos)
}

fn set_block_at(world: &mut World, pos: BlockPos, id: Block) {
    world.set_block_with_notify(pos, id);
}

pub fn spans_x(world: &World, pos: BlockPos) -> bool {
    block_at(world, pos.offset(-1, 0, 0)) == Block::portal
        || block_at(world, pos.offset(1, 0, 0)) == Block::portal
}

pub fn bounds(world: &World, pos: BlockPos) -> block::Bounds {
    block::portal_bounds(spans_x(world, pos))
}

pub fn faces_neighbour(world: &World, pos: BlockPos, side: Side) -> bool {
    if block_at(world, pos) == Block::portal {
        return false;
    }

    let along_x = (block_at(world, pos.offset(-1, 0, 0)) == Block::portal
        && block_at(world, pos.offset(-2, 0, 0)) != Block::portal)
        || (block_at(world, pos.offset(1, 0, 0)) == Block::portal
            && block_at(world, pos.offset(2, 0, 0)) != Block::portal);
    let along_z = (block_at(world, pos.offset(0, 0, -1)) == Block::portal
        && block_at(world, pos.offset(0, 0, -2)) != Block::portal)
        || (block_at(world, pos.offset(0, 0, 1)) == Block::portal
            && block_at(world, pos.offset(0, 0, 2)) != Block::portal);

    match side {
        Side::West | Side::East => along_x,
        Side::North | Side::South => along_z,
        Side::Down | Side::Up => false,
    }
}

pub fn try_create(world: &mut World, origin: BlockPos) -> bool {
    let mut pos = origin;

    let mut step_x: i32 = 0;
    let mut step_z: i32 = 0;
    if block_at(world, pos.offset(-1, 0, 0)) == Block::obsidian
        || block_at(world, pos.offset(1, 0, 0)) == Block::obsidian
    {
        step_x = 1;
    }
    if block_at(world, pos.offset(0, 0, -1)) == Block::obsidian
        || block_at(world, pos.offset(0, 0, 1)) == Block::obsidian
    {
        step_z = 1;
    }
    if step_x == step_z {
        return false;
    }

    if block_at(world, pos.offset(-step_x, 0, -step_z)) == Block::air {
        pos = pos.offset(-step_x, 0, -step_z);
    }

    let mut across: i32 = -1;
    while across <= FRAME_WIDTH {
        let mut up: i32 = -1;
        while up <= FRAME_HEIGHT {
            let on_frame = across == -1 || across == FRAME_WIDTH || up == -1 || up == FRAME_HEIGHT;
            if (across == -1 || across == FRAME_WIDTH) && (up == -1 || up == FRAME_HEIGHT) {
                up += 1;
                continue;
            }

            let found = block_at(world, pos.offset(step_x * across, up, step_z * across));
            if on_frame {
                if found != Block::obsidian {
                    return false;
                }
            } else if found != Block::air && found != Block::fire {
                return false;
            }
            up += 1;
        }
        across += 1;
    }

    world.editing_blocks = true;

    across = 0;
    while across < FRAME_WIDTH {
        let mut up: i32 = 0;
        while up < FRAME_HEIGHT {
            set_block_at(
                world,
                pos.offset(step_x * across, up, step_z * across),
                Block::portal,
            );
            up += 1;
        }
        across += 1;
    }

    world.editing_blocks = false;
    true
}

pub fn on_neighbor_change(world: &mut World, pos: BlockPos) {
    let mut side_x: i32 = 0;
    let mut side_z: i32 = 1;
    if block_at(world, pos.offset(-1, 0, 0)) == Block::portal
        || block_at(world, pos.offset(1, 0, 0)) == Block::portal
    {
        side_x = 1;
        side_z = 0;
    }

    let mut foot = pos;
    while block_at(world, foot.offset(0, -1, 0)) == Block::portal {
        foot = foot.offset(0, -1, 0);
    }

    if block_at(world, foot.offset(0, -1, 0)) != Block::obsidian {
        set_block_at(world, pos, Block::air);
        return;
    }

    let mut height: i32 = 1;
    while height < 4 && block_at(world, foot.offset(0, height, 0)) == Block::portal {
        height += 1;
    }

    if height != FRAME_HEIGHT || block_at(world, foot.offset(0, height, 0)) != Block::obsidian {
        set_block_at(world, pos, Block::air);
        return;
    }

    let along_x = block_at(world, pos.offset(-1, 0, 0)) == Block::portal
        || block_at(world, pos.offset(1, 0, 0)) == Block::portal;
    let along_z = block_at(world, pos.offset(0, 0, -1)) == Block::portal
        || block_at(world, pos.offset(0, 0, 1)) == Block::portal;
    if along_x && along_z {
        set_block_at(world, pos, Block::air);
        return;
    }

    let forward_framed = block_at(world, pos.offset(side_x, 0, side_z)) == Block::obsidian
        && block_at(world, pos.offset(-side_x, 0, -side_z)) == Block::portal;
    let backward_framed = block_at(world, pos.offset(-side_x, 0, -side_z)) == Block::obsidian
        && block_at(world, pos.offset(side_x, 0, side_z)) == Block::portal;
    if !forward_framed && !backward_framed {
        set_block_at(world, pos, Block::air);
    }
}

pub const SEARCH_RADIUS: i32 = 128;
pub const BUILD_RADIUS: i32 = 16;

pub fn find_existing(world: &World, from: Vec3) -> Option<Vec3> {
    let mut best_distance: f64 = -1.0;
    let mut best = BlockPos::new(0, 0, 0);

    let center_x = from.x.floor() as i32;
    let center_z = from.z.floor() as i32;

    let mut x = center_x - SEARCH_RADIUS;
    while x <= center_x + SEARCH_RADIUS {
        let dx = x as f64 + 0.5 - from.x;
        let mut z = center_z - SEARCH_RADIUS;
        while z <= center_z + SEARCH_RADIUS {
            let dz = z as f64 + 0.5 - from.z;
            let mut y: i32 = 127;
            while y >= 0 {
                if block_at(world, BlockPos::new(x, y, z)) != Block::portal {
                    y -= 1;
                    continue;
                }
                while block_at(world, BlockPos::new(x, y - 1, z)) == Block::portal {
                    y -= 1;
                }

                let dy = y as f64 + 0.5 - from.y;
                let distance = dx * dx + dy * dy + dz * dz;
                if best_distance < 0.0 || distance < best_distance {
                    best_distance = distance;
                    best = BlockPos::new(x, y, z);
                }
                y -= 1;
            }
            z += 1;
        }
        x += 1;
    }

    if best_distance < 0.0 {
        return None;
    }

    let mut out = Vec3::new(
        best.x as f64 + 0.5,
        best.y as f64 + 0.5,
        best.z as f64 + 0.5,
    );

    if block_at(world, best.offset(-1, 0, 0)) == Block::portal {
        out.x -= 0.5;
    }
    if block_at(world, best.offset(1, 0, 0)) == Block::portal {
        out.x += 0.5;
    }
    if block_at(world, best.offset(0, 0, -1)) == Block::portal {
        out.z -= 0.5;
    }
    if block_at(world, best.offset(0, 0, 1)) == Block::portal {
        out.z += 0.5;
    }

    Some(out)
}

struct Placement {
    pos: BlockPos,
    orientation: i32,
    distance: f64,
}

fn clearance_at(world: &World, pos: BlockPos, step_x: i32, step_z: i32, depth: i32) -> bool {
    for across in 0..4 {
        for up in -1..4 {
            let cell = pos.offset(
                (across - 1) * step_x + depth * step_z,
                up,
                (across - 1) * step_z - depth * step_x,
            );
            if up < 0 {
                if !block_at(world, cell).material().is_solid() {
                    return false;
                }
            } else if block_at(world, cell) != Block::air {
                return false;
            }
        }
    }
    true
}

fn search_placement(
    world: &World,
    from: Vec3,
    first_orientation: i32,
    orientations: i32,
    depths: i32,
) -> Option<Placement> {
    let mut best: Option<Placement> = None;

    let center_x = from.x.floor() as i32;
    let center_z = from.z.floor() as i32;

    let mut x = center_x - BUILD_RADIUS;
    while x <= center_x + BUILD_RADIUS {
        let dx = x as f64 + 0.5 - from.x;
        let mut z = center_z - BUILD_RADIUS;
        while z <= center_z + BUILD_RADIUS {
            let dz = z as f64 + 0.5 - from.z;
            let mut y: i32 = 127;

            'column: while y >= 0 {
                if block_at(world, BlockPos::new(x, y, z)) != Block::air {
                    y -= 1;
                    continue;
                }
                while y > 0 && block_at(world, BlockPos::new(x, y - 1, z)) == Block::air {
                    y -= 1;
                }

                let mut orientation = first_orientation;
                while orientation < first_orientation + orientations {
                    let mut step_x = orientation % 2;
                    let mut step_z = 1 - step_x;
                    if orientations == 4 && orientation % 4 >= 2 {
                        step_x = -step_x;
                        step_z = -step_z;
                    }

                    let mut depth: i32 = 0;
                    while depth < depths {
                        if !clearance_at(world, BlockPos::new(x, y, z), step_x, step_z, depth) {
                            y -= 1;
                            continue 'column;
                        }
                        depth += 1;
                    }

                    let dy = y as f64 + 0.5 - from.y;
                    let distance = dx * dx + dy * dy + dz * dz;
                    if best.is_none() || distance < best.as_ref().unwrap().distance {
                        best = Some(Placement {
                            pos: BlockPos::new(x, y, z),
                            orientation: orientation % orientations,
                            distance,
                        });
                    }
                    orientation += 1;
                }
                y -= 1;
            }
            z += 1;
        }
        x += 1;
    }

    best
}

pub fn create(world: &mut World, rand: &mut JavaRandom, from: Vec3) {
    let first_orientation = rand.next_int_bound(4);

    let mut placement = search_placement(world, from, first_orientation, 4, 3);
    if placement.is_none() {
        placement = search_placement(world, from, first_orientation, 2, 1);
    }

    let mut origin = BlockPos::new(
        from.x.floor() as i32,
        from.y.floor() as i32,
        from.z.floor() as i32,
    );
    let mut orientation: i32 = 0;
    let clear = placement.is_some();

    if let Some(found) = placement {
        origin = found.pos;
        orientation = found.orientation;
    }

    let mut step_x = orientation % 2;
    let mut step_z = 1 - step_x;
    if orientation % 4 >= 2 {
        step_x = -step_x;
        step_z = -step_z;
    }

    if !clear {
        origin.y = origin.y.clamp(70, 118);

        let mut side: i32 = -1;
        while side <= 1 {
            let mut across: i32 = 1;
            while across < 3 {
                let mut up: i32 = -1;
                while up < 3 {
                    let cell = origin.offset(
                        (across - 1) * step_x + side * step_z,
                        up,
                        (across - 1) * step_z - side * step_x,
                    );
                    set_block_at(
                        world,
                        cell,
                        if up < 0 { Block::obsidian } else { Block::air },
                    );
                    up += 1;
                }
                across += 1;
            }
            side += 1;
        }
    }

    for _ in 0..4 {
        world.editing_blocks = true;
        for across in 0..4 {
            for up in -1..4 {
                let cell = origin.offset((across - 1) * step_x, up, (across - 1) * step_z);
                let frame = across == 0 || across == 3 || up == -1 || up == FRAME_HEIGHT;
                set_block_at(
                    world,
                    cell,
                    if frame {
                        Block::obsidian
                    } else {
                        Block::portal
                    },
                );
            }
        }
        world.editing_blocks = false;

        for across in 0..4 {
            for up in -1..4 {
                let cell = origin.offset((across - 1) * step_x, up, (across - 1) * step_z);
                let source = block_at(world, cell);
                world.notify_blocks_of_neighbor_change(cell, source);
            }
        }
    }
}

pub fn place_into(world: &mut World, rand: &mut JavaRandom, from: Vec3) -> Vec3 {
    if let Some(found) = find_existing(world, from) {
        return found;
    }

    create(world, rand, from);
    find_existing(world, from).unwrap_or(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obsidian_frame_world(along_x: bool) -> World {
        let mut w = World::new();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        chunk.set_block(x, 63, z, Block::stone);
                    }
                }
            }
        }

        let step_x: i32 = if along_x { 1 } else { 0 };
        let step_z: i32 = if along_x { 0 } else { 1 };

        let mut across: i32 = -1;
        while across <= FRAME_WIDTH {
            let mut up: i32 = -1;
            while up <= FRAME_HEIGHT {
                let on_frame =
                    across == -1 || across == FRAME_WIDTH || up == -1 || up == FRAME_HEIGHT;
                let corner =
                    (across == -1 || across == FRAME_WIDTH) && (up == -1 || up == FRAME_HEIGHT);
                if !on_frame || corner {
                    up += 1;
                    continue;
                }
                w.set_block(
                    BlockPos::new(8 + step_x * across, 64 + up, 8 + step_z * across),
                    Block::obsidian,
                );
                up += 1;
            }
            across += 1;
        }
        w
    }

    #[test]
    fn lighting_a_fire_inside_a_finished_obsidian_frame_fills_it_with_portal_blocks() {
        for along_x in [true, false] {
            let mut w = obsidian_frame_world(along_x);

            assert!(try_create(&mut w, BlockPos::new(8, 64, 8)));

            let step_x: i32 = if along_x { 1 } else { 0 };
            let step_z: i32 = if along_x { 0 } else { 1 };
            let mut across: i32 = 0;
            while across < FRAME_WIDTH {
                let mut up: i32 = 0;
                while up < FRAME_HEIGHT {
                    assert_eq!(
                        Block::portal,
                        w.get_block(BlockPos::new(
                            8 + step_x * across,
                            64 + up,
                            8 + step_z * across
                        )),
                    );
                    up += 1;
                }
                across += 1;
            }
        }
    }

    #[test]
    fn obsidian_on_neither_axis_or_both_leaves_the_frame_unlit() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        assert!(!try_create(&mut w, BlockPos::new(8, 64, 8)));

        w.set_block(BlockPos::new(7, 64, 8), Block::obsidian);
        w.set_block(BlockPos::new(8, 64, 7), Block::obsidian);
        assert!(!try_create(&mut w, BlockPos::new(8, 64, 8)));
    }

    fn lit_portal_world() -> World {
        let mut w = obsidian_frame_world(true);
        assert!(try_create(&mut w, BlockPos::new(8, 64, 8)));
        w
    }

    #[test]
    fn a_portal_block_in_a_whole_frame_survives_its_neighbours_changing() {
        let mut w = lit_portal_world();

        let mut across: i32 = 0;
        while across < FRAME_WIDTH {
            let mut up: i32 = 0;
            while up < FRAME_HEIGHT {
                on_neighbor_change(&mut w, BlockPos::new(8 + across, 64 + up, 8));
                assert_eq!(
                    Block::portal,
                    w.get_block(BlockPos::new(8 + across, 64 + up, 8))
                );
                up += 1;
            }
            across += 1;
        }
    }

    #[test]
    fn the_teleporter_lands_on_the_nearest_portal_centred_in_its_mouth() {
        let w = lit_portal_world();

        let found = find_existing(&w, Vec3::new(8.5, 64.0, 8.5)).unwrap();

        assert!((found.x - 9.0).abs() < 1.0e-9, "found.x = {}", found.x);
        assert!((found.y - 64.5).abs() < 1.0e-9, "found.y = {}", found.y);
        assert!((found.z - 8.5).abs() < 1.0e-9, "found.z = {}", found.z);
    }

    fn stone_world(radius: i32) -> World {
        let mut w = World::new();
        for chunk_x in -radius..=radius {
            for chunk_z in -radius..=radius {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..16u32 {
                    for z in 0..16u32 {
                        for y in 0..64u32 {
                            chunk.set_block(x, y, z, Block::stone);
                        }
                    }
                }
            }
        }
        w
    }

    #[test]
    fn the_teleporter_carves_a_fresh_portal_where_none_exists_and_lands_in_it() {
        let mut w = stone_world(2);

        let mut rand = JavaRandom::new(7);
        let landed = place_into(&mut w, &mut rand, Vec3::new(8.5, 64.0, 8.5));

        let at_x = landed.x.floor() as i32;
        let at_y = landed.y.floor() as i32;
        let at_z = landed.z.floor() as i32;
        assert_eq!(Block::portal, w.get_block(BlockPos::new(at_x, at_y, at_z)));
        assert!(find_existing(&w, Vec3::new(8.5, 64.0, 8.5)).is_some());
    }

    #[test]
    fn a_portal_carved_out_of_thin_air_still_gets_an_obsidian_frame_under_it() {
        let mut w = World::new();
        for chunk_x in -2..=2 {
            for chunk_z in -2..=2 {
                w.create_chunk(chunk_x, chunk_z);
            }
        }

        let mut rand = JavaRandom::new(3);
        let landed = place_into(&mut w, &mut rand, Vec3::new(8.5, 90.0, 8.5));

        let at_x = landed.x.floor() as i32;
        let at_y = landed.y.floor() as i32;
        let at_z = landed.z.floor() as i32;

        assert_eq!(Block::portal, w.get_block(BlockPos::new(at_x, at_y, at_z)));
        assert!(at_y >= 70 && at_y <= 118, "at_y = {at_y}");
        assert_eq!(
            Block::obsidian,
            w.get_block(BlockPos::new(at_x, at_y - 1, at_z))
        );
    }

    #[test]
    fn a_portal_lights_the_frame_it_stands_in() {
        let mut w = lit_portal_world();

        crate::shim::light::relight_chunk(&mut w, 0, 0);

        assert_eq!(11u8, w.get_block_light(BlockPos::new(8, 64, 8)));
        assert_eq!(10u8, w.get_block_light(BlockPos::new(8, 64, 9)));
    }

    #[test]
    fn arriving_in_the_nether_carves_a_portal_into_real_nether_terrain() {
        use crate::nether_generator::NetherGenerator;

        let mut generator = NetherGenerator::new(12345);

        let mut w = World::new();

        let from_x: f64 = 8.5 / 8.0;
        let from_z: f64 = 8.5 / 8.0;
        for chunk_x in -2..=2 {
            for chunk_z in -2..=2 {
                w.get_or_generate_chunk(&mut generator, chunk_x, chunk_z);
            }
        }

        let mut rand = JavaRandom::new(9);
        let landed = place_into(&mut w, &mut rand, Vec3::new(from_x, 70.0, from_z));

        let at_x = landed.x.floor() as i32;
        let at_y = landed.y.floor() as i32;
        let at_z = landed.z.floor() as i32;

        assert_eq!(Block::portal, w.get_block(BlockPos::new(at_x, at_y, at_z)));
        assert_eq!(
            Block::obsidian,
            w.get_block(BlockPos::new(at_x, at_y - 1, at_z))
        );

        let found_again = find_existing(&w, Vec3::new(from_x, 70.0, from_z)).unwrap();
        assert!((landed.x - found_again.x).abs() < 1.0e-9);
        assert!((landed.z - found_again.z).abs() < 1.0e-9);
    }

    #[test]
    fn a_portal_shows_only_the_two_broad_faces_it_presents() {
        let w = lit_portal_world();

        assert!(faces_neighbour(&w, BlockPos::new(8, 64, 7), Side::North));
        assert!(faces_neighbour(&w, BlockPos::new(8, 64, 9), Side::South));

        assert!(!faces_neighbour(&w, BlockPos::new(7, 64, 8), Side::West));
        assert!(!faces_neighbour(&w, BlockPos::new(10, 64, 8), Side::East));
    }
}
