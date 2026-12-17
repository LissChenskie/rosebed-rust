//! PORT-STUB: the tree generators of `src/world/gen/decorate.zig`.
//!
//! `rosebed-decorate` is the real port of the same file, but its generators
//! take its own concrete `World`/`Chunk` shim types rather than a shared
//! trait, so driving them from this crate's `World` would mean copying the
//! whole world state in and out per call. Only the tree generators
//! `random_tick.rs` and `farming.rs` reach are extracted here: the oak/birch
//! variant generator, the spruce generator and the big-tree generator. Each is
//! a straight port of the Zig original with the same random draws and the same
//! order. The `JavaRandom` argument of the originals is folded into
//! `World::rand` because Rust cannot lend the same world out twice.

use rosebed_core::math::util::floor_double;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

use crate::shims::block::Block;
use crate::shims::world::World;

const HEIGHT: i32 = crate::shims::chunk::HEIGHT as i32;

pub fn generate_tree(world: &mut World, x: i32, y_in: i32, z: i32) -> bool {
    generate_tree_variant(world, x, y_in, z, 4, 0)
}

pub fn generate_birch_tree(world: &mut World, x: i32, y_in: i32, z: i32) -> bool {
    generate_tree_variant(world, x, y_in, z, 5, 2)
}

fn generate_tree_variant(
    world: &mut World,
    x: i32,
    y_in: i32,
    z: i32,
    height_base: i32,
    wood_metadata: u8,
) -> bool {
    let trunk_height = world.rand.next_int_bound(3) + height_base;
    if y_in < 1 || y_in + trunk_height + 1 > HEIGHT {
        return false;
    }

    let mut can_grow = true;
    let mut check_y = y_in;
    while check_y <= y_in + 1 + trunk_height && can_grow {
        let mut margin: i32 = 1;
        if check_y == y_in {
            margin = 0;
        }
        if check_y >= y_in + 1 + trunk_height - 2 {
            margin = 2;
        }

        let mut dx = -margin;
        while dx <= margin && can_grow {
            let mut dz = -margin;
            while dz <= margin && can_grow {
                if check_y < 0 || check_y >= HEIGHT {
                    can_grow = false;
                } else {
                    let id = world.get_block(BlockPos::new(x + dx, check_y, z + dz));
                    if id != Block::air && id != Block::leaves {
                        can_grow = false;
                    }
                }
                dz += 1;
            }
            dx += 1;
        }
        check_y += 1;
    }
    if !can_grow {
        return false;
    }

    if y_in < 1 {
        return false;
    }
    let below = world.get_block(BlockPos::new(x, y_in - 1, z));
    if (below != Block::grass && below != Block::dirt) || y_in >= HEIGHT - trunk_height - 1 {
        return false;
    }

    world.set_block(BlockPos::new(x, y_in - 1, z), Block::dirt);

    let mut ly = y_in - 3 + trunk_height;
    while ly <= y_in + trunk_height {
        let dy = ly - (y_in + trunk_height);
        let margin = 1 - dy / 2;

        let mut lx = x - margin;
        while lx <= x + margin {
            let dx = lx - x;
            let mut lz = z - margin;
            while lz <= z + margin {
                let dz = lz - z;
                if ly < 0 || ly >= HEIGHT {
                    lz += 1;
                    continue;
                }
                if dx.abs() != margin
                    || dz.abs() != margin
                    || (world.rand.next_int_bound(2) != 0 && dy != 0)
                {
                    if !world.get_block(BlockPos::new(lx, ly, lz)).is_opaque_cube() {
                        world.set_block(BlockPos::new(lx, ly, lz), Block::leaves);
                        world.set_block_metadata(BlockPos::new(lx, ly, lz), wood_metadata);
                    }
                }
                lz += 1;
            }
            lx += 1;
        }
        ly += 1;
    }

    let mut trunk_y: i32 = 0;
    while trunk_y < trunk_height {
        let ty = y_in + trunk_y;
        if ty < 0 || ty >= HEIGHT {
            trunk_y += 1;
            continue;
        }
        let id = world.get_block(BlockPos::new(x, ty, z));
        if id == Block::air || id == Block::leaves {
            world.set_block(BlockPos::new(x, ty, z), Block::log);
            world.set_block_metadata(BlockPos::new(x, ty, z), wood_metadata);
        }
        trunk_y += 1;
    }

    true
}

