//! Local stand-ins for the world modules `block_update.zig` imports that are
//! still bound to this crate's own `World` container.
//!
//! The crate uses the real `rosebed-block`, `rosebed-chunk`, `rosebed-fluid`,
//! `rosebed-item` and `rosebed-light` ports directly. Each module kept here is
//! marked `PORT-STUB` with the reason its real port cannot be reused:
//! `portal`, `rail`, `testing` and `world` because the real ports drive a
//! different world type.

pub mod portal;
pub mod rail;
pub mod testing;
pub mod world;
