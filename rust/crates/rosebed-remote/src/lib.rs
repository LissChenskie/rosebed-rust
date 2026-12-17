//! Rust port of rosebed's remote client connection.

pub mod connection;

/// Adapters onto the real workspace crates the connection drives.
///
/// This module is part of the public API because [`connection::Connection`]
/// speaks its types: the reduced [`shims::game::Level`] is what
/// [`connection::Connection::handle`] takes, and dependents such as
/// `rosebed-client-link` have to be able to name and construct it.
/// [`connection::Connection::handle_with_level`] is the higher-level entry
/// point for callers that already hold the workspace
/// [`rosebed_level::level::Level`].
///
/// Everything still reduced relative to the Zig original is marked
/// `// PORT-STUB:` with the reason it is kept.
#[allow(dead_code, non_snake_case)]
pub mod shims;

/// The Rust stand-in for the Zig `anyerror` error set.
pub type Error = Box<dyn std::error::Error>;

/// The Rust stand-in for Zig's inferred `!T` error union.
pub type Result<T> = std::result::Result<T, Error>;
