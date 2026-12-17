//! Port of `src/world/fluid.zig`.

use std::f64::consts::PI;

use rosebed_block::block::{Block, Material, Stack};
use rosebed_chunk::chunk::Chunk;
use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;

/// From `max_decay`.
const MAX_DECAY: i32 = 8;
/// From `falling` (a `u4` in the original).
const FALLING: u8 = 8;

/// The Rust form of the `anytype` block access that `fluid.zig` uses in
/// `Fluid.at`, `flowDecay`, `effectiveFlowDecay`, `isBlockSolid`, `flowVector`
/// and `flowAngle` (`World` in the port; `World`/`ChunkView` in the original).
pub trait BlockView {
    fn get_block(&self, pos: BlockPos) -> Block;
    fn get_block_metadata(&self, pos: BlockPos) -> u8;
}

/// The world operations the fluid simulation needs.
///
/// `fluid.zig` receives the whole `World` and mutates it directly. In the Rust
/// port this trait is exactly the slice of that surface the simulation uses,
/// so `rosebed-world` can implement it on its `World` without `rosebed-fluid`
/// having to depend on `rosebed-world` (which would be a cycle, since
/// `rosebed-world` calls the simulation).
pub trait FluidWorld: BlockView {
    fn set_block(&mut self, pos: BlockPos, id: Block);
    fn set_block_metadata(&mut self, pos: BlockPos, value: u8);
    fn set_block_with_notify(&mut self, pos: BlockPos, id: Block);
    fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8);
    fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8);
    fn mark_changed(&mut self, pos: BlockPos);
    fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block);
    fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32);
    fn drop_block(&mut self, pos: BlockPos, stack: Stack);
    fn rand(&mut self) -> &mut JavaRandom;
    fn has_sky(&self) -> bool;
    fn play_fizz_at(&mut self, pos: BlockPos);
}

/// A single chunk acts as a block view for the `ChunkView` uses of the
/// original (`flowVector`/`flowAngle`); positions outside it read as air.
impl BlockView for Chunk {
    fn get_block(&self, pos: BlockPos) -> Block {
        match local(pos) {
            Some((x, y, z)) => Chunk::get_block(self, x, y, z),
            None => Block::air,
        }
    }

    fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        match local(pos) {
            Some((x, y, z)) => Chunk::get_block_metadata(self, x, y, z),
            None => 0,
        }
    }
}

/// Chunk-local coordinates for `pos`, or `None` when it is outside the chunk.
fn local(pos: BlockPos) -> Option<(u32, u32, u32)> {
    if pos.y < 0
        || pos.y >= rosebed_chunk::chunk::HEIGHT as i32
        || pos.x < 0
        || pos.z < 0
        || pos.x >= rosebed_chunk::chunk::WIDTH as i32
        || pos.z >= rosebed_chunk::chunk::WIDTH as i32
    {
        return None;
    }
    Some((pos.x as u32, pos.y as u32, pos.z as u32))
}

/// From `Direction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Direction {
    dx: i32,
    dz: i32,
}

/// From `flow_order`.
const FLOW_ORDER: [Direction; 4] = [
    Direction { dx: -1, dz: 0 },
    Direction { dx: 1, dz: 0 },
    Direction { dx: 0, dz: -1 },
    Direction { dx: 0, dz: 1 },
];

/// From `vector_order`.
const VECTOR_ORDER: [Direction; 4] = [
    Direction { dx: -1, dz: 0 },
    Direction { dx: 0, dz: -1 },
    Direction { dx: 1, dz: 0 },
    Direction { dx: 0, dz: 1 },
];

/// From `percentAir`.
pub fn percent_air(meta: u8) -> f32 {
    let level: u8 = if meta >= FALLING { 0 } else { meta };
    (u32::from(level) + 1) as f32 / 9.0
}

/// From `Fluid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fluid {
    Water,
    Lava,
}

impl Fluid {
    /// From `Fluid.of`.
    fn of(target: Material) -> Option<Fluid> {
        match target {
            Material::Water => Some(Fluid::Water),
            Material::Lava => Some(Fluid::Lava),
            _ => None,
        }
    }

    /// From `Fluid.at`.
    fn at<V: BlockView + ?Sized>(world_map: &V, pos: BlockPos) -> Option<Fluid> {
        Fluid::of(world_map.get_block(pos).material())
    }

