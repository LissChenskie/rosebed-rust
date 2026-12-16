//! Mouse buttons, ids and cursor control, mirroring `sdl3.mouse`.

#[cfg(feature = "runtime")]
use crate::Result;
use sdl3_sys::mouse::{SDL_MouseButtonFlags, SDL_MouseID};

/// A mouse instance id (`sdl3.mouse.Id`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u32);

impl Id {
    /// The synthetic id SDL uses for mouse events synthesized from touch.
    pub const TOUCH: Id = Id(u32::MAX);
    /// The synthetic id SDL uses for pen events.
    pub const PEN: Id = Id(u32::MAX - 1);

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn from_raw(raw: SDL_MouseID) -> Self {
        Id(raw.0)
    }
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Left,
    Middle,
    Right,
    /// SDL's X1 (often "back").
    Side1,
    /// SDL's X2 (often "forward").
    Side2,
    /// Any button this crate does not name yet, with its raw SDL value.
    Unknown(u8),
}

impl Button {
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            1 => Button::Left,
            2 => Button::Middle,
            3 => Button::Right,
            4 => Button::Side1,
            5 => Button::Side2,
            other => Button::Unknown(other),
        }
    }

    pub fn to_raw(self) -> u8 {
        match self {
            Button::Left => 1,
            Button::Middle => 2,
            Button::Right => 3,
            Button::Side1 => 4,
            Button::Side2 => 5,
            Button::Unknown(raw) => raw,
        }
    }
}

/// The buttons held during a mouse motion event (Zig: `m.state`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ButtonState {
    pub left: bool,
    pub middle: bool,
    pub right: bool,
    pub side1: bool,
    pub side2: bool,
}

impl ButtonState {
    pub fn from_flags(flags: SDL_MouseButtonFlags) -> Self {
        let has = |mask: SDL_MouseButtonFlags| flags.0 & mask.0 != 0;
        Self {
            left: has(SDL_MouseButtonFlags::LMASK),
            middle: has(SDL_MouseButtonFlags::MMASK),
            right: has(SDL_MouseButtonFlags::RMASK),
            side1: has(SDL_MouseButtonFlags::X1MASK),
            side2: has(SDL_MouseButtonFlags::X2MASK),
        }
    }

    pub fn to_flags(self) -> SDL_MouseButtonFlags {
        let mut flags = SDL_MouseButtonFlags(0);
        if self.left {
            flags = SDL_MouseButtonFlags(flags.0 | SDL_MouseButtonFlags::LMASK.0);
        }
        if self.middle {
            flags = SDL_MouseButtonFlags(flags.0 | SDL_MouseButtonFlags::MMASK.0);
        }
        if self.right {
            flags = SDL_MouseButtonFlags(flags.0 | SDL_MouseButtonFlags::RMASK.0);
        }
        if self.side1 {
            flags = SDL_MouseButtonFlags(flags.0 | SDL_MouseButtonFlags::X1MASK.0);
        }
        if self.side2 {
            flags = SDL_MouseButtonFlags(flags.0 | SDL_MouseButtonFlags::X2MASK.0);
        }
        flags
    }
}

/// Enables or disables relative mouse mode for a window
/// (`sdl3.mouse.setWindowRelativeMode`).
#[cfg(feature = "runtime")]
pub fn set_window_relative_mode(window: &crate::video::Window, enabled: bool) -> Result<()> {
    // SAFETY: the window handle is live for the borrow.
    if unsafe { sdl3_sys::mouse::SDL_SetWindowRelativeMouseMode(window.raw(), enabled) } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// Hides the cursor (`sdl3.mouse.hide`).
#[cfg(feature = "runtime")]
pub fn hide() -> Result<()> {
    // SAFETY: plain SDL call.
    if unsafe { sdl3_sys::mouse::SDL_HideCursor() } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// Shows the cursor (`sdl3.mouse.show`).
#[cfg(feature = "runtime")]
pub fn show() -> Result<()> {
    // SAFETY: plain SDL call.
    if unsafe { sdl3_sys::mouse::SDL_ShowCursor() } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// The current mouse button state and position.
#[cfg(feature = "runtime")]
pub fn get_state() -> (ButtonState, f32, f32) {
    let mut x = 0.0f32;
    let mut y = 0.0f32;
    // SAFETY: out pointers are valid for the call.
    let flags = unsafe { sdl3_sys::mouse::SDL_GetMouseState(&mut x, &mut y) };
    (ButtonState::from_flags(flags), x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_roundtrip() {
        for button in [Button::Left, Button::Middle, Button::Right, Button::Side1, Button::Side2] {
            assert_eq!(Button::from_raw(button.to_raw()), button);
        }
        assert_eq!(Button::from_raw(42), Button::Unknown(42));
    }

    #[test]
    fn button_state_roundtrips() {
        let state = ButtonState { left: true, middle: false, right: true, side1: true, side2: false };
        assert_eq!(ButtonState::from_flags(state.to_flags()), state);
        assert_eq!(ButtonState::from_flags(SDL_MouseButtonFlags(0)), ButtonState::default());
    }

    #[test]
    fn touch_id_is_sdl_touch_mouseid() {
        // SDL_TOUCH_MOUSEID is ((SDL_MouseID)-1).
        assert_eq!(Id::TOUCH.value(), u32::MAX);
        assert_eq!(Id::PEN.value(), u32::MAX - 1);
        assert_eq!(Id::from_raw(SDL_MouseID(u32::MAX)), Id::TOUCH);
    }
}
