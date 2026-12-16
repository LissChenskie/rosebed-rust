//! Keyboard modifier state and text input, mirroring `sdl3.keyboard`.

#[cfg(feature = "runtime")]
use crate::keycode::Keycode;
#[cfg(feature = "runtime")]
use crate::Result;
use sdl3_sys::keycode::SDL_Keymod;

/// A set of keyboard modifiers (`SDL_Keymod`).
///
/// The Zig code reads fields such as `mods.left_shift` or `key.mod.left_control`;
/// in Rust these are the accessor methods [`Mod::left_shift`] and
/// [`Mod::left_control`].
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Mod(pub SDL_Keymod);

impl Mod {
    pub const NONE: Mod = Mod(SDL_Keymod::NONE);
    pub const LSHIFT: Mod = Mod(SDL_Keymod::LSHIFT);
    pub const RSHIFT: Mod = Mod(SDL_Keymod::RSHIFT);
    pub const LCTRL: Mod = Mod(SDL_Keymod::LCTRL);
    pub const RCTRL: Mod = Mod(SDL_Keymod::RCTRL);
    pub const LALT: Mod = Mod(SDL_Keymod::LALT);
    pub const RALT: Mod = Mod(SDL_Keymod::RALT);
    pub const LGUI: Mod = Mod(SDL_Keymod::LGUI);
    pub const RGUI: Mod = Mod(SDL_Keymod::RGUI);
    pub const NUM: Mod = Mod(SDL_Keymod::NUM);
    pub const CAPS: Mod = Mod(SDL_Keymod::CAPS);
    pub const MODE: Mod = Mod(SDL_Keymod::MODE);
    pub const SCROLL: Mod = Mod(SDL_Keymod::SCROLL);
    pub const SHIFT: Mod = Mod(SDL_Keymod(SDL_Keymod::LSHIFT.0 | SDL_Keymod::RSHIFT.0));
    pub const CTRL: Mod = Mod(SDL_Keymod(SDL_Keymod::LCTRL.0 | SDL_Keymod::RCTRL.0));
    pub const ALT: Mod = Mod(SDL_Keymod(SDL_Keymod::LALT.0 | SDL_Keymod::RALT.0));
    pub const GUI: Mod = Mod(SDL_Keymod(SDL_Keymod::LGUI.0 | SDL_Keymod::RGUI.0));

    /// True when every bit of `other` is set.
    pub fn contains(self, other: Mod) -> bool {
        self.0.0 & other.0.0 == other.0.0
    }

    pub fn left_shift(self) -> bool {
        self.contains(Mod::LSHIFT)
    }
    pub fn right_shift(self) -> bool {
        self.contains(Mod::RSHIFT)
    }
    pub fn shift(self) -> bool {
        self.left_shift() || self.right_shift()
    }
    pub fn left_control(self) -> bool {
        self.contains(Mod::LCTRL)
    }
    pub fn right_control(self) -> bool {
        self.contains(Mod::RCTRL)
    }
    pub fn control(self) -> bool {
        self.left_control() || self.right_control()
    }
    pub fn alt(self) -> bool {
        self.contains(Mod::LALT) || self.contains(Mod::RALT)
    }
    pub fn gui(self) -> bool {
        self.contains(Mod::LGUI) || self.contains(Mod::RGUI)
    }

    pub fn bits(self) -> u16 {
        self.0.0
    }
}

impl std::fmt::Debug for Mod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Mod(0x{:04x})", self.0.0)
    }
}

impl std::ops::BitOr for Mod {
    type Output = Mod;

    fn bitor(self, rhs: Mod) -> Mod {
        Mod(SDL_Keymod(self.0.0 | rhs.0.0))
    }
}

impl From<SDL_Keymod> for Mod {
    fn from(raw: SDL_Keymod) -> Self {
        Mod(raw)
    }
}

/// Returns the current modifier state (`sdl3.keyboard.getModState`).
#[cfg(feature = "runtime")]
pub fn get_mod_state() -> Mod {
    // SAFETY: plain SDL query.
    Mod(unsafe { sdl3_sys::keyboard::SDL_GetModState() })
}

/// Starts text input for the window (`sdl3.keyboard.startTextInput`).
#[cfg(feature = "runtime")]
pub fn start_text_input(window: &crate::video::Window) -> Result<()> {
    // SAFETY: the window handle is live for the borrow.
    if unsafe { sdl3_sys::keyboard::SDL_StartTextInput(window.raw()) } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// Stops text input for the window (`sdl3.keyboard.stopTextInput`).
#[cfg(feature = "runtime")]
pub fn stop_text_input(window: &crate::video::Window) -> Result<()> {
    // SAFETY: the window handle is live for the borrow.
    if unsafe { sdl3_sys::keyboard::SDL_StopTextInput(window.raw()) } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// Human-readable name of a key (`sdl3.keyboard.getKeyName`), or `None` when
/// SDL has no name for it. The string is copied because SDL owns it.
#[cfg(feature = "runtime")]
pub fn get_key_name(key: Keycode) -> Option<String> {
    // SAFETY: SDL_GetKeyName returns a NUL-terminated string owned by SDL; we
    // copy it before it can be overwritten.
    let ptr = unsafe { sdl3_sys::keyboard::SDL_GetKeyName(key.raw()) };
    if ptr.is_null() {
        return None;
    }
    // SAFETY: non-null NUL-terminated string as documented by SDL.
    let name = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_string_lossy();
    if name.is_empty() { None } else { Some(name.into_owned()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_and_combine() {
        let shift = Mod::LSHIFT | Mod::RCTRL;
        assert!(shift.left_shift());
        assert!(!shift.right_shift());
        assert!(shift.shift());
        assert!(shift.right_control());
        assert!(shift.control());
        assert!(!shift.alt());
        assert_eq!(shift.bits(), Mod::LSHIFT.bits() | Mod::RCTRL.bits());
    }

    #[test]
    fn combined_constants_cover_both_sides() {
        assert!(Mod::SHIFT.contains(Mod::LSHIFT));
        assert!(Mod::SHIFT.contains(Mod::RSHIFT));
        assert!(Mod::CTRL.contains(Mod::LCTRL));
        assert!(Mod::CTRL.contains(Mod::RCTRL));
        assert!(!Mod::SHIFT.contains(Mod::CTRL));
        assert!(!Mod::NONE.shift());
    }
}