    /// From `Fluid.material`.
    fn material(self) -> Material {
        match self {
            Fluid::Water => Material::Water,
            Fluid::Lava => Material::Lava,
        }
    }

    /// From `Fluid.flowing`.
    fn flowing(self) -> Block {
        match self {
            Fluid::Water => Block::flowing_water,
            Fluid::Lava => Block::flowing_lava,
        }
    }

    /// From `Fluid.stationary`.
    fn stationary(self) -> Block {
        match self {
            Fluid::Water => Block::stationary_water,
            Fluid::Lava => Block::stationary_lava,
        }
    }

    /// From `Fluid.spreadPerBlock`.
    fn spread_per_block(self, has_sky: bool) -> i32 {
        match self {
            Fluid::Water => 1,
            Fluid::Lava => {
                if has_sky {
                    2
                } else {
                    1
                }
            }
        }
    }

    /// From `Fluid.holds`.
    fn holds(self, id: Block) -> bool {
        id.material() == self.material()
    }

    /// From `Fluid.flowDecay`.
    fn flow_decay<V: BlockView + ?Sized>(self, world_map: &V, pos: BlockPos) -> i32 {
        if !self.holds(world_map.get_block(pos)) {
            return -1;
        }
        i32::from(world_map.get_block_metadata(pos))
    }

    /// From `Fluid.effectiveFlowDecay`.
    fn effective_flow_decay<V: BlockView + ?Sized>(self, world_map: &V, pos: BlockPos) -> i32 {
        let decay = self.flow_decay(world_map, pos);
        if decay >= MAX_DECAY {
            return 0;
        }
        decay
    }

    /// From `Fluid.isSource`.
    fn is_source<V: BlockView + ?Sized>(self, world_map: &V, pos: BlockPos) -> bool {
        self.holds(world_map.get_block(pos)) && world_map.get_block_metadata(pos) == 0
    }

    /// From `Fluid.canDisplace`.
    fn can_displace<V: BlockView + ?Sized>(self, world_map: &V, pos: BlockPos) -> bool {
        let target = world_map.get_block(pos).material();
        if target == self.material() {
            return false;
        }
        if target == Material::Lava {
            return false;
        }
        !blocks_flow(world_map, pos)
    }

    /// From `Fluid.isBlockSolid`.
    fn is_block_solid<V: BlockView + ?Sized>(self, world_map: &V, pos: BlockPos) -> bool {
        let target = world_map.get_block(pos).material();
        if target == self.material() {
            return false;
        }
        if target == Material::Ice {
            return false;
        }
        target.is_solid()
    }
}

/// From `blocksFlow`.
fn blocks_flow<V: BlockView + ?Sized>(world_map: &V, pos: BlockPos) -> bool {
    let id = world_map.get_block(pos);
    if id == Block::reed {
        return true;
    }
    id.is_solid()
}

/// From `Smallest`.
struct Smallest {
    decay: i32,
    adjacent_sources: u32,
}

impl Smallest {
    /// From `Smallest.merge`.
    fn merge<V: BlockView + ?Sized>(self, fluid: Fluid, world_map: &V, pos: BlockPos) -> Smallest {
        let mut decay = fluid.flow_decay(world_map, pos);
        if decay < 0 {
            return self;
        }

        let mut adjacent_sources = self.adjacent_sources;
        if decay == 0 {
            adjacent_sources += 1;
        }
        if decay >= MAX_DECAY {
            decay = 0;
        }

        Smallest {
            decay: if self.decay >= 0 && decay >= self.decay {
                self.decay
            } else {
                decay
            },
            adjacent_sources,
        }
    }
}

/// From `calculateFlowCost`.
fn calculate_flow_cost<V: BlockView + ?Sized>(
    fluid: Fluid,
    world_map: &V,
    pos: BlockPos,
    distance: u32,
    came_from: usize,
) -> u32 {
    let mut cost: u32 = 1000;

    for (index, direction) in FLOW_ORDER.iter().enumerate() {
        if index / 2 == came_from / 2 && index != came_from {
            continue;
        }

        let nx = pos.x + direction.dx;
        let nz = pos.z + direction.dz;
        if blocks_flow(world_map, BlockPos::new(nx, pos.y, nz)) {
            continue;
        }
        if fluid.is_source(world_map, BlockPos::new(nx, pos.y, nz)) {
            continue;
        }

        if !blocks_flow(world_map, BlockPos::new(nx, pos.y - 1, nz)) {
            return distance;
        }
        if distance < 4 {
            cost = cost.min(calculate_flow_cost(
                fluid,
                world_map,
                BlockPos::new(nx, pos.y, nz),
                distance + 1,
                index,
            ));
        }
    }

    cost
}

