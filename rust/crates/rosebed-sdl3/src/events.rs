//! The SDL event subset rosebed handles, mirroring `sdl3.events`.
//!
//! [`Event::from_raw`] decodes an `SDL_Event` into a safe Rust enum. That
//! decoding is pure logic (no SDL call), so it is tested without a runtime.
//! [`poll_event`] is the only part that talks to SDL and needs the `runtime`
//! feature.

use crate::gamepad;
use crate::joystick;
use crate::keyboard::Mod;
use crate::keycode::Keycode;
use crate::mouse;
use sdl3_sys::events::{
    SDL_Event, SDL_EVENT_FINGER_CANCELED, SDL_EVENT_FINGER_DOWN, SDL_EVENT_FINGER_MOTION,
    SDL_EVENT_FINGER_UP, SDL_EVENT_GAMEPAD_ADDED, SDL_EVENT_GAMEPAD_AXIS_MOTION,
    SDL_EVENT_GAMEPAD_BUTTON_DOWN, SDL_EVENT_GAMEPAD_BUTTON_UP, SDL_EVENT_GAMEPAD_REMOVED,
    SDL_EVENT_KEY_DOWN, SDL_EVENT_KEY_UP, SDL_EVENT_LOCALE_CHANGED, SDL_EVENT_LOW_MEMORY,
    SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_EVENT_MOUSE_BUTTON_UP, SDL_EVENT_MOUSE_MOTION,
    SDL_EVENT_MOUSE_WHEEL, SDL_EVENT_QUIT, SDL_EVENT_TERMINATING, SDL_EVENT_TEXT_INPUT,
    SDL_EVENT_DID_ENTER_BACKGROUND, SDL_EVENT_DID_ENTER_FOREGROUND, SDL_EVENT_WILL_ENTER_BACKGROUND,
    SDL_EVENT_WILL_ENTER_FOREGROUND,
};

/// Fields shared by every event (Zig: `common.timestamp`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Common {
    /// Nanoseconds since SDL was initialized.
    pub timestamp: u64,
}

impl Common {
    fn from_raw(timestamp: u64) -> Self {
        Common { timestamp }
    }
}

/// Keyboard event payload (Zig: `sdl3.events.Keyboard`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keyboard {
    pub common: Common,
    /// Keyboard instance id, if known.
    pub id: Option<u32>,
    /// Physical key code, if known.
    pub scancode: Option<i32>,
    pub key: Keycode,
    /// Active modifiers (Zig: `.mod`).
    pub keymod: Mod,
    /// Platform-dependent scancode.
    pub raw: u16,
    pub down: bool,
    pub repeat: bool,
}

impl Keyboard {
    pub fn default_for(key: Keycode, timestamp: u64) -> Self {
        Keyboard {
            common: Common { timestamp },
            id: None,
            scancode: None,
            key,
            keymod: Mod::default(),
            raw: 0,
            down: true,
            repeat: false,
        }
    }
}

/// Text input payload (Zig: `sdl3.events.TextInput`, `.text`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextInput {
    pub common: Common,
    pub window_id: u32,
    /// UTF-8 text, copied out of SDL's buffer.
    pub text: String,
}

/// Mouse motion payload (Zig: `sdl3.events.MouseMotion`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseMotion {
    pub common: Common,
    pub id: Option<mouse::Id>,
    pub state: mouse::ButtonState,
    pub x: f32,
    pub y: f32,
    pub x_rel: f32,
    pub y_rel: f32,
}

/// Mouse button payload (Zig: `sdl3.events.MouseButton`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MouseButton {
    pub common: Common,
    pub id: Option<mouse::Id>,
    pub button: mouse::Button,
    pub down: bool,
    pub clicks: u8,
    pub x: f32,
    pub y: f32,
}

/// Direction of a mouse wheel event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MouseWheelDirection {
    #[default]
    Normal,
    Flipped,
}

/// Mouse wheel payload (Zig: `sdl3.events.MouseWheel`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseWheel {
    pub common: Common,
    pub id: Option<mouse::Id>,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub direction: MouseWheelDirection,
    pub x: f32,
    pub y: f32,
}

/// Touch finger payload (Zig: `sdl3.events.TouchFinger`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TouchFinger {
    pub common: Common,
    pub touch_id: i64,
    pub finger_id: i64,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub pressure: f32,
    pub window_id: u32,
}

/// Gamepad device added/removed payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GamepadDevice {
    pub common: Common,
    pub id: joystick::Id,
}

/// Gamepad button payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GamepadButton {
    pub common: Common,
    pub id: joystick::Id,
    pub button: gamepad::Button,
    pub down: bool,
}

