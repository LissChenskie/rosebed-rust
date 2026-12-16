//! Port of `src/audio/Pool.zig`: sound sources grouped by a normalized name.
//!
//! The Zig original threads an allocator through every operation and frees
//! everything by hand in `deinit`; this port stores owned data in `Vec` and
//! `HashMap`, so dropping a [`Pool`] replaces `deinit`. The sentinel-terminated
//! `Source.file` slice becomes an owned `String`, since Rust file APIs take
//! ordinary paths rather than NUL-terminated ones.

use std::collections::HashMap;

/// Where a sound comes from: an index into the embedded asset table or a path
/// to a file on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Embedded(u32),
    File(String),
}

/// A pool of sources plus one index list per normalized key.
#[derive(Debug)]
pub struct Pool {
    pub entries: Vec<Source>,
    pub groups: HashMap<String, Vec<u32>>,
    pub strip_digits: bool,
}

impl Default for Pool {
    fn default() -> Self {
        Pool {
            entries: Vec::new(),
            groups: HashMap::new(),
            strip_digits: true,
        }
    }
}

/// The subset of Zig's `std.Random` interface that [`Pool`] uses.
pub trait Random {
    /// A uniformly distributed value in `0..upper`.
    fn uint_less_than(&mut self, upper: usize) -> usize;
}

/// Deterministic PRNG for tests: the analogue of Zig's
/// `std.Random.DefaultPrng` (Xoshiro256++ seeded through SplitMix64).
pub struct DefaultPrng {
    state: [u64; 4],
}

impl DefaultPrng {
    pub fn init(seed: u64) -> DefaultPrng {
        let mut sm = seed;
        let mut state = [0u64; 4];
        for slot in &mut state {
            *slot = splitmix64(&mut sm);
        }
        DefaultPrng { state }
    }

    fn next_u64(&mut self) -> u64 {
        let result = self.state[0]
            .wrapping_add(self.state[3])
            .rotate_left(23)
            .wrapping_add(self.state[0]);
        let t = self.state[1] << 17;
        self.state[2] ^= self.state[0];
        self.state[3] ^= self.state[1];
        self.state[1] ^= self.state[2];
        self.state[0] ^= self.state[3];
        self.state[2] ^= t;
        self.state[3] = self.state[3].rotate_left(45);
        result
    }

    /// The Zig tests call `prng.random()` to obtain the `std.Random` interface.
    pub fn random(&mut self) -> &mut Self {
        self
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Random for DefaultPrng {
    fn uint_less_than(&mut self, upper: usize) -> usize {
        if upper == 0 {
            return 0;
        }
        // Rejection sampling keeps the result unbiased, like Zig's
        // std.Random.uintLessThan.
        let bound = upper as u64;
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return (value % bound) as usize;
            }
        }
    }
}

impl Pool {
    /// The group key for a path: everything before the first `.`, minus
    /// trailing variant digits when `strip_digits` is set, with `/` turned
    /// into `.`.
    pub fn key_of(path: &str, strip_digits: bool) -> String {
        let mut end = path.find('.').unwrap_or(path.len());
        if strip_digits {
            let bytes = path.as_bytes();
            while end > 0 && bytes[end - 1].is_ascii_digit() {
                end -= 1;
            }
        }
        path[..end].replace('/', ".")
    }

    /// Adds a source under the key derived from `path`.
    pub fn add(&mut self, path: &str, source: Source) {
        let derived = Self::key_of(path, self.strip_digits);
        self.add_keyed(&derived, source);
    }

    /// Adds a source under an explicit key.
    pub fn add_keyed(&mut self, name: &str, source: Source) {
        let index: u32 = self
            .entries
            .len()
            .try_into()
            .expect("audio pool index does not fit in u32");
        self.entries.push(source);
        self.groups.entry(name.to_owned()).or_default().push(index);
    }

    /// Picks a random source from the group `name`, if it exists.
    pub fn pick(&self, name: &str, rand: &mut impl Random) -> Option<&Source> {
        let group = self.groups.get(name)?;
        Some(&self.entries[group[rand.uint_less_than(group.len())] as usize])
    }

    /// Picks a random source from the whole pool, if it is not empty.
    pub fn pick_any(&self, rand: &mut impl Random) -> Option<&Source> {
        if self.entries.is_empty() {
            return None;
        }
        Some(&self.entries[rand.uint_less_than(self.entries.len())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_key_drops_the_extension_the_variant_digits_and_the_directories() {
        assert_eq!(Pool::key_of("step/grass1.ogg", true), "step.grass");
        assert_eq!(Pool::key_of("ambient/cave/cave13.ogg", true), "ambient.cave.cave");
        assert_eq!(Pool::key_of("13.ogg", false), "13");
    }

    #[test]
    fn every_variant_of_a_name_lands_in_one_group() {
        let mut pool = Pool::default();

        pool.add("step/grass1.ogg", Source::Embedded(0));
        pool.add("step/grass2.ogg", Source::Embedded(1));
        pool.add("step/wood1.ogg", Source::Embedded(2));

        let mut prng = DefaultPrng::init(0);
        let rand = prng.random();

        assert_eq!(pool.pick("step.wood", rand), Some(&Source::Embedded(2)));
        assert_eq!(pool.pick("step.stone", rand), None);

        for _ in 0..16 {
            let picked = pool.pick("step.grass", rand).unwrap();
            assert!(matches!(picked, Source::Embedded(0) | Source::Embedded(1)));
        }
    }

    #[test]
    fn a_streaming_pool_keeps_the_digits_that_name_a_record() {
        let mut pool = Pool {
            strip_digits: false,
            ..Pool::default()
        };

        pool.add("13.ogg", Source::Embedded(0));
        pool.add("cat.ogg", Source::Embedded(1));

        let mut prng = DefaultPrng::init(0);
        let rand = prng.random();

        assert_eq!(pool.pick("13", rand), Some(&Source::Embedded(0)));
        assert_eq!(pool.pick("cat", rand), Some(&Source::Embedded(1)));
    }

    #[test]
    fn pick_any_covers_the_whole_pool_and_an_empty_pool_has_nothing() {
        let mut pool = Pool::default();
        let mut prng = DefaultPrng::init(0);
        let rand = prng.random();
        assert_eq!(pool.pick_any(rand), None);

        pool.add("step/grass1.ogg", Source::Embedded(0));
        pool.add_keyed("custom", Source::File("a.ogg".to_owned()));
        for _ in 0..16 {
            assert!(pool.pick_any(rand).is_some());
        }
    }
}