/// From `optimalFlowDirections`.
fn optimal_flow_directions<V: BlockView + ?Sized>(
    fluid: Fluid,
    world_map: &V,
    pos: BlockPos,
) -> [bool; 4] {
    let mut costs: [u32; 4] = [0; 4];

    for (index, direction) in FLOW_ORDER.iter().enumerate() {
        costs[index] = 1000;

        let nx = pos.x + direction.dx;
        let nz = pos.z + direction.dz;
        if blocks_flow(world_map, BlockPos::new(nx, pos.y, nz)) {
            continue;
        }
        if fluid.is_source(world_map, BlockPos::new(nx, pos.y, nz)) {
            continue;
        }

        costs[index] = if !blocks_flow(world_map, BlockPos::new(nx, pos.y - 1, nz)) {
            0
        } else {
            calculate_flow_cost(
                fluid,
                world_map,
                BlockPos::new(nx, pos.y, nz),
                1,
                index,
            )
        };
    }

    let cheapest = costs[0].min(costs[1]).min(costs[2].min(costs[3]));

    let mut optimal: [bool; 4] = [false; 4];
    for (index, cost) in costs.iter().enumerate() {
        optimal[index] = *cost == cheapest;
    }
    optimal
}

/// From `flowInto`.
fn flow_into<W: FluidWorld + ?Sized>(fluid: Fluid, world_map: &mut W, pos: BlockPos, decay: u8) {
    if !fluid.can_displace(world_map, pos) {
        return;
    }

    let washed_away = world_map.get_block(pos);
    if washed_away != Block::air && fluid == Fluid::Water {
        let meta = world_map.get_block_metadata(pos);
        if let Some(stack) = washed_away.drop(meta, world_map.rand()) {
            world_map.drop_block(pos, stack);
        }
    }

    world_map.set_block_and_metadata_with_notify(pos, fluid.flowing(), decay);
}

/// From `settle`.
fn settle<W: FluidWorld + ?Sized>(fluid: Fluid, world_map: &mut W, pos: BlockPos) {
    let meta = world_map.get_block_metadata(pos);
    world_map.set_block(pos, fluid.stationary());
    world_map.set_block_metadata(pos, meta);
    world_map.mark_changed(pos);
}

/// From `checkForHarden`.
fn check_for_harden<W: FluidWorld + ?Sized>(fluid: Fluid, world_map: &mut W, pos: BlockPos) {
    if fluid != Fluid::Lava {
        return;
    }

    // The original is a labeled `for (...) |offset| { ... break true; } else false;`.
    let mut touches_water = false;
    for offset in [
        [0, 0, -1],
        [0, 0, 1],
        [-1, 0, 0],
        [1, 0, 0],
        [0, 1, 0],
    ] {
        if world_map
            .get_block(pos.offset(offset[0], offset[1], offset[2]))
            .material()
            == Material::Water
        {
            touches_water = true;
            break;
        }
    }
    if !touches_water {
        return;
    }

    let meta = world_map.get_block_metadata(pos);
    if meta == 0 {
        world_map.set_block_with_notify(pos, Block::obsidian);
    } else if meta <= 4 {
        world_map.set_block_with_notify(pos, Block::cobblestone);
    }

    trigger_lava_mix_effects(world_map, pos);
}

/// From `triggerLavaMixEffects`.
fn trigger_lava_mix_effects<W: FluidWorld + ?Sized>(world_map: &mut W, pos: BlockPos) {
    world_map.play_fizz_at(pos);
}

/// From `onBlockAdded`.
pub fn on_block_added<W: FluidWorld + ?Sized>(world_map: &mut W, pos: BlockPos) {
    let Some(fluid) = Fluid::at(&*world_map, pos) else {
        return;
    };
    check_for_harden(fluid, world_map, pos);

    if world_map.get_block(pos) != fluid.flowing() {
        return;
    }
    world_map.schedule_block_update(pos, fluid.flowing(), fluid.flowing().tick_rate());
}

