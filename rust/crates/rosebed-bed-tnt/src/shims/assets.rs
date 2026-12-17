//! Adapter over the generated `rosebed-assets` registry.
//!
//! `tnt.zig` imports the generated `assets` module (`src/assets/root.zig`) for
//! `assets.Sound` and `assets.sounds.random.fuse`. `rosebed-assets` embeds
//! `rust/assets/` and generates the same nested module tree, so this module
//! re-exports it directly: sound entries carry the real generated key and
//! audio variants, and access paths like `assets::sounds::random::fuse` keep
//! working.

#![allow(non_upper_case_globals)]

pub use rosebed_assets::sounds;
pub use rosebed_assets::{Asset, Sound, IS_STUB};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuse_sound_comes_from_the_generated_registry() {
        assert_eq!(
            rosebed_assets::sounds::random::fuse.key,
            sounds::random::fuse.key
        );
        assert_eq!("random.fuse", sounds::random::fuse.key);
    }

    #[test]
    fn fuse_sound_keeps_its_embedded_variants() {
        let fuse = sounds::random::fuse;
        if IS_STUB {
            assert!(fuse.variants.is_empty());
        } else {
            assert!(!fuse.variants.is_empty());
            assert!(fuse.variants.iter().all(|variant| !variant.bytes.is_empty()));
        }
    }
}
