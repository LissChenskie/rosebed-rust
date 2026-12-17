//! Port of `src/game/entity/Painting.zig`.
//!
//! `box` is a Rust keyword, so the original field is kept as `box_`.

use rosebed_block::block::Side;
use rosebed_core::math::util::floor_double;
use rosebed_core::math::{Aabb, Vec3};
use rosebed_core::world::JavaRandom;
use rosebed_entity::entity;
use rosebed_entity_nbt::entity_nbt;
use rosebed_game_physics::physics;
use rosebed_world::world;

/// A painting direction is a `u2` in the original; values are 0..=3.
pub type Direction = u8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    Kebab,
    Aztec,
    Alban,
    Aztec2,
    Bomb,
    Plant,
    Wasteland,
    Pool,
    Courbet,
    Sea,
    Sunset,
    Creebet,
    Wanderer,
    Graham,
    Match,
    Bust,
    Stage,
    Void,
    SkullAndRoses,
    Fighters,
    Pointer,
    Pigscene,
    BurningSkull,
    Skeleton,
    DonkeyKong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub size_x: u8,
    pub size_y: u8,
    pub offset_x: u16,
    pub offset_y: u16,
    pub title: &'static str,
}

impl Art {
    /// Declaration order, matching `std.enums.values(Art)`.
    pub const ALL: [Art; 25] = [
        Art::Kebab,
        Art::Aztec,
        Art::Alban,
        Art::Aztec2,
        Art::Bomb,
        Art::Plant,
        Art::Wasteland,
        Art::Pool,
        Art::Courbet,
        Art::Sea,
        Art::Sunset,
        Art::Creebet,
        Art::Wanderer,
        Art::Graham,
        Art::Match,
        Art::Bust,
        Art::Stage,
        Art::Void,
        Art::SkullAndRoses,
        Art::Fighters,
        Art::Pointer,
        Art::Pigscene,
        Art::BurningSkull,
        Art::Skeleton,
        Art::DonkeyKong,
    ];

    pub fn by_title(title: &str) -> Option<Art> {
        Self::ALL.into_iter().find(|art| art.info().title == title)
    }

    pub fn info(self) -> Info {
        match self {
            Art::Kebab => Info { size_x: 16, size_y: 16, offset_x: 0, offset_y: 0, title: "Kebab" },
            Art::Aztec => Info { size_x: 16, size_y: 16, offset_x: 16, offset_y: 0, title: "Aztec" },
            Art::Alban => Info { size_x: 16, size_y: 16, offset_x: 32, offset_y: 0, title: "Alban" },
            Art::Aztec2 => Info { size_x: 16, size_y: 16, offset_x: 48, offset_y: 0, title: "Aztec2" },
            Art::Bomb => Info { size_x: 16, size_y: 16, offset_x: 64, offset_y: 0, title: "Bomb" },
            Art::Plant => Info { size_x: 16, size_y: 16, offset_x: 80, offset_y: 0, title: "Plant" },
            Art::Wasteland => Info { size_x: 16, size_y: 16, offset_x: 96, offset_y: 0, title: "Wasteland" },
            Art::Pool => Info { size_x: 32, size_y: 16, offset_x: 0, offset_y: 32, title: "Pool" },
            Art::Courbet => Info { size_x: 32, size_y: 16, offset_x: 32, offset_y: 32, title: "Courbet" },
            Art::Sea => Info { size_x: 32, size_y: 16, offset_x: 64, offset_y: 32, title: "Sea" },
            Art::Sunset => Info { size_x: 32, size_y: 16, offset_x: 96, offset_y: 32, title: "Sunset" },
            Art::Creebet => Info { size_x: 32, size_y: 16, offset_x: 128, offset_y: 32, title: "Creebet" },
            Art::Wanderer => Info { size_x: 16, size_y: 32, offset_x: 0, offset_y: 64, title: "Wanderer" },
            Art::Graham => Info { size_x: 16, size_y: 32, offset_x: 16, offset_y: 64, title: "Graham" },
            Art::Match => Info { size_x: 32, size_y: 32, offset_x: 0, offset_y: 128, title: "Match" },
            Art::Bust => Info { size_x: 32, size_y: 32, offset_x: 32, offset_y: 128, title: "Bust" },
            Art::Stage => Info { size_x: 32, size_y: 32, offset_x: 64, offset_y: 128, title: "Stage" },
            Art::Void => Info { size_x: 32, size_y: 32, offset_x: 96, offset_y: 128, title: "Void" },
            Art::SkullAndRoses => Info { size_x: 32, size_y: 32, offset_x: 128, offset_y: 128, title: "SkullAndRoses" },
            Art::Fighters => Info { size_x: 64, size_y: 32, offset_x: 0, offset_y: 96, title: "Fighters" },
            Art::Pointer => Info { size_x: 64, size_y: 64, offset_x: 0, offset_y: 192, title: "Pointer" },
            Art::Pigscene => Info { size_x: 64, size_y: 64, offset_x: 64, offset_y: 192, title: "Pigscene" },
            Art::BurningSkull => Info { size_x: 64, size_y: 64, offset_x: 128, offset_y: 192, title: "BurningSkull" },
            Art::Skeleton => Info { size_x: 64, size_y: 48, offset_x: 192, offset_y: 64, title: "Skeleton" },
            Art::DonkeyKong => Info { size_x: 64, size_y: 48, offset_x: 192, offset_y: 112, title: "DonkeyKong" },
        }
    }