/// From `onNeighborChange`.
pub fn on_neighbor_change<W: FluidWorld + ?Sized>(world_map: &mut W, pos: BlockPos) {
    let Some(fluid) = Fluid::at(&*world_map, pos) else {
        return;
    };
    check_for_harden(fluid, world_map, pos);

    if world_map.get_block(pos) != fluid.stationary() {
        return;
    }

    let meta = world_map.get_block_metadata(pos);
    world_map.set_block(pos, fluid.flowing());
    world_map.set_block_metadata(pos, meta);
    world_map.mark_changed(pos);
    world_map.schedule_block_update(pos, fluid.flowing(), fluid.flowing().tick_rate());
}

/// From `tick`.
pub fn tick<W: FluidWorld + ?Sized>(world_map: &mut W, pos: BlockPos) {
    let Some(fluid) = Fluid::at(&*world_map, pos) else {
        return;
    };
    let spread_per_block = fluid.spread_per_block(world_map.has_sky());

    let mut decay = fluid.flow_decay(&*world_map, pos);
    let mut settles = true;

    if decay > 0 {
        let mut smallest = Smallest {
            decay: -100,
            adjacent_sources: 0,
        };
        smallest = smallest.merge(fluid, world_map, pos.offset(-1, 0, 0));
        smallest = smallest.merge(fluid, world_map, pos.offset(1, 0, 0));
        smallest = smallest.merge(fluid, world_map, pos.offset(0, 0, -1));
        smallest = smallest.merge(fluid, world_map, pos.offset(0, 0, 1));

        let mut settled = smallest.decay + spread_per_block;
        if settled >= MAX_DECAY || smallest.decay < 0 {
            settled = -1;
        }

        let above = fluid.flow_decay(&*world_map, pos.offset(0, 1, 0));
        if above >= 0 {
            settled = if above >= MAX_DECAY {
                above
            } else {
                above + MAX_DECAY
            };
        }

        if smallest.adjacent_sources >= 2 && fluid == Fluid::Water {
            let below = world_map.get_block(pos.offset(0, -1, 0)).material();
            if below.is_solid() {
                settled = 0;
            } else if below == fluid.material() && world_map.get_block_metadata(pos) == 0 {
                settled = 0;
            }
        }

        if fluid == Fluid::Lava
            && decay < MAX_DECAY
            && settled < MAX_DECAY
            && settled > decay
            && world_map.rand().next_int_bound(4) != 0
        {
            settled = decay;
            settles = false;
        }

        if settled != decay {
            decay = settled;
            if settled < 0 {
                world_map.set_block_with_notify(pos, Block::air);
            } else {
                world_map.set_block_metadata_with_notify(pos, meta4(settled));
                world_map.schedule_block_update(
                    pos,
                    fluid.flowing(),
                    fluid.flowing().tick_rate(),
                );
                world_map.notify_blocks_of_neighbor_change(pos, fluid.flowing());
            }
        } else if settles {
            settle(fluid, world_map, pos);
        }
    } else {
        settle(fluid, world_map, pos);
    }

    if fluid.can_displace(world_map, pos.offset(0, -1, 0)) {
        let below_decay = if decay >= MAX_DECAY {
            decay
        } else {
            decay + MAX_DECAY
        };
        world_map.set_block_and_metadata_with_notify(
            pos.offset(0, -1, 0),
            fluid.flowing(),
            meta4(below_decay),
        );
        return;
    }

    if decay < 0 {
        return;
    }
    if decay != 0 && !blocks_flow(world_map, pos.offset(0, -1, 0)) {
        return;
    }

    let spread_decay: i32 = if decay >= MAX_DECAY {
        1
    } else {
        decay + spread_per_block
    };
    if spread_decay >= MAX_DECAY {
        return;
    }

    let optimal = optimal_flow_directions(fluid, world_map, pos);
    for (direction, allowed) in FLOW_ORDER.iter().zip(optimal) {
        if !allowed {
            continue;
        }
        flow_into(
            fluid,
            world_map,
            pos.offset(direction.dx, 0, direction.dz),
            meta4(spread_decay),
        );
    }
}

