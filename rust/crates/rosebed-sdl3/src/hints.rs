//! SDL hint names and setting, mirroring `sdl3.hints.set(.name, "value")`.

#[cfg(feature = "runtime")]
use crate::Result;
use std::ffi::CStr;

/// The hints rosebed actually sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hint {
    /// `SDL_JOYSTICK_HIDAPI` (Android: disable the hidapi joystick backend).
    JoystickHidapi,
    /// `SDL_ORIENTATIONS` (mobile: lock to landscape).
    Orientations,
    /// `SDL_ANDROID_TRAP_BACK_BUTTON`.
    AndroidTrapBackButton,
}

impl Hint {
    /// The SDL hint name, as a C string.
    pub fn name(self) -> &'static CStr {
        match self {
            Hint::JoystickHidapi => c"SDL_JOYSTICK_HIDAPI",
            Hint::Orientations => c"SDL_ORIENTATIONS",
            Hint::AndroidTrapBackButton => c"SDL_ANDROID_TRAP_BACK_BUTTON",
        }
    }

    /// All hints modelled by this crate.
    pub const ALL: [Hint; 3] = [
        Hint::JoystickHidapi,
        Hint::Orientations,
        Hint::AndroidTrapBackButton,
    ];
}

/// Sets a hint, mirroring `sdl3.hints.set`.
#[cfg(feature = "runtime")]
pub fn set(hint: Hint, value: &str) -> Result<()> {
    let value = crate::cstring(value)?;
    // SAFETY: both pointers are valid NUL-terminated strings for the call.
    if unsafe { sdl3_sys::hints::SDL_SetHint(hint.name().as_ptr(), value.as_ptr()) } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_names_match_sdl() {
        assert_eq!(Hint::JoystickHidapi.name().to_bytes(), b"SDL_JOYSTICK_HIDAPI");
        assert_eq!(Hint::Orientations.name().to_bytes(), b"SDL_ORIENTATIONS");
        assert_eq!(
            Hint::AndroidTrapBackButton.name().to_bytes(),
            b"SDL_ANDROID_TRAP_BACK_BUTTON"
        );
    }

    #[test]
    fn all_lists_every_hint_once() {
        for hint in Hint::ALL {
            assert_eq!(Hint::ALL.iter().filter(|h| **h == hint).count(), 1);
        }
    }
}
