//! Compatibility adapter over the real `rosebed_chunk::chunk::Chunk`.
//!
//! The 16x128x16 column, its block storage, metadata, lighting and climate
//! arrays now live in `rosebed-chunk`. This module keeps the one piece of the
//! old local shim that out-of-scope dependents still call: the `Chunk::new`
//! constructor name (`rosebed-light`, `rosebed-level`, `rosebed-server` and
//! `rosebed-client-app` build `shim::chunk::Chunk::new` and read the fields
//! through this type; the real type only has `Chunk::init`). Field access and
//! every method go straight to the real chunk through `Deref`.
//!
//! The real chunk is boxed so a `Chunk` handle stays pointer-sized on the
//! stack; holding the ~84 KB column inline overflowed the stack of
//! `rosebed-light`'s generator test in debug builds.
//!
//! `// PORT-STUB:` this adapter is required as long as the callers above this
//! crate use `Chunk::new`: an inherent `new` cannot be added to the foreign
//! `rosebed_chunk::chunk::Chunk`, and those crates cannot be edited from here.
//! It can go once they are moved onto `Chunk::init` directly.

use std::ops::{Deref, DerefMut};

pub use rosebed_chunk::chunk::{HEIGHT, VOLUME, WIDTH};

#[derive(Clone)]
pub struct Chunk(Box<rosebed_chunk::chunk::Chunk>);

impl Chunk {
    pub fn new(x: i32, z: i32) -> Chunk {
        Chunk(Box::new(rosebed_chunk::chunk::Chunk::init(x, z)))
    }
}

impl Deref for Chunk {
    type Target = rosebed_chunk::chunk::Chunk;

    fn deref(&self) -> &Self::Target {
        self.0.as_ref()
    }
}

impl DerefMut for Chunk {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.0.as_mut()
    }
}
