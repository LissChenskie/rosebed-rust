//! The `struct { button: Button, hit: Hit }` entries the screens build.
//!
//! The Zig original declares this anonymous struct per screen; naming it once
//! lets it implement [`HasButton`], which is what `button.indexAt` and
//! `button.appendAll` accept from `rosebed-gui`.

use rosebed_gui::button::{Button, HasButton};

/// The Zig original declares the label as a borrowed `[]const u8`; carrying the
/// lifetime lets an entry hold any label, not just a `'static` one.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a, H> {
    pub button: Button<'a>,
    pub hit: H,
}

impl<H> HasButton for Entry<'_, H> {
    fn button(&self) -> Button<'_> {
        self.button
    }
}
