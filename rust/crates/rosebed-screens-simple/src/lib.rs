//! Rust port of rosebed's simple GUI screens.
//!
//! Five screens of `src/render/screen/`: the confirm prompt, the death screen,
//! the sign editor, the loading screen and the Mojang splash. The unported
//! render dependencies (`gl`, `gui`, `button`, `Font`, `Atlas`, `Shader`,
//! `sign_render` and `world`) are locally shimmed in [`shims`], each marked
//! `PORT-STUB:` with the real Zig file it stands in for.

pub mod confirm;
pub mod death;
pub mod edit_sign;
pub mod loading;
pub mod mojang;
pub mod shims;
