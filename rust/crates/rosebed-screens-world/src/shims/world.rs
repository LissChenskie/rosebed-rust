//! PORT-STUB: minimal local stand-in for the `world` module, covering only
//! `world.save.Summary` as `select_world.zig` reads it.

pub mod save {
    /// One saved world as the selection screen lists it.
    ///
    /// PORT-STUB: `folder` is a `String` and `name` a `Vec<u8>`, matching the
    /// already-ported `rosebed-save` crate; the Zig original holds `[]u8` for
    /// both. `deinit`/`newestFirst` are not reached by the ported screen.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Summary {
        pub folder: String,
        pub name: Vec<u8>,
        pub last_played: i64,
        pub size_bytes: u64,
    }
}