/// Gamepad axis payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GamepadAxis {
    pub common: Common,
    pub id: joystick::Id,
    pub axis: gamepad::Axis,
    /// Range -32768..=32767.
    pub value: i16,
}

/// A decoded SDL event.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Quit,
    Terminating,
    LowMemory,
    WillEnterBackground,
    DidEnterBackground,
    WillEnterForeground,
    DidEnterForeground,
    LocaleChanged,
    KeyDown(Keyboard),
    KeyUp(Keyboard),
    TextInput(TextInput),
    MouseMotion(MouseMotion),
    MouseButtonDown(MouseButton),
    MouseButtonUp(MouseButton),
    MouseWheel(MouseWheel),
    FingerDown(TouchFinger),
    FingerMotion(TouchFinger),
    FingerUp(TouchFinger),
    FingerCanceled(TouchFinger),
    GamepadAdded(GamepadDevice),
    GamepadRemoved(GamepadDevice),
    GamepadButtonDown(GamepadButton),
    GamepadButtonUp(GamepadButton),
    GamepadAxisMotion(GamepadAxis),
    /// An event this crate does not model yet, with its raw SDL type.
    Unknown(u32),
}

impl Event {
    /// Decodes a raw `SDL_Event` without calling into SDL.
    pub fn from_raw(raw: &SDL_Event) -> Event {
        // SAFETY: `type` is the tag shared by every member of the union; SDL
        // guarantees it is initialized for a real event, and reading it does
        // not touch the payload.
        let ty = unsafe { raw.r#type };

        if ty == SDL_EVENT_QUIT.0 {
            Event::Quit
        } else if ty == SDL_EVENT_TERMINATING.0 {
            Event::Terminating
        } else if ty == SDL_EVENT_LOW_MEMORY.0 {
            Event::LowMemory
        } else if ty == SDL_EVENT_WILL_ENTER_BACKGROUND.0 {
            Event::WillEnterBackground
        } else if ty == SDL_EVENT_DID_ENTER_BACKGROUND.0 {
            Event::DidEnterBackground
        } else if ty == SDL_EVENT_WILL_ENTER_FOREGROUND.0 {
            Event::WillEnterForeground
        } else if ty == SDL_EVENT_DID_ENTER_FOREGROUND.0 {
            Event::DidEnterForeground
        } else if ty == SDL_EVENT_LOCALE_CHANGED.0 {
            Event::LocaleChanged
        } else if ty == SDL_EVENT_KEY_DOWN.0 {
            Event::KeyDown(keyboard_from_raw(raw))
        } else if ty == SDL_EVENT_KEY_UP.0 {
            Event::KeyUp(keyboard_from_raw(raw))
        } else if ty == SDL_EVENT_TEXT_INPUT.0 {
            Event::TextInput(text_input_from_raw(raw))
        } else if ty == SDL_EVENT_MOUSE_MOTION.0 {
            Event::MouseMotion(mouse_motion_from_raw(raw))
        } else if ty == SDL_EVENT_MOUSE_BUTTON_DOWN.0 {
            Event::MouseButtonDown(mouse_button_from_raw(raw))
        } else if ty == SDL_EVENT_MOUSE_BUTTON_UP.0 {
            Event::MouseButtonUp(mouse_button_from_raw(raw))
        } else if ty == SDL_EVENT_MOUSE_WHEEL.0 {
            Event::MouseWheel(mouse_wheel_from_raw(raw))
        } else if ty == SDL_EVENT_FINGER_DOWN.0 {
            Event::FingerDown(touch_finger_from_raw(raw))
        } else if ty == SDL_EVENT_FINGER_MOTION.0 {
            Event::FingerMotion(touch_finger_from_raw(raw))
        } else if ty == SDL_EVENT_FINGER_UP.0 {
            Event::FingerUp(touch_finger_from_raw(raw))
        } else if ty == SDL_EVENT_FINGER_CANCELED.0 {
            Event::FingerCanceled(touch_finger_from_raw(raw))
        } else if ty == SDL_EVENT_GAMEPAD_ADDED.0 {
            Event::GamepadAdded(gamepad_device_from_raw(raw, true))
        } else if ty == SDL_EVENT_GAMEPAD_REMOVED.0 {
            Event::GamepadRemoved(gamepad_device_from_raw(raw, false))
        } else if ty == SDL_EVENT_GAMEPAD_BUTTON_DOWN.0 {
            Event::GamepadButtonDown(gamepad_button_from_raw(raw))
        } else if ty == SDL_EVENT_GAMEPAD_BUTTON_UP.0 {
            Event::GamepadButtonUp(gamepad_button_from_raw(raw))
        } else if ty == SDL_EVENT_GAMEPAD_AXIS_MOTION.0 {
            Event::GamepadAxisMotion(gamepad_axis_from_raw(raw))
        } else {
            Event::Unknown(ty)
        }
    }
}

fn keyboard_from_raw(raw: &SDL_Event) -> Keyboard {
    // SAFETY: the caller checked the union tag is a key event.
    let key = unsafe { raw.key };
    Keyboard {
        common: Common::from_raw(key.timestamp),
        id: if key.which.0 == 0 { None } else { Some(key.which.0) },
        scancode: Some(key.scancode.0),
        key: Keycode(key.key),
        keymod: Mod(key.r#mod),
        raw: key.raw,
        down: key.down,
        repeat: key.repeat,
    }
}

fn text_input_from_raw(raw: &SDL_Event) -> TextInput {
    // SAFETY: the caller checked the union tag is a text input event.
    let text_event = unsafe { raw.text };
    let text = if text_event.text.is_null() {
        String::new()
    } else {
        // SAFETY: SDL documents `text` as a NUL-terminated UTF-8 string that is
        // valid for the duration of the event; we copy it immediately.
        unsafe { std::ffi::CStr::from_ptr(text_event.text) }
            .to_string_lossy()
            .into_owned()
    };
    TextInput {
        common: Common::from_raw(text_event.timestamp),
        window_id: text_event.windowID.0,
        text,
    }
}

fn mouse_motion_from_raw(raw: &SDL_Event) -> MouseMotion {
    // SAFETY: the caller checked the union tag is a mouse motion event.
    let motion = unsafe { raw.motion };
    MouseMotion {
        common: Common::from_raw(motion.timestamp),
        id: Some(mouse::Id::from_raw(motion.which)),
        state: mouse::ButtonState::from_flags(motion.state),
        x: motion.x,
        y: motion.y,
        x_rel: motion.xrel,
        y_rel: motion.yrel,
    }
}

fn mouse_button_from_raw(raw: &SDL_Event) -> MouseButton {
    // SAFETY: the caller checked the union tag is a mouse button event.
    let button = unsafe { raw.button };
    MouseButton {
        common: Common::from_raw(button.timestamp),
        id: Some(mouse::Id::from_raw(button.which)),
        button: mouse::Button::from_raw(button.button),
        down: button.down,
        clicks: button.clicks,
        x: button.x,
        y: button.y,
    }
}

fn mouse_wheel_from_raw(raw: &SDL_Event) -> MouseWheel {
    // SAFETY: the caller checked the union tag is a mouse wheel event.
    let wheel = unsafe { raw.wheel };
    MouseWheel {
        common: Common::from_raw(wheel.timestamp),
        id: if wheel.which.0 == 0 { None } else { Some(mouse::Id::from_raw(wheel.which)) },
        scroll_x: wheel.x,
        scroll_y: wheel.y,
        direction: if wheel.direction.0 == sdl3_sys::mouse::SDL_MOUSEWHEEL_FLIPPED.0 {
            MouseWheelDirection::Flipped
        } else {
            MouseWheelDirection::Normal
        },
        x: wheel.mouse_x,
        y: wheel.mouse_y,
    }
}

fn touch_finger_from_raw(raw: &SDL_Event) -> TouchFinger {
    // SAFETY: the caller checked the union tag is a finger event.
    let finger = unsafe { raw.tfinger };
    TouchFinger {
        common: Common::from_raw(finger.timestamp),
        touch_id: finger.touchID.0 as i64,
        finger_id: finger.fingerID.0 as i64,
        x: finger.x,
        y: finger.y,
        dx: finger.dx,
        dy: finger.dy,
        pressure: finger.pressure,
        window_id: finger.windowID.0,
    }
}

fn gamepad_device_from_raw(raw: &SDL_Event, _added: bool) -> GamepadDevice {
    // SAFETY: the caller checked the union tag is a gamepad device event.
    let device = unsafe { raw.gdevice };
    GamepadDevice {
        common: Common::from_raw(device.timestamp),
        id: joystick::Id(device.which.0),
    }
}

fn gamepad_button_from_raw(raw: &SDL_Event) -> GamepadButton {
    // SAFETY: the caller checked the union tag is a gamepad button event.
    let button = unsafe { raw.gbutton };
    GamepadButton {
        common: Common::from_raw(button.timestamp),
        id: joystick::Id(button.which.0),
        button: gamepad::Button::from_raw(button.button),
        down: button.down,
    }
}

fn gamepad_axis_from_raw(raw: &SDL_Event) -> GamepadAxis {
    // SAFETY: the caller checked the union tag is a gamepad axis event.
    let axis = unsafe { raw.gaxis };
    GamepadAxis {
        common: Common::from_raw(axis.timestamp),
        id: joystick::Id(axis.which.0),
        axis: gamepad::Axis::from_raw(axis.axis),
        value: axis.value,
    }
}

/// Polls the next pending event (`sdl3.events` polling loop).
///
/// Returns `None` when the queue is empty. Requires the `runtime` feature.
#[cfg(feature = "runtime")]
pub fn poll_event() -> Option<Event> {
    let mut raw = SDL_Event::default();
    // SAFETY: `raw` is a valid out pointer; SDL fills it when it returns true.
    if unsafe { sdl3_sys::events::SDL_PollEvent(&mut raw) } {
        Some(Event::from_raw(&raw))
    } else {
        None
    }
}

/// Waits for the next event (`SDL_WaitEvent`). Requires the `runtime` feature.
#[cfg(feature = "runtime")]
pub fn wait_event() -> Option<Event> {
    let mut raw = SDL_Event::default();
    // SAFETY: `raw` is a valid out pointer; SDL fills it when it returns true.
    if unsafe { sdl3_sys::events::SDL_WaitEvent(&mut raw) } {
        Some(Event::from_raw(&raw))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdl3_sys::events::{
        SDL_GamepadAxisEvent, SDL_GamepadButtonEvent, SDL_GamepadDeviceEvent, SDL_KeyboardEvent,
        SDL_MouseButtonEvent, SDL_MouseMotionEvent, SDL_MouseWheelEvent, SDL_TextInputEvent,
        SDL_TouchFingerEvent,
    };
    use sdl3_sys::keycode::{SDL_Keycode, SDL_Keymod};
    use sdl3_sys::mouse::{SDL_MouseButtonFlags, SDL_MouseID};

    #[test]
    fn decodes_key_down() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_KEY_DOWN.0;
            raw.key = SDL_KeyboardEvent {
                r#type: SDL_EVENT_KEY_DOWN,
                timestamp: 77,
                key: SDL_Keycode::ESCAPE,
                r#mod: SDL_Keymod::LCTRL,
                down: true,
                repeat: true,
                ..SDL_KeyboardEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::KeyDown(key) => {
                assert_eq!(key.common.timestamp, 77);
                assert_eq!(key.key, Keycode::escape);
                assert!(key.keymod.left_control());
                assert!(key.down);
                assert!(key.repeat);
                assert!(key.id.is_none());
            }
            other => panic!("expected key down, got {other:?}"),
        }
    }

    #[test]
    fn decodes_mouse_button_up() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_MOUSE_BUTTON_UP.0;
            raw.button = SDL_MouseButtonEvent {
                r#type: SDL_EVENT_MOUSE_BUTTON_UP,
                timestamp: 5,
                which: SDL_MouseID(3),
                button: 3,
                down: false,
                clicks: 2,
                x: 10.0,
                y: 20.0,
                ..SDL_MouseButtonEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::MouseButtonUp(button) => {
                assert_eq!(button.button, mouse::Button::Right);
                assert_eq!(button.id, Some(mouse::Id(3)));
                assert!(!button.down);
                assert_eq!(button.clicks, 2);
                assert_eq!((button.x, button.y), (10.0, 20.0));
            }
            other => panic!("expected mouse button up, got {other:?}"),
        }
    }

    #[test]
    fn decodes_mouse_motion_state() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_MOUSE_MOTION.0;
            raw.motion = SDL_MouseMotionEvent {
                r#type: SDL_EVENT_MOUSE_MOTION,
                timestamp: 9,
                which: SDL_MouseID(1),
                state: SDL_MouseButtonFlags::LMASK,
                x: 1.0,
                y: 2.0,
                xrel: -3.0,
                yrel: 4.0,
                ..SDL_MouseMotionEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::MouseMotion(motion) => {
                assert_eq!(motion.id, Some(mouse::Id(1)));
                assert!(motion.state.left);
                assert!(!motion.state.right);
                assert_eq!((motion.x_rel, motion.y_rel), (-3.0, 4.0));
            }
            other => panic!("expected mouse motion, got {other:?}"),
        }
    }