    pub fn from_title(title: &str) -> Option<Art> {
        Self::ALL.into_iter().find(|art| art.info().title == title)
    }
}

pub const RECHECK_TICKS: u32 = 100;
const HANG_DEPTH: f32 = 9.0 / 16.0;
const BOX_SHRINK: f64 = 0.1 / 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Painting {
    pub id: entity::Id,
    pub tile: [i32; 3],
    pub direction: Direction,
    pub art: Art,
    pub position: Vec3,
    pub box_: Aabb,
    pub age: u32,
}

fn centre_offset(size: u8) -> f32 {
    if size == 32 || size == 64 { 0.5 } else { 0.0 }
}

impl Painting {
    pub fn place(tile: [i32; 3], direction: Direction, art: Art) -> Painting {
        let size = art.info();

        let mut half_x: f32 = size.size_x as f32;
        let half_y: f32 = size.size_y as f32 / 32.0;
        let mut half_z: f32 = size.size_x as f32;
        if direction != 0 && direction != 2 {
            half_x = 0.5;
        } else {
            half_z = 0.5;
        }
        half_x /= 32.0;
        half_z /= 32.0;

        let mut x: f32 = tile[0] as f32 + 0.5;
        let mut y: f32 = tile[1] as f32 + 0.5;
        let mut z: f32 = tile[2] as f32 + 0.5;

        match direction {
            0 => z -= HANG_DEPTH,
            1 => x -= HANG_DEPTH,
            2 => z += HANG_DEPTH,
            3 => x += HANG_DEPTH,
            _ => unreachable!("a painting direction is a u2"),
        }
        match direction {
            0 => x -= centre_offset(size.size_x),
            1 => z += centre_offset(size.size_x),
            2 => x += centre_offset(size.size_x),
            3 => z -= centre_offset(size.size_x),
            _ => unreachable!("a painting direction is a u2"),
        }
        y += centre_offset(size.size_y);

        Painting {
            id: entity::NO_ID,
            tile,
            direction,
            art,
            position: Vec3::new(x as f64, y as f64, z as f64),
            box_: Aabb::new(
                (x - half_x) as f64 + BOX_SHRINK,
                (y - half_y) as f64 + BOX_SHRINK,
                (z - half_z) as f64 + BOX_SHRINK,
                (x + half_x) as f64 - BOX_SHRINK,
                (y + half_y) as f64 - BOX_SHRINK,
                (z + half_z) as f64 - BOX_SHRINK,
            ),
            age: 0,
        }
    }

    pub fn yaw(&self) -> f32 {
        self.direction as f32 * 90.0
    }

    pub fn due_for_recheck(&mut self) -> bool {
        if self.age == RECHECK_TICKS {
            self.age = 0;
            return true;
        }
        self.age += 1;
        false
    }

    pub fn fits(
        &self,
        world_map: &world::World,
        others: &[Painting],
        skip: Option<usize>,
    ) -> bool {
        if physics::is_box_obstructed(world_map, self.box_) {
            return false;
        }

        let size = self.art.info();
        let across = size.size_x / 16;
        let down = size.size_y / 16;

        let mut origin_x = self.tile[0];
        let mut origin_z = self.tile[2];
        let half_across: f64 = size.size_x as f64 / 32.0;
        match self.direction {
            0 | 2 => origin_x = floor_double(self.position.x - half_across),
            1 | 3 => origin_z = floor_double(self.position.z - half_across),
            _ => unreachable!("a painting direction is a u2"),
        }
        let origin_y = floor_double(self.position.y - size.size_y as f64 / 32.0);

        for column in 0..across {
            for row in 0..down {
                let step = column as i32;
                let lift = row as i32;
                let material = match self.direction {
                    0 | 2 => world_map
                        .get_block(rosebed_core::world::block_pos::BlockPos::new(
                            origin_x + step,
                            origin_y + lift,
                            self.tile[2],
                        ))
                        .material(),
                    1 | 3 => world_map
                        .get_block(rosebed_core::world::block_pos::BlockPos::new(
                            self.tile[0],
                            origin_y + lift,
                            origin_z + step,
                        ))
                        .material(),
                    _ => unreachable!("a painting direction is a u2"),
                };
                if !material.is_solid() {
                    return false;
                }
            }
        }

        for (index, other) in others.iter().enumerate() {
            if let Some(skip) = skip {
                if index == skip {
                    continue;
                }
            }
            if self.box_.intersects(other.box_) {
                return false;
            }
        }
        true
    }

