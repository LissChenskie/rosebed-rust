//! Rust port of rosebed's render-core helpers.
//!
//! Two self-contained pieces of `src/render/`: the vertex/index mesh builder
//! and the item lighting model. Both mirror the Zig original operation for
//! operation.

pub mod mesh_builder;
pub mod item_lighting;
pub mod mesh_testing;
