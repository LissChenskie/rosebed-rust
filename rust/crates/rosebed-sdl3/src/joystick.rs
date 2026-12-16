//! Joystick instance ids, mirroring `sdl3.joystick.Id`.

use sdl3_sys::joystick::SDL_JoystickID;

/// A joystick/gamepad instance id as used by device events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub u32);

impl Id {
    /// The numeric value, mirroring `.value` in the Zig code.
    pub fn value(self) -> u32 {
        self.0
    }

    pub fn from_raw(raw: SDL_JoystickID) -> Self {
        Id(raw.0)
    }

    pub fn to_raw(self) -> SDL_JoystickID {
        SDL_JoystickID(self.0)
    }
}

impl From<u32> for Id {
    fn from(value: u32) -> Self {
        Id(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_roundtrip() {
        let id = Id(7);
        assert_eq!(id.value(), 7);
        assert_eq!(Id::from_raw(id.to_raw()), id);
    }
}
