//! The `struct { button: Button, hit: Hit }` entries the screens build.
//!
//! The Zig original declares this anonymous struct per screen; naming it once
//! lets it implement [`HasButton`], which is what `button.indexAt` and
//! `button.appendAll` accept from `rosebed-gui`.

use rosebed_gui::button::{Button, HasButton};

/// PORT-STUB: `label` is `[]const u8` in Zig. Every label the ported screens
/// build is a string literal, so the button borrows it for `'static`.
#[derive(Clone, Copy, Debug)]
pub struct Entry<H> {
    pub button: Button<'static>,
    pub hit: H,
}

impl<H> HasButton for Entry<H> {
    fn button(&self) -> Button<'_> {
        self.button
    }
}