const TAIGA_WOOD_METADATA: u8 = 1;

fn taiga_space_is_clear(
    world: &World,
    pos: BlockPos,
    height: i32,
    bare_height: i32,
    max_radius: i32,
) -> bool {
    if pos.y < 1 || pos.y + height + 1 > HEIGHT {
        return false;
    }

    let mut cy = pos.y;
    while cy <= pos.y + 1 + height {
        if cy < 0 || cy >= HEIGHT {
            return false;
        }
        let radius: i32 = if cy - pos.y < bare_height { 0 } else { max_radius };

        let mut cx = pos.x - radius;
        while cx <= pos.x + radius {
            let mut cz = pos.z - radius;
            while cz <= pos.z + radius {
                let id = world.get_block(BlockPos::new(cx, cy, cz));
                if id != Block::air && id != Block::leaves {
                    return false;
                }
                cz += 1;
            }
            cx += 1;
        }
        cy += 1;
    }
    true
}

fn taiga_ground_is_suitable(world: &World, pos: BlockPos, height: i32) -> bool {
    let below = world.get_block(pos.offset(0, -1, 0));
    (below == Block::grass || below == Block::dirt) && pos.y < HEIGHT - height - 1
}

fn place_taiga_leaf_layer(world: &mut World, pos: BlockPos, radius: i32) {
    let mut cx = pos.x - radius;
    while cx <= pos.x + radius {
        let mut cz = pos.z - radius;
        while cz <= pos.z + radius {
            if (cx - pos.x).abs() == radius && (cz - pos.z).abs() == radius && radius > 0 {
                cz += 1;
                continue;
            }
            if world.get_block(BlockPos::new(cx, pos.y, cz)).is_opaque_cube() {
                cz += 1;
                continue;
            }
            world.set_block(BlockPos::new(cx, pos.y, cz), Block::leaves);
            world.set_block_metadata(BlockPos::new(cx, pos.y, cz), TAIGA_WOOD_METADATA);
            cz += 1;
        }
        cx += 1;
    }
}

fn place_taiga_trunk(world: &mut World, pos: BlockPos, height: i32) {
    let mut i: i32 = 0;
    while i < height {
        let id = world.get_block(pos.offset(0, i, 0));
        if id == Block::air || id == Block::leaves {
            world.set_block(pos.offset(0, i, 0), Block::log);
            world.set_block_metadata(pos.offset(0, i, 0), TAIGA_WOOD_METADATA);
        }
        i += 1;
    }
}

pub fn generate_spruce_tree(world: &mut World, pos: BlockPos) -> bool {
    let height = world.rand.next_int_bound(4) + 6;
    let bare_height = 1 + world.rand.next_int_bound(2);
    let leaf_layers = height - bare_height;
    let max_radius = 2 + world.rand.next_int_bound(2);

    if !taiga_space_is_clear(world, pos, height, bare_height, max_radius) {
        return false;
    }
    if !taiga_ground_is_suitable(world, pos, height) {
        return false;
    }

    world.set_block(pos.offset(0, -1, 0), Block::dirt);

    let mut radius: i32 = world.rand.next_int_bound(2);
    let mut radius_limit: i32 = 1;
    let mut radius_after_reset: i32 = 0;

    let mut layer: i32 = 0;
    while layer <= leaf_layers {
        place_taiga_leaf_layer(
            world,
            BlockPos::new(pos.x, pos.y + height - layer, pos.z),
            radius,
        );
        if radius >= radius_limit {
            radius = radius_after_reset;
            radius_after_reset = 1;
            radius_limit += 1;
            if radius_limit > max_radius {
                radius_limit = max_radius;
            }
        } else {
            radius += 1;
        }
        layer += 1;
    }

    let trunk_height = height - world.rand.next_int_bound(3);
    place_taiga_trunk(world, pos, trunk_height);
    true
}

const BIG_TREE_LEAF_CLUSTER_HEIGHT: i32 = 5;
const BIG_TREE_AXIS_PAIR: [usize; 6] = [2, 0, 0, 1, 2, 1];

fn big_tree_dominant_axis(delta: [i32; 3]) -> usize {
    let mut dominant: usize = 0;
    for axis in 0..3 {
        if delta[axis].abs() > delta[dominant].abs() {
            dominant = axis;
        }
    }
    dominant
}

