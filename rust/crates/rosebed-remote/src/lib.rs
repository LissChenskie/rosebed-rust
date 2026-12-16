//! Rust port of rosebed's remote client connection.

pub mod connection;

#[allow(dead_code, non_snake_case)]
pub(crate) mod shims;

/// The Rust stand-in for the Zig `anyerror` error set.
pub type Error = Box<dyn std::error::Error>;

/// The Rust stand-in for Zig's inferred `!T` error union.
pub type Result<T> = std::result::Result<T, Error>;
