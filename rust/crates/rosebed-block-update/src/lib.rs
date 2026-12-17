//! Rust port of rosebed's `src/world/block_update.zig`.
//!
//! The module keeps the Zig original's structure function for function. It
//! uses the real `rosebed-block`, `rosebed-chunk`, `rosebed-fluid`,
//! `rosebed-item` and `rosebed-light` ports; the remaining local shims are
//! marked `PORT-STUB` with the reason their real port cannot be reused.

pub mod block_update;
pub mod shims;
