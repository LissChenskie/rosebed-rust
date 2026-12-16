//! PORT-STUB: local stand-in for the external `sdl3` Zig binding
//! (zig-sdl3, pinned in `build.zig.zon`).
//!
//! `src/client/main.zig` only names `sdl3.Init`, `sdl3.AppResult`,
//! `sdl3.events.Event` and the `sdl3.main_callbacks` namespace, so only those
//! are covered here. The real binding is an external Zig dependency; a Rust
//! SDL3 crate will replace this module later.

use std::ffi::CString;

/// `sdl3.Init` (zig-sdl3 `src/Init.zig`).
///
/// The Zig struct owns the process-wide init data:
///
/// ```zig
/// /// Permanent storage for the entire process, cleaned automatically on exit.
/// arena: *std.heap.ArenaAllocator,
/// /// A default-selected general purpose allocator for temporary heap allocations.
/// gpa: std.mem.Allocator,
/// /// An appropriate default Io implementation based on the target configuration.
/// io: std.Io,
/// /// A list of arguments.
/// args: [][*:0]u8,
/// ```
///
/// PORT-STUB: Rust's standard library has no allocator or `Io` interface to
/// mirror `arena`, `gpa` and `io`, so only the argument list is modelled.
/// `app.init` ignores the value anyway (`_ = init_data;`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Init {
    /// `args: [][*:0]u8` - the NUL-terminated process arguments.
    pub args: Vec<CString>,
}

/// `sdl3.AppResult` (zig-sdl3 `src/sdl3.zig`: `enum(c.SDL_AppResult)`).
///
/// The backing values follow `SDL_AppResult` from SDL3's `SDL_init.h`.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppResult {
    /// `SDL_APP_CONTINUE`: keep running the main callbacks.
    Run = 0,
    /// `SDL_APP_SUCCESS`: terminate with success.
    Success = 1,
    /// `SDL_APP_FAILURE`: terminate with an error.
    Failure = 2,
}

/// `sdl3.events` (zig-sdl3 `src/events.zig`).
pub mod events {
    /// `sdl3.events.Event` - the Zig `union(Type)` over every SDL event.
    ///
    /// PORT-STUB: `src/client/main.zig` only forwards the event to
    /// `app.event` without inspecting it, so the full event union (about 180
    /// variants, each with its own payload struct) is not reproduced. The
    /// eventual SDL3 crate will provide it.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Event {
        /// Opaque stand-in for the SDL event payload.
        _opaque: (),
    }
}

/// `sdl3.main_callbacks` (zig-sdl3 `src/main_callbacks.zig`).
///
/// The Zig module exports the C entry points `SDL_AppInit`,
/// `SDL_AppIterate`, `SDL_AppEvent` and `SDL_AppQuit`, validating the shape of
/// the root module's `init`/`iterate`/`event`/`quit` at comptime and
/// forwarding the calls to them.
///
/// PORT-STUB: the C entry points are not ported - this crate exposes the
/// callback functions instead of a process entry point - so the module only
/// anchors that contract.
pub mod main_callbacks {}
