//! Gamepad axes, buttons and device handle, mirroring `sdl3.gamepad`.

#[cfg(feature = "runtime")]
use crate::Result;
use sdl3_sys::gamepad::{SDL_GamepadAxis, SDL_GamepadButton};

/// A gamepad analog axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
    LeftTrigger,
    RightTrigger,
    /// Any axis this crate does not name yet, with its raw SDL value.
    Unknown(u8),
}

impl Axis {
    /// Converts a raw `SDL_GamepadAxis` value (as found in events).
    pub fn from_raw(raw: u8) -> Self {
        let raw = raw as i32;
        if raw == SDL_GamepadAxis::LEFTX.0 {
            Axis::LeftX
        } else if raw == SDL_GamepadAxis::LEFTY.0 {
            Axis::LeftY
        } else if raw == SDL_GamepadAxis::RIGHTX.0 {
            Axis::RightX
        } else if raw == SDL_GamepadAxis::RIGHTY.0 {
            Axis::RightY
        } else if raw == SDL_GamepadAxis::LEFT_TRIGGER.0 {
            Axis::LeftTrigger
        } else if raw == SDL_GamepadAxis::RIGHT_TRIGGER.0 {
            Axis::RightTrigger
        } else {
            Axis::Unknown(raw as u8)
        }
    }

    pub fn to_sdl(self) -> SDL_GamepadAxis {
        match self {
            Axis::LeftX => SDL_GamepadAxis::LEFTX,
            Axis::LeftY => SDL_GamepadAxis::LEFTY,
            Axis::RightX => SDL_GamepadAxis::RIGHTX,
            Axis::RightY => SDL_GamepadAxis::RIGHTY,
            Axis::LeftTrigger => SDL_GamepadAxis::LEFT_TRIGGER,
            Axis::RightTrigger => SDL_GamepadAxis::RIGHT_TRIGGER,
            Axis::Unknown(raw) => SDL_GamepadAxis(raw as i32),
        }
    }
}

/// A gamepad button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    South,
    East,
    West,
    North,
    Back,
    Start,
    Guide,
    LeftStick,
    RightStick,
    LeftShoulder,
    RightShoulder,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
    /// Any button this crate does not name yet, with its raw SDL value.
    Unknown(u8),
}

impl Button {
    /// Converts a raw `SDL_GamepadButton` value (as found in events).
    pub fn from_raw(raw: u8) -> Self {
        let raw_i = raw as i32;
        let pairs = [
            (SDL_GamepadButton::SOUTH, Button::South),
            (SDL_GamepadButton::EAST, Button::East),
            (SDL_GamepadButton::WEST, Button::West),
            (SDL_GamepadButton::NORTH, Button::North),
            (SDL_GamepadButton::BACK, Button::Back),
            (SDL_GamepadButton::START, Button::Start),
            (SDL_GamepadButton::GUIDE, Button::Guide),
            (SDL_GamepadButton::LEFT_STICK, Button::LeftStick),
            (SDL_GamepadButton::RIGHT_STICK, Button::RightStick),
            (SDL_GamepadButton::LEFT_SHOULDER, Button::LeftShoulder),
            (SDL_GamepadButton::RIGHT_SHOULDER, Button::RightShoulder),
            (SDL_GamepadButton::DPAD_UP, Button::DPadUp),
            (SDL_GamepadButton::DPAD_DOWN, Button::DPadDown),
            (SDL_GamepadButton::DPAD_LEFT, Button::DPadLeft),
            (SDL_GamepadButton::DPAD_RIGHT, Button::DPadRight),
        ];
        for (sdl, button) in pairs {
            if sdl.0 == raw_i {
                return button;
            }
        }
        Button::Unknown(raw)
    }