/// From `flowVector`.
pub fn flow_vector<V: BlockView + ?Sized>(world_map: &V, pos: BlockPos) -> Vec3 {
    let mut vector = Vec3::new(0.0, 0.0, 0.0);
    let Some(fluid) = Fluid::at(world_map, pos) else {
        return vector;
    };
    let decay = fluid.effective_flow_decay(world_map, pos);

    for direction in VECTOR_ORDER {
        let nx = pos.x + direction.dx;
        let nz = pos.z + direction.dz;
        let mut neighbor_decay =
            fluid.effective_flow_decay(world_map, BlockPos::new(nx, pos.y, nz));

        if neighbor_decay < 0 {
            if world_map
                .get_block(BlockPos::new(nx, pos.y, nz))
                .material()
                .is_solid()
            {
                continue;
            }
            neighbor_decay =
                fluid.effective_flow_decay(world_map, BlockPos::new(nx, pos.y - 1, nz));
            if neighbor_decay < 0 {
                continue;
            }
            let difference = f64::from(neighbor_decay - (decay - MAX_DECAY));
            vector = vector.add(Vec3::new(
                f64::from(direction.dx) * difference,
                0.0,
                f64::from(direction.dz) * difference,
            ));
        } else {
            let difference = f64::from(neighbor_decay - decay);
            vector = vector.add(Vec3::new(
                f64::from(direction.dx) * difference,
                0.0,
                f64::from(direction.dz) * difference,
            ));
        }
    }

    if world_map.get_block_metadata(pos) >= FALLING {
        let blocked = fluid.is_block_solid(world_map, pos.offset(0, 0, -1))
            || fluid.is_block_solid(world_map, pos.offset(0, 0, 1))
            || fluid.is_block_solid(world_map, pos.offset(-1, 0, 0))
            || fluid.is_block_solid(world_map, pos.offset(1, 0, 0))
            || fluid.is_block_solid(world_map, pos.offset(0, 1, -1))
            || fluid.is_block_solid(world_map, pos.offset(0, 1, 1))
            || fluid.is_block_solid(world_map, pos.offset(-1, 1, 0))
            || fluid.is_block_solid(world_map, pos.offset(1, 1, 0));
        if blocked {
            vector = vector.normalize().add(Vec3::new(0.0, -6.0, 0.0));
        }
    }

    vector.normalize()
}

/// From `flowAngle`.
pub fn flow_angle<V: BlockView + ?Sized>(world_map: &V, pos: BlockPos) -> Option<f32> {
    let vector = flow_vector(world_map, pos);
    if vector.x == 0.0 && vector.z == 0.0 {
        return None;
    }
    Some((vector.z.atan2(vector.x) - PI * 0.5) as f32)
}