fn big_tree_line_is_clear(world: &World, from: [i32; 3], to: [i32; 3]) -> bool {
    let mut delta = [0i32; 3];
    for axis in 0..3 {
        delta[axis] = to[axis] - from[axis];
    }

    let dominant = big_tree_dominant_axis(delta);
    if delta[dominant] == 0 {
        return true;
    }

    let first = BIG_TREE_AXIS_PAIR[dominant];
    let second = BIG_TREE_AXIS_PAIR[dominant + 3];
    let step: i32 = if delta[dominant] > 0 { 1 } else { -1 };
    let first_slope = delta[first] as f64 / delta[dominant] as f64;
    let second_slope = delta[second] as f64 / delta[dominant] as f64;

    let mut at = [0i32; 3];
    let mut i: i32 = 0;
    let end = delta[dominant] + step;
    while i != end {
        at[dominant] = from[dominant] + i;
        at[first] = floor_double(from[first] as f64 + i as f64 * first_slope);
        at[second] = floor_double(from[second] as f64 + i as f64 * second_slope);
        let id = world.get_block(BlockPos::new(at[0], at[1], at[2]));
        if id != Block::air && id != Block::leaves {
            return false;
        }
        i += step;
    }
    true
}

fn big_tree_draw_log_line(world: &mut World, from: [i32; 3], to: [i32; 3]) {
    let mut delta = [0i32; 3];
    for axis in 0..3 {
        delta[axis] = to[axis] - from[axis];
    }

    let dominant = big_tree_dominant_axis(delta);
    if delta[dominant] == 0 {
        return;
    }

    let first = BIG_TREE_AXIS_PAIR[dominant];
    let second = BIG_TREE_AXIS_PAIR[dominant + 3];
    let step: i32 = if delta[dominant] > 0 { 1 } else { -1 };
    let first_slope = delta[first] as f64 / delta[dominant] as f64;
    let second_slope = delta[second] as f64 / delta[dominant] as f64;

    let mut at = [0i32; 3];
    let mut i: i32 = 0;
    let end = delta[dominant] + step;
    while i != end {
        at[dominant] = from[dominant] + i;
        at[first] = floor_double(from[first] as f64 + i as f64 * first_slope + 0.5);
        at[second] = floor_double(from[second] as f64 + i as f64 * second_slope + 0.5);
        world.set_block(BlockPos::new(at[0], at[1], at[2]), Block::log);
        i += step;
    }
}

fn big_tree_leaf_disc(world: &mut World, center: [i32; 3], radius: f32) {
    let reach: i32 = (radius as f64 + 0.618) as i32;
    let mut dx = -reach;
    while dx <= reach {
        let mut dz = -reach;
        while dz <= reach {
            let fdx = (dx.abs() as f64) + 0.5;
            let fdz = (dz.abs() as f64) + 0.5;
            if (fdx.powf(2.0) + fdz.powf(2.0)).sqrt() > radius as f64 {
                dz += 1;
                continue;
            }
            let id = world.get_block(BlockPos::new(center[0] + dx, center[1], center[2] + dz));
            if id != Block::air && id != Block::leaves {
                dz += 1;
                continue;
            }
            world.set_block(BlockPos::new(center[0] + dx, center[1], center[2] + dz), Block::leaves);
            dz += 1;
        }
        dx += 1;
    }
}

fn big_tree_leaf_radius(offset: i32) -> f32 {
    if offset < 0 || offset >= BIG_TREE_LEAF_CLUSTER_HEIGHT {
        return -1.0;
    }
    if offset != 0 && offset != BIG_TREE_LEAF_CLUSTER_HEIGHT - 1 {
        3.0
    } else {
        2.0
    }
}

fn big_tree_layer_size(trunk_size: i32, layer: i32) -> f32 {
    let trunk_size_f = trunk_size as f32;
    if (layer as f64) < (trunk_size_f as f64) * 0.3 {
        return -1.618;
    }

    let half = trunk_size_f / 2.0;
    let offset = half - layer as f32;

    let size: f32;
    if offset == 0.0 {
        size = half;
    } else if offset.abs() >= half {
        size = 0.0;
    } else {
        size = (((half as f64).abs().powf(2.0)) - ((offset as f64).abs().powf(2.0)))
            .sqrt() as f32;
    }
    size * 0.5
}