    pub fn pick_art(
        tile: [i32; 3],
        direction: Direction,
        world_map: &world::World,
        others: &[Painting],
        rand: &mut JavaRandom,
    ) -> Option<Painting> {
        let mut fitting = [Art::Kebab; Art::ALL.len()];
        let mut count = 0usize;
        for art in Art::ALL {
            if Painting::place(tile, direction, art).fits(world_map, others, None) {
                fitting[count] = art;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }

        let chosen = fitting[rand.next_int_bound(count as i32) as usize];
        Some(Painting::place(tile, direction, chosen))
    }

    pub fn direction_from_face(face: Side) -> Option<Direction> {
        match face {
            Side::Down | Side::Up => None,
            Side::North => Some(0),
            Side::West => Some(1),
            Side::South => Some(2),
            Side::East => Some(3),
        }
    }

    pub fn to_record(&self) -> entity_nbt::Painting<'static> {
        entity_nbt::Painting {
            tile: self.tile,
            direction: self.direction,
            motive: self.art.info().title.as_bytes(),
        }
    }

    pub fn from_record(record: entity_nbt::Painting<'_>) -> Option<Painting> {
        let title = std::str::from_utf8(record.motive).ok()?;
        let art = Art::from_title(title)?;
        // `& 3` mirrors the original's `u2` direction field width.
        Some(Painting::place(record.tile, record.direction & 3, art))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::flat_world;
    use rosebed_block::block::Block;
    use rosebed_core::world::block_pos::BlockPos;

    fn approx(expected: f64, actual: f64) {
        assert!(
            (expected - actual).abs() < 1.0e-6,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn the_art_table_matches_enum_art_entry_for_entry() {
        let arts = Art::ALL;
        assert_eq!(25usize, arts.len());

        assert_eq!("Kebab", arts[0].info().title);
        assert_eq!("DonkeyKong", arts[arts.len() - 1].info().title);
        assert_eq!("SkullAndRoses", Art::SkullAndRoses.info().title);

        let donkey = Art::DonkeyKong.info();
        assert_eq!(64u8, donkey.size_x);
        assert_eq!(48u8, donkey.size_y);
        assert_eq!(192u16, donkey.offset_x);
        assert_eq!(112u16, donkey.offset_y);
    }

    #[test]
    fn a_painting_hangs_just_clear_of_the_block_it_was_placed_against() {
        let north = Painting::place([8, 4, 8], 0, Art::Kebab);
        approx(8.5 - 9.0 / 16.0, north.position.z);
        approx(8.5, north.position.x);

        let south = Painting::place([8, 4, 8], 2, Art::Kebab);
        approx(8.5 + 9.0 / 16.0, south.position.z);

        let west = Painting::place([8, 4, 8], 1, Art::Kebab);
        approx(8.5 - 9.0 / 16.0, west.position.x);

        let east = Painting::place([8, 4, 8], 3, Art::Kebab);
        approx(8.5 + 9.0 / 16.0, east.position.x);
    }

    #[test]
    fn an_even_sized_painting_is_nudged_half_a_block_so_it_stays_on_the_grid() {
        let small = Painting::place([8, 4, 8], 0, Art::Kebab);
        approx(8.5, small.position.x);
        approx(4.5, small.position.y);

        let wide = Painting::place([8, 4, 8], 0, Art::Pool);
        approx(8.0, wide.position.x);
        approx(4.5, wide.position.y);

        let tall = Painting::place([8, 4, 8], 0, Art::Wanderer);
        approx(8.5, tall.position.x);
        approx(5.0, tall.position.y);
    }

    #[test]
    fn the_art_is_chosen_only_from_the_ones_that_fit_the_space() {
        let mut w = flat_world(1);

        w.set_block_with_notify(BlockPos::new(8, 2, 8), Block::stone);

        let mut rand = JavaRandom::new(1);
        for _ in 0..40 {
            let hung = Painting::pick_art([8, 2, 8], 0, &w, &[], &mut rand).unwrap();
            let size = hung.art.info();
            assert_eq!(16u8, size.size_x);
            assert_eq!(16u8, size.size_y);
        }
    }
}