    #[test]
    fn decodes_mouse_wheel() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_MOUSE_WHEEL.0;
            raw.wheel = SDL_MouseWheelEvent {
                r#type: SDL_EVENT_MOUSE_WHEEL,
                timestamp: 11,
                x: 0.5,
                y: -1.5,
                direction: sdl3_sys::mouse::SDL_MOUSEWHEEL_FLIPPED,
                mouse_x: 3.0,
                mouse_y: 4.0,
                ..SDL_MouseWheelEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::MouseWheel(wheel) => {
                assert_eq!(wheel.scroll_x, 0.5);
                assert_eq!(wheel.scroll_y, -1.5);
                assert_eq!(wheel.direction, MouseWheelDirection::Flipped);
                assert_eq!((wheel.x, wheel.y), (3.0, 4.0));
                assert!(wheel.id.is_none());
            }
            other => panic!("expected mouse wheel, got {other:?}"),
        }
    }

    #[test]
    fn decodes_touch_finger() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_FINGER_DOWN.0;
            raw.tfinger = SDL_TouchFingerEvent {
                r#type: SDL_EVENT_FINGER_DOWN,
                timestamp: 13,
                touchID: Default::default(),
                fingerID: Default::default(),
                x: 0.25,
                y: 0.75,
                dx: 0.1,
                dy: -0.1,
                pressure: 0.5,
                ..SDL_TouchFingerEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::FingerDown(finger) => {
                assert_eq!(finger.x, 0.25);
                assert_eq!(finger.y, 0.75);
                assert_eq!(finger.dx, 0.1);
                assert_eq!(finger.pressure, 0.5);
            }
            other => panic!("expected finger down, got {other:?}"),
        }
    }

    #[test]
    fn decodes_gamepad_events() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_GAMEPAD_ADDED.0;
            raw.gdevice = SDL_GamepadDeviceEvent {
                r#type: SDL_EVENT_GAMEPAD_ADDED,
                timestamp: 1,
                which: Default::default(),
                ..SDL_GamepadDeviceEvent::default()
            };
        }
        assert!(matches!(Event::from_raw(&raw), Event::GamepadAdded(_)));

        {
            raw.r#type = SDL_EVENT_GAMEPAD_BUTTON_DOWN.0;
            raw.gbutton = SDL_GamepadButtonEvent {
                r#type: SDL_EVENT_GAMEPAD_BUTTON_DOWN,
                timestamp: 2,
                button: sdl3_sys::gamepad::SDL_GAMEPAD_BUTTON_SOUTH.0 as u8,
                down: true,
                ..SDL_GamepadButtonEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::GamepadButtonDown(button) => {
                assert_eq!(button.button, gamepad::Button::South);
                assert!(button.down);
            }
            other => panic!("expected gamepad button down, got {other:?}"),
        }

        {
            raw.r#type = SDL_EVENT_GAMEPAD_AXIS_MOTION.0;
            raw.gaxis = SDL_GamepadAxisEvent {
                r#type: SDL_EVENT_GAMEPAD_AXIS_MOTION,
                timestamp: 3,
                axis: sdl3_sys::gamepad::SDL_GAMEPAD_AXIS_LEFTX.0 as u8,
                value: -1234,
                ..SDL_GamepadAxisEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::GamepadAxisMotion(axis) => {
                assert_eq!(axis.axis, gamepad::Axis::LeftX);
                assert_eq!(axis.value, -1234);
            }
            other => panic!("expected gamepad axis, got {other:?}"),
        }
    }

    #[test]
    fn decodes_text_input() {
        let mut raw = SDL_Event::default();
        {
            raw.r#type = SDL_EVENT_TEXT_INPUT.0;
            raw.text = SDL_TextInputEvent {
                r#type: SDL_EVENT_TEXT_INPUT,
                timestamp: 4,
                text: c"hello".as_ptr(),
                ..SDL_TextInputEvent::default()
            };
        }
        match Event::from_raw(&raw) {
            Event::TextInput(text) => assert_eq!(text.text, "hello"),
            other => panic!("expected text input, got {other:?}"),
        }
    }

    #[test]
    fn unknown_events_keep_their_type() {
        let mut raw = SDL_Event::default();
        { raw.r#type = 0x7777 };
        assert_eq!(Event::from_raw(&raw), Event::Unknown(0x7777));
    }

    #[test]
    fn quit_and_terminating_are_plain_variants() {
        let mut raw = SDL_Event::default();
        { raw.r#type = SDL_EVENT_QUIT.0 };
        assert_eq!(Event::from_raw(&raw), Event::Quit);
        { raw.r#type = SDL_EVENT_TERMINATING.0 };
        assert_eq!(Event::from_raw(&raw), Event::Terminating);
    }
}
