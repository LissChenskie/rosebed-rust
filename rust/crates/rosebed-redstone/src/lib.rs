//! Rust port of rosebed's redstone logic.
//!
//! The port lives in [`redstone`]. Foundation types come from the real
//! `rosebed-block`, `rosebed-chunk` and `rosebed-world` ports; the behavior
//! crates it also talks to are shimmed inside the module and marked
//! `PORT-STUB` with the reason each cannot be wired in yet.

pub mod redstone;
