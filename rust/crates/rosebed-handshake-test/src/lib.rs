//! Rust port of `src/server/handshake_test.zig`.
//!
//! The original is a 72 KB integration test that wires a rosebed server
//! `Session` to a rosebed client `Connection` over the real packet codec and
//! checks the join handshake, entity tracking, inventories, chat, commands,
//! weather, sounds and world edits end to end.
//!
//! Only `rosebed-core` and `rosebed-net` are ported here so far. Everything
//! else the original imports (`game`, `remote`, `Session`, `world`) is
//! provided by the local `shims` module, which mirrors the API surface used by
//! the tests with signatures taken from the Zig sources. See each shim's
//! `PORT-STUB:` markers and the crate report for what is and is not faithful.

pub mod handshake_test;
pub mod shims;
