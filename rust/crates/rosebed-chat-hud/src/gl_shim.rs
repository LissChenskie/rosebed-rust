// PORT-STUB: minimal local stand-in for the generated `gl` OpenGL bindings
// (the `zigglgen` module the Zig build wires in as `gl`).
//
// Only the constants and entry points `chat.zig`, `hud.zig`,
// `achievement_toast.zig` and the `gui` shim reach are declared, with the same
// names in snake_case. Every entry point is a no-op: there is no GL context in
// this crate, and the real bindings become a Rust crate later.

/// `gl.@"enum"`: GLenum.
pub type Enum = u32;

pub const DEPTH_TEST: Enum = 0x0B71;
pub const BLEND: Enum = 0x0BE2;
pub const SRC_ALPHA: Enum = 0x0302;
pub const ONE_MINUS_SRC_ALPHA: Enum = 0x0303;
pub const ONE_MINUS_SRC_COLOR: Enum = 0x0301;
pub const ONE_MINUS_DST_COLOR: Enum = 0x0307;

/// `gl.TRUE` (GLboolean).
pub const TRUE: bool = true;
/// `gl.FALSE` (GLboolean).
pub const FALSE: bool = false;

pub fn disable(_cap: Enum) {}

pub fn enable(_cap: Enum) {}

pub fn blend_func(_sfactor: Enum, _dfactor: Enum) {}

pub fn color_mask(_red: bool, _green: bool, _blue: bool, _alpha: bool) {}
