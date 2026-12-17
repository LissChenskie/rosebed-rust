//! Port of `src/world/rail.zig`.
//!
//! `Logic` in the original keeps a `*World` field; here the world is passed in
//! to each method instead, which keeps the same operations without aliasing
//! mutable borrows.

use rosebed_core::world::block_pos::BlockPos;

use crate::block_shim as block;
use crate::redstone_shim as redstone;
use crate::world_shim::World;

/// From `max_links`.
const MAX_LINKS: usize = 4;

/// From `Logic`.
pub struct Logic {
    pub pos: BlockPos,
    pub flagged: bool,
    pub links: [BlockPos; MAX_LINKS],
    pub count: usize,
}

impl Logic {
    /// From `Logic.at`.
    pub fn at(world_map: &World, pos: BlockPos) -> Logic {
        let id = world_map.get_block(pos);
        let flagged = block::rail_is_flagged(id);
        let metadata = world_map.get_block_metadata(pos);
        let mut logic = Logic {
            pos,
            flagged,
            links: [BlockPos::new(0, 0, 0); MAX_LINKS],
            count: 0,
        };
        logic.set_connections(if flagged {
            metadata & block::rail_shape_mask
        } else {
            metadata
        });
        logic
    }

    /// From `Logic.add`.
    fn add(&mut self, pos: BlockPos) {
        if self.count == MAX_LINKS {
            return;
        }
        self.links[self.count] = BlockPos::new(pos.x, pos.y, pos.z);
        self.count += 1;
    }

    /// From `Logic.removeAt`.
    fn remove_at(&mut self, index: usize) {
        let mut i = index;
        while i + 1 < self.count {
            self.links[i] = self.links[i + 1];
            i += 1;
        }
        self.count -= 1;
    }

    /// From `Logic.setConnections`.
    fn set_connections(&mut self, shape: u8) {
        self.count = 0;
        match shape {
            0 => {
                self.add(self.pos.offset(0, 0, -1));
                self.add(self.pos.offset(0, 0, 1));
            }
            1 => {
                self.add(self.pos.offset(-1, 0, 0));
                self.add(self.pos.offset(1, 0, 0));
            }
            2 => {
                self.add(self.pos.offset(-1, 0, 0));
                self.add(self.pos.offset(1, 1, 0));
            }
            3 => {
                self.add(self.pos.offset(-1, 1, 0));
                self.add(self.pos.offset(1, 0, 0));
            }
            4 => {
                self.add(self.pos.offset(0, 1, -1));
                self.add(self.pos.offset(0, 0, 1));
            }
            5 => {
                self.add(self.pos.offset(0, 0, -1));
                self.add(self.pos.offset(0, 1, 1));
            }
            6 => {
                self.add(self.pos.offset(1, 0, 0));
                self.add(self.pos.offset(0, 0, 1));
            }
            7 => {
                self.add(self.pos.offset(-1, 0, 0));
                self.add(self.pos.offset(0, 0, 1));
            }
            8 => {
                self.add(self.pos.offset(-1, 0, 0));
                self.add(self.pos.offset(0, 0, -1));
            }
            9 => {
                self.add(self.pos.offset(1, 0, 0));
                self.add(self.pos.offset(0, 0, -1));
            }
            _ => {}
        }
    }

    /// From `Logic.refresh`.
    fn refresh(&mut self, world_map: &World) {
        let mut index: usize = 0;
        while index < self.count {
            if let Some(found) = Self::logic_at(world_map, self.links[index]) {
                if found.is_connected_to(self) {
                    self.links[index] = found.pos;
                    index += 1;
                    continue;
                }
            }
            self.remove_at(index);
        }
    }

    /// From `Logic.isTrack` (the world field of the original is a parameter
    /// here).
    fn is_track(world_map: &World, pos: BlockPos) -> bool {
        if block::is_rail(world_map.get_block(pos)) {
            return true;
        }
        if block::is_rail(world_map.get_block(pos.offset(0, 1, 0))) {
            return true;
        }
        block::is_rail(world_map.get_block(pos.offset(0, -1, 0)))
    }

    /// From `Logic.logicAt`.
    fn logic_at(world_map: &World, pos: BlockPos) -> Option<Logic> {
        if block::is_rail(world_map.get_block(pos)) {
            return Some(Logic::at(world_map, pos));
        }
        if block::is_rail(world_map.get_block(pos.offset(0, 1, 0))) {
            return Some(Logic::at(world_map, pos.offset(0, 1, 0)));
        }
        if block::is_rail(world_map.get_block(pos.offset(0, -1, 0))) {
            return Some(Logic::at(world_map, pos.offset(0, -1, 0)));
        }
        None
    }

    /// From `Logic.isConnectedTo`.
    fn is_connected_to(&self, other: &Logic) -> bool {
        for link in &self.links[..self.count] {
            if link.x == other.pos.x && link.z == other.pos.z {
                return true;
            }
        }
        false
    }