pub fn generate_big_tree(world: &mut World, x: i32, y_in: i32, z: i32) -> bool {
    let mut rand = JavaRandom::new(world.rand.next_long());
    let base = [x, y_in, z];

    let mut trunk_size: i32 = 5 + rand.next_int_bound(12);

    let below = world.get_block(BlockPos::new(x, y_in - 1, z));
    if below != Block::grass && below != Block::dirt {
        return false;
    }

    let mut probed: i32 = 0;
    while probed < trunk_size {
        let id = world.get_block(BlockPos::new(x, y_in + probed, z));
        if id == Block::air || id == Block::leaves {
            probed += 1;
            continue;
        }
        if probed < 6 {
            return false;
        }
        trunk_size = probed;
        break;
    }

    let crown_height: i32 = floor_double(trunk_size as f64 * 0.618).min(trunk_size - 1);
    let trunk_top = base[1] + crown_height;

    let branches_per_layer_f = 1.382 + ((trunk_size as f64) / 13.0).powf(2.0);
    let branches_per_layer: i32 = 1.max(branches_per_layer_f as i32);

    #[derive(Clone, Copy)]
    struct Cluster {
        x: i32,
        y: i32,
        z: i32,
        base_y: i32,
    }

    let mut clusters = [Cluster {
        x: 0,
        y: 0,
        z: 0,
        base_y: 0,
    }; 128];

    let mut cluster_y = base[1] + trunk_size - BIG_TREE_LEAF_CLUSTER_HEIGHT;
    let mut layer = cluster_y - base[1];
    clusters[0] = Cluster {
        x: base[0],
        y: cluster_y,
        z: base[2],
        base_y: trunk_top,
    };
    let mut cluster_count: usize = 1;
    cluster_y -= 1;

    while layer >= 0 {
        let layer_size = big_tree_layer_size(trunk_size, layer);
        if layer_size >= 0.0 {
            let mut i: i32 = 0;
            while i < branches_per_layer {
                let reach = layer_size as f64 * (rand.next_float() as f64 + 0.328);
                let angle = rand.next_float() as f64 * 2.0 * 3.14159;
                let tip = [
                    floor_double(reach * angle.sin() + base[0] as f64 + 0.5),
                    cluster_y,
                    floor_double(reach * angle.cos() + base[2] as f64 + 0.5),
                ];
                if !big_tree_line_is_clear(
                    world,
                    tip,
                    [tip[0], tip[1] + BIG_TREE_LEAF_CLUSTER_HEIGHT, tip[2]],
                ) {
                    i += 1;
                    continue;
                }

                let spread = (((base[0] - tip[0]).abs() as f64).powf(2.0)
                    + ((base[2] - tip[2]).abs() as f64).powf(2.0))
                .sqrt();
                let tip_y_f = tip[1] as f64;
                let drop = spread * 0.381;
                let branch_base_y: i32 = if tip_y_f - drop > trunk_top as f64 {
                    trunk_top
                } else {
                    (tip_y_f - drop) as i32
                };

                if !big_tree_line_is_clear(world, [base[0], branch_base_y, base[2]], tip) {
                    i += 1;
                    continue;
                }

                if cluster_count >= clusters.len() {
                    break;
                }
                clusters[cluster_count] = Cluster {
                    x: tip[0],
                    y: tip[1],
                    z: tip[2],
                    base_y: branch_base_y,
                };
                cluster_count += 1;
                i += 1;
            }
        }
        cluster_y -= 1;
        layer -= 1;
    }

    for c in &clusters[..cluster_count] {
        let mut offset: i32 = 0;
        while offset < BIG_TREE_LEAF_CLUSTER_HEIGHT {
            big_tree_leaf_disc(
                world,
                [c.x, c.y + offset, c.z],
                big_tree_leaf_radius(offset),
            );
            offset += 1;
        }
    }

    big_tree_draw_log_line(world, base, [base[0], trunk_top, base[2]]);

    for c in &clusters[..cluster_count] {
        if ((c.base_y - base[1]) as f64) < (trunk_size as f64) * 0.2 {
            continue;
        }
        big_tree_draw_log_line(world, [base[0], c.base_y, base[2]], [c.x, c.y, c.z]);
    }

    true
}
