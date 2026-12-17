//! Canonical dimension enum.
//!
//! The original Zig project keeps one `Dimension` enum in `world/gen/generator.zig`;
//! the Rust port grew several copies (map, terrain, world shims, server, client).
//! This is the shared one. Crate-specific behavior (coordinate scale, ambient
//! light, chunk generation) stays in the crates that own it, as extension
//! helpers over this type.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i8)]
pub enum Dimension {
    #[default]
    Overworld = 0,
    Nether = -1,
}

impl Dimension {
    pub const ALL: [Dimension; 2] = [Dimension::Overworld, Dimension::Nether];

    pub const fn has_sky(self) -> bool {
        matches!(self, Dimension::Overworld)
    }

    pub const fn as_i8(self) -> i8 {
        self as i8
    }

    pub const fn from_i8(value: i8) -> Option<Dimension> {
        match value {
            0 => Some(Dimension::Overworld),
            -1 => Some(Dimension::Nether),
            _ => None,
        }
    }

    pub const fn other(self) -> Dimension {
        match self {
            Dimension::Overworld => Dimension::Nether,
            Dimension::Nether => Dimension::Overworld,
        }
    }

    /// The save-folder subdirectory that holds this dimension's regions.
    pub const fn region_path(self) -> &'static str {
        match self {
            Dimension::Overworld => "region",
            Dimension::Nether => "DIM-1/region",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backing_values_match_the_original_enum() {
        assert_eq!(0, Dimension::Overworld.as_i8());
        assert_eq!(-1, Dimension::Nether.as_i8());
        assert_eq!(Some(Dimension::Overworld), Dimension::from_i8(0));
        assert_eq!(Some(Dimension::Nether), Dimension::from_i8(-1));
        assert_eq!(None, Dimension::from_i8(1));
    }

    #[test]
    fn other_flips_between_the_two_dimensions() {
        assert_eq!(Dimension::Nether, Dimension::Overworld.other());
        assert_eq!(Dimension::Overworld, Dimension::Nether.other());
        for dimension in Dimension::ALL {
            assert_eq!(dimension, dimension.other().other());
        }
    }

    #[test]
    fn only_the_overworld_has_a_sky() {
        assert!(Dimension::Overworld.has_sky());
        assert!(!Dimension::Nether.has_sky());
    }

    #[test]
    fn region_paths_match_the_save_layout() {
        assert_eq!("region", Dimension::Overworld.region_path());
        assert_eq!("DIM-1/region", Dimension::Nether.region_path());
    }
}
