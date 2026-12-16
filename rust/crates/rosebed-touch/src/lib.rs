//! Rust port of rosebed's touch controls.
//!
//! `touch.zig` lays out, hit-tests and draws the on-screen touch controls. The
//! crate is standalone: it only depends on `rosebed-core`, and the render-side
//! dependencies it needs are represented by the minimal local shims inside
//! [`touch`].

pub mod touch;
