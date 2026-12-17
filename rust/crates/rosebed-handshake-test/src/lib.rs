//! Rust port of `src/server/handshake_test.zig`.
//!
//! The original is a 72 KB integration test that wires a rosebed server
//! `Session` to a rosebed client `Connection` over the real packet codec and
//! checks the join handshake, entity tracking, inventories, chat, commands,
//! weather, sounds and world edits end to end.
//!
//! The real workspace crates are used where they provide the type directly:
//! `rosebed-core` (math, `BlockPos`, `JavaRandom`, `Weather`), `rosebed-net`
//! (packet codec), `rosebed-block` / `rosebed-item` / `rosebed-inventory` /
//! `rosebed-chunk` / `rosebed-map` / `rosebed-tiles` / `rosebed-world`
//! (world element types), `rosebed-entity` (the entity base) and
//! `rosebed-entity-fx` (the pickup animation). The `shims` module keeps the
//! adapters that no single real crate composes into the shape this test
//! drives: the test-level `World`/`Level` containers, the flat deterministic
//! generator, and the paired server `Session` / client `Connection` drivers.
//! See each shim's `PORT-STUB:` markers for what is and is not faithful.

pub mod handshake_test;
pub mod shims;