/// Mirrors Zig's `@intCast` to `u4`, which traps on an out-of-range value.
fn meta4(value: i32) -> u8 {
    assert!(
        (0..16).contains(&value),
        "metadata out of range for u4: {value}"
    );
    value as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_world::World;
    use rosebed_block::block::Id;
    use rosebed_chunk::chunk::WIDTH;

    fn test_world(floor_top_y: u32) -> World {
        let mut world_map = World::new();

        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = world_map.create_chunk(chunk_x, chunk_z);
                for x in 0..WIDTH as u32 {
                    for z in 0..WIDTH as u32 {
                        let mut y: u32 = 0;
                        while y < floor_top_y {
                            chunk.set_block(x, y, z, Block::stone);
                            y += 1;
                        }
                    }
                }
            }
        }
        world_map
    }

    fn run_ticks(world_map: &mut World, count: usize) {
        for _ in 0..count {
            world_map.time += 1;
            world_map.tick_updates();
            world_map.changed.clear();
            world_map.dropped.clear();
        }
    }

    fn place_source(world_map: &mut World, pos: BlockPos) {
        world_map.set_block_and_metadata_with_notify(pos, Block::flowing_water, 0);
    }

    fn place_lava(world_map: &mut World, pos: BlockPos, decay: u8) {
        world_map.set_block_and_metadata_with_notify(pos, Block::flowing_lava, decay);
    }

    #[test]
    fn a_source_settles_into_stationary_water_and_spreads_to_its_four_neighbours() {
        let mut world_map = test_world(64);

        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 100);

        assert_eq!(
            Block::stationary_water,
            world_map.get_block(BlockPos::new(8, 64, 8))
        );
        assert_eq!(0, world_map.get_block_metadata(BlockPos::new(8, 64, 8)));

        for offset in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
            let x = 8 + offset[0];
            let z = 8 + offset[1];
            assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(x, 64, z))));
            assert_eq!(1, world_map.get_block_metadata(BlockPos::new(x, 64, z)));
        }
    }

    #[test]
    fn water_spreads_exactly_seven_blocks_from_a_source() {
        let mut world_map = test_world(64);

        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 100);

        assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(15, 64, 8))));
        assert_eq!(7, world_map.get_block_metadata(BlockPos::new(15, 64, 8)));
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(16, 64, 8)));
    }

    #[test]
    fn water_falls_straight_down_and_marks_the_falling_metadata_bit() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(8, 63, 8), Block::air);
        world_map.set_block(BlockPos::new(8, 62, 8), Block::air);
        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 20);

        for y in [63, 62] {
            assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(8, y, 8))));
            assert!(world_map.get_block_metadata(BlockPos::new(8, y, 8)) >= FALLING);
        }
    }

    #[test]
    fn two_sources_one_block_apart_turn_the_gap_between_them_into_a_source() {
        let mut world_map = test_world(64);

        place_source(&mut world_map, BlockPos::new(7, 64, 8));
        place_source(&mut world_map, BlockPos::new(9, 64, 8));
        run_ticks(&mut world_map, 20);

        assert_eq!(
            Block::stationary_water,
            world_map.get_block(BlockPos::new(8, 64, 8))
        );
        assert_eq!(0, world_map.get_block_metadata(BlockPos::new(8, 64, 8)));
    }

    #[test]
    fn removing_the_source_drains_every_block_it_filled() {
        let mut world_map = test_world(64);

        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 100);
        assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(12, 64, 8))));

        world_map.set_block_with_notify(BlockPos::new(8, 64, 8), Block::air);
        run_ticks(&mut world_map, 200);

        let mut x: i32 = 1;
        while x <= 15 {
            let mut z: i32 = 1;
            while z <= 15 {
                assert_eq!(Block::air, world_map.get_block(BlockPos::new(x, 64, z)));
                z += 1;
            }
            x += 1;
        }
    }

    #[test]
    fn flowing_water_prefers_the_direction_with_a_hole_to_fall_into() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(11, 63, 8), Block::air);
        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 10);

        assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(9, 64, 8))));
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(7, 64, 8)));
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(8, 64, 7)));
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(8, 64, 9)));
    }

    #[test]
    fn a_solid_wall_stops_water_from_spreading_through_it() {
        let mut world_map = test_world(64);

        let mut z: i32 = 0;
        while z < 16 {
            world_map.set_block(BlockPos::new(10, 64, z), Block::stone);
            z += 1;
        }

        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 100);

        assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(9, 64, 8))));
        assert_eq!(Block::stone, world_map.get_block(BlockPos::new(10, 64, 8)));
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(11, 64, 8)));
    }

    #[test]
    fn water_washes_a_flower_away_and_leaves_its_drop_behind() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(9, 64, 8), Block::rose);
        place_source(&mut world_map, BlockPos::new(8, 64, 8));

        for _ in 0..6 {
            world_map.time += 1;
            world_map.tick_updates();
        }

        assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(9, 64, 8))));

        let mut found_rose = false;
        for drop in world_map.dropped_stacks() {
            if drop.id.eql(Id::Block(Block::rose)) {
                found_rose = true;
            }
        }
        assert!(found_rose);
    }

    #[test]
    fn breaking_a_block_beside_settled_water_lets_it_flow_back_in() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(8, 64, 8), Block::stationary_water);
        world_map.set_block(BlockPos::new(9, 64, 8), Block::stone);
        run_ticks(&mut world_map, 5);
        assert_eq!(
            Block::stationary_water,
            world_map.get_block(BlockPos::new(8, 64, 8))
        );

        world_map.set_block_with_notify(BlockPos::new(9, 64, 8), Block::air);
        run_ticks(&mut world_map, 10);

        assert!(Fluid::Water.holds(world_map.get_block(BlockPos::new(9, 64, 8))));
    }

    #[test]
    fn the_flow_vector_points_away_from_the_source() {
        let mut world_map = test_world(64);

        place_source(&mut world_map, BlockPos::new(8, 64, 8));
        run_ticks(&mut world_map, 20);

        let flow = flow_vector(&world_map, BlockPos::new(10, 64, 8));
        assert!(flow.x > 0.0);
        assert!((0.0 - flow.z).abs() < 1.0e-9);
    }

    #[test]
    fn a_real_chunk_works_as_the_block_view_for_the_flow_vector() {
        let mut chunk = Chunk::init(0, 0);

        // A source at (8, 64, 8) and one flowing level at (9, 64, 8): at the
        // flowing block the gradient must point away from the source.
        chunk.set_block(8, 64, 8, Block::stationary_water);
        chunk.set_block(9, 64, 8, Block::flowing_water);
        chunk.set_block_metadata(9, 64, 8, 1);

        let flow = flow_vector(&chunk, BlockPos::new(9, 64, 8));
        assert!(flow.x > 0.0);
        assert!((0.0 - flow.z).abs() < 1.0e-9);
        assert!(flow_angle(&chunk, BlockPos::new(9, 64, 8)).is_some());
    }

    #[test]
    fn a_lava_source_spreads_exactly_three_blocks_and_settles_into_stationary_lava() {
        let mut world_map = test_world(64);

        place_lava(&mut world_map, BlockPos::new(8, 64, 8), 0);
        run_ticks(&mut world_map, 200);

        assert_eq!(
            Block::stationary_lava,
            world_map.get_block(BlockPos::new(8, 64, 8))
        );
        assert_eq!(0, world_map.get_block_metadata(BlockPos::new(8, 64, 8)));

        for (expected, distance) in [2u8, 4, 6].into_iter().zip(1i32..) {
            let x = 8 + distance;
            assert!(Fluid::Lava.holds(world_map.get_block(BlockPos::new(x, 64, 8))));
            assert_eq!(expected, world_map.get_block_metadata(BlockPos::new(x, 64, 8)));
        }
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(12, 64, 8)));
    }

    #[test]
    fn lava_under_no_sky_spreads_as_far_as_water_does() {
        let mut world_map = test_world(64);
        world_map.has_sky = false;

        place_lava(&mut world_map, BlockPos::new(8, 64, 8), 0);
        run_ticks(&mut world_map, 2000);

        for (expected, distance) in [1u8, 2, 3, 4, 5, 6, 7].into_iter().zip(1i32..) {
            let x = 8 + distance;
            assert!(Fluid::Lava.holds(world_map.get_block(BlockPos::new(x, 64, 8))));
            assert_eq!(expected, world_map.get_block_metadata(BlockPos::new(x, 64, 8)));
        }
        assert_eq!(Block::air, world_map.get_block(BlockPos::new(16, 64, 8)));
    }

    #[test]
    fn lava_falls_straight_down_and_marks_the_falling_metadata_bit() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(8, 63, 8), Block::air);
        world_map.set_block(BlockPos::new(8, 62, 8), Block::air);
        place_lava(&mut world_map, BlockPos::new(8, 64, 8), 0);
        run_ticks(&mut world_map, 200);

        for y in [63, 62] {
            assert!(Fluid::Lava.holds(world_map.get_block(BlockPos::new(8, y, 8))));
            assert!(world_map.get_block_metadata(BlockPos::new(8, y, 8)) >= FALLING);
        }
    }

    #[test]
    fn water_beside_flowing_lava_hardens_it_into_cobblestone_up_to_level_four() {
        for decay in [1u8, 2, 4] {
            let mut world_map = test_world(64);

            place_lava(&mut world_map, BlockPos::new(8, 64, 8), decay);
            world_map.set_block_with_notify(BlockPos::new(9, 64, 8), Block::stationary_water);

            assert_eq!(
                Block::cobblestone,
                world_map.get_block(BlockPos::new(8, 64, 8))
            );
        }
    }

    #[test]
    fn lava_flowing_towards_water_hardens_where_the_two_meet() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(10, 64, 8), Block::stationary_water);
        place_lava(&mut world_map, BlockPos::new(8, 64, 8), 0);
        run_ticks(&mut world_map, 200);

        assert_eq!(
            Block::cobblestone,
            world_map.get_block(BlockPos::new(9, 64, 8))
        );
        assert!(Fluid::Lava.holds(world_map.get_block(BlockPos::new(8, 64, 8))));
    }

    #[test]
    fn lava_washes_water_away_instead_of_dropping_it_as_an_item() {
        let mut world_map = test_world(64);

        world_map.set_block(BlockPos::new(8, 63, 8), Block::air);
        world_map.set_block(BlockPos::new(8, 62, 8), Block::stationary_water);
        place_lava(&mut world_map, BlockPos::new(8, 64, 8), 0);
        run_ticks(&mut world_map, 200);

        assert!(Fluid::Lava.holds(world_map.get_block(BlockPos::new(8, 62, 8))));
        assert_eq!(0, world_map.dropped.len());
    }
}