    /// From `Logic.linksTo`.
    fn links_to(&self, x: i32, z: i32) -> bool {
        for link in &self.links[..self.count] {
            if link.x == x && link.z == z {
                return true;
            }
        }
        false
    }

    /// From `Logic.adjacentTracks`.
    pub fn adjacent_tracks(&self, world_map: &World) -> u8 {
        let mut found: u8 = 0;
        if Self::is_track(world_map, self.pos.offset(0, 0, -1)) {
            found += 1;
        }
        if Self::is_track(world_map, self.pos.offset(0, 0, 1)) {
            found += 1;
        }
        if Self::is_track(world_map, self.pos.offset(-1, 0, 0)) {
            found += 1;
        }
        if Self::is_track(world_map, self.pos.offset(1, 0, 0)) {
            found += 1;
        }
        found
    }

    /// From `Logic.canConnect`.
    fn can_connect(&self, other: &Logic) -> bool {
        if self.is_connected_to(other) {
            return true;
        }
        self.count != 2
    }

    /// From `Logic.connectTo`.
    fn connect_to(&mut self, world_map: &mut World, other: &Logic) {
        self.add(other.pos);
        let north = self.links_to(self.pos.x, self.pos.z - 1);
        let south = self.links_to(self.pos.x, self.pos.z + 1);
        let west = self.links_to(self.pos.x - 1, self.pos.z);
        let east = self.links_to(self.pos.x + 1, self.pos.z);

        let mut shape: i8 = -1;
        if north || south {
            shape = 0;
        }
        if west || east {
            shape = 1;
        }

        if !self.flagged {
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
        }

        shape = self.slope_for(world_map, shape);
        if shape < 0 {
            shape = 0;
        }

        self.write_shape(world_map, shape as u8);
    }

    /// From `Logic.slopeFor`.
    fn slope_for(&self, world_map: &World, shape: i8) -> i8 {
        let mut out = shape;
        if out == 0 {
            if block::is_rail(world_map.get_block(self.pos.offset(0, 1, -1))) {
                out = 4;
            }
            if block::is_rail(world_map.get_block(self.pos.offset(0, 1, 1))) {
                out = 5;
            }
        }
        if out == 1 {
            if block::is_rail(world_map.get_block(self.pos.offset(1, 1, 0))) {
                out = 2;
            }
            if block::is_rail(world_map.get_block(self.pos.offset(-1, 1, 0))) {
                out = 3;
            }
        }
        out
    }

    /// From `Logic.writeShape`.
    fn write_shape(&mut self, world_map: &mut World, shape: u8) {
        let kept = world_map.get_block_metadata(self.pos) & block::rail_flag_bit;
        let metadata = if self.flagged { kept | shape } else { shape };
        world_map.set_block_metadata_with_notify(self.pos, metadata);
    }

    /// From `Logic.probe`.
    fn probe(&self, world_map: &World, pos: BlockPos) -> bool {
        let Some(mut neighbour) = Self::logic_at(world_map, pos) else {
            return false;
        };
        neighbour.refresh(world_map);
        neighbour.can_connect(self)
    }

    /// From `Logic.place`.
    pub fn place(&mut self, world_map: &mut World, powered: bool, force: bool) {
        let north = self.probe(world_map, self.pos.offset(0, 0, -1));
        let south = self.probe(world_map, self.pos.offset(0, 0, 1));
        let west = self.probe(world_map, self.pos.offset(-1, 0, 0));
        let east = self.probe(world_map, self.pos.offset(1, 0, 0));

        let mut shape: i8 = -1;
        if (north || south) && !west && !east {
            shape = 0;
        }
        if (west || east) && !north && !south {
            shape = 1;
        }

        if !self.flagged {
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
        }

        if shape == -1 {
            if north || south {
                shape = 0;
            }
            if west || east {
                shape = 1;
            }

            if !self.flagged {
                if powered {
                    if south && east {
                        shape = 6;
                    }
                    if west && south {
                        shape = 7;
                    }
                    if east && north {
                        shape = 9;
                    }
                    if north && west {
                        shape = 8;
                    }
                } else {
                    if north && west {
                        shape = 8;
                    }
                    if east && north {
                        shape = 9;
                    }
                    if west && south {
                        shape = 7;
                    }
                    if south && east {
                        shape = 6;
                    }
                }
            }
        }

        shape = self.slope_for(world_map, shape);
        if shape < 0 {
            shape = 0;
        }

        self.set_connections(shape as u8);
        let kept = world_map.get_block_metadata(self.pos) & block::rail_flag_bit;
        let written: u8 = if self.flagged {
            kept | shape as u8
        } else {
            shape as u8
        };

        if !force && world_map.get_block_metadata(self.pos) == written {
            return;
        }
        world_map.set_block_metadata_with_notify(self.pos, written);

        for &link in &self.links[..self.count] {
            let Some(mut neighbour) = Self::logic_at(world_map, link) else {
                continue;
            };
            neighbour.refresh(world_map);
            if neighbour.can_connect(self) {
                neighbour.connect_to(world_map, self);
            }
        }
    }
}