    pub fn to_raw(self) -> u8 {
        let sdl = match self {
            Button::South => SDL_GamepadButton::SOUTH,
            Button::East => SDL_GamepadButton::EAST,
            Button::West => SDL_GamepadButton::WEST,
            Button::North => SDL_GamepadButton::NORTH,
            Button::Back => SDL_GamepadButton::BACK,
            Button::Start => SDL_GamepadButton::START,
            Button::Guide => SDL_GamepadButton::GUIDE,
            Button::LeftStick => SDL_GamepadButton::LEFT_STICK,
            Button::RightStick => SDL_GamepadButton::RIGHT_STICK,
            Button::LeftShoulder => SDL_GamepadButton::LEFT_SHOULDER,
            Button::RightShoulder => SDL_GamepadButton::RIGHT_SHOULDER,
            Button::DPadUp => SDL_GamepadButton::DPAD_UP,
            Button::DPadDown => SDL_GamepadButton::DPAD_DOWN,
            Button::DPadLeft => SDL_GamepadButton::DPAD_LEFT,
            Button::DPadRight => SDL_GamepadButton::DPAD_RIGHT,
            Button::Unknown(raw) => return raw,
        };
        sdl.0 as u8
    }
}

/// An opened gamepad. Closes the device on drop.
#[cfg(feature = "runtime")]
pub struct Gamepad {
    raw: *mut sdl3_sys::gamepad::SDL_Gamepad,
}

#[cfg(feature = "runtime")]
impl Gamepad {
    /// Opens a gamepad by joystick instance id
    /// (`sdl3.gamepad.Gamepad.init(id)`).
    pub fn open(id: crate::joystick::Id) -> Result<Self> {
        // SAFETY: SDL_OpenGamepad takes a plain instance id.
        let raw = unsafe { sdl3_sys::gamepad::SDL_OpenGamepad(id.to_raw()) };
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Reads an axis as -32768..=32767, like `device.getAxis(axis)`.
    pub fn axis(&self, axis: Axis) -> i16 {
        // SAFETY: self.raw is a live gamepad handle.
        unsafe { sdl3_sys::gamepad::SDL_GetGamepadAxis(self.raw, axis.to_sdl()) }
    }

    /// The joystick instance id backing this gamepad
    /// (`device.getJoystickId()`).
    pub fn joystick_id(&self) -> crate::joystick::Id {
        // SAFETY: self.raw is a live gamepad handle; the joystick stays owned
        // by the gamepad.
        let joystick = unsafe { sdl3_sys::gamepad::SDL_GetGamepadJoystick(self.raw) };
        // SAFETY: joystick belongs to the gamepad and is valid while it is.
        let id = unsafe { sdl3_sys::joystick::SDL_GetJoystickID(joystick) };
        crate::joystick::Id(id.0)
    }

    pub fn raw(&self) -> *mut sdl3_sys::gamepad::SDL_Gamepad {
        self.raw
    }
}

#[cfg(feature = "runtime")]
impl Drop for Gamepad {
    fn drop(&mut self) {
        // SAFETY: self.raw came from SDL_OpenGamepad and is closed once.
        unsafe { sdl3_sys::gamepad::SDL_CloseGamepad(self.raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_roundtrip_through_sdl_values() {
        for axis in [
            Axis::LeftX,
            Axis::LeftY,
            Axis::RightX,
            Axis::RightY,
            Axis::LeftTrigger,
            Axis::RightTrigger,
        ] {
            assert_eq!(Axis::from_raw(axis.to_sdl().0 as u8), axis);
        }
        assert_eq!(Axis::from_raw(200), Axis::Unknown(200));
    }

    #[test]
    fn buttons_roundtrip_through_sdl_values() {
        for button in [
            Button::South,
            Button::East,
            Button::West,
            Button::North,
            Button::Back,
            Button::Start,
            Button::LeftShoulder,
            Button::RightShoulder,
            Button::DPadUp,
            Button::DPadDown,
            Button::DPadLeft,
            Button::DPadRight,
        ] {
            assert_eq!(Button::from_raw(button.to_raw()), button);
        }
        assert_eq!(Button::from_raw(240), Button::Unknown(240));
    }

    #[test]
    fn south_is_the_face_button() {
        assert_eq!(Button::South.to_raw(), SDL_GamepadButton::SOUTH.0 as u8);
        assert_ne!(Button::South, Button::East);
    }
}
