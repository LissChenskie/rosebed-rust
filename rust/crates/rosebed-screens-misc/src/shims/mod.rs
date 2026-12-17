//! The few adapters the ported screens still need.
//!
//! Everything else now comes from the real workspace crates. `gui` and
//! `button` mirror `rosebed-gui` and `scroll_list` mirrors
//! `rosebed-screens-world::scroll_list`; both crates currently fail to build
//! (see the `PORT-STUB:` notes in `gui.rs`).

// An adapter is a subset by nature: pieces kept for signature fidelity may not
// be reachable until the screens or the real modules grow into them.
#![allow(dead_code)]

pub mod button;
pub mod gui;
pub mod scroll_list;
