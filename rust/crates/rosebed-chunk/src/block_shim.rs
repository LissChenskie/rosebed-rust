// PORT-STUB: minimal stand-in for `src/world/block.zig`.
//
// Only the pieces the chunk modules touch are ported:
//   * `Block`, the non-exhaustive `enum(u8)` of block ids, as a newtype over
//     `u8` so every byte is a valid id (Zig's `enum(u8) { ..., _ }`);
//   * the `@backingInt` / `@fromBackingInt` conversions;
//   * the per-id `Def` registry entries the chunk code reads (`key`, `name`);
//   * `isVanilla`, `fromKey`, `register` and `resetRegistry`.
//
// The real port of `block.zig` lives in another crate; swap this module out
// once it lands. The registry is thread-local so that the ported tests (which
// the Zig runner executes one at a time) stay isolated when cargo runs them
// in parallel.

use std::cell::RefCell;

/// Mirror of Zig's non-exhaustive `Block = enum(u8)`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Block(u8);

impl Block {
    pub const AIR: Block = Block(0);
    pub const STONE: Block = Block(1);
    pub const DIRT: Block = Block(3);
    pub const BEDROCK: Block = Block(7);

    /// Zig `@fromBackingInt`.
    pub const fn from_backing_int(raw: u8) -> Block {
        Block(raw)
    }

    /// Zig `@backingInt`.
    pub const fn backing_int(self) -> u8 {
        self.0
    }

    /// `Block.isVanilla`: true when the id has a named vanilla variant.
    pub fn is_vanilla(self) -> bool {
        !VANILLA_KEYS[self.0 as usize].is_empty()
    }

    /// `Block.def`: the registry entry for this id.
    pub fn def(self) -> Def {
        REGISTRY.with(|registry| registry.borrow()[self.0 as usize].clone())
    }

    /// `Block.register`.
    pub fn register(self, definition: Def) {
        REGISTRY.with(|registry| registry.borrow_mut()[self.0 as usize] = definition);
    }

    /// `Block.resetRegistry`.
    pub fn reset_registry() {
        REGISTRY.with(|registry| *registry.borrow_mut() = vanilla_defs());
    }

    /// `Block.fromKey`.
    pub fn from_key(key: &[u8]) -> Option<Block> {
        if key.is_empty() {
            return None;
        }
        REGISTRY.with(|registry| {
            let defs = registry.borrow();
            defs.iter()
                .position(|entry| entry.key.as_bytes() == key)
                .map(|id| Block(id as u8))
        })
    }
}

/// The subset of Zig's `Block.Def` the chunk modules read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Def {
    pub key: String,
    pub name: String,
}

/// Vanilla enum tags, as `keysFromEnum` derives them in `block.zig`. Only the
/// ids these chunk modules name are filled in; every other slot stays empty,
/// which `isVanilla` treats as "not a vanilla variant".
const VANILLA_KEYS: [&str; 256] = {
    let mut keys = [""; 256];
    keys[0] = "air";
    keys[1] = "stone";
    keys[3] = "dirt";
    keys[7] = "bedrock";
    keys
};

fn vanilla_name(id: u8) -> &'static str {
    match id {
        1 => "Stone",
        3 => "Dirt",
        7 => "Bedrock",
        _ => "",
    }
}

fn vanilla_defs() -> [Def; 256] {
    std::array::from_fn(|id| Def {
        key: VANILLA_KEYS[id].to_string(),
        name: vanilla_name(id as u8).to_string(),
    })
}

thread_local! {
    static REGISTRY: RefCell<[Def; 256]> = RefCell::new(vanilla_defs());
}