/// From `refreshAt`.
pub fn refresh_at(world_map: &mut World, pos: BlockPos, force: bool) {
    if !block::is_rail(world_map.get_block(pos)) {
        return;
    }
    let mut logic = Logic::at(world_map, pos);
    let powered = redstone::is_block_indirectly_getting_powered(world_map, pos);
    logic.place(world_map, powered, force);
}

/// From `canStay`.
pub fn can_stay(world_map: &World, pos: BlockPos) -> bool {
    let id = world_map.get_block(pos);
    if !world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube() {
        return false;
    }

    let shape = block::rail_shape(id, world_map.get_block_metadata(pos));
    match shape {
        2 => world_map.get_block(pos.offset(1, 0, 0)).is_normal_cube(),
        3 => world_map.get_block(pos.offset(-1, 0, 0)).is_normal_cube(),
        4 => world_map.get_block(pos.offset(0, 0, -1)).is_normal_cube(),
        5 => world_map.get_block(pos.offset(0, 0, 1)).is_normal_cube(),
        _ => true,
    }
}

/// From `canPlaceAt`.
pub fn can_place_at(world_map: &World, pos: BlockPos) -> bool {
    world_map.get_block(pos.offset(0, -1, 0)).is_normal_cube()
}

#[cfg(test)]
mod tests {
    use crate::block_shim::Block;
    use crate::testing_shim::flat_world;

    use super::*;

    #[test]
    fn a_second_rail_beside_the_first_turns_the_pair_along_x() {
        let mut w = flat_world(12);

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail);
        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::rail);

        assert_eq!(1, w.get_block_metadata(BlockPos::new(8, 12, 8)));
        assert_eq!(1, w.get_block_metadata(BlockPos::new(9, 12, 8)));
    }

    #[test]
    fn a_rail_on_a_corner_bends_into_one_of_the_four_curve_shapes() {
        let mut w = flat_world(12);

        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::rail);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail);
        w.set_block_with_notify(BlockPos::new(8, 12, 9), Block::rail);

        let corner = w.get_block_metadata(BlockPos::new(8, 12, 8));
        assert_eq!(6, corner);
    }

    #[test]
    fn a_rail_climbs_onto_the_rail_one_step_above_it() {
        let mut w = flat_world(12);

        w.set_block(BlockPos::new(9, 12, 8), Block::stone);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail);
        w.set_block_with_notify(BlockPos::new(9, 13, 8), Block::rail);

        assert_eq!(2, w.get_block_metadata(BlockPos::new(8, 12, 8)));
    }

    #[test]
    fn a_lever_switches_a_powered_rail_on_and_its_shape_still_follows_the_track() {
        let mut w = flat_world(12);

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail_powered);
        assert_eq!(
            0,
            w.get_block_metadata(BlockPos::new(8, 12, 8)) & block::rail_flag_bit
        );

        w.set_block_and_metadata_with_notify(
            BlockPos::new(7, 12, 8),
            Block::lever,
            5 | block::power_bit,
        );
        assert_eq!(
            block::rail_flag_bit,
            w.get_block_metadata(BlockPos::new(8, 12, 8)) & block::rail_flag_bit
        );

        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::rail_powered);
        let metadata = w.get_block_metadata(BlockPos::new(8, 12, 8));
        assert_eq!(1, metadata & block::rail_shape_mask);
        assert_eq!(block::rail_flag_bit, metadata & block::rail_flag_bit);

        w.set_block_with_notify(BlockPos::new(7, 12, 8), Block::air);
        assert_eq!(
            0,
            w.get_block_metadata(BlockPos::new(8, 12, 8)) & block::rail_flag_bit
        );
    }

    #[test]
    fn a_powered_rail_never_curves_where_a_plain_rail_does() {
        let mut w = flat_world(12);

        w.set_block_with_notify(BlockPos::new(9, 12, 8), Block::rail);
        w.set_block_with_notify(BlockPos::new(8, 12, 9), Block::rail);
        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail_powered);

        assert!(
            block::rail_shape(
                Block::rail_powered,
                w.get_block_metadata(BlockPos::new(8, 12, 8))
            ) < 6
        );
    }

    #[test]
    fn a_rail_needs_solid_ground_and_reports_when_it_has_none() {
        let mut w = flat_world(12);

        assert!(can_place_at(&w, BlockPos::new(8, 12, 8)));
        assert!(!can_place_at(&w, BlockPos::new(8, 14, 8)));

        w.set_block_with_notify(BlockPos::new(8, 12, 8), Block::rail);
        assert!(can_stay(&w, BlockPos::new(8, 12, 8)));
    }
}
