#![allow(
    non_upper_case_globals,
    non_snake_case,
    non_camel_case_types,
    unused_variables,
    unused_mut,
    unused_imports,
    dead_code,
    unreachable_code,
    clippy::all
)]

//! Port of `src/client/app.zig`.
//!
//! The app is the client's outer shell: window/GL bring-up, the world
//! lifecycle (create/load/save/quit), the tick loop, input dispatch and the
//! whole UI state machine. It sits on top of every other module of the game,
//! so the modules that have not been ported yet are represented here by local
//! shims (marked `PORT-STUB`) that mirror the Zig API surface used by this
//! file. `rosebed-core` is a real dependency: math, the Java RNG, `Timer`,
//! `BlockPos` and `Weather` come from it.

use std::ffi::CStr;
use std::sync::OnceLock;

use rosebed_core::core::timer::Timer;
use rosebed_core::math::util as math_util;
use rosebed_core::math::{Frustum, Mat4, Vec3};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::weather::Weather;

use shim::link::Link;
use shim::*;

/// The platform the file was compiled for.
const WASM: bool = cfg!(target_arch = "wasm32");
const ANDROID: bool = cfg!(target_os = "android");
const IOS: bool = cfg!(target_os = "ios");
const GLES: bool = WASM || ANDROID || IOS;
const TOUCH_UI: bool = ANDROID || IOS;

pub mod shim {
    use super::*;

    // Shared leaf types, re-exported so every nested shim module can reach
    // them with `use crate::app::shim::*;`.
    pub use rosebed_core::math::util as math_util;
    pub use rosebed_core::math::{Frustum, Mat4, Vec3};
    pub use rosebed_core::world::block_pos::BlockPos;
    pub use rosebed_core::world::java_random::JavaRandom;
    pub use rosebed_core::world::weather::Weather;
    // Frequently used world leaves, hoisted so nested shim modules can reach
    // them through `use crate::app::shim::*;`.
    pub use world::{Block, Dimension, Generator, Item, Side, Stack, StackId, World};

    /// Error set used in place of the Zig error sets the original propagates.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Error {
        NoInternalStorage,
        GlInitFailed,
        OutOfMemory,
        Io,
        InvalidInput,
        InvalidUtf8,
        Overflow,
        NotFound,
        NotSupported,
        Other,
    }

    pub type Result<T> = std::result::Result<T, Error>;

    /// Stand-in for `std.mem.Allocator`. Rust manages memory itself, so the
    /// ported code only carries the handle around for signature fidelity.
    #[derive(Clone, Copy, Default)]
    pub struct Gpa;

    impl Gpa {
        pub fn reset(&mut self) {}
        pub fn free<T>(&self, _value: T) {}
    }

    /// Stand-in for `std.Io`.
    #[derive(Clone, Copy, Default)]
    pub struct Io;

    impl Io {
        pub fn from_const_mem(_bytes: &'static [u8]) -> Io {
            Io
        }
    }

    /// Stand-in for `std.Io.Dir`.
    #[derive(Clone, Copy, Default)]
    pub struct Dir;

    impl Dir {
        pub fn close(&mut self, _io: Io) {}
    }

    /// `std.heap.ArenaAllocator`, reduced to its allocator role.
    pub struct Arena;

    impl Arena {
        pub fn init(_gpa: Gpa) -> Arena {
            Arena
        }
        pub fn allocator(&self) -> Gpa {
            Gpa
        }
        pub fn reset(&mut self, _retain_capacity: bool) {}
        pub fn deinit(&mut self) {}
    }

    /// `std.Io.Threaded`.
    pub struct ThreadedIo;

    impl ThreadedIo {
        pub fn init(_gpa: Gpa) -> ThreadedIo {
            ThreadedIo
        }
        pub fn io(&self) -> Io {
            Io
        }
    }

    /// PORT-STUB: `sdl3` (the SDL3 wrapper module).
    pub mod sdl3 {
        use super::*;
        use crate::app::shim::*;

        #[derive(Clone, Copy, Default)]
        pub struct InitFlags {
            pub video: bool,
            pub audio: bool,
            pub gamepad: bool,
        }

        /// The init options handed to `app.init`.
        #[derive(Default)]
        pub struct Init;

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum AppResult {
            Run,
            Success,
        }

        pub fn init(_flags: InitFlags) -> Result<()> {
            Ok(())
        }

        pub fn quit(_flags: InitFlags) {}

        pub fn shutdown() {}

        pub fn free<T>(_value: T) {}

        pub fn openURL(_url: &str) -> Result<()> {
            Ok(())
        }

        pub mod hints {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy)]
            pub enum Hint {
                joystick_hidapi,
                orientations,
                android_trap_back_button,
            }

            pub fn set(_hint: Hint, _value: &str) -> Result<()> {
                Ok(())
            }
        }

        pub mod timer {
            use super::*;
            use std::time::Instant;

            fn start() -> Instant {
                static START: OnceLock<Instant> = OnceLock::new();
                *START.get_or_init(Instant::now)
            }

            pub fn getNanosecondsSinceInit() -> u64 {
                start().elapsed().as_nanos() as u64
            }

            pub fn getMillisecondsSinceInit() -> u64 {
                getNanosecondsSinceInit() / 1_000_000
            }
        }

        pub mod time {
            use super::*;
            use std::time::{SystemTime, UNIX_EPOCH};

            #[derive(Clone, Copy)]
            pub struct Time {
                millis: u128,
            }

            #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
            #[allow(non_camel_case_types)]
            pub enum Month {
                January = 1,
                February = 2,
                March = 3,
                April = 4,
                May = 5,
                June = 6,
                July = 7,
                August = 8,
                September = 9,
                October = 10,
                November = 11,
                December = 12,
            }

            impl Month {
                fn fromNumber(number: u32) -> Month {
                    match number {
                        1 => Month::January,
                        2 => Month::February,
                        3 => Month::March,
                        4 => Month::April,
                        5 => Month::May,
                        6 => Month::June,
                        7 => Month::July,
                        8 => Month::August,
                        9 => Month::September,
                        10 => Month::October,
                        11 => Month::November,
                        _ => Month::December,
                    }
                }
            }

            pub struct DateTime {
                pub month: Month,
                pub day: u8,
                pub year: i64,
            }

            impl Time {
                pub fn getCurrent() -> Result<Time> {
                    let elapsed = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_err(|_| Error::Other)?;
                    Ok(Time {
                        millis: elapsed.as_millis(),
                    })
                }
            }

            impl DateTime {
                /// Converts the instant to a civil date (Howard Hinnant's
                /// days-from-civil inverse), either UTC or local time.
                pub fn fromTime(time: Time, utc: bool) -> Result<DateTime> {
                    let _ = utc; // the shim has no timezone database; use UTC
                    let secs = (time.millis / 1000) as i64;
                    let days = secs.div_euclid(86_400);
                    let z = days + 719_468;
                    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
                    let doe = z - era * 146_097;
                    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
                    let y = yoe + era * 400;
                    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
                    let mp = (5 * doy + 2) / 153;
                    let d = doy - (153 * mp + 2) / 5 + 1;
                    let m = if mp < 10 { mp + 3 } else { mp - 9 };
                    let year = if m <= 2 { y + 1 } else { y };
                    Ok(DateTime {
                        month: Month::fromNumber(m as u32),
                        day: d as u8,
                        year,
                    })
                }
            }
        }

        pub mod video {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy)]
            pub struct WindowOptions {
                pub open_gl: bool,
                pub resizable: bool,
                pub fill_document: bool,
                pub fullscreen: bool,
            }

            impl Default for WindowOptions {
                fn default() -> WindowOptions {
                    WindowOptions {
                        open_gl: false,
                        resizable: false,
                        fill_document: false,
                        fullscreen: false,
                    }
                }
            }

            pub struct Window {
                width: i32,
                height: i32,
            }

            impl Window {
                pub fn init(
                    _title: &str,
                    width: i32,
                    height: i32,
                    _options: WindowOptions,
                ) -> Result<Window> {
                    Ok(Window { width, height })
                }

                pub fn deinit(&mut self) {}

                pub fn setIcon(&mut self, _icon: &surface::Surface) -> Result<()> {
                    Ok(())
                }

                pub fn setFullscreen(&mut self, _fullscreen: bool) -> Result<()> {
                    Ok(())
                }

                pub fn getSizeInPixels(&self) -> Result<[i32; 2]> {
                    Ok([self.width, self.height])
                }

                pub fn getDisplayForWindow(&self) -> Result<Display> {
                    Ok(Display)
                }
            }

            pub struct Display;

            pub struct DisplayMode {
                pub refresh_rate: Option<f32>,
            }

            impl Display {
                pub fn getCurrentMode(&self) -> Result<DisplayMode> {
                    Ok(DisplayMode {
                        refresh_rate: None,
                    })
                }
            }

            pub mod gl {
                use super::*;
                use crate::app::shim::*;

                pub struct Context;

                impl Context {
                    pub fn init(_window: &Window) -> Result<Context> {
                        Ok(Context)
                    }

                    pub fn deinit(&mut self) -> Result<()> {
                        Ok(())
                    }
                }

                #[derive(Clone, Copy)]
                pub enum Attr {
                    depth_size,
                    context_major_version,
                    context_minor_version,
                    context_profile_mask,
                }

                pub fn setAttribute(_attr: Attr, _value: i32) -> Result<()> {
                    Ok(())
                }

                #[derive(Clone, Copy)]
                pub enum Profile {
                    core,
                    es,
                }

                impl Profile {
                    pub fn backingInt(self) -> i32 {
                        match self {
                            Profile::core => 0,
                            Profile::es => 1,
                        }
                    }
                }

                pub fn swapWindow(_window: &mut Window) -> Result<()> {
                    Ok(())
                }
            }
        }

        pub mod mouse {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub struct Id {
                pub value: u32,
            }

            impl Id {
                pub const touch: Id = Id { value: u32::MAX };
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Button {
                left,
                middle,
                right,
                side1,
                side2,
            }

            pub fn setWindowRelativeMode(_window: &mut video::Window, _enabled: bool) -> Result<()> {
                Ok(())
            }

            pub fn hide() -> Result<()> {
                Ok(())
            }

            pub fn show() -> Result<()> {
                Ok(())
            }
        }

        pub mod keyboard {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, Default)]
            pub struct ModState {
                pub left_shift: bool,
                pub right_shift: bool,
                pub left_control: bool,
                pub right_control: bool,
            }

            pub fn getModState() -> ModState {
                ModState::default()
            }

            pub fn startTextInput(_window: &mut video::Window) -> Result<()> {
                Ok(())
            }

            pub fn stopTextInput(_window: &mut video::Window) -> Result<()> {
                Ok(())
            }
        }

        pub mod clipboard {
            use super::*;
            use crate::app::shim::*;

            pub fn getText() -> Result<String> {
                Ok(String::new())
            }

            pub fn setText(_text: &str) -> Result<()> {
                Ok(())
            }
        }

        pub mod joystick {
            #[derive(Clone, Copy, PartialEq, Eq)]
            pub struct Id {
                pub value: u32,
            }
        }

        pub mod gamepad {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy)]
            pub struct Gamepad {
                id: joystick::Id,
            }

            impl Gamepad {
                pub fn init(id: joystick::Id) -> Result<Gamepad> {
                    Ok(Gamepad { id })
                }

                pub fn deinit(self) {}

                pub fn getAxis(&self, _axis: Axis) -> i16 {
                    0
                }

                pub fn getJoystickId(&self) -> Result<joystick::Id> {
                    Ok(self.id)
                }
            }

            #[derive(Clone, Copy)]
            pub enum Axis {
                left_x,
                left_y,
                right_x,
                right_y,
                left_trigger,
                right_trigger,
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Button {
                south,
                east,
                west,
                north,
                dpad_up,
                dpad_down,
                dpad_left,
                dpad_right,
                start,
                back,
                left_shoulder,
                right_shoulder,
            }
        }

        pub mod keycode {
            #[derive(Clone, Copy, PartialEq, Eq, Debug)]
            pub enum Keycode {
                unknown,
                escape,
                backspace,
                tab,
                return_key,
                kp_enter,
                up,
                down,
                left,
                right,
                one,
                two,
                three,
                four,
                five,
                six,
                seven,
                eight,
                nine,
                a,
                d,
                e,
                f,
                q,
                s,
                t,
                v,
                w,
                space,
                left_shift,
                func1,
                func2,
                func3,
                func5,
                func11,
                ac_back,
            }

            const SCANCODE_MASK: u32 = 1 << 30;

            impl Keycode {
                pub fn backingInt(self) -> u32 {
                    match self {
                        Keycode::unknown => 0,
                        Keycode::escape => 27,
                        Keycode::backspace => 8,
                        Keycode::tab => 9,
                        Keycode::return_key => 13,
                        Keycode::kp_enter => SCANCODE_MASK | 10,
                        Keycode::up => SCANCODE_MASK | 52,
                        Keycode::down => SCANCODE_MASK | 51,
                        Keycode::left => SCANCODE_MASK | 50,
                        Keycode::right => SCANCODE_MASK | 49,
                        Keycode::one => b'1' as u32,
                        Keycode::two => b'2' as u32,
                        Keycode::three => b'3' as u32,
                        Keycode::four => b'4' as u32,
                        Keycode::five => b'5' as u32,
                        Keycode::six => b'6' as u32,
                        Keycode::seven => b'7' as u32,
                        Keycode::eight => b'8' as u32,
                        Keycode::nine => b'9' as u32,
                        Keycode::a => b'a' as u32,
                        Keycode::d => b'd' as u32,
                        Keycode::e => b'e' as u32,
                        Keycode::f => b'f' as u32,
                        Keycode::q => b'q' as u32,
                        Keycode::s => b's' as u32,
                        Keycode::t => b't' as u32,
                        Keycode::v => b'v' as u32,
                        Keycode::w => b'w' as u32,
                        Keycode::space => b' ' as u32,
                        Keycode::left_shift => SCANCODE_MASK | 225,
                        Keycode::func1 => SCANCODE_MASK | 58,
                        Keycode::func2 => SCANCODE_MASK | 59,
                        Keycode::func3 => SCANCODE_MASK | 60,
                        Keycode::func5 => SCANCODE_MASK | 62,
                        Keycode::func11 => SCANCODE_MASK | 68,
                        Keycode::ac_back => SCANCODE_MASK | 4,
                    }
                }

                pub fn fromBackingInt(value: u32) -> Keycode {
                    const ALL: [Keycode; 36] = [
                        Keycode::unknown,
                        Keycode::escape,
                        Keycode::backspace,
                        Keycode::tab,
                        Keycode::return_key,
                        Keycode::kp_enter,
                        Keycode::up,
                        Keycode::down,
                        Keycode::left,
                        Keycode::right,
                        Keycode::one,
                        Keycode::two,
                        Keycode::three,
                        Keycode::four,
                        Keycode::five,
                        Keycode::six,
                        Keycode::seven,
                        Keycode::eight,
                        Keycode::nine,
                        Keycode::a,
                        Keycode::d,
                        Keycode::e,
                        Keycode::f,
                        Keycode::q,
                        Keycode::s,
                        Keycode::t,
                        Keycode::v,
                        Keycode::w,
                        Keycode::space,
                        Keycode::left_shift,
                        Keycode::func1,
                        Keycode::func2,
                        Keycode::func3,
                        Keycode::func5,
                        Keycode::func11,
                        Keycode::ac_back,
                    ];
                    for key in ALL {
                        if key.backingInt() == value {
                            return key;
                        }
                    }
                    Keycode::unknown
                }

                pub fn name(self) -> &'static str {
                    match self {
                        Keycode::unknown => "???",
                        Keycode::escape => "Escape",
                        Keycode::backspace => "Backspace",
                        Keycode::tab => "Tab",
                        Keycode::return_key => "Enter",
                        Keycode::kp_enter => "Numpad Enter",
                        Keycode::up => "Up",
                        Keycode::down => "Down",
                        Keycode::left => "Left",
                        Keycode::right => "Right",
                        Keycode::one => "1",
                        Keycode::two => "2",
                        Keycode::three => "3",
                        Keycode::four => "4",
                        Keycode::five => "5",
                        Keycode::six => "6",
                        Keycode::seven => "7",
                        Keycode::eight => "8",
                        Keycode::nine => "9",
                        Keycode::a => "A",
                        Keycode::d => "D",
                        Keycode::e => "E",
                        Keycode::f => "F",
                        Keycode::q => "Q",
                        Keycode::s => "S",
                        Keycode::t => "T",
                        Keycode::v => "V",
                        Keycode::w => "W",
                        Keycode::space => "Space",
                        Keycode::left_shift => "LShift",
                        Keycode::func1 => "F1",
                        Keycode::func2 => "F2",
                        Keycode::func3 => "F3",
                        Keycode::func5 => "F5",
                        Keycode::func11 => "F11",
                        Keycode::ac_back => "Back",
                    }
                }
            }
        }

        pub mod events {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, Default)]
            pub struct CommonEvent {
                pub timestamp: u64,
            }

            #[derive(Clone, Copy, Default)]
            pub struct Keymod {
                pub left_shift: bool,
                pub right_shift: bool,
                pub left_control: bool,
                pub right_control: bool,
            }

            #[derive(Clone, Copy)]
            pub struct Keyboard {
                pub common: CommonEvent,
                pub id: Option<joystick::Id>,
                pub scancode: Option<u32>,
                pub key: Option<keycode::Keycode>,
                pub mod_: Keymod,
                pub raw: u32,
                pub down: bool,
                pub repeat: bool,
            }

            #[derive(Clone, Copy, Default)]
            pub struct MouseButtonState {
                pub left: bool,
                pub middle: bool,
                pub right: bool,
                pub side1: bool,
                pub side2: bool,
            }

            #[derive(Clone, Copy)]
            pub struct MouseMotion {
                pub common: CommonEvent,
                pub id: Option<mouse::Id>,
                pub state: MouseButtonState,
                pub x: f32,
                pub y: f32,
                pub x_rel: f32,
                pub y_rel: f32,
            }

            #[derive(Clone, Copy)]
            pub struct MouseButton {
                pub common: CommonEvent,
                pub id: Option<mouse::Id>,
                pub button: mouse::Button,
                pub down: bool,
                pub clicks: u8,
                pub x: f32,
                pub y: f32,
            }

            #[derive(Clone, Copy)]
            pub enum WheelDirection {
                normal,
                flipped,
            }

            #[derive(Clone, Copy)]
            pub struct MouseWheel {
                pub common: CommonEvent,
                pub scroll_x: f32,
                pub scroll_y: f32,
                pub direction: WheelDirection,
                pub x: f32,
                pub y: f32,
            }

            #[derive(Clone, Copy)]
            pub struct TextInput {
                pub text: [u8; 32],
                pub len: usize,
            }

            impl TextInput {
                pub fn fromStr(value: &str) -> TextInput {
                    let mut text = [0u8; 32];
                    let bytes = value.as_bytes();
                    let len = bytes.len().min(text.len());
                    text[..len].copy_from_slice(&bytes[..len]);
                    TextInput { text, len }
                }

                pub fn text(&self) -> &[u8] {
                    &self.text[..self.len]
                }
            }

            #[derive(Clone, Copy)]
            pub struct FingerId {
                pub value: u64,
            }

            #[derive(Clone, Copy)]
            pub struct TouchFinger {
                pub finger_id: FingerId,
                pub x: f32,
                pub y: f32,
                pub dx: f32,
                pub dy: f32,
            }

            #[derive(Clone, Copy)]
            pub struct GamepadDevice {
                pub id: joystick::Id,
            }

            #[derive(Clone, Copy)]
            pub struct GamepadButtonEvent {
                pub id: joystick::Id,
                pub button: gamepad::Button,
            }

            #[derive(Clone, Copy)]
            pub struct GamepadAxisEvent {
                pub id: joystick::Id,
                pub axis: gamepad::Axis,
                pub value: i16,
            }

            #[derive(Clone, Copy)]
            pub enum Event {
                quit,
                terminating,
                finger_down(TouchFinger),
                finger_motion(TouchFinger),
                finger_up(TouchFinger),
                finger_canceled(TouchFinger),
                key_down(Keyboard),
                key_up(Keyboard),
                mouse_motion(MouseMotion),
                mouse_button_down(MouseButton),
                mouse_button_up(MouseButton),
                mouse_wheel(MouseWheel),
                text_input(TextInput),
                gamepad_added(GamepadDevice),
                gamepad_removed(GamepadDevice),
                gamepad_button_down(GamepadButtonEvent),
                gamepad_button_up(GamepadButtonEvent),
                gamepad_axis_motion(GamepadAxisEvent),
            }

            impl Event {
                /// Whether this is a down event for `key`.
                pub fn isKeyDown(&self, key: keycode::Keycode) -> bool {
                    matches!(self, Event::key_down(k) if k.key == Some(key))
                }
            }
        }

        pub mod extras {
            #[derive(Clone, Copy)]
            pub enum Mode {
                unlimited,
                limited(f32),
            }

            pub struct FramerateCapper {
                pub mode: Mode,
            }

            impl FramerateCapper {
                pub fn init(mode: Mode) -> FramerateCapper {
                    FramerateCapper { mode }
                }

                pub fn delay(&mut self) -> f32 {
                    match self.mode {
                        Mode::unlimited => 0.0,
                        Mode::limited(cap) if cap > 0.0 => 1.0 / cap,
                        Mode::limited(_) => 0.0,
                    }
                }
            }
        }

        pub mod filesystem {
            use super::*;
            use crate::app::shim::*;

            pub fn getBasePath() -> Result<String> {
                std::env::current_dir()
                    .map(|path| path.to_string_lossy().into_owned())
                    .map_err(|_| Error::Io)
            }

            pub fn getPrefPath(_org: &str, _app: &str) -> Result<String> {
                getBasePath()
            }
        }

        pub mod surface {
            use super::*;
            use crate::app::shim::*;

            pub struct Surface;

            impl Surface {
                pub fn initFromPngIo(_data: Io, _close: bool) -> Result<Surface> {
                    Ok(Surface)
                }

                pub fn deinit(&mut self) {}
            }
        }

        pub mod c {
            use std::ffi::{c_char, c_void, CStr};

            pub fn SDL_GL_GetProcAddress(_name: &CStr) -> Option<*mut c_void> {
                None
            }

            pub fn SDL_GetAndroidInternalStoragePath() -> Option<*const c_char> {
                None
            }
        }
    }

    /// PORT-STUB: `gl` (OpenGL bindings).
    pub mod gl {
        use super::*;
        use crate::app::shim::*;

        pub type sizei = i32;
        pub type Proc = *const std::ffi::c_void;

        pub const LEQUAL: i32 = 0x0203;
        pub const TEXTURE0: i32 = 0x84C0;
        pub const CULL_FACE: i32 = 0x0B44;
        pub const BLEND: i32 = 0x0BE2;
        pub const DEPTH_TEST: i32 = 0x0B71;
        pub const POLYGON_OFFSET_FILL: i32 = 0x8037;
        pub const SRC_ALPHA: i32 = 0x0302;
        pub const ONE_MINUS_SRC_ALPHA: i32 = 0x0303;
        pub const DST_ALPHA: i32 = 0x0304;
        pub const SRC_COLOR: i32 = 0x0300;
        pub const DST_COLOR: i32 = 0x0306;
        pub const ONE: i32 = 1;
        pub const FALSE: u8 = 0;
        pub const TRUE: u8 = 1;
        pub const COLOR_BUFFER_BIT: i32 = 0x4000;
        pub const DEPTH_BUFFER_BIT: i32 = 0x0100;

        #[derive(Default)]
        pub struct ProcTable {
            loaded: bool,
        }

        impl ProcTable {
            pub fn init(&mut self, loader: fn(&CStr) -> Option<Proc>) -> bool {
                self.loaded = true;
                true
            }
        }

        pub fn makeProcTableCurrent(_table: &ProcTable) {}

        pub fn DepthFunc(_func: i32) {}
        pub fn ActiveTexture(_texture: i32) {}
        pub fn Enable(_cap: i32) {}
        pub fn Disable(_cap: i32) {}
        pub fn DepthMask(_flag: u8) {}
        pub fn BlendFunc(_src: i32, _dst: i32) {}
        pub fn PolygonOffset(_factor: f32, _units: f32) {}
        pub fn Clear(_mask: i32) {}
        pub fn Viewport(_x: i32, _y: i32, _w: sizei, _h: sizei) {}
        pub fn LineWidth(_width: f32) {}
        pub fn ClearColor(_r: f32, _g: f32, _b: f32, _a: f32) {}
    }

    /// PORT-STUB: `assets` (the embedded game assets).
    pub mod assets {
        use super::*;
        use crate::app::shim::*;

        pub mod font {
            pub mod default_png {
                pub const bytes: &[u8] = &[];
            }
        }

        pub mod title {
            pub mod splashes_txt {
                pub const bytes: &[u8] = b"Made by Notch!\nWow!\nAs seen on TV!\nOne of a kind!";
            }
        }

        pub mod gui {
            pub mod items_png {
                pub const bytes: &[u8] = &[];
            }
            pub mod unknown_pack_png {
                pub const bytes: &[u8] = &[];
            }
        }

        pub mod misc {
            pub mod dial_png {
                pub const bytes: &[u8] = &[];
            }
        }

        pub mod pack_png {
            pub const bytes: &[u8] = &[];
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub struct Sound(pub &'static str);

        pub mod sounds {
            use super::Sound;

            pub mod random {
                use super::Sound;
                pub const click: Sound = Sound("random.click");
                pub const bow: Sound = Sound("random.bow");
                pub const door_open: Sound = Sound("random.door_open");
                pub const door_close: Sound = Sound("random.door_close");
            }

            pub mod portal {
                use super::Sound;
                pub const trigger: Sound = Sound("portal.trigger");
                pub const travel: Sound = Sound("portal.travel");
                pub const portal: Sound = Sound("portal.portal");
            }

            pub mod ambient {
                pub mod weather {
                    use super::super::super::Sound;
                    pub const rain: Sound = Sound("ambient.weather.rain");
                }
            }

            pub mod liquid {
                use super::Sound;
                pub const water: Sound = Sound("liquid.water");
            }

            pub mod fire {
                use super::Sound;
                pub const fire: Sound = Sound("fire.fire");
            }
        }
    }

    /// PORT-STUB: `audio` (sound manager).
    pub mod audio {
        use super::*;
        use crate::app::shim::*;

        pub struct Manager;

        impl Manager {
            pub const folder_name: &str = "resources";
            pub const fade_distance: f32 = 16.0;

            pub fn init(_gpa: Gpa, _seed: u64) -> Result<Manager> {
                Ok(Manager)
            }

            pub fn deinit(&mut self, _gpa: Gpa) {}

            pub fn loadResources(&mut self, _gpa: Gpa, _io: Io, _root: &str) -> Result<()> {
                Ok(())
            }

            pub fn setVolumes(&mut self, _sound: f32, _music: f32) -> Result<()> {
                Ok(())
            }

            pub fn setListener(&mut self, _position: Vec3, _yaw: f32) -> Result<()> {
                Ok(())
            }

            pub fn playSound(
                &mut self,
                _sound: assets::Sound,
                _at: Vec3,
                _volume: f32,
                _pitch: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn playSoundFx(
                &mut self,
                _sound: assets::Sound,
                _volume: f32,
                _pitch: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn playStreaming(
                &mut self,
                _name: Option<&str>,
                _at: Vec3,
                _volume: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn playRandomMusicIfReady(&mut self) -> Result<()> {
                Ok(())
            }
        }
    }

    /// PORT-STUB: `net` (network protocol types).
    pub mod net {
        pub mod packet {
            #[derive(Clone, Copy, Default, PartialEq, Eq)]
            pub struct Stack {
                pub id: i32,
                pub count: i32,
                pub damage: u16,
            }
        }
    }

    /// PORT-STUB: `remote` (the remote server connection).
    pub mod remote {
        use super::*;
        use crate::app::shim::*;

        pub struct Peer {
            pub player: game::Player,
        }

        pub struct ChatLine {
            pub text: String,
        }

        impl ChatLine {
            pub fn text(&self) -> &str {
                &self.text
            }
        }

        pub struct Awarded {
            pub stat: game::stats::Stat,
            pub amount: i32,
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum WindowKind {
            workbench,
            furnace,
            dispenser,
            chest,
            other,
        }

        #[derive(Clone, Copy)]
        pub struct Opened {
            pub kind: WindowKind,
            pub at: [i32; 3],
            pub cart: game::EntityId,
        }

        pub struct Connection {
            pub peers: Vec<Peer>,
            pub carried: Option<world::Stack>,
            pub crafting: [Option<world::Stack>; 4],
            pub workbench: [Option<world::Stack>; 9],
            pub opened: Option<Opened>,
            pub placed: bool,
            outbox: Vec<u8>,
            closed: bool,
        }

        impl Connection {
            pub const outside_slot: i16 = -999;

            pub fn new() -> Connection {
                Connection {
                    peers: Vec::new(),
                    carried: None,
                    crafting: [None; 4],
                    workbench: [None; 9],
                    opened: None,
                    placed: false,
                    outbox: Vec::new(),
                    closed: false,
                }
            }

            pub fn reportUse(&mut self, _gpa: Gpa, _target: game::EntityId, _attack: bool) -> Result<()> {
                Ok(())
            }

            pub fn reportDigStart(&mut self, _gpa: Gpa, _pos: BlockPos, _face: u8) -> Result<()> {
                Ok(())
            }

            pub fn reportDig(&mut self, _gpa: Gpa, _pos: BlockPos, _face: u8) -> Result<()> {
                Ok(())
            }

            pub fn reportWindowClick(
                &mut self,
                _gpa: Gpa,
                _slot: i16,
                _right: bool,
                _shift: bool,
                _held: Option<world::Stack>,
            ) -> Result<()> {
                Ok(())
            }

            pub fn reportCloseWindow(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn reportSign(&mut self, _gpa: Gpa, _pos: BlockPos, _sign: &world::sign::Sign) -> Result<()> {
                Ok(())
            }

            pub fn reportRespawn(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn say(&mut self, _gpa: Gpa, _message: &str) -> Result<()> {
                Ok(())
            }

            pub fn reportSwing(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn reportSneak(&mut self, _gpa: Gpa, _sneaking: bool) -> Result<()> {
                Ok(())
            }

            pub fn reportHeldSlot(&mut self, _gpa: Gpa, _slot: u8) -> Result<()> {
                Ok(())
            }

            pub fn reportPosition(&mut self, _gpa: Gpa, _player: &game::Player) -> Result<()> {
                Ok(())
            }

            pub fn reportUseInAir(&mut self, _gpa: Gpa, _held: Option<net::packet::Stack>) -> Result<()> {
                Ok(())
            }

            pub fn reportPlace(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _face: u8,
                _held: Option<net::packet::Stack>,
            ) -> Result<()> {
                Ok(())
            }

            pub fn aimAtMinecart(&mut self, _id: game::EntityId) {}

            pub fn takeChat(&mut self, _gpa: Gpa) -> Result<Vec<ChatLine>> {
                Ok(Vec::new())
            }

            pub fn takeAwards(&mut self, _gpa: Gpa) -> Result<Vec<Awarded>> {
                Ok(Vec::new())
            }

            pub fn takeDimensionChange(&mut self) -> Option<world::Dimension> {
                None
            }

            pub fn tickBodies(&mut self, _gpa: Gpa, _level: &mut game::Level) -> Result<()> {
                Ok(())
            }

            pub fn isClosed(&self) -> bool {
                self.closed
            }

            pub fn pump(&mut self, _level: &mut game::Level) {}
        }
    }

    /// PORT-STUB: `Link` (`src/client/Link.zig`, or `WebLink.zig` on wasm).
    pub mod link {
        use super::*;
        use crate::app::shim::*;

        pub struct Link {
            pub connection: remote::Connection,
            open: bool,
            reason: Option<String>,
        }

        impl Link {
            pub fn connect(
                _gpa: Gpa,
                _io: Io,
                _host: &str,
                _port: u16,
                _username: &str,
            ) -> Result<Box<Link>> {
                Ok(Box::new(Link {
                    connection: remote::Connection::new(),
                    open: true,
                    reason: None,
                }))
            }

            pub fn pump(&mut self, level: &mut game::Level) -> Result<()> {
                self.connection.pump(level);
                Ok(())
            }

            pub fn flush(&mut self) -> Result<()> {
                Ok(())
            }

            pub fn isOpen(&self) -> bool {
                self.open
            }

            pub fn disconnectReason(&self) -> Option<&str> {
                self.reason.as_deref()
            }

            pub fn deinit(self: Box<Self>) {}
        }
    }

    /// PORT-STUB: `core` (only the pieces app.zig uses; `Timer` is real).
    pub mod core {
        pub use rosebed_core::core::timer::Timer;

        pub mod process {
            #[derive(Clone, Copy, Default)]
            pub struct Memory {
                pub used: u64,
                pub allocated: u64,
                pub max: u64,
            }

            pub fn sample() -> Memory {
                Memory::default()
            }
        }
    }

    /// PORT-STUB: `world` (blocks, chunks, the world, items, saves, maps,
    /// containers, generators...).
    pub mod world {
        use super::*;
        use crate::app::shim::*;

        pub use rosebed_core::world::block_pos::BlockPos;
        pub use rosebed_core::world::java_random::JavaRandom;
        pub use rosebed_core::world::weather::Weather;

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Side {
            down,
            up,
            north,
            south,
            west,
            east,
        }

        impl Side {
            pub fn backingInt(self) -> u8 {
                match self {
                    Side::down => 0,
                    Side::up => 1,
                    Side::north => 2,
                    Side::south => 3,
                    Side::west => 4,
                    Side::east => 5,
                }
            }
        }

        /// Stack of an item/block id, a count and metadata.
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub struct Stack {
            pub id: StackId,
            pub count: u8,
            pub meta: u8,
        }

        impl Default for Stack {
            fn default() -> Stack {
                Stack {
                    id: StackId::default(),
                    count: 0,
                    meta: 0,
                }
            }
        }

        impl Stack {
            pub fn new(id: StackId, count: u8) -> Stack {
                Stack {
                    id,
                    count,
                    meta: 0,
                }
            }

            pub fn withMeta(id: StackId, count: u8, meta: u8) -> Stack {
                Stack { id, count, meta }
            }

            pub fn displayName(&self) -> &'static str {
                self.id.tagName()
            }

            pub fn blockMeta(&self) -> u8 {
                self.meta
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum StackId {
            Block(block::Block),
            Item(Item),
        }

        impl Default for StackId {
            fn default() -> StackId {
                StackId::Item(Item(0))
            }
        }

        impl StackId {
            pub fn eql(self, other: StackId) -> bool {
                self == other
            }

            pub fn numeric(self) -> i32 {
                match self {
                    StackId::Block(id) => id.0 as i32,
                    StackId::Item(id) => 256 + id.0 as i32,
                }
            }

            pub fn tagName(self) -> &'static str {
                match self {
                    StackId::Block(id) => id.name(),
                    StackId::Item(id) => id.name(),
                }
            }
        }

        /// Item ids.
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct Item(pub u8);

        impl Item {
            pub const FLINT_AND_STEEL: Item = Item(1);
            pub const COAL: Item = Item(2);
            pub const DYE: Item = Item(3);
            pub const BOAT: Item = Item(4);
            pub const BED: Item = Item(5);
            pub const MAP: Item = Item(6);
            pub const SIGN: Item = Item(7);
            pub const SEEDS: Item = Item(8);
            pub const FISHING_ROD: Item = Item(9);
            pub const PAINTING: Item = Item(10);
            pub const BUCKET: Item = Item(11);
            pub const FISH: Item = Item(12);

            pub fn name(self) -> &'static str {
                match self {
                    Item::FLINT_AND_STEEL => "flint_and_steel",
                    Item::COAL => "coal",
                    Item::DYE => "dye",
                    Item::BOAT => "boat",
                    Item::BED => "bed",
                    Item::MAP => "map",
                    Item::SIGN => "sign",
                    Item::SEEDS => "seeds",
                    Item::FISHING_ROD => "fishing_rod",
                    Item::PAINTING => "painting",
                    Item::BUCKET => "bucket",
                    _ => "item",
                }
            }

            pub fn damageVsEntity(self) -> i32 {
                match self {
                    Item::FLINT_AND_STEEL => 4,
                    _ => 1,
                }
            }

            /// PORT-STUB: bucket fills are part of the unported interact code.
            pub fn bucketFill(self) -> Option<u8> {
                None
            }

            pub fn tool(self) -> Option<Tool> {
                None
            }

            pub fn recordName(self) -> Option<&'static str> {
                None
            }

            pub fn minecartKind(self) -> Option<game::MinecartKind> {
                None
            }

            pub fn placedBlock(self) -> Option<block::Block> {
                None
            }

            pub fn def(self) -> ItemDef {
                ItemDef::default()
            }

            pub fn armor(self) -> Option<Armor> {
                None
            }

            pub fn eql(self, other: Item) -> bool {
                self == other
            }

            pub fn backingInt(self) -> u16 {
                self.0 as u16
            }
        }

        #[derive(Default)]
        pub struct ItemDef {
            pub on_use: Option<fn(&mut World, BlockPos, Side, Item, u8) -> Result<bool>>,
        }

        pub struct Tool {
            pub kind: ToolKind,
        }

        #[derive(PartialEq, Eq)]
        pub enum ToolKind {
            pickaxe,
            axe,
            shovel,
            hoe,
            sword,
        }

        pub struct Armor {
            pub slot: item::ArmorSlot,
            pub material: u8,
        }

        pub mod item {
            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum ArmorSlot {
                helmet,
                chestplate,
                leggings,
                boots,
            }

            impl ArmorSlot {
                pub fn fromBackingInt(value: u8) -> ArmorSlot {
                    match value {
                        1 => ArmorSlot::chestplate,
                        2 => ArmorSlot::leggings,
                        3 => ArmorSlot::boots,
                        _ => ArmorSlot::helmet,
                    }
                }

                pub fn backingInt(self) -> u8 {
                    match self {
                        ArmorSlot::helmet => 0,
                        ArmorSlot::chestplate => 1,
                        ArmorSlot::leggings => 2,
                        ArmorSlot::boots => 3,
                    }
                }
            }

            pub const dye_meta_bone: u8 = 15;
        }

        pub mod block {
            use super::*;
            use crate::app::shim::*;

            pub use super::Side;
            pub type Stack = super::Stack;
            pub type Bounds = rosebed_core::math::Aabb;

            /// Block ids. A newtype keeps the shim small while still allowing
            /// `match` on the constants like the Zig enum.
            #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
            pub struct Block(pub u8);

            impl Block {
                pub const AIR: Block = Block(0);
                pub const GRASS: Block = Block(2);
                pub const SAND: Block = Block(12);
                pub const FLOWING_WATER: Block = Block(8);
                pub const STATIONARY_WATER: Block = Block(9);
                pub const FLOWING_LAVA: Block = Block(10);
                pub const STATIONARY_LAVA: Block = Block(11);
                pub const DISPENSER: Block = Block(23);
                pub const NOTE_BLOCK: Block = Block(25);
                pub const BED: Block = Block(26);
                pub const CHEST: Block = Block(54);
                pub const FURNACE: Block = Block(61);
                pub const BURNING_FURNACE: Block = Block(62);
                pub const WORKBENCH: Block = Block(58);
                pub const TNT: Block = Block(46);
                pub const DOOR_WOOD: Block = Block(64);
                pub const DOOR_IRON: Block = Block(71);
                pub const TRAPDOOR: Block = Block(96);
                pub const CAKE: Block = Block(92);
                pub const LEVER: Block = Block(69);
                pub const BUTTON: Block = Block(77);
                pub const ORE_REDSTONE: Block = Block(73);
                pub const ORE_REDSTONE_GLOWING: Block = Block(74);
                pub const JUKEBOX: Block = Block(84);
                pub const SIGN_POST: Block = Block(63);
                pub const WALL_SIGN: Block = Block(68);
                pub const REPEATER_OFF: Block = Block(93);
                pub const REPEATER_ON: Block = Block(94);
                pub const PORTAL: Block = Block(90);
                pub const FIRE: Block = Block(51);
                pub const TORCH: Block = Block(50);
                pub const REDSTONE_WIRE: Block = Block(55);
                pub const TORCH_REDSTONE_ON: Block = Block(76);
                pub const PUMPKIN: Block = Block(86);
                pub const JACK_O_LANTERN: Block = Block(91);

                pub fn fromId(id: u8) -> Block {
                    Block(id)
                }

                pub fn id(self) -> u8 {
                    self.0
                }

                pub fn name(self) -> &'static str {
                    match self {
                        Block::AIR => "air",
                        Block::GRASS => "grass",
                        Block::SAND => "sand",
                        Block::FLOWING_WATER => "flowing_water",
                        Block::STATIONARY_WATER => "stationary_water",
                        Block::FLOWING_LAVA => "flowing_lava",
                        Block::STATIONARY_LAVA => "stationary_lava",
                        Block::DISPENSER => "dispenser",
                        Block::NOTE_BLOCK => "note_block",
                        Block::BED => "bed",
                        Block::CHEST => "chest",
                        Block::FURNACE => "furnace",
                        Block::BURNING_FURNACE => "burning_furnace",
                        Block::WORKBENCH => "workbench",
                        Block::TNT => "tnt",
                        Block::DOOR_WOOD => "door_wood",
                        Block::DOOR_IRON => "door_iron",
                        Block::TRAPDOOR => "trapdoor",
                        Block::CAKE => "cake",
                        Block::LEVER => "lever",
                        Block::BUTTON => "button",
                        Block::ORE_REDSTONE => "ore_redstone",
                        Block::ORE_REDSTONE_GLOWING => "ore_redstone_glowing",
                        Block::JUKEBOX => "jukebox",
                        Block::SIGN_POST => "sign_post",
                        Block::WALL_SIGN => "wall_sign",
                        Block::REPEATER_OFF => "repeater_off",
                        Block::REPEATER_ON => "repeater_on",
                        Block::PORTAL => "portal",
                        Block::FIRE => "fire",
                        Block::TORCH => "torch",
                        Block::REDSTONE_WIRE => "redstone_wire",
                        Block::TORCH_REDSTONE_ON => "torch_redstone_on",
                        Block::PUMPKIN => "pumpkin",
                        Block::JACK_O_LANTERN => "jack_o_lantern",
                        _ => "block",
                    }
                }

                pub fn strength(self, held: Option<Stack>, dig_speed: f32) -> f32 {
                    if self == Block::AIR {
                        return 0.0;
                    }
                    let _ = (held, dig_speed);
                    0.5
                }

                pub fn stepSound(self) -> StepSound {
                    StepSound::default()
                }

                pub fn selectionBounds(self, _meta: u8) -> Bounds {
                    Bounds::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0)
                }

                pub fn particleTile(self, _meta: u8) -> u32 {
                    self.0 as u32
                }

                pub fn harvestableWith(self, _held: Option<Stack>) -> bool {
                    true
                }

                pub fn harvestDrop(
                    self,
                    meta: u8,
                    _held: Option<Stack>,
                    _rand: &mut JavaRandom,
                ) -> Option<Stack> {
                    Some(Stack::withMeta(StackId::Block(self), 1, meta))
                }

                pub fn bonusDrops<'a>(
                    self,
                    _meta: u8,
                    _rand: &'a mut JavaRandom,
                    _extra: &'a mut [Stack; 3],
                ) -> &'a [Stack] {
                    &[]
                }

                pub fn def(self) -> BlockDef {
                    BlockDef::default()
                }

                pub fn isReplaceable(self) -> bool {
                    matches!(self, Block::AIR | Block::FLOWING_WATER | Block::STATIONARY_WATER)
                }

                pub fn isStairs(self) -> bool {
                    false
                }

                pub fn isSign(self) -> bool {
                    matches!(self, Block::SIGN_POST | Block::WALL_SIGN)
                }

                pub fn material(self) -> Material {
                    Material
                }
            }

            #[derive(Default)]
            pub struct BlockDef {
                pub on_activated:
                    Option<fn(&mut World, BlockPos, Block) -> Result<bool>>,
            }

            #[derive(Clone, Copy)]
            pub struct Material;

            impl Material {
                pub fn isSolid(self) -> bool {
                    true
                }
            }

            #[derive(Clone, Copy, Default)]
            pub struct StepSound;

            impl StepSound {
                pub fn walk(self) -> assets::Sound {
                    assets::sounds::random::click
                }
                pub fn destroy(self) -> assets::Sound {
                    assets::sounds::random::click
                }
                pub fn volume(self) -> f32 {
                    1.0
                }
                pub fn pitch(self) -> f32 {
                    1.0
                }
            }

            pub fn signPostFacingFromYaw(_yaw: f32) -> u8 {
                0
            }
            pub fn furnaceFacingFromYaw(_yaw: f32) -> u8 {
                0
            }
            pub fn dispenserFacingFromYaw(_yaw: f32) -> u8 {
                0
            }
            pub fn stairsFacingFromYaw(_yaw: f32) -> u8 {
                0
            }
            pub fn pumpkinFacingFromYaw(_yaw: f32) -> u8 {
                0
            }
            pub fn bedIsOccupied(meta: u8) -> bool {
                meta & 0x8 != 0
            }
        }

        pub use block::Block;

        pub mod chunk {
            pub const width: i32 = 16;
            pub const height: i32 = 128;

            #[derive(Default)]
            pub struct Chunk;

            impl Chunk {
                pub fn getTemperature(&self, _lx: u32, _lz: u32) -> f32 {
                    0.5
                }
                pub fn getHumidity(&self, _lx: u32, _lz: u32) -> f32 {
                    0.5
                }
            }
        }

        pub use chunk::Chunk;

        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        pub enum Dimension {
            #[default]
            overworld,
            nether,
        }

        impl Dimension {
            pub const nether_handle: Dimension = Dimension::nether;

            pub fn coordinateScale(self) -> f64 {
                match self {
                    Dimension::overworld => 1.0,
                    Dimension::nether => 8.0,
                }
            }

            pub fn hasSky(self) -> bool {
                self == Dimension::overworld
            }

            pub fn ambientLight(self) -> f32 {
                match self {
                    Dimension::overworld => 0.05,
                    Dimension::nether => 0.1,
                }
            }

            pub fn fogColor(self) -> [f32; 3] {
                match self {
                    Dimension::overworld => [0.7529412, 0.84705883, 1.0],
                    Dimension::nether => [0.2, 0.03, 0.03],
                }
            }

            pub fn other(self) -> Dimension {
                match self {
                    Dimension::overworld => Dimension::nether,
                    Dimension::nether => Dimension::overworld,
                }
            }

            pub fn regionPath(self) -> &'static str {
                match self {
                    Dimension::overworld => "region",
                    Dimension::nether => "DIM-1/region",
                }
            }
        }

        /// Mirror of `world.Dimension.nether.coordinateScale()`.
        pub struct NetherHandle;

        impl NetherHandle {
            pub fn coordinateScale(self) -> f64 {
                Dimension::nether.coordinateScale()
            }
        }

        pub struct Generator {
            seed: i64,
            dimension: Dimension,
        }

        impl Default for Generator {
            fn default() -> Generator {
                Generator { seed: 0, dimension: Dimension::overworld }
            }
        }

        impl Generator {
            pub fn init(_gpa: Gpa, which: Dimension, seed: i64) -> Result<Generator> {
                Ok(Generator {
                    seed,
                    dimension: which,
                })
            }

            pub fn deinit(self: Generator, _gpa: Gpa) {}

            pub fn dimension(&self) -> Dimension {
                self.dimension
            }

            pub fn worldSeed(self: &Generator) -> i64 {
                self.seed
            }

            pub fn temperatureAt(self: &Generator, _x: i32, _z: i32) -> f64 {
                0.5
            }
        }

        pub mod light {
            use super::*;
            use crate::app::shim::*;

            pub fn brightnessAt(_world: &World, _pos: BlockPos, _layer: u8) -> f32 {
                1.0
            }

            pub fn brightnessTable(_ambient: f32) -> Vec<f32> {
                vec![1.0; 16]
            }
        }

        pub mod RegionFile {
            use super::*;
            use crate::app::shim::*;

            /// Signature adapter over the ported `unix_milliseconds()`.
            pub fn unixMilliseconds(_io: Io) -> i64 {
                rosebed_core::world::region_file::RegionFile::unix_milliseconds()
            }
        }

        pub mod save {
            use super::*;
            use crate::app::shim::*;

            pub const max_name_len: usize = 32;

            #[derive(Clone, Default)]
            pub struct InventoryEntry {
                pub slot: u8,
                pub stack: Option<Stack>,
            }

            #[derive(Clone)]
            pub struct PlayerState {
                pub pos: Vec3,
                pub motion: Vec3,
                pub yaw: f32,
                pub pitch: f32,
                pub dimension: Dimension,
                pub fall_distance: f32,
                pub fire: i32,
                pub air: i32,
                pub on_ground: bool,
                pub health: i32,
                pub hurt_time: i32,
                pub death_time: i32,
                pub spawn: Option<[i32; 3]>,
                pub sleeping: bool,
                pub sleep_timer: i32,
                pub inventory: Vec<InventoryEntry>,
            }

            #[derive(Clone)]
            pub struct LevelInfo {
                pub seed: i64,
                pub spawn: [i32; 3],
                pub time: i64,
                pub raining: bool,
                pub rain_time: i32,
                pub thundering: bool,
                pub thunder_time: i32,
                pub last_played: i64,
                pub size_on_disk: u64,
                pub name: String,
                pub player: Option<PlayerState>,
            }

            impl LevelInfo {
                pub fn deinit(&mut self, _gpa: Gpa) {}
            }

            #[derive(Clone)]
            pub struct Summary {
                pub folder: String,
                pub name: String,
            }

            pub struct Save {
                folder: String,
            }

            impl Save {
                pub fn diskSize(&self, _io: Io) -> u64 {
                    0
                }

                pub fn writeLevel(&mut self, _gpa: Gpa, _io: Io, _info: &LevelInfo) -> Result<()> {
                    Ok(())
                }

                pub fn readLevel(&mut self, _gpa: Gpa, _io: Io) -> Result<LevelInfo> {
                    Err(Error::NotFound)
                }

                pub fn useDimension(&mut self, _gpa: Gpa, _io: Io, _dimension: Dimension) -> Result<()> {
                    Ok(())
                }

                pub fn close(self: &mut Save, _gpa: Gpa, _io: Io) {}
            }

            pub fn openSavesDir(_io: Io, _base: Dir) -> Result<Dir> {
                Ok(Dir)
            }

            pub fn open(_io: Io, _saves_dir: Dir, folder: &str) -> Result<Save> {
                Ok(Save {
                    folder: folder.to_owned(),
                })
            }

            pub fn list(_gpa: Gpa, _io: Io, _saves_dir: Dir) -> Result<Vec<Summary>> {
                Ok(Vec::new())
            }

            pub fn freeList(_gpa: Gpa, _summaries: Vec<Summary>) {}

            pub fn deleteWorld(_io: Io, _saves_dir: Dir, _folder: &str) -> Result<()> {
                Ok(())
            }

            pub fn sanitizeFolderName<'a>(buffer: &'a mut [u8], name: &[u8]) -> &'a [u8] {
                let mut len = 0;
                for &c in name {
                    if len == buffer.len() {
                        break;
                    }
                    let keep = c.is_ascii_alphanumeric() || matches!(c, b' ' | b'-' | b'_');
                    buffer[len] = if keep { c } else { b'_' };
                    len += 1;
                }
                &buffer[..len]
            }

            pub fn unusedFolderName(_gpa: Gpa, _io: Io, _saves_dir: Dir, name: &[u8]) -> Result<Vec<u8>> {
                let mut buffer = [0u8; max_name_len];
                Ok(sanitizeFolderName(&mut buffer, name).to_vec())
            }
        }

        pub mod map {
            use super::*;
            use crate::app::shim::*;

            pub const default_scale: u8 = 3;

            pub struct ViewerState {
                pub id: game::EntityId,
                pub x: f64,
                pub z: f64,
                pub dimension: Dimension,
                pub alive: bool,
                pub holding: bool,
            }

            #[derive(Clone, Copy)]
            pub struct Marker;

            pub struct MapData {
                pub id: i16,
                pub center_x: i32,
                pub center_z: i32,
                pub scale: u8,
                pub dimension: Dimension,
                pub colors: [u8; 16384],
                pub markers: Vec<Marker>,
                dirty: bool,
            }

            impl MapData {
                pub fn new(id: i16) -> MapData {
                    MapData {
                        id,
                        center_x: 0,
                        center_z: 0,
                        scale: default_scale,
                        dimension: Dimension::overworld,
                        colors: [0; 16384],
                        markers: Vec::new(),
                        dirty: false,
                    }
                }

                pub fn markDirty(&mut self) {
                    self.dirty = true;
                }

                pub fn updateMarkers(
                    &mut self,
                    _gpa: Gpa,
                    _yaw: f32,
                    _viewers: &[ViewerState],
                ) -> Result<()> {
                    Ok(())
                }

                pub fn updateColors(&mut self, _dim: Dimension, _x: f64, _z: f64) {}
            }
        }

        pub mod furnace {
            use super::*;
            use crate::app::shim::*;

            pub const slot_count: usize = 3;

            #[derive(Default, Clone)]
            pub struct Furnace {
                pub input: Option<Stack>,
                pub fuel: Option<Stack>,
                pub output: Option<Stack>,
            }

            impl Furnace {
                pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
                    match index {
                        0 => &mut self.input,
                        1 => &mut self.fuel,
                        _ => &mut self.output,
                    }
                }
            }
        }

        pub mod dispenser {
            use super::*;
            use crate::app::shim::*;

            pub const slot_count: usize = 9;

            #[derive(Clone)]
            pub struct Dispenser {
                pub items: Vec<Option<Stack>>,
            }

            impl Default for Dispenser {
                fn default() -> Dispenser {
                    Dispenser {
                        items: vec![None; slot_count],
                    }
                }
            }

            impl Dispenser {
                pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
                    &mut self.items[index]
                }
            }
        }

        pub mod chest {
            use super::*;
            use crate::app::shim::*;

            pub const rows: u8 = 3;

            #[derive(Default, Clone)]
            pub struct Chest {
                pub items: Vec<Option<Stack>>,
            }

            impl Chest {
                pub fn new() -> Chest {
                    Chest {
                        items: vec![None; 27],
                    }
                }
            }
        }

        pub mod sign {
            use super::*;
            use crate::app::shim::*;

            pub const line_count: usize = 4;

            #[derive(Clone, Default)]
            pub struct Sign {
                pub lines: [[u8; 15]; line_count],
                pub lengths: [usize; line_count],
            }

            impl Sign {
                pub fn text(&self, line: usize) -> &[u8] {
                    &self.lines[line][..self.lengths[line]]
                }

                pub fn append(&mut self, line: usize, c: u8) {
                    let len = self.lengths[line];
                    if len < self.lines[line].len() {
                        self.lines[line][len] = c;
                        self.lengths[line] += 1;
                    }
                }

                pub fn backspace(&mut self, line: usize) {
                    if self.lengths[line] > 0 {
                        self.lengths[line] -= 1;
                    }
                }
            }
        }

        pub mod note {
            use super::*;

            #[derive(Clone, Copy)]
            pub enum Instrument {
                harp,
                bass,
                snare,
            }

            pub fn onPunched(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn onActivated(_world: &mut World, _pos: BlockPos, _id: Block) -> Result<bool> {
                Ok(false)
            }
        }

        pub mod tnt {
            use super::*;
            use crate::app::shim::*;

            pub fn markLit(_world: &mut World, _pos: BlockPos) {}

            pub fn isLit(meta: u8) -> bool {
                meta & 0x1 != 0
            }

            pub fn primeByPlayer(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }
        }

        pub mod block_update {
            use super::*;
            use crate::app::shim::*;

            pub struct Target {
                pub pos: BlockPos,
                pub face: Side,
            }

            pub fn toggleDoor(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn toggleTrapdoor(_world: &mut World, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn placementTarget(_world: &World, pos: BlockPos, face: Side) -> Target {
                let offset = match face {
                    Side::down => BlockPos::new(0, -1, 0),
                    Side::up => BlockPos::new(0, 1, 0),
                    Side::north => BlockPos::new(0, 0, -1),
                    Side::south => BlockPos::new(0, 0, 1),
                    Side::west => BlockPos::new(-1, 0, 0),
                    Side::east => BlockPos::new(1, 0, 0),
                };
                Target {
                    pos: pos.offset(offset.x, offset.y, offset.z),
                    face,
                }
            }

            pub fn canPlaceOnSide(_world: &World, _pos: BlockPos, _id: Block, _face: Side) -> bool {
                true
            }

            pub fn placementMetadata(
                _world: &World,
                _pos: BlockPos,
                _id: Block,
                _face: Side,
                block_meta: u8,
            ) -> u8 {
                block_meta
            }

            pub fn mergeSlabBelow(_world: &mut World, _pos: BlockPos) -> Result<bool> {
                Ok(false)
            }

            pub struct Pillow {
                pub at: [i32; 3],
                pub metadata: u8,
            }

            pub fn bedPillowAt(_world: &mut World, pos: BlockPos) -> Option<Pillow> {
                Some(Pillow {
                    at: [pos.x, pos.y, pos.z],
                    metadata: 0,
                })
            }

            pub fn bedRespawnSpot(_world: &mut World, _pos: BlockPos, _yaw: f32) -> Option<[i32; 3]> {
                None
            }

            pub fn setBedOccupied(_world: &mut World, _pos: BlockPos, _occupied: bool) -> Result<()> {
                Ok(())
            }
        }

        pub mod redstone {
            use super::*;
            use crate::app::shim::*;

            pub fn activate(_world: &mut World, _pos: BlockPos) -> Result<bool> {
                Ok(false)
            }

            pub fn onBlockPlaced(
                _world: &mut World,
                _pos: BlockPos,
                _id: Block,
                _player: Vec3,
                _yaw: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod portal {
            use super::*;
            use crate::app::shim::*;

            pub fn placeInto(_world: &mut World, from: Vec3) -> Result<Vec3> {
                Ok(from)
            }

            pub fn spansX(_world: &World, _pos: BlockPos) -> bool {
                false
            }
        }

        /// A block pushed by a piston.
        pub struct Piston;

        #[derive(Clone, Copy, PartialEq, Eq, Hash)]
        pub struct ChunkCoord {
            pub x: i32,
            pub z: i32,
        }

        /// PORT-STUB: the block access hooks. The context pointer of the Zig
        /// version cannot be stored inside `AppState` in safe Rust, so the
        /// hooks are inert markers and the ported callback functions are plain
        /// functions over `&mut AppState`.
        #[derive(Clone, Copy, Default)]
        pub struct Access;

        #[derive(Clone, Copy)]
        pub enum AuxSfx {
            dispenser_dispense = 1000,
            dispenser_fail = 1001,
            dispenser_launch = 1002,
            door_toggle = 1003,
            fizz = 1004,
            record_play = 1005,
            dispenser_smoke = 2000,
            block_break = 2001,
        }

        #[derive(Clone, Copy, Default)]
        pub struct AuxSfxSink;

        #[derive(Clone, Copy, Default)]
        pub struct NoteSink;

        #[derive(Clone, Copy, Default)]
        pub struct SoundSink;

        #[derive(Default)]
        pub struct Persistence {
            pub io: Io,
        }

        pub struct World {
            pub rand: JavaRandom,
            pub time: i64,
            pub weather: Weather,
            pub difficulty: game::Difficulty,
            pub has_sky: bool,
            pub brightness: Vec<f32>,
            pub persistence: Option<Persistence>,
            pub access: Option<Access>,
            pub sound_sink: Option<SoundSink>,
            pub note_sink: Option<NoteSink>,
            pub aux_sfx_sink: Option<AuxSfxSink>,
            pub remote: bool,
            pub pistons: std::collections::HashMap<BlockPos, Piston>,
            pub signs: std::collections::HashMap<BlockPos, sign::Sign>,
            pub chunks: std::collections::HashMap<ChunkCoord, Chunk>,
            blocks: std::collections::HashMap<BlockPos, (Block, u8)>,
            furnaces: std::collections::HashMap<BlockPos, furnace::Furnace>,
            dispensers: std::collections::HashMap<BlockPos, dispenser::Dispenser>,
            chests: std::collections::HashMap<BlockPos, chest::Chest>,
            maps: std::collections::HashMap<i16, map::MapData>,
            next_map_id: i16,
            time_ticks: i64,
            decorate_calls: usize,
        }

        impl Default for World {
            fn default() -> World {
                World {
                    rand: JavaRandom::new(0),
                    time: 0,
                    weather: Weather::default(),
                    difficulty: game::Difficulty::normal,
                    has_sky: true,
                    brightness: Vec::new(),
                    persistence: None,
                    access: None,
                    sound_sink: None,
                    note_sink: None,
                    aux_sfx_sink: None,
                    remote: false,
                    pistons: std::collections::HashMap::new(),
                    signs: std::collections::HashMap::new(),
                    chunks: std::collections::HashMap::new(),
                    blocks: std::collections::HashMap::new(),
                    furnaces: std::collections::HashMap::new(),
                    dispensers: std::collections::HashMap::new(),
                    chests: std::collections::HashMap::new(),
                    maps: std::collections::HashMap::new(),
                    next_map_id: 0,
                    time_ticks: 0,
                    decorate_calls: 0,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum DecorateStep {
            generated,
            decorated,
        }

        impl World {
            pub fn init(_gpa: Gpa) -> World {
                World::default()
            }

            pub fn isDecorated(&self, _chunk_x: i32, _chunk_z: i32) -> bool {
                true
            }

            pub fn stepDecorate(
                &mut self,
                _generator: &mut Generator,
                _chunk_x: i32,
                _chunk_z: i32,
            ) -> Result<DecorateStep> {
                self.decorate_calls += 1;
                Ok(DecorateStep::decorated)
            }

            pub fn ensureDecorated(
                &mut self,
                _generator: &mut Generator,
                _chunk_x: i32,
                _chunk_z: i32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn getBlock(&self, pos: BlockPos) -> Block {
                // PORT-STUB: unset terrain is a flat sand world so the ported
                // spawn search terminates; generated worlds come from the real
                // generator once it is ported.
                self.blocks
                    .get(&pos)
                    .map(|(id, _)| *id)
                    .unwrap_or(if pos.y < 64 { Block::SAND } else { Block::AIR })
            }

            pub fn getBlockMetadata(&self, pos: BlockPos) -> u8 {
                self.blocks.get(&pos).map(|(_, meta)| *meta).unwrap_or(0)
            }

            pub fn setBlockWithNotify(&mut self, pos: BlockPos, id: Block) -> Result<()> {
                self.blocks.insert(pos, (id, 0));
                Ok(())
            }

            pub fn setBlockAndMetadataWithNotify(
                &mut self,
                pos: BlockPos,
                id: Block,
                meta: u8,
            ) -> Result<()> {
                self.blocks.insert(pos, (id, meta));
                Ok(())
            }

            pub fn setBlockMetadataWithNotify(&mut self, pos: BlockPos, meta: u8) -> Result<()> {
                let id = self.getBlock(pos);
                self.blocks.insert(pos, (id, meta));
                Ok(())
            }

            pub fn getChunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
                self.chunks.get(&ChunkCoord { x: chunk_x, z: chunk_z })
            }

            pub fn playSoundEffect(
                &mut self,
                _at: Vec3,
                _sound: assets::Sound,
                _volume: f32,
                _pitch: f32,
            ) {
            }

            pub fn playFizzAt(&mut self, _pos: BlockPos) {}

            pub fn playAuxSfx(&mut self, _effect: AuxSfx, _pos: BlockPos, _data: i32) {}

            pub fn onBlockHit(&mut self, _pos: BlockPos, _face: Side) {}

            pub fn removeSign(&mut self, pos: BlockPos) -> Option<sign::Sign> {
                self.signs.remove(&pos)
            }

            pub fn removeNote(&mut self, _pos: BlockPos) -> Option<Block> {
                None
            }

            pub fn removeFurnace(&mut self, pos: BlockPos) -> Option<furnace::Furnace> {
                self.furnaces.remove(&pos)
            }

            pub fn removeDispenser(&mut self, pos: BlockPos) -> Option<dispenser::Dispenser> {
                self.dispensers.remove(&pos)
            }

            pub fn removeJukebox(&mut self, _pos: BlockPos) -> Option<Jukebox> {
                None
            }

            pub fn addFurnace(&mut self, pos: BlockPos) -> Result<&mut furnace::Furnace> {
                Ok(self.furnaces.entry(pos).or_default())
            }

            pub fn addDispenser(&mut self, pos: BlockPos) -> Result<&mut dispenser::Dispenser> {
                Ok(self.dispensers.entry(pos).or_default())
            }

            pub fn addChest(&mut self, pos: BlockPos) -> Result<&mut chest::Chest> {
                Ok(self.chests.entry(pos).or_insert_with(chest::Chest::new))
            }

            pub fn addSign(&mut self, pos: BlockPos) -> Result<&mut sign::Sign> {
                Ok(self.signs.entry(pos).or_default())
            }

            pub fn chestIsBlocked(&self, _pos: BlockPos) -> bool {
                false
            }

            pub fn chestPairAt(&self, pos: BlockPos) -> ChestPair {
                ChestPair {
                    upper: pos,
                    lower: None,
                }
            }

            pub fn chestAt(&mut self, pos: BlockPos) -> Option<&mut chest::Chest> {
                self.chests.get_mut(&pos)
            }

            pub fn dispenserAt(&mut self, pos: BlockPos) -> Option<&mut dispenser::Dispenser> {
                self.dispensers.get_mut(&pos)
            }

            pub fn furnaceAt(&mut self, pos: BlockPos) -> Option<&mut furnace::Furnace> {
                self.furnaces.get_mut(&pos)
            }

            pub fn signAt(&mut self, pos: BlockPos) -> Option<&mut sign::Sign> {
                self.signs.get_mut(&pos)
            }

            pub fn canPlaceChestAt(&self, _pos: BlockPos) -> bool {
                true
            }

            pub fn saveDirtyMaps(&mut self) -> Result<()> {
                Ok(())
            }

            pub fn saveLoadedChunks(&mut self) -> Result<()> {
                Ok(())
            }

            pub fn beginSaveRound(&mut self) -> Result<()> {
                Ok(())
            }

            pub fn saveQueuedChunks(&mut self, _limit: usize) -> Result<usize> {
                Ok(0)
            }

            pub fn mapData(&mut self, id: i16) -> Result<&mut map::MapData> {
                Ok(self.maps.entry(id).or_insert_with(|| map::MapData::new(id)))
            }

            pub fn nextMapId(&mut self) -> Result<i16> {
                self.next_map_id += 1;
                Ok(self.next_map_id)
            }

            pub fn setTime(&mut self, time: i64) {
                self.time = time;
            }

            pub fn celestialAngle(&self, partial: f32) -> f64 {
                let _ = partial;
                let day = self.time.rem_euclid(24000) as f64 + 0.5;
                (day / 24000.0 - 0.25) * 2.0 * std::f64::consts::PI
            }

            pub fn findTopSolidBlock(&self, _x: i32, _z: i32) -> i32 {
                64
            }

            pub fn biomeAt(&self, _x: i32, _z: i32) -> Biome {
                Biome
            }

            pub fn tick(&mut self) {
                self.time_ticks += 1;
            }
        }

        pub struct ChestPair {
            pub upper: BlockPos,
            pub lower: Option<BlockPos>,
        }

        pub struct Jukebox {
            pub record: Option<Item>,
        }

        #[derive(Clone, Copy)]
        pub struct Biome;

        impl Biome {
            pub fn canSpawnLightningBolt(self) -> bool {
                true
            }
        }
    }

    /// PORT-STUB: `game` (the client-side game state and its helpers).
    pub mod game {
        use super::*;
        use crate::app::shim::*;

        pub type EntityId = u64;

        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        pub enum Difficulty {
            peaceful,
            easy,
            #[default]
            normal,
            hard,
        }

        impl Difficulty {
            pub fn next(self) -> Difficulty {
                match self {
                    Difficulty::peaceful => Difficulty::easy,
                    Difficulty::easy => Difficulty::normal,
                    Difficulty::normal => Difficulty::hard,
                    Difficulty::hard => Difficulty::peaceful,
                }
            }
        }

        /// A growable list mirroring `std.ArrayList(T)`'s public shape.
        pub struct List<T> {
            pub items: Vec<T>,
        }

        impl<T> Default for List<T> {
            fn default() -> List<T> {
                List { items: Vec::new() }
            }
        }

        impl<T> List<T> {
            pub fn append(&mut self, _gpa: Gpa, value: T) -> Result<()> {
                self.items.push(value);
                Ok(())
            }

            pub fn len(&self) -> usize {
                self.items.len()
            }
        }

        #[derive(Clone, Copy)]
        pub struct Entity {
            pub id: EntityId,
            pub position: Vec3,
            pub motion: Vec3,
            pub prev_position: Vec3,
            pub on_ground: bool,
            pub in_water: bool,
            pub sneaking: bool,
            pub blocked_horizontally: bool,
            pub width: f64,
            pub height: f64,
        }

        impl Default for Entity {
            fn default() -> Entity {
                Entity {
                    id: 0,
                    position: Vec3::ZERO,
                    motion: Vec3::ZERO,
                    prev_position: Vec3::ZERO,
                    on_ground: false,
                    in_water: false,
                    sneaking: false,
                    blocked_horizontally: false,
                    width: 0.6,
                    height: 1.8,
                }
            }
        }

        impl Entity {
            pub const no_id: EntityId = u64::MAX;

            pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
                Entity {
                    position,
                    prev_position: position,
                    width,
                    height,
                    ..Entity::default()
                }
            }

            pub fn boundingBox(&self) -> rosebed_core::math::Aabb {
                rosebed_core::math::Aabb::new(
                    self.position.x - self.width / 2.0,
                    self.position.y,
                    self.position.z - self.width / 2.0,
                    self.position.x + self.width / 2.0,
                    self.position.y + self.height,
                    self.position.z + self.width / 2.0,
                )
            }

            pub fn renderPosition(&self, partial: f32) -> Vec3 {
                self.prev_position.lerp(self.position, partial as f64)
            }

            pub fn lightSamplePosition(&self) -> [i32; 3] {
                [
                    math_util::floor_double(self.position.x),
                    math_util::floor_double(self.position.y + 0.5),
                    math_util::floor_double(self.position.z),
                ]
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum PortalTick {
            none,
            trigger,
            travel,
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum SleepResult {
            ok,
            not_possible_now,
            other,
        }

        #[derive(Clone)]
        pub struct Player {
            pub base: Entity,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
            pub render_yaw: f32,
            pub prev_render_yaw: f32,
            pub inventory: Inventory,
            pub flying: bool,
            pub spawn_point: Option<[i32; 3]>,
            pub hurt_rand: JavaRandom,
            pub riding: EntityId,
            pub sleeping: bool,
            pub wake_pending: bool,
            pub bed: [i32; 3],
            pub fall_distance: f32,
            pub fire: i32,
            pub air: i32,
            pub health: i32,
            pub prev_health: i32,
            pub hurt_time: i32,
            pub death_time: i32,
            pub jumped: bool,
            pub damage_taken: i32,
            pub distance_fallen: f32,
            pub drowned: bool,
            pub minecart_start: Option<[i32; 3]>,
            pub sleep_timer: i32,
            pub earned: Vec<achievements::Id>,
        }

        impl Default for Player {
            fn default() -> Player {
                Player {
                    base: Entity::default(),
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                    render_yaw: 0.0,
                    prev_render_yaw: 0.0,
                    inventory: Inventory::default(),
                    flying: false,
                    spawn_point: None,
                    hurt_rand: JavaRandom::new(0),
                    riding: Entity::no_id,
                    sleeping: false,
                    wake_pending: false,
                    bed: [0; 3],
                    fall_distance: 0.0,
                    fire: 0,
                    air: 300,
                    health: 20,
                    prev_health: 20,
                    hurt_time: 0,
                    death_time: 0,
                    jumped: false,
                    damage_taken: 0,
                    distance_fallen: 0.0,
                    drowned: false,
                    minecart_start: None,
                    sleep_timer: 0,
                    earned: Vec::new(),
                }
            }
        }

        impl Player {
            pub const width: f64 = 0.6;
            pub const height: f64 = 1.8;
            pub const eye_height: f64 = 1.62;

            pub fn spawn(position: Vec3) -> Player {
                let mut player = Player::default();
                player.base.position = position;
                player.base.prev_position = position;
                player
            }

            pub fn kill(&mut self) {
                self.health = 0;
            }

            pub fn isMovementBlocked(&self) -> bool {
                self.sleeping
            }

            pub fn isDead(&self) -> bool {
                self.health <= 0
            }

            pub fn tickRidden(&mut self, _world: &mut World, _strafe: f32, _forward: f32) {}

            pub fn tick(
                &mut self,
                _world: &mut World,
                _strafe: f32,
                _forward: f32,
                _jumping: bool,
                _sneak: bool,
            ) {
            }

            pub fn tickSwing(&mut self) {}

            pub fn tickSleep(&mut self) {}

            pub fn tickSleepWake(&mut self, _world: &mut World) -> Result<bool> {
                Ok(false)
            }

            pub fn tickPortal(&mut self) -> PortalTick {
                PortalTick::none
            }

            pub fn eyePosition(&self) -> Vec3 {
                self.base
                    .position
                    .add(Vec3::new(0.0, Player::eye_height, 0.0))
            }

            pub fn respawn(&mut self, position: Vec3) {
                self.base.position = position;
                self.base.prev_position = position;
                self.base.motion = Vec3::ZERO;
                self.health = 20;
                self.death_time = 0;
                self.hurt_time = 0;
            }

            pub fn sleepInBedAt(
                &mut self,
                _world: &mut World,
                _dimension: Dimension,
                pos: BlockPos,
            ) -> SleepResult {
                self.sleeping = true;
                self.bed = [pos.x, pos.y, pos.z];
                SleepResult::ok
            }

            pub fn hurtMatrix(&self, _partial: f32) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn bobMatrix(&self, _partial: f32) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn cameraRotation(&self, _world: &World) -> Mat4 {
                Mat4::rotation_x(-self.pitch * std::f32::consts::PI / 180.0)
                    .mul(Mat4::rotation_y(-self.yaw * std::f32::consts::PI / 180.0))
            }

            pub fn viewRotation(&self) -> Mat4 {
                Mat4::rotation_x(self.pitch * std::f32::consts::PI / 180.0)
                    .mul(Mat4::rotation_y(self.yaw * std::f32::consts::PI / 180.0))
            }

            pub fn portalMatrix(&self, _partial: f32, _tick_count: u64) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn thirdPersonDistance(&self, _world: &World, _partial: f32) -> f64 {
                4.0
            }

            pub fn renderEyePosition(&self, partial: f32) -> Vec3 {
                let position = self.base.renderPosition(partial);
                Vec3::new(position.x, position.y + Player::eye_height, position.z)
            }

            pub fn sleepEyePosition(&self, partial: f32) -> Vec3 {
                self.renderEyePosition(partial)
            }

            pub fn moveDirection(&self, strafe: f32, forward: f32) -> [f32; 3] {
                let yaw = self.yaw * std::f32::consts::PI / 180.0;
                let sin = math_util::sin(yaw);
                let cos = math_util::cos(yaw);
                [strafe * cos - forward * sin, 0.0, forward * cos + strafe * sin]
            }

            pub fn swingProgress(&self, _partial: f32) -> f32 {
                0.0
            }

            pub fn isSubmerged(&self, _world: &World) -> bool {
                false
            }

            pub fn isEyeInLava(&self, _world: &World) -> bool {
                false
            }

            pub fn isInsideOpaqueBlock(&self, _world: &World) -> bool {
                false
            }

            pub fn portalOverlay(&self, _partial: f32) -> f32 {
                0.0
            }

            pub fn digSpeedFactor(&self, _world: &World) -> f32 {
                1.0
            }

            pub fn anchorY(&self) -> f64 {
                self.base.position.y + Player::eye_height
            }

            pub fn swingItem(&mut self) {}

            pub fn takeEarned(&mut self) -> std::vec::IntoIter<achievements::Id> {
                std::mem::take(&mut self.earned).into_iter()
            }

            pub fn tp(&mut self, position: Vec3) {
                self.base.position = position;
                self.base.prev_position = position;
            }

            pub fn turn(&mut self, dx: f32, dy: f32, sensitivity: f32, invert_mouse: bool) {
                let scale = sensitivity * 0.6;
                self.yaw -= dx * scale;
                self.pitch += dy * scale * if invert_mouse { -1.0 } else { 1.0 };
                self.pitch = self.pitch.clamp(-90.0, 90.0);
            }
        }

        pub const armor_size: usize = 4;

        #[derive(Clone)]
        pub struct Inventory {
            pub slots: [Option<ItemStack>; 36],
            pub armor: [Option<ItemStack>; armor_size],
            pub selected: u8,
        }

        impl Default for Inventory {
            fn default() -> Inventory {
                Inventory {
                    slots: [None; 36],
                    armor: [None; armor_size],
                    selected: 0,
                }
            }
        }

        pub type ItemStack = world::Stack;

        impl Inventory {
            pub const armor_size: usize = 4;

            pub fn selectedStack(&self) -> Option<ItemStack> {
                self.slots[self.selected as usize]
            }

            pub fn addStack(&mut self, stack: Stack) -> u8 {
                for slot in &mut self.slots {
                    if slot.is_none() {
                        *slot = Some(stack);
                        return 0;
                    }
                }
                stack.count
            }

            pub fn clear(&mut self) -> u32 {
                let mut removed = 0;
                for slot in &mut self.slots {
                    if let Some(stack) = slot.take() {
                        removed += stack.count as u32;
                    }
                }
                for slot in &mut self.armor {
                    if let Some(stack) = slot.take() {
                        removed += stack.count as u32;
                    }
                }
                removed
            }

            pub fn selectHotbar(&mut self, index: u8) {
                self.selected = index % 9;
            }

            pub fn cycleHotbar(&mut self, direction: i32) {
                let next = self.selected as i32 + direction;
                self.selected = next.rem_euclid(9) as u8;
            }

            pub fn appendSaveEntries(
                &self,
                _gpa: Gpa,
                entries: &mut Vec<world::save::InventoryEntry>,
            ) -> Result<()> {
                for (index, stack) in self.slots.iter().enumerate() {
                    if let Some(stack) = stack {
                        entries.push(world::save::InventoryEntry {
                            slot: index as u8,
                            stack: Some(*stack),
                        });
                    }
                }
                Ok(())
            }

            pub fn loadSaveEntries(&mut self, entries: &[world::save::InventoryEntry]) {
                for entry in entries {
                    if (entry.slot as usize) < self.slots.len() {
                        self.slots[entry.slot as usize] = entry.stack;
                    }
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, Default)]
        pub enum Click {
            #[default]
            left,
            right,
        }

        #[derive(Clone, Copy, PartialEq, Eq, Default)]
        pub enum SlotKind {
            #[default]
            normal,
            output,
            armor,
            craft_result,
        }

        #[derive(Default)]
        pub struct WindowSlot {
            pub stack: Option<ItemStack>,
            pub kind: SlotKind,
            pub armor: Option<world::item::ArmorSlot>,
        }

        pub struct AddSlot<'a> {
            pub stack: &'a Option<ItemStack>,
            pub kind: SlotKind,
            pub armor: Option<world::item::ArmorSlot>,
        }

        impl<'a> AddSlot<'a> {
            pub fn new(stack: &'a Option<ItemStack>) -> AddSlot<'a> {
                AddSlot {
                    stack,
                    kind: SlotKind::normal,
                    armor: None,
                }
            }

            pub fn kind(mut self, kind: SlotKind) -> AddSlot<'a> {
                self.kind = kind;
                self
            }

            pub fn armor(mut self, armor: world::item::ArmorSlot) -> AddSlot<'a> {
                self.armor = Some(armor);
                self
            }
        }

        #[derive(Default)]
        pub struct Outcome {
            pub thrown: Option<ItemStack>,
            pub crafted: Option<ItemStack>,
            pub smelted: Option<ItemStack>,
        }

        #[derive(Default)]
        pub struct Window {
            pub slots: Vec<WindowSlot>,
            pub grid: Vec<Option<ItemStack>>,
            pub grid_side: usize,
            pub store_count: usize,
            pub count: usize,
            pub minted_map: i16,
        }

        impl Window {
            pub const max_slots: usize = 90;
            pub const crafting_side: u8 = 2;
            pub const workbench_side: u8 = 3;

            pub fn add(&mut self, slot: AddSlot) {
                self.slots.push(WindowSlot {
                    stack: *slot.stack,
                    kind: slot.kind,
                    armor: slot.armor,
                });
                self.count = self.slots.len();
            }

            pub fn addStore(&mut self, store: &mut Vec<Option<ItemStack>>, _kind: world::block::Block) {
                self.store_count = store.len();
                for stack in store.iter() {
                    self.slots.push(WindowSlot {
                        stack: *stack,
                        kind: SlotKind::normal,
                        armor: None,
                    });
                }
                self.count = self.slots.len();
            }

            pub fn addGrid(&mut self, grid: &mut [Option<ItemStack>], side: u8) {
                self.grid = grid.to_vec();
                self.grid_side = side as usize;
            }

            pub fn addPlayer(&mut self, inventory: &Inventory) {
                for stack in inventory.slots.iter() {
                    self.slots.push(WindowSlot {
                        stack: *stack,
                        kind: SlotKind::normal,
                        armor: None,
                    });
                }
                self.count = self.slots.len();
            }

            pub fn stackAt(&self, index: usize) -> Option<ItemStack> {
                self.slots.get(index).and_then(|slot| slot.stack)
            }

            pub fn click(
                &mut self,
                index: i16,
                click_type: Click,
                shift: bool,
                held: &mut Option<ItemStack>,
            ) -> Outcome {
                let mut outcome = Outcome::default();
                if index < 0 || index as usize >= self.slots.len() {
                    return outcome;
                }
                let slot = &mut self.slots[index as usize];
                if shift {
                    if let Some(stack) = slot.stack.take() {
                        outcome.thrown = Some(stack);
                    }
                    return outcome;
                }
                match click_type {
                    Click::left => std::mem::swap(&mut slot.stack, held),
                    Click::right => {
                        if held.is_none() {
                            if let Some(mut stack) = slot.stack.take() {
                                stack.count = 1;
                                *held = Some(stack);
                            }
                        } else if let Some(mut stack) = *held {
                            if stack.count > 0 {
                                stack.count -= 1;
                                *held = if stack.count == 0 { None } else { Some(stack) };
                            }
                        }
                    }
                }
                if matches!(slot.kind, SlotKind::output | SlotKind::craft_result) {
                    outcome.crafted = slot.stack;
                }
                outcome
            }

            pub fn throwCarried(
                click_type: Click,
                held: &mut Option<ItemStack>,
            ) -> Option<ItemStack> {
                let mut stack = (*held)?;
                let thrown = match click_type {
                    Click::left => stack,
                    Click::right => {
                        stack.count = 1;
                        stack
                    }
                };
                stack.count -= thrown.count;
                *held = if stack.count == 0 { None } else { Some(stack) };
                Some(thrown)
            }
        }

        pub struct Level {
            pub world_map: World,
            pub generator: Generator,
            pub entities: Entities,
            pub tick_count: u64,
            pub spawn: [i32; 3],
        }

        impl Default for Level {
            fn default() -> Level {
                Level {
                    world_map: World::default(),
                    generator: Generator::default(),
                    entities: Entities::default(),
                    tick_count: 0,
                    spawn: [0, 64, 0],
                }
            }
        }

        impl Level {
            pub fn deinit(&mut self, _gpa: Gpa) {}

            pub fn closeWorld(&mut self, _gpa: Gpa) {
                self.entities = Entities::default();
            }

            pub fn reseed(&mut self, _gpa: Gpa, dimension: Dimension, seed: i64) -> Result<()> {
                self.generator = Generator::init(Gpa, dimension, seed)?;
                Ok(())
            }

            pub fn enter(&mut self, _gpa: Gpa, _player: &mut Player) -> Result<()> {
                Ok(())
            }

            pub fn leave(&mut self, _player: &Player) {}

            pub fn setOccupantActive(&mut self, _active: bool) {}

            pub fn tick(&mut self, _gpa: Gpa, _frame: Gpa) -> Result<()> {
                self.tick_count += 1;
                self.world_map.tick();
                Ok(())
            }

            pub fn standInPortals(&mut self) {}

            pub fn applyBlockChanges(&mut self, _gpa: Gpa, _frame: Gpa) -> Result<()> {
                Ok(())
            }
        }

        pub mod mob {
            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            #[derive(Default)]
            pub struct MobType(pub u8);

            pub const pig: MobType = MobType(1);
            pub const cow: MobType = MobType(2);
            pub const sheep: MobType = MobType(3);
            pub const chicken: MobType = MobType(4);
            pub const slime: MobType = MobType(5);
            pub const wolf: MobType = MobType(6);
            pub const ghast: MobType = MobType(7);
            pub const creeper: MobType = MobType(8);
            pub const skeleton: MobType = MobType(9);
            pub const spider: MobType = MobType(10);
            pub const zombie: MobType = MobType(11);
            pub const pig_zombie: MobType = MobType(12);
            pub const squid: MobType = MobType(13);
            pub const giant: MobType = MobType(14);
        }

        #[derive(Clone, Copy, Default)]
        pub struct Animal {
            pub base: Entity,
            pub last_fall: f32,
            pub fire: i32,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Pig {
            pub animal: Animal,
            pub saddled: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Cow {
            pub animal: Animal,
        }

        impl Cow {
            pub fn interact(held: Item) -> Option<Item> {
                let _ = held;
                None
            }
        }

        #[derive(Clone, Copy, Default)]
        pub struct Sheep {
            pub animal: Animal,
            pub sheared: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Chicken {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Slime {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Squid {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Ghast {
            pub animal: Animal,
            pub attacking: bool,
        }

        impl Ghast {
            pub fn isAttacking(&self) -> bool {
                self.attacking
            }
        }

        #[derive(Clone, Copy, Default)]
        pub struct Wolf {
            pub animal: Animal,
            pub tamed: bool,
            pub angry: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Spider {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Skeleton {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Creeper {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Zombie {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Giant {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct PigZombie {
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct MobEntry {
            pub type_id: mob::MobType,
            pub animal: Animal,
        }

        #[derive(Clone, Copy, Default)]
        pub struct ItemEntity {
            pub base: Entity,
            pub stack: ItemStack,
        }

        #[derive(Clone, Copy, Default)]
        pub struct PickupFx {
            pub base: Entity,
            pub stack: ItemStack,
        }

        impl PickupFx {
            pub fn swallowed(&self, _player: &Player, _partial: f32) -> ItemEntity {
                ItemEntity {
                    base: self.base,
                    stack: self.stack,
                }
            }
        }

        #[derive(Clone, Copy, Default)]
        pub struct FallingBlock {
            pub base: Entity,
            pub id: Block,
        }

        #[derive(Clone, Copy, Default)]
        pub struct PrimedTnt {
            pub base: Entity,
            pub fuse: i32,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Arrow {
            pub base: Entity,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Thrown {
            pub base: Entity,
            pub dead: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Fireball {
            pub base: Entity,
            pub dead: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Painting {
            pub base: Entity,
        }

        #[derive(Clone, Copy, Default)]
        pub struct LightningBolt {
            pub base: Entity,
            pub seed: i64,
            pub life: i32,
        }

        impl LightningBolt {
            pub fn isVisible(&self) -> bool {
                self.life > 0
            }
        }

        #[derive(Clone, Copy, Default)]
        pub struct Boat {
            pub base: Entity,
            pub dead: bool,
        }

        #[derive(Clone, Copy, PartialEq, Eq, Default)]
        pub enum MinecartKind {
            #[default]
            empty,
            chest,
            furnace,
        }

        #[derive(Clone)]
        pub struct Minecart {
            pub base: Entity,
            pub kind: MinecartKind,
            pub items: Vec<Option<ItemStack>>,
            pub fuel: i32,
            pub push: Vec3,
            pub dead: bool,
        }

        impl Default for Minecart {
            fn default() -> Minecart {
                Minecart {
                    base: Entity::default(),
                    kind: MinecartKind::empty,
                    items: vec![None; 27],
                    fuel: 0,
                    push: Vec3::ZERO,
                    dead: false,
                }
            }
        }

        impl Minecart {
            pub const inventory_name: &str = "Minecart";
            pub const chest_rows: u8 = 3;
            pub const coal_fuel: i32 = 1200;
        }

        pub struct FishHook {
            pub base: Entity,
            pub dead: bool,
            pub angler: EntityId,
        }

        impl Default for FishHook {
            fn default() -> FishHook {
                FishHook {
                    base: Entity::default(),
                    dead: false,
                    angler: Entity::no_id,
                }
            }
        }

        #[derive(Clone, Copy)]
        pub struct Angler {
            pub eye: Vec3,
            pub yaw: f32,
            pub pitch: f32,
            pub body_yaw: f32,
            pub swing: f32,
            pub third_person: bool,
        }

        impl Default for Angler {
            fn default() -> Angler {
                Angler { eye: Vec3::ZERO, yaw: 0.0, pitch: 0.0, body_yaw: 0.0, swing: 0.0, third_person: false }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum ParticleKind {
            digging,
            slime,
            other,
        }

        #[derive(Clone, Copy)]
        pub struct Particle {
            pub kind: ParticleKind,
        }

        impl Particle {
            pub fn spawnNote(_at: Vec3, _tone: f32, _rand: &mut JavaRandom) -> Particle {
                Particle {
                    kind: ParticleKind::other,
                }
            }

            pub fn spawnSmoke(_at: Vec3, _velocity: Vec3, _rand: &mut JavaRandom) -> Particle {
                Particle {
                    kind: ParticleKind::other,
                }
            }

            pub fn spawnRain(_at: Vec3, _rand: &mut JavaRandom) -> Particle {
                Particle {
                    kind: ParticleKind::other,
                }
            }

            pub fn spawnLava(_at: Vec3, _rand: &mut JavaRandom) -> Particle {
                Particle {
                    kind: ParticleKind::other,
                }
            }
        }

        #[derive(Clone, Copy)]
        pub enum Target {
            Painting(EntityId),
            Minecart(EntityId),
            Boat(EntityId),
            Mob(EntityId),
        }

        impl Target {
            pub fn id(self) -> EntityId {
                match self {
                    Target::Painting(id)
                    | Target::Minecart(id)
                    | Target::Boat(id)
                    | Target::Mob(id) => id,
                }
            }
        }

        pub struct DamageSource {
            pub position: Vec3,
            pub player: EntityId,
        }

        #[derive(Default)]
        pub struct Entities {
            pub items: List<ItemEntity>,
            pub mobs: List<MobEntry>,
            pub particles: List<Particle>,
            pub pickups: List<PickupFx>,
            pub falling_blocks: List<FallingBlock>,
            pub primed: List<PrimedTnt>,
            pub hooks: List<FishHook>,
            pub fireballs: List<Fireball>,
            pub thrown: List<Thrown>,
            pub minecarts: List<Minecart>,
            pub boats: List<Boat>,
            pub arrows: List<Arrow>,
            pub paintings: List<Painting>,
            pub bolts: List<LightningBolt>,
        }

        impl Entities {
            pub fn count(&self) -> usize {
                self.mobs.items.len()
            }

            pub fn of<T: 'static>(&mut self, _mob: mob::MobType) -> std::iter::Empty<&mut T> {
                std::iter::empty()
            }

            pub fn minecartById(&mut self, id: EntityId) -> Option<&mut Minecart> {
                self.minecarts.items.iter_mut().find(|cart| cart.base.id == id)
            }

            pub fn boatById(&mut self, id: EntityId) -> Option<&mut Boat> {
                self.boats.items.iter_mut().find(|boat| boat.base.id == id)
            }

            pub fn mobById(&mut self, id: EntityId) -> Option<&mut MobEntry> {
                self.mobs.items.iter_mut().find(|entry| entry.animal.base.id == id)
            }

            pub fn mobAt(&mut self, target: Target) -> Option<&mut MobEntry> {
                self.mobById(target.id())
            }

            pub fn boardMinecart(&mut self, _cart: EntityId, _player: EntityId) -> bool {
                true
            }

            // PORT-STUB: the Zig version also takes and; the shim reads it
            // from world.rand to stay borrowable from Rust.
            pub fn hurtTarget(
                &mut self,
                _world: &mut World,
                _target: Target,
                _damage: i32,
                _source: DamageSource,
            ) -> bool {
                false
            }

            pub fn spawnBlockHitParticle(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _face: Side,
                _bounds: rosebed_core::math::Aabb,
                _tile: u32,
                _tint: [u8; 3],
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn puffDispenserSmoke(
                &mut self,
                _gpa: Gpa,
                _at: Vec3,
                _dx: f64,
                _dz: f64,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnBlockDestroyParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _tile: u32,
                _tint: [u8; 3],
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn ejectRecord(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _stack: ItemStack,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn throwFromPlayer(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _stack: ItemStack,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn scatterFromPlayer(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _stack: ItemStack,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn reelHook(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _rand: &mut JavaRandom,
            ) -> Result<Option<world::Item>> {
                Ok(None)
            }

            pub fn castHook(
                &mut self,
                _gpa: Gpa,
                _player: &mut Player,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnWaterSplash(
                &mut self,
                _gpa: Gpa,
                _world: &mut World,
                _base: Entity,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnDrowningBubbles(
                &mut self,
                _gpa: Gpa,
                _eye: Vec3,
                _motion: Vec3,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn tickParticles(&mut self, _gpa: Gpa, _world: &mut World) -> Result<()> {
                Ok(())
            }

            pub fn tickPickups(&mut self) {}

            pub fn spawnPortalParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _spans_x: bool,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnFireParticles(
                &mut self,
                _gpa: Gpa,
                _world: &mut World,
                _pos: BlockPos,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnTorchParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _meta: u8,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnWireParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _meta: u8,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnRedstoneTorchParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _meta: u8,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnRepeaterParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _meta: u8,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnRedstoneOreParticles(
                &mut self,
                _gpa: Gpa,
                _world: &mut World,
                _pos: BlockPos,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnFurnaceParticles(
                &mut self,
                _gpa: Gpa,
                _pos: BlockPos,
                _meta: u8,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }

            pub fn spawnPig(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnCow(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnSheep(
                &mut self,
                _gpa: Gpa,
                _position: Vec3,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }
            pub fn spawnChicken(
                &mut self,
                _gpa: Gpa,
                _position: Vec3,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }
            pub fn spawnSlime(
                &mut self,
                _gpa: Gpa,
                _position: Vec3,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }
            pub fn spawnWolf(
                &mut self,
                _gpa: Gpa,
                _position: Vec3,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }
            pub fn spawnGhast(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnCreeper(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnSkeleton(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnSpider(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnZombie(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnPigZombie(&mut self, _gpa: Gpa, _position: Vec3) -> Result<()> {
                Ok(())
            }
            pub fn spawnSquid(
                &mut self,
                _gpa: Gpa,
                _position: Vec3,
                _rand: &mut JavaRandom,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod raycast {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy)]
            pub struct Hit {
                pub pos: BlockPos,
                pub face: Side,
                pub distance: f64,
            }

            impl Default for Hit {
                fn default() -> Hit {
                    Hit { pos: BlockPos::new(0, 0, 0), face: Side::down, distance: 0.0 }
                }
            }
        }

        pub mod physics {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Material {
                lava,
                water,
            }

            pub fn isBoxObstructed(
                _world: &World,
                _box: rosebed_core::math::Aabb,
            ) -> bool {
                false
            }

            pub fn isInsideWater(_world: &World, _x: f64, _y: f64, _z: f64) -> bool {
                false
            }

            pub fn isInsideMaterial(
                _world: &World,
                _material: Material,
                _x: f64,
                _y: f64,
                _z: f64,
            ) -> bool {
                false
            }

            pub fn stepIsJumpable(
                _world: &World,
                _box: rosebed_core::math::Aabb,
                _direction: [f32; 3],
            ) -> bool {
                false
            }
        }

        #[derive(Clone, Copy)]
        pub struct Freecam {
            pub active: bool,
            pub position: Vec3,
            pub yaw: f32,
            pub pitch: f32,
            pub prev_yaw: f32,
            pub prev_pitch: f32,
        }

        impl Default for Freecam {
            fn default() -> Freecam {
                Freecam {
                    active: false,
                    position: Vec3::ZERO,
                    yaw: 0.0,
                    pitch: 0.0,
                    prev_yaw: 0.0,
                    prev_pitch: 0.0,
                }
            }
        }

        impl Freecam {
            pub fn enter(&mut self, eye: Vec3, yaw: f32, pitch: f32) {
                self.active = true;
                self.position = eye;
                self.yaw = yaw;
                self.pitch = pitch;
                self.prev_yaw = yaw;
                self.prev_pitch = pitch;
            }

            pub fn leave(&mut self) {
                self.active = false;
            }

            pub fn beginTick(&mut self) {
                self.prev_yaw = self.yaw;
                self.prev_pitch = self.pitch;
            }

            pub fn r#move(&mut self, x: f32, y: f32, z: f32) {
                let yaw = self.yaw * std::f32::consts::PI / 180.0;
                let pitch = self.pitch * std::f32::consts::PI / 180.0;
                let speed = 0.5f64;
                let forward = Vec3::new(
                    -(math_util::sin(yaw) as f64) * (math_util::cos(pitch) as f64),
                    -(math_util::sin(pitch) as f64),
                    (math_util::cos(yaw) as f64) * (math_util::cos(pitch) as f64),
                );
                self.position = self.position.add(forward.scale(z as f64 * speed));
                self.position.y += y as f64 * speed;
            }

            pub fn turn(&mut self, dx: f32, dy: f32, sensitivity: f32, invert_mouse: bool) {
                let scale = sensitivity * 0.6;
                self.yaw -= dx * scale;
                self.pitch += dy * scale * if invert_mouse { -1.0 } else { 1.0 };
                self.pitch = self.pitch.clamp(-90.0, 90.0);
            }

            pub fn renderPosition(&self, partial: f32) -> Vec3 {
                self.position
                    .lerp(self.position, partial as f64)
            }

            pub fn rotationMatrix(&self, partial: f32) -> Mat4 {
                let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial;
                let pitch = self.prev_pitch + (self.pitch - self.prev_pitch) * partial;
                Mat4::rotation_x(-pitch * std::f32::consts::PI / 180.0)
                    .mul(Mat4::rotation_y(-yaw * std::f32::consts::PI / 180.0))
            }
        }

        pub mod achievements {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
            pub enum Id {
                #[default]
                taking_inventory,
                open_inventory,
                getting_wood,
                building_blocks,
                on_a_rail,
                fly_pig,
                kill_enemy,
                mine_stone,
            }

            impl Id {
                pub fn values() -> &'static [Id] {
                    &[
                        Id::taking_inventory,
                        Id::open_inventory,
                        Id::getting_wood,
                        Id::building_blocks,
                        Id::on_a_rail,
                        Id::fly_pig,
                        Id::kill_enemy,
                        Id::mine_stone,
                    ]
                }

                pub fn def(self) -> AchievementDef {
                    AchievementDef { parent: None }
                }

                pub fn descendsFrom(self, other: Id) -> bool {
                    self == other
                }
            }

            pub struct AchievementDef {
                pub parent: Option<Id>,
            }

            pub fn forCrafted(_id: world::StackId) -> Option<Id> {
                None
            }

            pub fn forSmelted(_id: world::StackId) -> Option<Id> {
                None
            }
        }

        pub mod stats {
            use super::*;
            use crate::app::shim::*;

            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            pub enum General {
                damage_dealt,
                drop,
                deaths,
                minutes_played,
                jump,
                damage_taken,
                distance_fallen,
                distance_dove,
                distance_swum,
                distance_walked,
                distance_flown,
                distance_by_minecart,
                distance_by_boat,
                distance_by_pig,
                fish_caught,
                leave_game,
                create_world,
                load_world,
                start_game,
                open_inventory,
            }

            #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
            pub enum Stat {
                General(General),
            }

            pub fn general(value: General) -> Stat {
                Stat::General(value)
            }

            #[derive(Default)]
            pub struct Stats {
                pub dirty: bool,
                general: std::collections::HashMap<General, i32>,
                achievements: std::collections::HashSet<achievements::Id>,
            }

            impl Stats {
                pub fn add(&mut self, _gpa: Gpa, stat: Stat, amount: i32) -> Result<()> {
                    match stat {
                        Stat::General(value) => {
                            *self.general.entry(value).or_insert(0) += amount;
                        }
                    }
                    self.dirty = true;
                    Ok(())
                }

                pub fn mine(&mut self, _gpa: Gpa, _block: Block) -> Result<()> {
                    Ok(())
                }

                pub fn use_(&mut self, _gpa: Gpa, _id: world::StackId) -> Result<()> {
                    Ok(())
                }

                pub fn craft(&mut self, _gpa: Gpa, _id: world::StackId, _count: u8) -> Result<()> {
                    Ok(())
                }

                pub fn award(&mut self, _gpa: Gpa, id: achievements::Id) -> Result<bool> {
                    self.dirty = true;
                    Ok(self.achievements.insert(id))
                }

                pub fn hasAchievement(&self, id: achievements::Id) -> bool {
                    self.achievements.contains(&id)
                }

                pub fn revoke(&mut self, id: achievements::Id) -> bool {
                    self.dirty = true;
                    self.achievements.remove(&id)
                }

                pub fn deinit(&mut self, _gpa: Gpa) {}
            }
        }

        pub mod stats_file {
            use super::*;
            use crate::app::shim::*;

            pub const default_username: &str = "Player";

            pub fn load(_gpa: Gpa, _io: Io, _dir: Dir, _username: &str) -> Result<stats::Stats> {
                Ok(stats::Stats::default())
            }

            pub fn save(
                _gpa: Gpa,
                _io: Io,
                _dir: Dir,
                _username: &str,
                _stats: &stats::Stats,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod options_file {
            use super::*;
            use crate::app::shim::*;

            pub const file_name: &str = "options.txt";

            pub fn load(_gpa: Gpa, _io: Io, _dir: Dir) -> Settings {
                Settings::default()
            }

            pub fn save(_gpa: Gpa, _io: Io, _dir: Dir, _settings: &Settings) -> Result<()> {
                Ok(())
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Binding {
            forward,
            left,
            back,
            right,
            jump,
            sneak,
            drop,
            inventory,
            chat,
            fog,
        }

        impl Binding {
            pub const COUNT: usize = 10;

            pub fn backingInt(self) -> usize {
                match self {
                    Binding::forward => 0,
                    Binding::left => 1,
                    Binding::back => 2,
                    Binding::right => 3,
                    Binding::jump => 4,
                    Binding::sneak => 5,
                    Binding::drop => 6,
                    Binding::inventory => 7,
                    Binding::chat => 8,
                    Binding::fog => 9,
                }
            }

            pub fn label(self) -> &'static str {
                match self {
                    Binding::forward => "Forward",
                    Binding::left => "Left",
                    Binding::back => "Back",
                    Binding::right => "Right",
                    Binding::jump => "Jump",
                    Binding::sneak => "Sneak",
                    Binding::drop => "Drop",
                    Binding::inventory => "Inventory",
                    Binding::chat => "Chat",
                    Binding::fog => "Toggle Fog",
                }
            }
        }

        #[derive(Clone)]
        pub struct KeyBindings {
            keys: [u32; Binding::COUNT],
        }

        impl KeyBindings {
            pub fn init(defaults: [(Binding, u32); Binding::COUNT]) -> KeyBindings {
                let mut keys = [0u32; Binding::COUNT];
                for (binding, value) in defaults {
                    keys[binding.backingInt()] = value;
                }
                KeyBindings { keys }
            }

            pub fn get(&self, binding: Binding) -> u32 {
                self.keys[binding.backingInt()]
            }

            pub fn set(&mut self, binding: Binding, value: u32) {
                self.keys[binding.backingInt()] = value;
            }
        }

        #[derive(Clone)]
        pub struct Name {
            bytes: [u8; 128],
            len: usize,
        }

        impl Default for Name {
            fn default() -> Name {
                Name {
                    bytes: [0; 128],
                    len: 0,
                }
            }
        }

        impl Name {
            pub fn init(value: &[u8]) -> Name {
                let mut name = Name::default();
                name.set(value);
                name
            }

            pub fn text(&self) -> &[u8] {
                &self.bytes[..self.len]
            }

            pub fn set(&mut self, value: &[u8]) {
                self.len = value.len().min(self.bytes.len());
                self.bytes[..self.len].copy_from_slice(&value[..self.len]);
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum RenderDistance {
            tiny,
            short,
            normal,
            far,
        }

        impl RenderDistance {
            pub fn backingInt(self) -> i32 {
                match self {
                    RenderDistance::tiny => 0,
                    RenderDistance::short => 1,
                    RenderDistance::normal => 2,
                    RenderDistance::far => 3,
                }
            }

            pub fn limit(self) -> f32 {
                match self {
                    RenderDistance::tiny => 2.0,
                    RenderDistance::short => 4.0,
                    RenderDistance::normal => 8.0,
                    RenderDistance::far => 16.0,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum GuiScale {
            auto,
            small,
            normal,
            large,
        }

        impl GuiScale {
            pub fn limit(self) -> f32 {
                match self {
                    GuiScale::auto => 2.0,
                    GuiScale::small => 1.0,
                    GuiScale::normal => 2.0,
                    GuiScale::large => 3.0,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum FramerateLimit {
            max,
            balanced,
            power_saver,
        }

        impl FramerateLimit {
            pub fn fpsCap(self, refresh_rate: Option<f32>) -> Option<f32> {
                match self {
                    FramerateLimit::max => None,
                    FramerateLimit::balanced => Some(refresh_rate.unwrap_or(60.0)),
                    FramerateLimit::power_saver => Some(40.0),
                }
            }

            pub fn rebuildDeadlineNs(self, started_ns: u64) -> u64 {
                match self {
                    FramerateLimit::max => 0,
                    FramerateLimit::balanced => started_ns.wrapping_add(1_000_000_000 / 120),
                    FramerateLimit::power_saver => started_ns.wrapping_add(1_000_000_000 / 40),
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum TextureFiltering {
            off,
            mipmaps,
            anisotropic_4x,
            anisotropic_16x,
        }

        impl TextureFiltering {
            pub fn usesMipmaps(self) -> bool {
                !matches!(self, TextureFiltering::off)
            }

            pub fn anisotropy(self) -> u8 {
                match self {
                    TextureFiltering::off | TextureFiltering::mipmaps => 1,
                    TextureFiltering::anisotropic_4x => 4,
                    TextureFiltering::anisotropic_16x => 16,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum TouchScheme {
            joystick,
            floating,
            dpad,
        }

        impl TouchScheme {
            pub fn next(self) -> TouchScheme {
                match self {
                    TouchScheme::joystick => TouchScheme::floating,
                    TouchScheme::floating => TouchScheme::dpad,
                    TouchScheme::dpad => TouchScheme::joystick,
                }
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum TouchButtons {
            full,
            minimal,
        }

        impl TouchButtons {
            pub fn next(self) -> TouchButtons {
                match self {
                    TouchButtons::full => TouchButtons::minimal,
                    TouchButtons::minimal => TouchButtons::full,
                }
            }
        }

        #[derive(Clone)]
        pub struct Settings {
            pub music_volume: f32,
            pub sound_volume: f32,
            pub sensitivity: f32,
            pub invert_mouse: bool,
            pub difficulty: Difficulty,
            pub fancy_graphics: bool,
            pub render_distance: RenderDistance,
            pub ambient_occlusion: bool,
            pub framerate_limit: FramerateLimit,
            pub anaglyph: bool,
            pub view_bobbing: bool,
            pub gui_scale: GuiScale,
            pub advanced_opengl: bool,
            pub texture_filtering: TextureFiltering,
            pub fullscreen: bool,
            pub auto_jump: bool,
            pub touch_scheme: TouchScheme,
            pub touch_buttons: TouchButtons,
            pub skin: Name,
            pub last_server: Name,
            pub keys: KeyBindings,
        }

        impl Default for Settings {
            fn default() -> Settings {
                Settings {
                    music_volume: 1.0,
                    sound_volume: 1.0,
                    sensitivity: 0.5,
                    invert_mouse: false,
                    difficulty: Difficulty::normal,
                    fancy_graphics: true,
                    render_distance: RenderDistance::far,
                    ambient_occlusion: true,
                    framerate_limit: FramerateLimit::balanced,
                    anaglyph: false,
                    view_bobbing: true,
                    gui_scale: GuiScale::auto,
                    advanced_opengl: false,
                    texture_filtering: TextureFiltering::off,
                    fullscreen: false,
                    auto_jump: TOUCH_UI,
                    touch_scheme: TouchScheme::joystick,
                    touch_buttons: TouchButtons::full,
                    skin: Name::init(b"Default"),
                    last_server: Name::default(),
                    keys: KeyBindings::init([
                        (Binding::forward, b'w' as u32),
                        (Binding::left, b'a' as u32),
                        (Binding::back, b's' as u32),
                        (Binding::right, b'd' as u32),
                        (Binding::jump, b' ' as u32),
                        (Binding::sneak, (1 << 30) | 225),
                        (Binding::drop, b'q' as u32),
                        (Binding::inventory, b'e' as u32),
                        (Binding::chat, b't' as u32),
                        (Binding::fog, b'f' as u32),
                    ]),
                }
            }
        }

        pub mod interact {
            use super::*;
            use crate::app::shim::*;

            pub struct Context<'a> {
                pub gpa: Gpa,
                pub frame: Gpa,
                pub level: &'a mut Level,
                pub player: &'a mut Player,
                pub stats: &'a mut stats::Stats,
                pub dimension: Dimension,
            }

            impl<'a> Context<'a> {
                pub fn pickedBlock(&mut self) -> Option<raycast::Hit> {
                    None
                }

                pub fn pickedEntity(&mut self) -> Result<Option<Target>> {
                    Ok(None)
                }

                pub fn applyBlockChanges(&mut self) -> Result<()> {
                    self.level.applyBlockChanges(self.gpa, self.frame)
                }

                pub fn consumeSelectedStack(&mut self) {
                    let selected = self.player.inventory.selected as usize;
                    if let Some(stack) = &mut self.player.inventory.slots[selected] {
                        stack.count -= 1;
                        if stack.count == 0 {
                            self.player.inventory.slots[selected] = None;
                        }
                    }
                }

                pub fn damageHeldItem(&mut self, _cost: u16) -> Result<()> {
                    Ok(())
                }

                pub fn wearHeldItem(&mut self, _destroyed: Block) -> Result<()> {
                    Ok(())
                }

                pub fn spawnDroppedItem(&mut self, _pos: BlockPos, _stack: ItemStack) -> Result<()> {
                    Ok(())
                }

                pub fn holdStack(&mut self, _held: world::Item) {}

                pub fn dismount(&mut self) {
                    self.player.riding = Entity::no_id;
                }
            }

            pub fn eatCakeSlice(_context: Context, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn lightRedstoneOre(_context: Context, _pos: BlockPos) -> Result<()> {
                Ok(())
            }

            pub fn breakPainting(_context: Context, _id: EntityId) -> Result<()> {
                Ok(())
            }

            pub fn interactWithPig(
                _context: Context,
                _animal: Animal,
                _held: Option<world::Item>,
            ) -> Result<bool> {
                Ok(false)
            }

            pub fn interactWithWolf(
                _context: Context,
                _animal: Animal,
                _held: Option<world::Item>,
            ) -> Result<bool> {
                Ok(false)
            }

            pub fn interactWithSheep(
                _context: Context,
                _animal: Animal,
                _held: Option<world::Item>,
            ) -> Result<bool> {
                Ok(false)
            }

            pub fn ejectJukeboxRecord(_context: Context, _pos: BlockPos) -> Result<bool> {
                Ok(false)
            }

            pub fn useBucket(_context: Context, _held: world::Item, _fill: u8) -> Result<bool> {
                Ok(false)
            }

            pub fn strikeFlintAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn plantSeedsAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn applyBoneMeal(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn tillWithHoe(_context: Context, _held: world::Item) -> Result<bool> {
                Ok(false)
            }

            pub fn hangPaintingAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn placeBedAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn placeBoatAtTarget(_context: Context) -> Result<bool> {
                Ok(false)
            }

            pub fn insertRecordAtTarget(_context: Context, _held: world::Item) -> Result<bool> {
                Ok(false)
            }

            pub fn placeMinecartAtTarget(_context: Context, _kind: MinecartKind) -> Result<bool> {
                Ok(false)
            }

            pub fn placeDoorAtTarget(_context: Context, _held: world::Item) -> Result<bool> {
                Ok(false)
            }

            pub fn useHeldItem(_context: Context) -> Result<()> {
                Ok(())
            }
        }

        pub mod commands {
            use super::*;
            use crate::app::shim::*;

            pub const max_count: u8 = 64;
            pub const max_fill_volume: u32 = 32768;

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Mob {
                pig,
                cow,
                sheep,
                chicken,
                slime,
                wolf,
                ghast,
                creeper,
                skeleton,
                spider,
                zombie,
                pigzombie,
                squid,
            }

            impl Mob {
                pub fn tagName(self) -> &'static str {
                    match self {
                        Mob::pig => "pig",
                        Mob::cow => "cow",
                        Mob::sheep => "sheep",
                        Mob::chicken => "chicken",
                        Mob::slime => "slime",
                        Mob::wolf => "wolf",
                        Mob::ghast => "ghast",
                        Mob::creeper => "creeper",
                        Mob::skeleton => "skeleton",
                        Mob::spider => "spider",
                        Mob::zombie => "zombie",
                        Mob::pigzombie => "pigzombie",
                        Mob::squid => "squid",
                    }
                }
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum AchievementMethod {
                grant,
                revoke,
            }

            #[derive(Clone, Copy)]
            pub enum AchievementTarget {
                everything,
                one(achievements::Id),
            }

            #[derive(Clone, Copy)]
            pub struct Achievement {
                pub method: AchievementMethod,
                pub target: AchievementTarget,
            }

            #[derive(Clone, Copy)]
            pub struct Fill {
                pub from: BlockPos,
                pub to: BlockPos,
                pub id: Block,
            }

            #[derive(Clone, Copy)]
            pub struct Give {
                pub id: world::StackId,
                pub count: u8,
            }

            #[derive(Clone, Copy)]
            pub struct Seed {
                pub copy: bool,
            }

            #[derive(Clone, Copy)]
            pub struct Spawn {
                pub mob: Mob,
                pub count: u8,
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum TimeMethod {
                add,
                set,
            }

            #[derive(Clone, Copy)]
            pub struct Time {
                pub method: TimeMethod,
                pub amount: i64,
            }

            #[derive(Clone, Copy)]
            pub struct Tp {
                pub x: f64,
                pub y: f64,
                pub z: f64,
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Sky {
                clear,
                rain,
                thunder,
            }

            impl Sky {
                pub fn tagName(self) -> &'static str {
                    match self {
                        Sky::clear => "clear",
                        Sky::rain => "rain",
                        Sky::thunder => "thunder",
                    }
                }
            }

            #[derive(Clone, Copy)]
            pub struct Weather {
                pub sky: Sky,
                pub duration: Option<i32>,
            }

            pub enum Command {
                nothing,
                help,
                freecam,
                fly,
                kill,
                clear,
                achievement(Achievement),
                fill(Fill),
                seed(Seed),
                give(Give),
                spawn(Spawn),
                time(Time),
                tp(Tp),
                weather(Weather),
                missing_item(u32),
                missing_block(String),
                missing_achievement(String),
                missing_mob(String),
                too_many_blocks(u128),
                unparsed(String),
                unparsed_item(String),
                unknown_method(String),
                unknown(String),
            }

            pub const help_lines: &[&str] = &[
                "Commands:",
                "- help: shows this message",
                "- achievement <grant|revoke> <name|everything>: grants or revokes an achievement",
                "- clear: empties your inventory, armor and all",
                "- freecam: detaches the camera from the player",
                "- fill <x1> <y1> <z1> <x2> <y2> <z2> <id|name>: fills a box of blocks, corner to corner",
                "- fly: lets the player fly, free of gravity",
                "- give <id|name> [num]: gives the player a resource",
                "- kill: kills the player",
                "- spawn <mob> [num]: spawns a mob where you look",
                "- seed <|copy>: shows world seed",
                "- time <add|set> <amount>: adds to or sets the world time (0-24000)",
                "- tp <x> <y> <z>: teleports player to position in world",
                "- weather <clear|rain|thunder> [duration]: sets the sky, for a while or until it turns",
            ];

            pub const unknown_command_line: &str = "Unknown command. Type /help for a list.";
            pub const kill_line: &str = "Ouch. That look like it hurt.";
            pub const freecam_on_line: &str = "Freecam on. The camera flies, your body stays.";
            pub const freecam_off_line: &str = "Freecam off.";
            pub const fly_on_line: &str = "Flying on. Jump to rise, sneak to sink.";
            pub const fly_off_line: &str = "Flying off.";
            pub const no_sky_line: &str = "There is no sky here to change.";
            pub const set_weather_line: &str = "Set the weather to {s}";

            pub fn applyWeather(sky: &mut world::Weather, asked: Weather) {
                sky.raining = asked.sky != Sky::clear;
                sky.thundering = asked.sky == Sky::thunder;
                sky.rain_time = asked.duration.unwrap_or(0);
                sky.thunder_time = asked.duration.unwrap_or(0);
            }

            fn number<T: std::str::FromStr + Copy>(text: Option<&str>, fallback: T) -> T {
                text.and_then(|value| value.parse().ok()).unwrap_or(fallback)
            }

            pub fn parse(line: &[u8]) -> Command {
                let text = String::from_utf8_lossy(line);
                let trimmed = text.trim();
                let without_slash = trimmed.strip_prefix('/').unwrap_or(trimmed);
                let mut parts = without_slash.split_whitespace();
                let verb = parts.next().unwrap_or("");
                match verb {
                    "" => Command::nothing,
                    "help" => Command::help,
                    "freecam" => Command::freecam,
                    "fly" => Command::fly,
                    "kill" => Command::kill,
                    "clear" => Command::clear,
                    "achievement" => {
                        let method = match parts.next() {
                            Some("revoke") => AchievementMethod::revoke,
                            _ => AchievementMethod::grant,
                        };
                        let target = match parts.next() {
                            Some("everything") | None => AchievementTarget::everything,
                            Some(_) => AchievementTarget::one(achievements::Id::taking_inventory),
                        };
                        Command::achievement(Achievement { method, target })
                    }
                    "fill" => {
                        let from = BlockPos::new(
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                        );
                        let to = BlockPos::new(
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                            number(parts.next(), 0),
                        );
                        let id = number(parts.next(), 0);
                        Command::fill(Fill {
                            from,
                            to,
                            id: Block::fromId(id),
                        })
                    }
                    "seed" => Command::seed(Seed {
                        copy: parts.next() == Some("copy"),
                    }),
                    "give" => Command::give(Give {
                        id: world::StackId::Item(world::Item(number(parts.next(), 0))),
                        count: number(parts.next(), 1).min(max_count),
                    }),
                    "spawn" => Command::spawn(Spawn {
                        mob: Mob::pig,
                        count: number(parts.next(), 1).min(max_count),
                    }),
                    "time" => {
                        let method = match parts.next() {
                            Some("set") => TimeMethod::set,
                            _ => TimeMethod::add,
                        };
                        Command::time(Time {
                            method,
                            amount: number(parts.next(), 0),
                        })
                    }
                    "tp" => Command::tp(Tp {
                        x: number(parts.next(), 0.0),
                        y: number(parts.next(), 0.0),
                        z: number(parts.next(), 0.0),
                    }),
                    "weather" => {
                        let sky = match parts.next() {
                            Some("rain") => Sky::rain,
                            Some("thunder") => Sky::thunder,
                            _ => Sky::clear,
                        };
                        Command::weather(Weather {
                            sky,
                            duration: parts.next().and_then(|text| text.parse().ok()),
                        })
                    }
                    other => Command::unknown(other.to_owned()),
                }
            }
        }

        pub mod crafting {
            use super::*;
            use crate::app::shim::*;

            pub const player_grid_size: u8 = 2;
            pub const workbench_grid_size: u8 = 3;

            pub struct Recipe {
                pub id: world::StackId,
            }

            pub fn findMatch(_grid: &[Option<ItemStack>], _side: usize) -> Option<Recipe> {
                None
            }
        }

        pub mod bed {
            use super::*;
            use crate::app::shim::*;

            pub const occupied_line: &str = "This bed is occupied";
            pub const no_sleep_line: &str = "You can only sleep at night";

            pub fn blowUp(_gpa: Gpa, _level: &mut Level, _pillow: [i32; 3], _metadata: u8) -> Result<()> {
                Ok(())
            }
        }
    }

    /// PORT-STUB: `render` (all client rendering and UI drawing).
    pub mod render {
        use super::*;

        #[derive(Clone, Copy, Default)]
        pub struct Texture;

        impl Texture {
            pub fn bind(&self) {}
            pub fn applyFiltering(&self, _filtering: Filtering) {}
        }

        #[derive(Clone, Copy, Default)]
        pub struct Filtering {
            pub mipmaps: bool,
            pub anisotropy: u8,
        }

        #[derive(Clone, Copy)]
        pub struct Atlas {
            bound: bool,
        }

        impl Default for Atlas {
            fn default() -> Atlas {
                Atlas { bound: false }
            }
        }

        impl Atlas {
            pub const tiles_per_row: u8 = 16;

            pub fn load(_bytes: &[u8], _anaglyph: bool) -> Result<Atlas> {
                Ok(Atlas::default())
            }

            pub fn deinit(self) {}

            pub fn bind(&self) {}
        }

        #[derive(Clone, Copy)]
        pub struct Vertex;

        pub struct MeshBuilder {
            pub origin: Vec3,
            pub vertices: Vec<Vertex>,
        }

        impl Default for MeshBuilder {
            fn default() -> MeshBuilder {
                MeshBuilder { origin: Vec3::ZERO, vertices: Vec::new() }
            }
        }

        impl MeshBuilder {
            pub fn at(origin: Vec3) -> MeshBuilder {
                MeshBuilder {
                    origin,
                    vertices: Vec::new(),
                }
            }

            pub fn deinit(&mut self, _frame: Gpa) {}
        }

        pub struct GpuMesh;

        impl GpuMesh {
            pub fn upload(_mesh: &MeshBuilder) -> GpuMesh {
                GpuMesh
            }

            pub fn uploadLines(_mesh: &MeshBuilder) -> GpuMesh {
                GpuMesh
            }

            pub fn draw(&self) {}

            pub fn deinit(self) {}
        }

        #[derive(Clone, Copy, Default)]
        pub struct Font;

        impl Font {
            pub fn load(_png: &[u8], _anaglyph: bool) -> Result<Font> {
                Ok(Font)
            }

            pub fn deinit(self) {}

            pub fn bind(&self) {}
        }

        #[derive(Clone, Copy)]
        pub enum Uniform {
            u_fog_enabled,
            u_fog_color,
            u_fog_exponential,
            u_fog_density,
            u_fog_start,
            u_fog_end,
            u_alpha_cutoff,
            u_view_proj,
            u_model_offset,
            u_atlas,
            u_alpha_test,
            u_textured,
            u_tint,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Shader;

        impl Shader {
            pub const default_alpha_cutoff: f32 = 0.1;

            pub fn deinit(self) {}

            pub fn use_(&self) {}

            pub fn setInt(&self, _uniform: Uniform, _value: i32) {}

            pub fn setFloat(&self, _uniform: Uniform, _value: f32) {}

            pub fn setVec3(&self, _uniform: Uniform, _value: [f32; 3]) {}

            pub fn setVec4(&self, _uniform: Uniform, _value: [f32; 4]) {}

            pub fn setMat4(&self, _uniform: Uniform, _value: [f32; 16]) {}
        }

        pub mod terrain_shader {
            use super::*;

            pub fn init() -> Result<Shader> {
                Ok(Shader)
            }
        }

        pub trait Bindable {
            fn bind(&self);
        }

        impl Bindable for Texture {
            fn bind(&self) {
                Texture::bind(self)
            }
        }

        impl Bindable for Font {
            fn bind(&self) {
                Font::bind(self)
            }
        }

        impl Bindable for map_render::Surface {
            fn bind(&self) {}
        }

        #[derive(Clone, Copy, Default)]
        pub struct Textures {
            pub terrain: Texture,
            pub shadow: Texture,
            pub particles: Texture,
            pub items: Texture,
            pub art: Texture,
            pub arrows: Texture,
            pub sign: Texture,
            pub boat: Texture,
            pub cart: Texture,
            pub pig: Texture,
            pub saddle: Texture,
            pub sheep: Texture,
            pub sheep_fur: Texture,
            pub cow: Texture,
            pub chicken: Texture,
            pub wolf: Texture,
            pub wolf_tame: Texture,
            pub wolf_angry: Texture,
            pub squid: Texture,
            pub ghast: Texture,
            pub ghast_fire: Texture,
            pub spider: Texture,
            pub spider_eyes: Texture,
            pub skeleton: Texture,
            pub creeper: Texture,
            pub zombie: Texture,
            pub pig_zombie: Texture,
            pub slime: Texture,
            pub char: Texture,
            pub water: Texture,
            pub pumpkin_blur: Texture,
            pub map_background: Texture,
            pub map_icons: Texture,
            pub rain: Atlas,
            pub snow: Atlas,
        }

        impl Textures {
            pub fn load(_gpa: Gpa, _archive: Option<&[u8]>, _anaglyph: bool) -> Result<Textures> {
                Ok(Textures::default())
            }

            pub fn openArchive(
                _gpa: Gpa,
                _io: Io,
                _packs_dir: Dir,
                _skin: &[u8],
            ) -> Option<Vec<u8>> {
                None
            }

            pub fn deinit(self) {}

            pub fn armor(&self, _material: u8, _second_texture: Option<u8>) -> Texture {
                Texture
            }

            pub fn byName(&self, name: &str) -> Texture {
                match name {
                    "wolf" => self.wolf,
                    "wolf_tame" => self.wolf_tame,
                    "wolf_angry" => self.wolf_angry,
                    "ghast" => self.ghast,
                    "ghast_fire" => self.ghast_fire,
                    _ => Texture,
                }
            }
        }

        #[derive(Clone, Copy, Default)]
        pub struct Colorizer;

        impl Colorizer {
            pub fn load(_gpa: Gpa) -> Result<Colorizer> {
                Ok(Colorizer)
            }

            pub fn deinit(self, _gpa: Gpa) {}
        }

        pub mod sky {
            use super::*;

            pub type Color = [f32; 3];

            pub const cloud_scroll_per_tick: f64 = 0.03;
            pub const fog_brightness_step: f32 = 0.1;

            pub fn skyColor(_temperature: f32, _angle: f64) -> Color {
                [0.5, 0.7, 1.0]
            }

            pub fn fogColor(_angle: f64) -> Color {
                [0.7, 0.8, 1.0]
            }

            pub fn blendedFogColor(sky: Color, fog: Color, _render_distance: i32) -> Color {
                let _ = sky;
                fog
            }

            pub fn weatheredFogColor(color: Color, _rain: f32, _thunder: f32) -> Color {
                color
            }

            pub fn weatheredSkyColor(color: Color, _rain: f32, _thunder: f32, _flash: f32) -> Color {
                color
            }

            pub fn dimmed(color: Color, brightness: f32) -> Color {
                [
                    color[0] * brightness,
                    color[1] * brightness,
                    color[2] * brightness,
                ]
            }

            pub fn cloudColor(_angle: f64) -> Color {
                [1.0, 1.0, 1.0]
            }

            pub fn farPlaneDistance(render_distance: i32) -> f32 {
                (render_distance as f32 * 16.0).max(64.0)
            }

            pub fn fogBrightnessTarget(light: f32, _render_distance: i32) -> f32 {
                light
            }
        }

        pub mod anaglyph {
            use super::*;

            pub type Pass = Option<u8>;

            pub fn beginPass(_pass: Pass) {}

            pub fn endPasses() {}

            pub fn color(_enabled: bool, color: sky::Color) -> sky::Color {
                color
            }

            pub fn projection(_pass: Pass, projection: Mat4) -> Mat4 {
                projection
            }

            pub fn view(_pass: Pass, view: Mat4) -> Mat4 {
                view
            }
        }

        pub struct SkyDrawOptions {
            pub shader: Shader,
            pub textures: Textures,
            pub gpa: Gpa,
            pub projection: Mat4,
            pub view_rotation: Mat4,
            pub celestial_angle: f64,
            pub sky_color: sky::Color,
            pub fog_color: sky::Color,
            pub far_plane_distance: f32,
            pub fog_density: Option<f32>,
            pub pass: anaglyph::Pass,
        }

        pub struct CloudDrawOptions {
            pub shader: Shader,
            pub textures: Textures,
            pub gpa: Gpa,
            pub view_proj: Mat4,
            pub eye: Vec3,
            pub scroll: f64,
            pub color: sky::Color,
        }

        pub struct SkyRenderer;

        impl SkyRenderer {
            pub fn init(_gpa: Gpa) -> Result<SkyRenderer> {
                Ok(SkyRenderer)
            }

            pub fn deinit(&self) {}

            pub fn draw(&self, _options: SkyDrawOptions) -> Result<()> {
                Ok(())
            }

            pub fn drawClouds(
                _options: CloudDrawOptions,
                _fancy: bool,
                _pass: anaglyph::Pass,
            ) -> Result<()> {
                Ok(())
            }

            pub fn visibleAt(_render_distance: i32) -> bool {
                true
            }
        }

        pub struct TextureFx;

        impl TextureFx {
            pub const fire_tile: u8 = 31;

            pub fn init(_seed: u64) -> TextureFx {
                TextureFx
            }

            pub fn loadSprites(&mut self, _items_png: &[u8], _dial_png: &[u8]) -> Result<()> {
                Ok(())
            }

            pub fn tick(&mut self, _compass_angle: f64, _clock_angle: f64, _spins_freely: bool) {}

            pub fn upload(&self, _terrain: Texture, _items: Texture, _anaglyph: bool) {}
        }

        pub struct FlushOptions {
            pub smooth: bool,
            pub fancy: bool,
            pub anaglyph: bool,
        }

        #[derive(Clone, Copy, Default)]
        pub struct Origin {
            pub x: f32,
            pub y: f32,
            pub z: f32,
        }

        #[derive(Default)]
        pub struct ChunkRenderer;

        impl ChunkRenderer {
            pub fn loadedCount(&self) -> usize {
                0
            }

            pub fn hasMesh(&self, _chunk_x: i32, _chunk_z: i32) -> bool {
                false
            }

            pub fn markDirty(&mut self, _gpa: Gpa, _chunk_x: i32, _chunk_z: i32) -> Result<()> {
                Ok(())
            }

            pub fn markAllDirty(&mut self, _gpa: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn markBlockDirty(&mut self, _gpa: Gpa, _x: i32, _z: i32) -> Result<()> {
                Ok(())
            }

            pub fn flush(
                &mut self,
                _gpa: Gpa,
                _world: &mut World,
                _colorizer: &Colorizer,
                _options: FlushOptions,
                _x: f64,
                _z: f64,
                _deadline_ns: u64,
            ) -> Result<u32> {
                Ok(0)
            }

            pub fn drawSolid(
                &mut self,
                _frame: Gpa,
                _shader: Shader,
                _frustum: Frustum,
                _origin: Origin,
                _advanced_opengl: bool,
                _cloud_offset: u64,
            ) -> Result<u32> {
                Ok(0)
            }

            pub fn drawTranslucent(
                &mut self,
                _frame: Gpa,
                _shader: Shader,
                _frustum: Frustum,
                _origin: Origin,
            ) -> Result<()> {
                Ok(())
            }

            pub fn deinit(&mut self, _gpa: Gpa) {}

            pub fn radiusFor(render_distance: i32) -> i32 {
                render_distance * 2 + 2
            }
        }

        pub mod gui {
            #[derive(Clone, Copy, Default)]
            pub struct Scaled {
                pub factor: f32,
                pub ortho_width: f32,
                pub ortho_height: f32,
                pub width: f32,
                pub height: f32,
            }

            pub fn scaledResolution(
                pixel_width: f32,
                pixel_height: f32,
                scale_limit: f32,
            ) -> Scaled {
                let mut factor: f32 = 1.0;
                while factor < scale_limit
                    && (pixel_width / (factor + 1.0)).floor() >= 320.0
                    && (pixel_height / (factor + 1.0)).floor() >= 240.0
                {
                    factor += 1.0;
                }

                let ortho_width = pixel_width / factor;
                let ortho_height = pixel_height / factor;
                Scaled {
                    factor,
                    ortho_width,
                    ortho_height,
                    width: ortho_width,
                    height: ortho_height,
                }
            }

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Backdrop {
                dirt,
                veil,
            }
        }

        #[derive(Clone, Copy, Default)]
        pub struct Ui {
            pub gpa: Gpa,
            pub shader: Shader,
            pub textures: Textures,
            pub font: Font,
            pub mouse_x: f32,
            pub mouse_y: f32,
            pub res: gui::Scaled,
        }

        pub mod item_lighting {
            use super::*;

            #[derive(Clone, Copy, Default)]
            pub struct Material;

            #[derive(Clone, Copy, Default)]
            pub struct Orient;

            #[derive(Clone, Copy, Default)]
            pub struct Normalized;

            #[derive(Clone, Copy, Default)]
            pub struct Turned;

            pub fn material(_brightness: f32, _color: [f32; 3]) -> Material {
                Material
            }

            pub fn orientOf(_matrix: Mat4) -> Orient {
                Orient
            }

            pub fn turned(_value: Orient, _normal: [f32; 3]) -> Turned {
                Turned
            }

            pub fn normalized(_value: Turned) -> Normalized {
                Normalized
            }

            pub fn shade(_value: Normalized) -> f32 {
                1.0
            }
        }

        pub mod mob_model {
            use super::*;

            #[derive(Clone, Copy, Default)]
            pub struct Biped;

            pub const biped: Biped = Biped;

            #[derive(Clone, Copy, Default)]
            pub struct ArmorLayer {
                pub second_texture: Option<u8>,
            }

            pub fn bipedArmor(_slot: world::item::ArmorSlot) -> ArmorLayer {
                ArmorLayer::default()
            }
        }

        pub mod held_item {
            use super::*;

            #[derive(Clone, Copy)]
            pub enum SpriteAtlas {
                terrain,
                items,
            }

            #[derive(Clone, Copy)]
            pub struct Sprite {
                pub tile: u8,
                pub atlas: SpriteAtlas,
            }

            #[derive(Clone, Copy)]
            pub enum HeldShape {
                cube(Block),
                sprite(Sprite),
            }

            pub struct AppendOptions {
                pub orient: item_lighting::Orient,
                pub material: item_lighting::Material,
            }

            #[derive(Default)]
            pub struct Equip {
                pub shown: Option<game::ItemStack>,
                ticks: u32,
            }

            impl Equip {
                pub fn tick(&mut self, stack: Option<game::ItemStack>) {
                    if stack.is_some() {
                        self.shown = stack;
                    }
                    self.ticks += 1;
                }

                pub fn interpolated(&self, _partial: f32) -> f32 {
                    0.0
                }
            }

            pub const fire_quads: usize = 2;

            pub fn heldShape(_shown: Option<game::ItemStack>) -> Option<HeldShape> {
                None
            }

            pub fn turnsAroundInHand(_shown: Option<game::ItemStack>) -> bool {
                false
            }

            pub fn handMatrix(_swing: f32, _equipped: f32) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn spriteMatrix() -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn armMatrix(_swing: f32, _equipped: f32) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn fireMatrix(_quad: usize) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn appendBlock(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _id: Block,
                _options: AppendOptions,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSprite(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _tile: u8,
                _options: AppendOptions,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendArm(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _brightness: f32,
                _orient: item_lighting::Orient,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFire(_mesh: &mut MeshBuilder, _frame: Gpa, _tile: u8) -> Result<()> {
                Ok(())
            }
        }

        pub mod chunk_mesher {
            use super::*;

            pub fn blockTint(
                _colorizer: &Colorizer,
                _id: Block,
                _meta: u8,
                _side: Side,
                _temperature: f32,
                _humidity: f32,
            ) -> [u8; 3] {
                [255, 255, 255]
            }
        }

        pub mod map_render {
            use super::*;

            #[derive(Clone, Copy, Default)]
            pub struct Surface;

            impl Surface {
                pub fn init() -> Surface {
                    Surface
                }

                pub fn upload(&mut self, _colors: &[u8], _anaglyph: bool) {}
            }

            pub const arm_sides: [Side; 2] = [Side::west, Side::east];

            pub fn armMatrix(_side: Side) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn baseMatrix(_swing: f32, _equipped: f32, _pitch: f32) -> Mat4 {
                Mat4::IDENTITY
            }

            pub fn boardMatrix(_swing: f32) -> Mat4 {
                Mat4::IDENTITY
            }

            pub const board_normal: [f32; 3] = [0.0, 0.0, 1.0];

            pub fn appendBackground(_mesh: &mut MeshBuilder, _frame: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn appendFace(_mesh: &mut MeshBuilder, _frame: Gpa) -> Result<()> {
                Ok(())
            }

            pub fn appendMarkers(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _markers: &[world::map::Marker],
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendLabel(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _font: Font,
                _text: &str,
            ) -> Result<()> {
                Ok(())
            }

            pub fn labelText(name: &mut [u8; 16], id: i16) -> &str {
                let text = id.to_string();
                let len = text.len().min(name.len());
                name[..len].copy_from_slice(&text.as_bytes()[..len]);
                std::str::from_utf8(&name[..len]).unwrap_or("")
            }
        }

        pub mod chat {
            use super::*;

            pub const max_message_length: usize = 100;

            #[derive(Default)]
            pub struct State {
                pub open: bool,
                input: String,
                history: Vec<String>,
                scroll: i32,
                messages: Vec<String>,
            }

            impl State {
                pub fn openInput(&mut self) {
                    self.open = true;
                }

                pub fn closeInput(&mut self) {
                    self.open = false;
                    self.input.clear();
                }

                pub fn message(&self) -> &str {
                    &self.input
                }

                pub fn addMessage(&mut self, _font: Font, text: impl AsRef<[u8]>) {
                    self.messages
                        .push(String::from_utf8_lossy(text.as_ref()).into_owned());
                }

                pub fn pushHistory(&mut self, text: &str) {
                    if !text.is_empty() {
                        self.history.push(text.to_owned());
                    }
                }

                pub fn tick(&mut self) {}

                pub fn typeText(&mut self, text: &[u8]) {
                    for &c in text {
                        if isAllowed(c) && self.input.len() < max_message_length {
                            self.input.push(c as char);
                        }
                    }
                }

                pub fn backspace(&mut self, whole_word: bool) {
                    if whole_word {
                        while self.input.ends_with(' ') {
                            self.input.pop();
                        }
                        while let Some(c) = self.input.chars().last() {
                            if c == ' ' {
                                break;
                            }
                            self.input.pop();
                        }
                    } else {
                        self.input.pop();
                    }
                }

                pub fn setTextFromHistory(&mut self, direction: i32) {
                    let _ = direction;
                }

                pub fn scrollBy(&mut self, amount: i32) {
                    self.scroll = (self.scroll + amount).max(0);
                }

                pub fn clear(&mut self) {
                    self.messages.clear();
                    self.scroll = 0;
                }
            }

            pub fn isAllowed(c: u8) -> bool {
                c >= 32 && c != 127
            }

            pub fn draw(_ui: Ui, _state: &mut State) -> Result<()> {
                Ok(())
            }
        }

        pub mod screenshot {
            use super::*;

            pub const max_name_len: usize = 40;
            pub const saved_prefix: &str = "Saved screenshot as ";
            pub const failed_prefix: &str = "Could not save screenshot: ";

            pub fn save(
                _gpa: Gpa,
                _io: Io,
                _dir: Dir,
                _width: u32,
                _height: u32,
                _name_buf: &mut [u8; max_name_len],
            ) -> Result<&'static str> {
                Err(Error::NotSupported)
            }
        }

        pub mod texture_pack {
            use super::*;

            pub const folder_name: &str = "texturepacks";

            #[derive(Clone, Default)]
            pub struct Pack {
                pub name: Vec<u8>,
                pub thumbnail: Option<Vec<u8>>,
            }

            pub fn open(_io: Io, _base: Dir) -> Result<Dir> {
                Ok(Dir)
            }

            pub fn scan(_gpa: Gpa, _io: Io, _packs_dir: Dir) -> Result<Vec<Pack>> {
                Ok(Vec::new())
            }

            pub fn deinitAll(_gpa: Gpa, _packs: Vec<Pack>) {}

            pub fn isDefault(_pack: &Pack) -> bool {
                true
            }

            pub fn indexOf(packs: &[Pack], name: &[u8]) -> Option<usize> {
                packs.iter().position(|pack| pack.name == name)
            }
        }

        pub mod entity_render {
            use super::*;

            #[derive(Clone, Copy, Default)]
            pub struct CameraBasis;

            impl CameraBasis {
                pub fn fromLook(_yaw: f32, _pitch: f32) -> CameraBasis {
                    CameraBasis
                }
            }

            pub const shadow_opacity: f32 = 0.5;

            pub fn mobShadowSize(_type_id: game::mob::MobType) -> f32 {
                0.5
            }

            pub fn appendItem(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _item: &game::ItemEntity,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendItemShadow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _item: &game::ItemEntity,
                _camera_eye: Vec3,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendEntityShadow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _base: &game::Entity,
                _size: f32,
                _opacity: f32,
                _camera_eye: Vec3,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFallingBlock(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _block: &game::FallingBlock,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPrimedTnt(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _lit: &game::PrimedTnt,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPrimedTntFlash(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _lit: &game::PrimedTnt,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendMovingPiston(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _colorizer: &Colorizer,
                _pos: &BlockPos,
                _piston: &world::Piston,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendParticle(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _particle: &game::Particle,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFishHook(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _hook: &game::FishHook,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFireball(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _fireball: &game::Fireball,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendEntityFire(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _base: &game::Entity,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendThrown(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _projectile: &game::Thrown,
                _basis: CameraBasis,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPlayer(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _player: &game::Player,
                _holding_item: bool,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPlayerHeadBlock(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _player: &game::Player,
                _holding_item: bool,
                _partial: f32,
                _id: Block,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPlayerArmor(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _player: &game::Player,
                _holding_item: bool,
                _partial: f32,
                _layer: mob_model::ArmorLayer,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendMinecart(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _cart: &game::Minecart,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendMinecartCargo(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _cart: &game::Minecart,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendBoat(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _boat: &game::Boat,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPig(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _pig: &game::Pig,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPigSaddle(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _pig: &game::Pig,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendCow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _cow: &game::Cow,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendChicken(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _chicken: &game::Chicken,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSheep(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _sheep: &game::Sheep,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSheepFur(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _sheep: &game::Sheep,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSlime(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _slime: &game::Slime,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSlimeShell(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _slime: &game::Slime,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSquid(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _squid: &game::Squid,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendGhast(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _ghast: &game::Ghast,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendWolf(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _wolf: &game::Wolf,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSpider(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _spider: &game::Spider,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSpiderEyes(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _spider: &game::Spider,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSkeleton(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _skeleton: &game::Skeleton,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendSkeletonBow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _skeleton: &game::Skeleton,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendCreeper(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _creeper: &game::Creeper,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendZombie(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _zombie: &game::Zombie,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendGiant(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _giant: &game::Giant,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPigZombie(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _pig_zombie: &game::PigZombie,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendPainting(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _painting: &game::Painting,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendArrow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _arrow: &game::Arrow,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendItemIcon(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _item: &game::ItemEntity,
                _yaw: f32,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendFishLine(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _hook: &game::FishHook,
                _angler: game::Angler,
                _partial: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod hud {
            use super::*;

            pub fn draw(
                _ui: Ui,
                _inventory: &game::Inventory,
                _player: &game::Player,
                _submerged: bool,
                _tick: i64,
            ) -> Result<()> {
                Ok(())
            }

            pub fn drawCursor(_ui: Ui) -> Result<()> {
                Ok(())
            }

            pub fn hotbarSlotAt(_gx: f32, _gy: f32, _res: gui::Scaled) -> Option<u8> {
                None
            }
        }

        pub mod touch {
            use super::*;

            pub const dead_zone: f32 = 0.3;

            #[derive(Clone, Copy, PartialEq, Eq, Hash)]
            pub enum Control {
                r#move,
                jump,
                sneak,
                attack,
                interact,
                drop,
                inventory,
                menu,
                chat,
                perspective,
                debug,
            }

            impl Control {
                fn index(self) -> u16 {
                    match self {
                        Control::r#move => 0,
                        Control::jump => 1,
                        Control::sneak => 2,
                        Control::attack => 3,
                        Control::interact => 4,
                        Control::drop => 5,
                        Control::inventory => 6,
                        Control::menu => 7,
                        Control::chat => 8,
                        Control::perspective => 9,
                        Control::debug => 10,
                    }
                }
            }

            #[derive(Clone, Copy, Default)]
            pub struct Held {
                bits: u16,
            }

            impl Held {
                pub fn empty() -> Held {
                    Held::default()
                }

                pub fn insert(&mut self, control: Control) {
                    self.bits |= 1 << control.index();
                }

                pub fn contains(&self, control: Control) -> bool {
                    self.bits & (1 << control.index()) != 0
                }
            }

            pub struct DrawOptions {
                pub scheme: game::TouchScheme,
                pub buttons: game::TouchButtons,
                pub origin: Option<[f32; 2]>,
                pub move_: Option<[f32; 2]>,
                pub held: Held,
            }

            pub fn controlAt(
                _gx: f32,
                _gy: f32,
                _scheme: game::TouchScheme,
                _buttons: game::TouchButtons,
                _res: gui::Scaled,
            ) -> Option<Control> {
                None
            }

            pub fn moveAt(
                _gx: f32,
                _gy: f32,
                _scheme: game::TouchScheme,
                _origin: Option<[f32; 2]>,
                _res: gui::Scaled,
            ) -> [f32; 2] {
                [0.0, 0.0]
            }

            pub fn draw(_ui: Ui, _state: DrawOptions, _atlas: Atlas) -> Result<()> {
                Ok(())
            }
        }

        pub mod underwater {
            use super::*;

            pub fn draw(
                _frame: Gpa,
                _shader: Shader,
                _texture: Texture,
                _yaw: f32,
                _pitch: f32,
                _brightness: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod pumpkin_blur {
            use super::*;

            pub fn draw(_frame: Gpa, _shader: Shader, _texture: Texture) -> Result<()> {
                Ok(())
            }
        }

        pub mod portal_overlay {
            use super::*;

            pub fn draw(_frame: Gpa, _shader: Shader, _texture: Texture, _amount: f32) -> Result<()> {
                Ok(())
            }
        }

        pub mod weather {
            use super::*;

            pub const alpha_cutoff: f32 = 0.01;

            #[derive(Clone, Copy)]
            pub struct View<'a> {
                pub world_map: &'a World,
                pub eye: Vec3,
                pub tick_count: i64,
                pub partial_ticks: f32,
                pub strength: f32,
                pub fancy: bool,
            }

            pub fn appendSnow(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _view: View<'_>,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendRain(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _view: View<'_>,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod selection {
            use super::*;

            pub fn appendCrack(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _colorizer: &Colorizer,
                _id: Block,
                _meta: u8,
                _pos: BlockPos,
                _progress: f32,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendOutline(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _id: Block,
                _meta: u8,
                _pos: BlockPos,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod sign_render {
            use super::*;

            pub fn appendBoard(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _world: &World,
                _id: Block,
                _meta: u8,
                _pos: BlockPos,
            ) -> Result<()> {
                Ok(())
            }

            pub fn appendText(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _font: Font,
                _id: Block,
                _meta: u8,
                _pos: BlockPos,
                _sign: &world::sign::Sign,
                _scale: Option<f32>,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod lightning {
            use super::*;

            pub fn append(
                _mesh: &mut MeshBuilder,
                _frame: Gpa,
                _position: Vec3,
                _seed: i64,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod menu {
            use super::*;

            #[derive(Clone, Copy, PartialEq, Eq)]
            pub enum Action {
                resume_game,
                achievements,
                statistics,
                options,
                quit_to_title,
            }

            pub fn actionAt(_mouse_x: f32, _mouse_y: f32, _res: gui::Scaled) -> Option<Action> {
                None
            }

            pub fn draw(_ui: Ui, _saving: bool, _ticks: u32, _partial: f32) -> Result<()> {
                Ok(())
            }
        }

        pub mod debug_graph {
            use super::*;

            #[derive(Default)]
            pub struct Samples;

            impl Samples {
                pub fn record(&mut self, _now_ns: u64, _tick_ns: u64) {}

                pub fn skip(&mut self, _now_ns: u64) {}
            }

            pub fn draw(
                _frame: Gpa,
                _shader: Shader,
                _samples: &mut Samples,
                _width: f32,
                _height: f32,
            ) -> Result<()> {
                Ok(())
            }
        }

        pub mod debug_overlay {
            use super::*;

            #[derive(Default)]
            pub struct Stats {
                pub fps: u32,
                pub chunk_updates: u32,
                pub renderers_rendered: u32,
                pub renderers_loaded: u32,
                pub entities_rendered: u32,
                pub entities_total: u32,
                pub particles: u32,
                pub chunk_cache: u32,
                pub x: f64,
                pub y: f64,
                pub z: f64,
                pub yaw: f32,
                pub used_memory: u64,
                pub allocated_memory: u64,
                pub max_memory: u64,
            }

            pub fn draw(_ui: Ui, _stats: Stats) -> Result<()> {
                Ok(())
            }
        }

        pub mod achievement_toast {
            use super::*;

            #[derive(Default, Clone, Copy)]
            pub struct State;

            impl State {
                pub fn announce(&mut self, _id: game::achievements::Id, _now: f32) {}

                pub fn hint(&mut self, _id: game::achievements::Id, _now: f32) {}
            }

            pub fn draw(_ui: Ui, _state: State, _now: f32, _key: &str) -> Result<()> {
                Ok(())
            }
        }

        pub mod text_field {
            use super::*;

            pub const max_length: usize = 64;

            #[derive(Clone, Copy, PartialEq, Eq, Default)]
            pub enum Charset {
                #[default]
                text,
                address,
            }

            #[derive(Clone)]
            pub struct TextField {
                pub focused: bool,
                pub charset: Charset,
                pub text: String,
            }

            impl Default for TextField {
                fn default() -> TextField {
                    TextField {
                        focused: false,
                        charset: Charset::text,
                        text: String::new(),
                    }
                }
            }

            impl TextField {
                pub fn setText(&mut self, value: &str) {
                    self.text.clear();
                    self.text.push_str(value);
                }

                pub fn text(&self) -> &str {
                    &self.text
                }

                pub fn insert(&mut self, value: &[u8]) {
                    for &c in value {
                        if self.text.len() < max_length {
                            self.text.push(c as char);
                        }
                    }
                }

                pub fn backspace(&mut self) {
                    self.text.pop();
                }

                pub fn tick(&mut self) {}
            }
        }

        pub mod screen {
            use super::*;

            pub mod container {
                use super::*;

                pub const height: f32 = 166.0;
                pub const slot_pitch: f32 = 18.0;
                pub const player_slot_count: usize = 36;
                pub const box_width: f32 = 176.0;

                #[derive(Clone, Copy, PartialEq, Eq, Default)]
                pub enum SlotKind {
                    #[default]
                    inventory,
                    craft_input,
                    craft_result,
                    armor,
                    furnace_input,
                    furnace_fuel,
                    furnace_output,
                    chest,
                    dispenser,
                    minecart,
                }

                #[derive(Clone, Copy, Default)]
                pub struct Slot {
                    pub x: f32,
                    pub y: f32,
                    pub kind: SlotKind,
                    pub index: usize,
                }

                impl Slot {
                    pub fn new(x: f32, y: f32) -> Slot {
                        Slot {
                            x,
                            y,
                            kind: SlotKind::inventory,
                            index: 0,
                        }
                    }

                    pub fn kind(mut self, kind: SlotKind, index: usize) -> Slot {
                        self.kind = kind;
                        self.index = index;
                        self
                    }
                }

                fn boxLeft(res: gui::Scaled) -> f32 {
                    (res.width - box_width).floor() / 2.0
                }

                fn boxTop(res: gui::Scaled, box_height: f32) -> f32 {
                    (res.height - box_height).floor() / 2.0
                }

                pub fn slotAt(
                    slots: &[Slot],
                    mouse_x: f32,
                    mouse_y: f32,
                    res: gui::Scaled,
                    box_height: f32,
                ) -> Option<usize> {
                    let gx = mouse_x / res.factor;
                    let gy = mouse_y / res.factor;
                    let left = boxLeft(res);
                    let top = boxTop(res, box_height);
                    for (index, slot) in slots.iter().enumerate() {
                        let x = left + slot.x;
                        let y = top + slot.y;
                        if gx >= x && gx < x + 16.0 && gy >= y && gy < y + 16.0 {
                            return Some(index);
                        }
                    }
                    None
                }

                pub fn isOutside(
                    mouse_x: f32,
                    mouse_y: f32,
                    res: gui::Scaled,
                    box_height: f32,
                ) -> bool {
                    let gx = mouse_x / res.factor;
                    let gy = mouse_y / res.factor;
                    let left = boxLeft(res);
                    let top = boxTop(res, box_height);
                    gx < left || gx >= left + box_width || gy < top || gy >= top + box_height
                }

                pub fn playerSlots(start: usize, top: f32) -> Vec<Slot> {
                    let mut slots = Vec::with_capacity(player_slot_count);
                    for row in 0..3 {
                        for column in 0..9 {
                            slots.push(Slot::new(
                                8.0 + column as f32 * slot_pitch,
                                top + row as f32 * slot_pitch,
                            ));
                        }
                    }
                    for column in 0..9 {
                        slots.push(Slot::new(8.0 + column as f32 * slot_pitch, top + 58.0));
                    }
                    slots
                }
            }

            pub mod options {
                use super::*;

                pub use super::super::gui::Backdrop;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Slider {
                    music,
                    sound,
                    sensitivity,
                }

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    slider(Slider),
                    toggle_invert,
                    toggle_auto_jump,
                    cycle_touch_scheme,
                    cycle_touch_buttons,
                    cycle_difficulty,
                    video,
                    controls,
                    done,
                }

                pub fn hitAt(_mouse_x: f32, _mouse_y: f32, _res: gui::Scaled) -> Option<Hit> {
                    None
                }

                pub fn sliderValueAt(_slider: Slider, mouse_x: f32, res: gui::Scaled) -> f32 {
                    (mouse_x / res.factor / res.width).clamp(0.0, 1.0)
                }

                pub fn draw(
                    _ui: Ui,
                    _settings: &game::Settings,
                    _backdrop: Backdrop,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod video_settings {
                use super::*;

                pub use super::options::Backdrop;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    graphics,
                    render_distance,
                    ambient_occlusion,
                    framerate_limit,
                    anaglyph,
                    view_bobbing,
                    gui_scale,
                    advanced_opengl,
                    texture_filtering,
                    fullscreen,
                    done,
                }

                pub fn hitAt(_mouse_x: f32, _mouse_y: f32, _res: gui::Scaled) -> Option<Hit> {
                    None
                }

                pub fn cycle(settings: &mut game::Settings, hit: Hit) {
                    match hit {
                        Hit::graphics => settings.fancy_graphics = !settings.fancy_graphics,
                        Hit::render_distance => {
                            settings.render_distance = match settings.render_distance {
                                game::RenderDistance::tiny => game::RenderDistance::short,
                                game::RenderDistance::short => game::RenderDistance::normal,
                                game::RenderDistance::normal => game::RenderDistance::far,
                                game::RenderDistance::far => game::RenderDistance::tiny,
                            }
                        }
                        Hit::ambient_occlusion => {
                            settings.ambient_occlusion = !settings.ambient_occlusion
                        }
                        Hit::framerate_limit => {
                            settings.framerate_limit = match settings.framerate_limit {
                                game::FramerateLimit::max => game::FramerateLimit::balanced,
                                game::FramerateLimit::balanced => game::FramerateLimit::power_saver,
                                game::FramerateLimit::power_saver => game::FramerateLimit::max,
                            }
                        }
                        Hit::anaglyph => settings.anaglyph = !settings.anaglyph,
                        Hit::view_bobbing => settings.view_bobbing = !settings.view_bobbing,
                        Hit::gui_scale => {
                            settings.gui_scale = match settings.gui_scale {
                                game::GuiScale::auto => game::GuiScale::small,
                                game::GuiScale::small => game::GuiScale::normal,
                                game::GuiScale::normal => game::GuiScale::large,
                                game::GuiScale::large => game::GuiScale::auto,
                            }
                        }
                        Hit::advanced_opengl => {
                            settings.advanced_opengl = !settings.advanced_opengl
                        }
                        Hit::texture_filtering => {
                            settings.texture_filtering = match settings.texture_filtering {
                                game::TextureFiltering::off => game::TextureFiltering::mipmaps,
                                game::TextureFiltering::mipmaps => {
                                    game::TextureFiltering::anisotropic_4x
                                }
                                game::TextureFiltering::anisotropic_4x => {
                                    game::TextureFiltering::anisotropic_16x
                                }
                                game::TextureFiltering::anisotropic_16x => {
                                    game::TextureFiltering::off
                                }
                            }
                        }
                        Hit::fullscreen => settings.fullscreen = !settings.fullscreen,
                        Hit::done => {}
                    }
                }

                pub fn draw(
                    _ui: Ui,
                    _settings: &game::Settings,
                    _backdrop: Backdrop,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod controls {
                use super::*;

                pub use super::options::Backdrop;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    binding(game::Binding),
                    done,
                }

                pub fn hitAt(_mouse_x: f32, _mouse_y: f32, _res: gui::Scaled) -> Option<Hit> {
                    None
                }

                pub fn keyName(key: u32) -> &'static str {
                    sdl3::keycode::Keycode::fromBackingInt(key).name()
                }

                pub fn draw(
                    _ui: Ui,
                    _settings: &game::Settings,
                    _backdrop: Backdrop,
                    _rebinding: Option<game::Binding>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod create_world {
                use super::*;

                pub const field_width: f32 = 200.0;
                pub const name_y: f32 = 60.0;
                pub const seed_y: f32 = 116.0;

                #[derive(Clone, Copy, PartialEq, Eq, Default)]
                pub enum Mode {
                    #[default]
                    create,
                    rename,
                }

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    name_field,
                    seed_field,
                    confirm,
                    cancel,
                }

                pub struct State {
                    pub mode: Mode,
                    pub name: text_field::TextField,
                    pub seed: text_field::TextField,
                    folder: [u8; 64],
                    folder_len: usize,
                }

                impl Default for State {
                    fn default() -> State {
                        State {
                            mode: Mode::create,
                            name: text_field::TextField {
                                focused: true,
                                ..Default::default()
                            },
                            seed: text_field::TextField::default(),
                            folder: [0; 64],
                            folder_len: 0,
                        }
                    }
                }

                impl State {
                    pub fn folderName(&self) -> &[u8] {
                        &self.folder[..self.folder_len]
                    }

                    pub fn setFolderName(&mut self, value: &[u8]) {
                        self.folder_len = value.len().min(self.folder.len());
                        self.folder[..self.folder_len].copy_from_slice(&value[..self.folder_len]);
                    }

                    pub fn tick(&mut self) {
                        self.name.tick();
                        self.seed.tick();
                    }

                    pub fn focus(&mut self, hit: Hit) {
                        self.name.focused = hit == Hit::name_field;
                        self.seed.focused = hit == Hit::seed_field && self.mode == Mode::create;
                    }

                    pub fn typeText(&mut self, value: &[u8]) {
                        if self.name.focused {
                            self.name.insert(value);
                        }
                        if self.seed.focused {
                            self.seed.insert(value);
                        }
                    }

                    pub fn backspace(&mut self) {
                        if self.name.focused {
                            self.name.backspace();
                        }
                        if self.seed.focused {
                            self.seed.backspace();
                        }
                    }
                }

                pub fn init(mode: Mode) -> State {
                    State {
                        mode,
                        ..Default::default()
                    }
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _state: &State,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(_ui: Ui, _state: &State) -> Result<()> {
                    Ok(())
                }

                pub fn seedFromText(text: &str, random_seed: i64) -> i64 {
                    let trimmed = text.trim();
                    if let Ok(value) = trimmed.parse::<i64>() {
                        return value;
                    }
                    if let Ok(value) = trimmed.parse::<u64>() {
                        return value as i64;
                    }
                    random_seed
                }
            }

            pub mod multiplayer {
                use super::*;

                pub const field_width: f32 = 200.0;
                pub const default_port: u16 = 25565;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    address_field,
                    connect,
                    cancel,
                }

                pub struct State {
                    pub address: text_field::TextField,
                }

                impl Default for State {
                    fn default() -> State {
                        State {
                            address: text_field::TextField {
                                focused: true,
                                charset: text_field::Charset::address,
                                ..Default::default()
                            },
                        }
                    }
                }

                impl State {
                    pub fn tick(&mut self) {
                        self.address.tick();
                    }

                    pub fn typeText(&mut self, value: &[u8]) {
                        self.address.insert(value);
                    }

                    pub fn backspace(&mut self) {
                        self.address.backspace();
                    }

                    pub fn canConnect(&self) -> bool {
                        !self.address.text().is_empty()
                    }
                }

                pub fn init(last_server: &[u8]) -> State {
                    let mut state = State::default();
                    let mut typed = [0u8; text_field::max_length];
                    let length = last_server.len().min(typed.len());
                    for (c, out) in last_server[..length].iter().zip(typed[..length].iter_mut()) {
                        *out = if *c == b'_' { b':' } else { *c };
                    }
                    let text = String::from_utf8_lossy(&typed[..length]).into_owned();
                    state.address.setText(&text);
                    state
                }

                pub struct Address {
                    pub host: String,
                    pub port: u16,
                }

                pub fn parseAddress(text: &[u8]) -> Address {
                    let text = String::from_utf8_lossy(text);
                    let trimmed = text.trim_matches(' ');

                    if trimmed.starts_with('[') {
                        if let Some(close) = trimmed.find(']') {
                            if close > 0 {
                                let host = &trimmed[1..close];
                                let rest = trimmed[close + 1..].trim_matches(' ');
                                if rest.starts_with(':') {
                                    return Address {
                                        host: host.to_owned(),
                                        port: parsePort(&rest[1..]),
                                    };
                                }
                                return Address {
                                    host: host.to_owned(),
                                    port: default_port,
                                };
                            }
                        }
                    }

                    let mut parts = trimmed.split(':');
                    let host = parts.next().unwrap_or(trimmed);
                    let port_text = match parts.next() {
                        Some(value) => value,
                        None => {
                            return Address {
                                host: trimmed.to_owned(),
                                port: default_port,
                            }
                        }
                    };
                    if parts.next().is_some() {
                        return Address {
                            host: trimmed.to_owned(),
                            port: default_port,
                        };
                    }
                    Address {
                        host: host.to_owned(),
                        port: parsePort(port_text),
                    }
                }

                fn parsePort(text: &str) -> u16 {
                    text.trim_matches(' ').parse().unwrap_or(default_port)
                }

                pub fn storedName<'a>(text: &[u8], out: &'a mut [u8]) -> &'a [u8] {
                    let mut begin = 0;
                    let mut end = text.len();
                    while begin < end && text[begin] == b' ' {
                        begin += 1;
                    }
                    while end > begin && text[end - 1] == b' ' {
                        end -= 1;
                    }
                    let trimmed = &text[begin..end];
                    let length = trimmed.len().min(out.len());
                    for (c, stored) in trimmed[..length].iter().zip(out[..length].iter_mut()) {
                        *stored = if *c == b':' { b'_' } else { *c };
                    }
                    &out[..length]
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _state: &State,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(_ui: Ui, _state: &mut State) -> Result<()> {
                    Ok(())
                }
            }

            pub mod achievements {
                use super::*;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    done,
                }

                #[derive(Default, Clone)]
                pub struct State {
                    scroll: f32,
                }

                impl State {
                    pub fn tick(&mut self) {}

                    pub fn drag(&mut self, _mouse_x: f32, _mouse_y: f32, _res: gui::Scaled, grabbing: bool) {
                        if !grabbing {
                            self.scroll = self.scroll.max(0.0);
                        }
                    }
                }

                pub fn hitAt(_mouse_x: f32, _mouse_y: f32, _res: gui::Scaled) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _state: &State,
                    _stats: &game::stats::Stats,
                    _progress: f32,
                    _now: f32,
                    _key: &str,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod stats {
                use super::*;

                #[derive(Clone, Copy, PartialEq, Eq, Default)]
                pub enum Tab {
                    #[default]
                    general,
                    blocks,
                    items,
                }

                impl Tab {
                    pub fn index(self) -> usize {
                        match self {
                            Tab::general => 0,
                            Tab::blocks => 1,
                            Tab::items => 2,
                        }
                    }
                }

                #[derive(Clone, Copy)]
                pub struct Sort {
                    pub column: usize,
                    pub ascending: bool,
                }

                #[derive(Default)]
                pub struct Scroll([f32; 3]);

                impl Scroll {
                    pub fn set(&mut self, tab: Tab, value: f32) {
                        self.0[tab.index()] = value;
                    }

                    pub fn get(&self, tab: Tab) -> f32 {
                        self.0[tab.index()]
                    }
                }

                #[derive(Default)]
                pub struct State {
                    pub tab: Tab,
                    pub scroll: Scroll,
                    pub sort: [Option<Sort>; 3],
                    pub pressed: Option<usize>,
                    blocks: Vec<u8>,
                    items: Vec<u8>,
                }

                impl State {
                    pub fn init(_gpa: Gpa, _source: &game::stats::Stats) -> Result<State> {
                        Ok(State::default())
                    }

                    pub fn deinit(&mut self, _gpa: Gpa) {
                        self.blocks.clear();
                        self.items.clear();
                    }

                    pub fn scrollOf(&self) -> f32 {
                        self.scroll.get(self.tab)
                    }
                }

                #[derive(Clone, Copy)]
                pub enum Hit {
                    done,
                    tab(Tab),
                    header(usize),
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _state: &State,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _state: &State,
                    _stats: &game::stats::Stats,
                ) -> Result<()> {
                    Ok(())
                }

                pub fn applySort(
                    state: &mut State,
                    _stats: &mut game::stats::Stats,
                    column: usize,
                ) {
                    state.sort[state.tab.index()] = Some(Sort {
                        column,
                        ascending: true,
                    });
                }

                pub fn clampScroll(_res: gui::Scaled, _state: &State, scroll: f32) -> f32 {
                    scroll.max(0.0)
                }

                pub fn dragScroll(_res: gui::Scaled, _state: &State, dy: f32) -> f32 {
                    -dy
                }

                pub fn scrollStep(_tab: Tab) -> f32 {
                    12.0
                }

                pub fn scrollbarAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _state: &State,
                ) -> bool {
                    false
                }
            }

            pub mod edit_sign {
                use super::*;

                pub const blink_ticks: i32 = 6;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    done,
                }

                #[derive(Clone, Copy)]
                pub struct State {
                    pub pos: BlockPos,
                    pub line: usize,
                    pub counter: i32,
                }

                impl Default for State {
                    fn default() -> State {
                        State { pos: BlockPos::new(0, 0, 0), line: 0, counter: 0 }
                    }
                }

                impl State {
                    pub fn tick(&mut self) {
                        self.counter = self.counter.wrapping_add(1);
                    }

                    pub fn previousLine(&mut self) {
                        self.line = (self.line + world::sign::line_count - 1) % world::sign::line_count;
                    }

                    pub fn nextLine(&mut self) {
                        self.line = (self.line + 1) % world::sign::line_count;
                    }
                }

                pub fn hitAt(_mouse_x: f32, _mouse_y: f32, _res: gui::Scaled) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _open: State,
                    _id: Block,
                    _meta: u8,
                    _sign: world::sign::Sign,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod furnace {
                use super::*;

                pub fn slots() -> Vec<container::Slot> {
                    let mut slots = vec![
                        container::Slot::new(56.0, 17.0).kind(container::SlotKind::furnace_input, 0),
                        container::Slot::new(56.0, 53.0).kind(container::SlotKind::furnace_fuel, 1),
                        container::Slot::new(116.0, 35.0).kind(container::SlotKind::furnace_output, 2),
                    ];
                    slots.extend(container::playerSlots(3, 84.0));
                    slots
                }

                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _furnace: &world::furnace::Furnace,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod chest {
                use super::*;

                pub const max_rows: u8 = 6;
                pub const max_slot_count: usize = max_rows as usize * 9 + container::player_slot_count;

                pub fn slots<'a>(
                    rows: u8,
                    buffer: &'a mut [container::Slot; max_slot_count],
                    _kind: Block,
                ) -> &'a [container::Slot] {
                    let mut count = 0;
                    for row in 0..rows {
                        for column in 0..9 {
                            buffer[count] = container::Slot::new(
                                8.0 + column as f32 * container::slot_pitch,
                                18.0 + row as f32 * container::slot_pitch,
                            )
                            .kind(container::SlotKind::chest, count);
                            count += 1;
                        }
                    }
                    let player_top = 18.0 + rows as f32 * container::slot_pitch + 14.0;
                    for slot in container::playerSlots(count, player_top) {
                        buffer[count] = slot;
                        count += 1;
                    }
                    &buffer[..count]
                }

                pub fn height(rows: u8) -> f32 {
                    114.0 + rows as f32 * container::slot_pitch
                }

                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _upper: &world::chest::Chest,
                    _lower: Option<&world::chest::Chest>,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }

                pub fn drawCargo(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _items: &[Option<game::ItemStack>],
                    _name: &str,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod dispenser {
                use super::*;

                pub fn slots() -> Vec<container::Slot> {
                    let mut slots = Vec::new();
                    for row in 0..3 {
                        for column in 0..3 {
                            slots.push(
                                container::Slot::new(
                                    62.0 + column as f32 * container::slot_pitch,
                                    17.0 + row as f32 * container::slot_pitch,
                                )
                                .kind(container::SlotKind::dispenser, slots.len()),
                            );
                        }
                    }
                    slots.extend(container::playerSlots(9, 84.0));
                    slots
                }

                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _open: &world::dispenser::Dispenser,
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod crafting {
                use super::*;

                pub fn slots() -> Vec<container::Slot> {
                    let mut slots = vec![
                        container::Slot::new(124.0, 35.0)
                            .kind(container::SlotKind::craft_result, 0),
                    ];
                    for row in 0..3 {
                        for column in 0..3 {
                            slots.push(
                                container::Slot::new(
                                    30.0 + column as f32 * container::slot_pitch,
                                    17.0 + row as f32 * container::slot_pitch,
                                )
                                .kind(container::SlotKind::craft_input, slots.len()),
                            );
                        }
                    }
                    slots.extend(container::playerSlots(10, 84.0));
                    slots
                }

                pub fn draw(
                    _ui: Ui,
                    _inventory: &game::Inventory,
                    _grid: [Option<game::ItemStack>; 9],
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod inventory {
                use super::*;

                pub fn slots() -> Vec<container::Slot> {
                    let mut slots = vec![
                        container::Slot::new(144.0, 36.0)
                            .kind(container::SlotKind::craft_result, 0),
                    ];
                    for row in 0..2 {
                        for column in 0..2 {
                            slots.push(
                                container::Slot::new(
                                    88.0 + column as f32 * container::slot_pitch,
                                    26.0 + row as f32 * container::slot_pitch,
                                )
                                .kind(container::SlotKind::craft_input, slots.len()),
                            );
                        }
                    }
                    for piece in 0..4 {
                        slots.push(
                            container::Slot::new(8.0, 8.0 + piece as f32 * container::slot_pitch)
                                .kind(container::SlotKind::armor, piece),
                        );
                    }
                    slots.extend(container::playerSlots(9, 84.0));
                    slots
                }

                pub fn draw(
                    _ui: Ui,
                    _biped: mob_model::Biped,
                    _inventory: &game::Inventory,
                    _grid: [Option<game::ItemStack>; 4],
                    _held: Option<game::ItemStack>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod confirm {
                use super::*;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Hit {
                    confirm,
                    cancel,
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _confirm_label: &str,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _title: &str,
                    _message: &str,
                    _confirm_label: &str,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod loading {
                use super::*;

                pub fn draw(
                    _ui: Ui,
                    _title: &str,
                    _subtitle: &str,
                    _progress: i32,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod death {
                use super::*;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Action {
                    respawn,
                    title_menu,
                }

                pub fn actionAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                ) -> Option<Action> {
                    None
                }

                pub fn draw(_ui: Ui) -> Result<()> {
                    Ok(())
                }
            }

            pub mod title {
                use super::*;

                #[derive(Clone, Copy, PartialEq, Eq)]
                pub enum Action {
                    singleplayer,
                    multiplayer,
                    texture_packs,
                    options,
                    quit,
                    github,
                }

                pub fn actionAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                ) -> Option<Action> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _splash: &str,
                    _now_ms: u64,
                    _github_icon: Option<Atlas>,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod select_world {
                use super::*;

                #[derive(Clone, Copy)]
                pub enum Hit {
                    entry(usize),
                    select,
                    rename,
                    delete,
                    create,
                    cancel,
                }

                pub const entry_height: f32 = 36.0;
                pub const double_click_ms: u64 = 250;

                pub fn isDoubleClick(
                    selected: Option<usize>,
                    index: usize,
                    now_ms: u64,
                    last_click_ms: u64,
                ) -> bool {
                    selected == Some(index) && now_ms.wrapping_sub(last_click_ms) < double_click_ms
                }

                pub fn scrollbarAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _count: usize,
                ) -> bool {
                    false
                }

                pub fn clampScroll(_res: gui::Scaled, _count: usize, scroll: f32) -> f32 {
                    scroll.max(0.0)
                }

                pub fn dragScroll(
                    _res: gui::Scaled,
                    _count: usize,
                    scroll: f32,
                    dy: f32,
                ) -> f32 {
                    (scroll - dy).max(0.0)
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _count: usize,
                    _scroll: f32,
                    _has_selection: bool,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _summaries: &[world::save::Summary],
                    _selected: Option<usize>,
                    _scroll: f32,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod texture_packs {
                use super::*;

                #[derive(Clone, Copy)]
                pub enum Hit {
                    entry(usize),
                    open_folder,
                    done,
                }

                pub const entry_height: f32 = 36.0;

                pub fn scrollbarAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _count: usize,
                ) -> bool {
                    false
                }

                pub fn clampScroll(_res: gui::Scaled, _count: usize, scroll: f32) -> f32 {
                    scroll.max(0.0)
                }

                pub fn dragScroll(
                    _res: gui::Scaled,
                    _count: usize,
                    scroll: f32,
                    dy: f32,
                ) -> f32 {
                    (scroll - dy).max(0.0)
                }

                pub fn hitAt(
                    _mouse_x: f32,
                    _mouse_y: f32,
                    _res: gui::Scaled,
                    _count: usize,
                    _scroll: f32,
                ) -> Option<Hit> {
                    None
                }

                pub fn draw(
                    _ui: Ui,
                    _packs: &[texture_pack::Pack],
                    _thumbnails: &[Atlas],
                    _selected: Option<usize>,
                    _scroll: f32,
                ) -> Result<()> {
                    Ok(())
                }
            }

            pub mod mojang {
                use super::*;

                pub const hold_ms: u64 = 1000;

                pub fn draw(_ui: Ui) -> Result<()> {
                    Ok(())
                }
            }
        }
    }
}

// === APP PORT ===

const ticks_per_second: f32 = 20.0;
const screen_width: i32 = 854;
const screen_height: i32 = 480;
const init_flags: sdl3::InitFlags = sdl3::InitFlags {
    video: true,
    audio: true,
    gamepad: true,
};
const fov_y_radians: f32 = 70.0 * std::f32::consts::PI / 180.0;
const near_plane: f32 = 0.05;
const far_plane: f32 = 1000.0;
const chunk_load_budget_ns: u64 = 8 * 1_000_000;
const chunk_stream_budget_ns: u64 = 4 * 1_000_000;
const spawn_position: Vec3 = Vec3::new(8.0, 90.0, 8.0);
const touch_dig_delay_ms: u64 = 180;
const touch_drag_slop: f32 = 12.0;
const max_touches: usize = 4;
const touch_split_hold_ms: u64 = 350;
const pad_dead_zone: f32 = 0.25;
const pad_trigger_press: f32 = 0.5;
const pad_trigger_release: f32 = 0.3;
const pad_look_speed: f32 = 1000.0;
const pad_cursor_speed: f32 = 1.2;
const pad_scroll_speed: f32 = 8.0;

// PORT-STUB: embedded image assets (icon/github/touch). The asset module is
// shimmed, so only the byte slices' existence is mirrored here.
const icon_png: &[u8] = &[];
const github_png: &[u8] = &[];
const touch_png: &[u8] = &[];

fn splashes() -> &'static [String] {
    static SPLASHES: OnceLock<Vec<String>> = OnceLock::new();
    SPLASHES.get_or_init(|| {
        let text = String::from_utf8_lossy(assets::title::splashes_txt::bytes);
        text.split(['\r', '\n'])
            .map(|line| line.trim_matches([' ', '\t']).to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    })
}

fn pick_splash(rand: &mut JavaRandom) -> &'static str {
    let list = splashes();
    let chosen = list[rand.next_int_bound(list.len() as i32) as usize].as_str();
    let now = match sdl3::time::Time::getCurrent() {
        Ok(now) => now,
        Err(_) => return chosen,
    };
    let date = match sdl3::time::DateTime::fromTime(now, true) {
        Ok(date) => date,
        Err(_) => return chosen,
    };
    let month = date.month as i32;
    if month == 11 && date.day == 9 {
        return "Happy birthday, ez!";
    }
    if month == 6 && date.day == 1 {
        return "Happy birthday, Notch!";
    }
    if month == 12 && date.day == 24 {
        return "Merry X-mas!";
    }
    if month == 1 && date.day == 1 {
        return "Happy new year!";
    }
    chosen
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TouchRole {
    #[default]
    none,
    r#move,
    button,
    world,
}

#[derive(Clone, Copy)]
struct Touch {
    id: u64,
    role: TouchRole,
    control: render::touch::Control,
    still_since_ms: u64,
    travel: f32,
    digging: bool,
}

impl Default for Touch {
    fn default() -> Touch {
        Touch {
            id: 0,
            role: TouchRole::none,
            control: render::touch::Control::r#move,
            still_since_ms: 0,
            travel: 0.0,
            digging: false,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct SlotPaint(u128);

impl SlotPaint {
    fn empty() -> SlotPaint {
        SlotPaint(0)
    }

    fn set(&mut self, index: usize) {
        self.0 |= 1 << index;
    }

    fn isSet(self, index: usize) -> bool {
        self.0 & (1 << index) != 0
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Keys {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    jump: bool,
    sneak: bool,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    title,
    select_world,
    create_world,
    multiplayer,
    texture_packs,
    confirm_delete,
    loading,
    playing,
}

const name_buffer_len: usize = 64;

struct NameBuffer {
    bytes: [u8; name_buffer_len],
    len: usize,
}

impl Default for NameBuffer {
    fn default() -> NameBuffer {
        NameBuffer {
            bytes: [0; name_buffer_len],
            len: 0,
        }
    }
}

impl NameBuffer {
    fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    fn set(&mut self, value: &[u8]) {
        self.len = value.len().min(self.bytes.len());
        self.bytes[..self.len].copy_from_slice(&value[..self.len]);
    }
}

#[derive(Clone, Copy)]
struct Loading {
    done: usize,
    total: usize,
    next: i32,
    center: [i32; 2],
    title: &'static str,
}

impl Default for Loading {
    fn default() -> Loading {
        Loading {
            done: 0,
            total: 0,
            next: 0,
            center: [0, 0],
            title: "Loading level",
        }
    }
}

const spawn_load_radius: i32 = 3;
const autosave_interval_ticks: u32 = 40;
const save_chunks_per_pass: usize = 24;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum OptionsParent {
    #[default]
    title,
    pause,
}

#[derive(Clone, Copy)]
struct Digging {
    pos: BlockPos,
    progress: f32,
    sound_ticks: u32,
}

pub struct AppState {
    gpa: Gpa,
    frame: Gpa,
    fps_capper: sdl3::extras::FramerateCapper,
    window: sdl3::video::Window,
    gl_context: sdl3::video::gl::Context,
    gl_procs: gl::ProcTable,
    textures: render::Textures,
    map_surface: render::map_render::Surface,
    texture_fx: render::TextureFx,
    sound: Option<audio::Manager>,
    colorizer: render::Colorizer,
    sky: render::SkyRenderer,
    font: render::Font,
    shader: render::Shader,
    level: game::Level,
    chunks: render::ChunkRenderer,
    timer: Timer,
    frame_started_ns: u64,
    chunk_stream_deadline_ns: u64,
    chunk_stream_cost_ns: u64,
    chunk_streamed_this_frame: bool,
    cloud_offset: u64,
    fog_brightness: f32,
    prev_fog_brightness: f32,
    chunks_drawn: u32,
    equip: render::held_item::Equip,
    player: game::Player,
    touches: [Touch; max_touches],
    touch_move: Option<[f32; 2]>,
    touch_origin: Option<[f32; 2]>,
    slot_press_since_ms: Option<u64>,
    slot_paint: Option<SlotPaint>,
    pad: Pad,
    keys: Keys,
    mouse_left_down: bool,
    last_held_swing_tick: u64,
    missed_click_cooldown: u32,
    digging: Option<Digging>,
    mouse_x: f32,
    mouse_y: f32,
    screen: Screen,
    splash: &'static str,
    github_icon: Option<render::Atlas>,
    touch_atlas: Option<render::Atlas>,
    mojang_until_ms: u64,
    inventory_open: bool,
    sign_edit: Option<render::screen::edit_sign::State>,
    workbench_open: bool,
    furnace_open: Option<BlockPos>,
    chest_open: Option<BlockPos>,
    dispenser_open: Option<BlockPos>,
    minecart_open: game::EntityId,
    paused: bool,
    dead: bool,
    options_open: bool,
    video_open: bool,
    controls_open: bool,
    rebinding: Option<game::Binding>,
    show_debug: bool,
    hide_gui: bool,
    screenshot_pending: bool,
    debug_graph: render::debug_graph::Samples,
    anaglyph_pass: render::anaglyph::Pass,
    third_person: bool,
    freecam: game::Freecam,
    frames_this_second: u32,
    chunk_updates_this_second: u32,
    debug_fps: u32,
    debug_chunk_updates: u32,
    debug_latched_ms: u64,
    options_parent: OptionsParent,
    dragging_slider: Option<render::screen::options::Slider>,
    dragging_scrollbar: bool,
    settings: game::Settings,
    held_stack: Option<game::ItemStack>,
    crafting_grid: [Option<game::ItemStack>; 4],
    workbench_grid: [Option<game::ItemStack>; 9],
    io: Io,
    base_path: String,
    base_dir: Dir,
    saves_dir: Dir,
    packs_dir: Dir,
    packs: Vec<render::texture_pack::Pack>,
    pack_thumbnails: Vec<render::Atlas>,
    pack_scroll: f32,
    save_handle: Option<world::save::Save>,
    open_folder: NameBuffer,
    open_name: NameBuffer,
    summaries: Vec<world::save::Summary>,
    selected_world: Option<usize>,
    last_list_click_ms: u64,
    list_scroll: f32,
    create_state: render::screen::create_world::State,
    multiplayer_state: render::screen::multiplayer::State,
    loading: Loading,
    dimension: world::Dimension,
    needs_spawn: bool,
    pending_portal: bool,
    ticks_since_save: u32,
    rain_sound_ticks: u32,
    pause_save_frames: u32,
    pause_ticks: u32,
    pause_saving: bool,
    link: Option<Box<Link>>,
    stats: game::stats::Stats,
    stats_sync_cooldown: i32,
    stats_open: bool,
    achievements_open: bool,
    achievements_view: render::screen::achievements::State,
    achievements_grabbing: bool,
    achievement_toast: render::achievement_toast::State,
    stats_view: render::screen::stats::State,
    chat: render::chat::State,
}

fn player_at_spawn() -> game::Player {
    let mut player = game::Player::spawn(spawn_position);
    player.inventory = starter_inventory();
    player
}

fn starter_inventory() -> game::Inventory {
    game::Inventory::default()
}

fn debug_stats(app_state: &AppState) -> render::debug_overlay::Stats {
    let loaded: u32 = app_state.chunks.loadedCount() as u32;
    let entities: u32 = app_state.level.entities.count() as u32;
    let memory = core::process::sample();
    render::debug_overlay::Stats {
        fps: app_state.debug_fps,
        chunk_updates: app_state.debug_chunk_updates,
        renderers_rendered: app_state.chunks_drawn,
        renderers_loaded: loaded,
        entities_rendered: entities,
        entities_total: entities,
        particles: (app_state.level.entities.particles.items.len()
            + app_state.level.entities.pickups.items.len()) as u32,
        chunk_cache: app_state.level.world_map.chunks.len() as u32,
        x: app_state.player.base.position.x,
        y: app_state.player.base.position.y,
        z: app_state.player.base.position.z,
        yaw: app_state.player.yaw,
        used_memory: memory.used,
        allocated_memory: memory.allocated,
        max_memory: memory.max,
    }
}

fn player_chunk_coord(app_state: &AppState) -> world::ChunkCoord {
    let centre = if app_state.freecam.active {
        app_state.freecam.position
    } else {
        app_state.player.base.position
    };
    let x: i32 = math_util::floor_double(centre.x);
    let z: i32 = math_util::floor_double(centre.z);
    world::ChunkCoord {
        x: x.div_euclid(world::chunk::width),
        z: z.div_euclid(world::chunk::width),
    }
}

fn view_radius(app_state: &AppState) -> i32 {
    render::ChunkRenderer::radiusFor(app_state.settings.render_distance.backingInt())
}

struct Pending {
    coord: world::ChunkCoord,
    distance: i64,
}

impl Pending {
    fn nearest_first(a: &Pending, b: &Pending) -> bool {
        a.distance < b.distance
    }
}

fn ensure_chunks_around_player(app_state: &mut AppState) -> Result<()> {
    let center = player_chunk_coord(app_state);
    let radius = view_radius(app_state);

    let mut pending: Vec<Pending> = Vec::new();

    let mut cx = center.x - radius - 1;
    while cx <= center.x + radius + 1 {
        let mut cz = center.z - radius - 1;
        while cz <= center.z + radius + 1 {
            if app_state.level.world_map.isDecorated(cx, cz) {
                if !app_state.chunks.hasMesh(cx, cz)
                    && neighborhood_decorated(&app_state.level.world_map, cx, cz)
                {
                    app_state.chunks.markDirty(app_state.gpa, cx, cz)?;
                }
                cz += 1;
                continue;
            }
            if app_state.link.is_some() {
                cz += 1;
                continue;
            }
            let dx: i64 = (cx - center.x) as i64;
            let dz: i64 = (cz - center.z) as i64;
            pending.push(Pending {
                coord: world::ChunkCoord { x: cx, z: cz },
                distance: dx * dx + dz * dz,
            });
            cz += 1;
        }
        cx += 1;
    }

    pending.sort_unstable_by(|a, b| {
        if Pending::nearest_first(a, b) {
            std::cmp::Ordering::Less
        } else if Pending::nearest_first(b, a) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });

    for entry in pending {
        loop {
            let started = sdl3::timer::getNanosecondsSinceInit();
            if app_state.chunk_streamed_this_frame
                && started.wrapping_add(app_state.chunk_stream_cost_ns)
                    > app_state.chunk_stream_deadline_ns
            {
                return Ok(());
            }

            let step = app_state.level.world_map.stepDecorate(
                &mut app_state.level.generator,
                entry.coord.x,
                entry.coord.z,
            )?;

            app_state.chunk_stream_cost_ns =
                sdl3::timer::getNanosecondsSinceInit().wrapping_sub(started);
            app_state.chunk_streamed_this_frame = true;
            if step != world::DecorateStep::generated {
                break;
            }
        }
        mark_meshable_around(app_state, entry.coord)?;
    }
    Ok(())
}

fn neighborhood_decorated(world_map: &world::World, chunk_x: i32, chunk_z: i32) -> bool {
    for dx in -1..=1 {
        for dz in -1..=1 {
            if !world_map.isDecorated(chunk_x + dx, chunk_z + dz) {
                return false;
            }
        }
    }
    true
}

fn mark_meshable_around(app_state: &mut AppState, coord: world::ChunkCoord) -> Result<()> {
    for dx in -1..=1 {
        for dz in -1..=1 {
            let cx = coord.x + dx;
            let cz = coord.z + dz;
            if app_state.chunks.hasMesh(cx, cz)
                || neighborhood_decorated(&app_state.level.world_map, cx, cz)
            {
                app_state.chunks.markDirty(app_state.gpa, cx, cz)?;
            }
        }
    }
    Ok(())
}

const persist_root: &str = "/rosebed";
const repository_url: &str = "https://github.com/mdmrk/rosebed";

#[cfg(target_arch = "wasm32")]
unsafe extern "C" {
    fn rosebed_persist();
}

fn persist() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        rosebed_persist();
    }
}

fn gl_get_proc_address(name: &CStr) -> Option<gl::Proc> {
    let proc = match sdl3::c::SDL_GL_GetProcAddress(name) {
        Some(proc) => proc,
        None => {
            eprintln!("GL proc unavailable: {}", name.to_string_lossy());
            return None;
        }
    };
    Some(proc as gl::Proc)
}

fn internal_storage_path() -> Result<String> {
    let path = match sdl3::c::SDL_GetAndroidInternalStoragePath() {
        Some(path) => path,
        None => return Err(Error::NoInternalStorage),
    };
    Ok(unsafe { CStr::from_ptr(path) }.to_string_lossy().into_owned())
}

fn set_icon(window: &mut sdl3::video::Window) -> Result<()> {
    let icon = sdl3::surface::Surface::initFromPngIo(Io::from_const_mem(icon_png), true)?;
    window.setIcon(&icon)
}

pub fn init(_init_data: sdl3::Init) -> Result<(AppState, sdl3::AppResult)> {
    if ANDROID {
        sdl3::hints::set(sdl3::hints::Hint::joystick_hidapi, "0")?;
    }
    sdl3::init(init_flags)?;

    if ANDROID || IOS {
        sdl3::hints::set(
            sdl3::hints::Hint::orientations,
            "LandscapeLeft LandscapeRight",
        )?;
    }
    if ANDROID {
        sdl3::hints::set(sdl3::hints::Hint::android_trap_back_button, "1")?;
    }

    sdl3::video::gl::setAttribute(sdl3::video::gl::Attr::depth_size, 24)?;
    sdl3::video::gl::setAttribute(sdl3::video::gl::Attr::context_major_version, 3)?;
    sdl3::video::gl::setAttribute(
        sdl3::video::gl::Attr::context_minor_version,
        if GLES { 0 } else { 3 },
    )?;
    sdl3::video::gl::setAttribute(
        sdl3::video::gl::Attr::context_profile_mask,
        if GLES {
            sdl3::video::gl::Profile::es.backingInt()
        } else {
            sdl3::video::gl::Profile::core.backingInt()
        },
    )?;

    let mut window = sdl3::video::Window::init(
        "Rosebed",
        screen_width,
        screen_height,
        sdl3::video::WindowOptions {
            open_gl: true,
            resizable: true,
            fill_document: WASM,
            fullscreen: ANDROID || IOS,
        },
    )?;

    if !WASM && !ANDROID && !IOS {
        if let Err(err) = set_icon(&mut window) {
            eprintln!("could not set the window icon: {err:?}");
        }
    }

    let mut gl_context = sdl3::video::gl::Context::init(&window)?;

    sdl3::mouse::setWindowRelativeMode(&mut window, false)?;

    let gpa = Gpa;
    let frame_arena = Arena::init(gpa);
    let io_threaded = ThreadedIo::init(gpa);
    let io = io_threaded.io();
    let base_path = if WASM {
        persist_root.to_owned()
    } else if ANDROID {
        internal_storage_path()?
    } else if IOS {
        sdl3::filesystem::getPrefPath("mdmrk", "rosebed")?
    } else {
        sdl3::filesystem::getBasePath()?
    };
    let base_dir = Dir;
    let saves_dir = world::save::openSavesDir(io, base_dir)?;
    let packs_dir = render::texture_pack::open(io, base_dir)?;

    let mut app_state = AppState {
        gpa,
        frame: frame_arena.allocator(),
        fps_capper: sdl3::extras::FramerateCapper::init(sdl3::extras::Mode::unlimited),
        window,
        gl_context,
        gl_procs: gl::ProcTable::default(),
        textures: render::Textures::default(),
        map_surface: render::map_render::Surface::default(),
        texture_fx: render::TextureFx::init(sdl3::timer::getNanosecondsSinceInit()),
        sound: None,
        colorizer: render::Colorizer,
        sky: render::SkyRenderer,
        font: render::Font,
        shader: render::Shader,
        level: game::Level {
            world_map: world::World::init(gpa),
            ..Default::default()
        },
        chunks: render::ChunkRenderer,
        timer: Timer::new(ticks_per_second, sdl3::timer::getNanosecondsSinceInit()),
        frame_started_ns: 0,
        chunk_stream_deadline_ns: 0,
        chunk_stream_cost_ns: 0,
        chunk_streamed_this_frame: false,
        cloud_offset: 0,
        fog_brightness: 0.0,
        prev_fog_brightness: 0.0,
        chunks_drawn: 0,
        equip: render::held_item::Equip::default(),
        player: player_at_spawn(),
        touches: [Touch::default(); max_touches],
        touch_move: None,
        touch_origin: None,
        slot_press_since_ms: None,
        slot_paint: None,
        pad: Pad::default(),
        keys: Keys::default(),
        mouse_left_down: false,
        last_held_swing_tick: 0,
        missed_click_cooldown: 0,
        digging: None,
        mouse_x: 0.0,
        mouse_y: 0.0,
        screen: Screen::title,
        splash: splashes()[0].as_str(),
        github_icon: None,
        touch_atlas: None,
        mojang_until_ms: 0,
        inventory_open: false,
        sign_edit: None,
        workbench_open: false,
        furnace_open: None,
        chest_open: None,
        dispenser_open: None,
        minecart_open: game::Entity::no_id,
        paused: false,
        dead: false,
        options_open: false,
        video_open: false,
        controls_open: false,
        rebinding: None,
        show_debug: false,
        hide_gui: false,
        screenshot_pending: false,
        debug_graph: render::debug_graph::Samples::default(),
        anaglyph_pass: None,
        third_person: false,
        freecam: game::Freecam::default(),
        frames_this_second: 0,
        chunk_updates_this_second: 0,
        debug_fps: 0,
        debug_chunk_updates: 0,
        debug_latched_ms: 0,
        options_parent: OptionsParent::title,
        dragging_slider: None,
        dragging_scrollbar: false,
        settings: game::Settings::default(),
        held_stack: None,
        crafting_grid: [None; 4],
        workbench_grid: [None; 9],
        io,
        base_path,
        base_dir,
        saves_dir,
        packs_dir,
        packs: Vec::new(),
        pack_thumbnails: Vec::new(),
        pack_scroll: 0.0,
        save_handle: None,
        open_folder: NameBuffer::default(),
        open_name: NameBuffer::default(),
        summaries: Vec::new(),
        selected_world: None,
        last_list_click_ms: 0,
        list_scroll: 0.0,
        create_state: render::screen::create_world::State::default(),
        multiplayer_state: render::screen::multiplayer::State::default(),
        loading: Loading::default(),
        dimension: world::Dimension::overworld,
        needs_spawn: false,
        pending_portal: false,
        ticks_since_save: 0,
        rain_sound_ticks: 0,
        pause_save_frames: 0,
        pause_ticks: 0,
        pause_saving: false,
        link: None,
        stats: game::stats::Stats::default(),
        stats_sync_cooldown: 0,
        stats_open: false,
        achievements_open: false,
        achievements_view: render::screen::achievements::State::default(),
        achievements_grabbing: false,
        achievement_toast: render::achievement_toast::State::default(),
        stats_view: render::screen::stats::State::default(),
        chat: render::chat::State::default(),
    };
    app_state.settings = game::options_file::load(gpa, io, base_dir);
    if app_state.settings.fullscreen {
        apply_fullscreen(&mut app_state);
    }
    if !app_state.gl_procs.init(gl_get_proc_address) {
        return Err(Error::GlInitFailed);
    }
    gl::makeProcTableCurrent(&app_state.gl_procs);
    gl::DepthFunc(gl::LEQUAL);

    app_state.stats =
        game::stats_file::load(gpa, io, base_dir, game::stats_file::default_username)?;

    app_state
        .level
        .world_map
        .rand
        .set_seed(sdl3::timer::getNanosecondsSinceInit() as i64);
    app_state.splash = pick_splash(&mut app_state.level.world_map.rand);

    let startup_pack = render::Textures::openArchive(
        gpa,
        io,
        packs_dir,
        app_state.settings.skin.text(),
    );
    app_state.textures = render::Textures::load(
        gpa,
        startup_pack.as_deref(),
        app_state.settings.anaglyph,
    )?;
    apply_texture_filtering(&mut app_state);
    app_state.map_surface = render::map_render::Surface::init();

    if WASM {
        app_state.github_icon = Some(render::Atlas::load(github_png, app_state.settings.anaglyph)?);
    }

    if TOUCH_UI {
        app_state.touch_atlas = Some(render::Atlas::load(touch_png, app_state.settings.anaglyph)?);
    }

    app_state.colorizer = render::Colorizer::load(gpa)?;

    app_state.font = render::Font::load(
        assets::font::default_png::bytes,
        app_state.settings.anaglyph,
    )?;

    app_state.texture_fx.loadSprites(
        assets::gui::items_png::bytes,
        assets::misc::dial_png::bytes,
    )?;

    app_state.shader = render::terrain_shader::init()?;

    render::screen::mojang::draw(ui_context(&app_state, gui_size(&app_state)))?;
    sdl3::video::gl::swapWindow(&mut app_state.window)?;
    app_state.mojang_until_ms =
        sdl3::timer::getMillisecondsSinceInit() + render::screen::mojang::hold_ms;

    app_state.sky = render::SkyRenderer::init(gpa)?;

    app_state.sound =
        audio::Manager::init(gpa, sdl3::timer::getNanosecondsSinceInit()).ok();
    if let Some(sound) = &mut app_state.sound {
        let resources = format!("{}/{}", app_state.base_path, audio::Manager::folder_name);
        sound.loadResources(gpa, io, &resources)?;
        sound.setVolumes(app_state.settings.sound_volume, app_state.settings.music_volume)?;
    }

    app_state.level.generator =
        world::Generator::init(gpa, world::Dimension::overworld, 0)?;

    Ok((app_state, sdl3::AppResult::Run))
}

const missed_click_ticks: u32 = 10;

fn attack_entity(app_state: &mut AppState, target: game::Target) -> Result<()> {
    let mut damage: i32 = 1;
    if let Some(stack) = app_state.player.inventory.selectedStack() {
        damage = match stack.id {
            world::StackId::Item(held) => held.damageVsEntity(),
            world::StackId::Block(_) => 1,
        };
    }
    if damage <= 0 {
        return Ok(());
    }
    if app_state.player.base.motion.y < 0.0 {
        damage += 1;
    }

    if let Some(link) = app_state.link.as_mut() {
        let id = target.id();
        return link.connection.reportUse(app_state.gpa, id, true);
    }

    if let game::Target::Painting(painting) = target {
        return game::interact::breakPainting(interact_context(app_state), painting);
    }

    let _ = app_state.level.entities.hurtTarget(
        &mut app_state.level.world_map,
        target,
        damage,
        game::DamageSource {
            position: app_state.player.base.position,
            player: app_state.player.base.id,
        },
    );
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::damage_dealt),
        damage,
    )?;
    Ok(())
}

fn click_left(app_state: &mut AppState) -> Result<()> {
    if app_state.freecam.active {
        return Ok(());
    }
    if app_state.missed_click_cooldown > 0 {
        return Ok(());
    }
    swing_arm(app_state);
    if let Some(target) = picked_entity(app_state)? {
        attack_entity(app_state, target)?;
        return Ok(());
    }
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => {
            app_state.missed_click_cooldown = missed_click_ticks;
            return Ok(());
        }
    };
    if app_state.digging.is_some() {
        return Ok(());
    }
    match app_state.level.world_map.getBlock(hit.pos) {
        Block::DOOR_WOOD => {
            world::block_update::toggleDoor(&mut app_state.level.world_map, hit.pos)?;
            apply_block_changes(app_state)?;
        }
        Block::TRAPDOOR => {
            world::block_update::toggleTrapdoor(&mut app_state.level.world_map, hit.pos)?;
            apply_block_changes(app_state)?;
        }
        Block::CAKE => game::interact::eatCakeSlice(interact_context(app_state), hit.pos)?,
        Block::LEVER | Block::BUTTON => {
            let _ = world::redstone::activate(&mut app_state.level.world_map, hit.pos)?;
            apply_block_changes(app_state)?;
        }
        Block::ORE_REDSTONE | Block::ORE_REDSTONE_GLOWING => {
            game::interact::lightRedstoneOre(interact_context(app_state), hit.pos)?
        }
        _ => {}
    }
    Ok(())
}

fn dig_step(app_state: &mut AppState) -> Result<()> {
    if !app_state.mouse_left_down {
        app_state.digging = None;
        return Ok(());
    }
    if app_state.missed_click_cooldown > 0 {
        return Ok(());
    }

    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => {
            app_state.digging = None;
            return Ok(());
        }
    };

    let restart = match app_state.digging {
        Some(digging) => digging.pos != hit.pos,
        None => true,
    };
    if restart {
        app_state.digging = Some(Digging {
            pos: hit.pos,
            progress: 0.0,
            sound_ticks: 0,
        });
        start_digging(app_state, hit)?;
    }

    let block_id = app_state.level.world_map.getBlock(hit.pos);
    let strength = block_id.strength(
        app_state.player.inventory.selectedStack(),
        app_state.player.digSpeedFactor(&app_state.level.world_map),
    );
    if strength <= 0.0 {
        return Ok(());
    }
    if strength >= 1.0 {
        break_block(app_state, hit.pos, block_id)?;
        apply_block_changes(app_state)?;
        return Ok(());
    }

    if let Some(digging) = &mut app_state.digging {
        digging.progress += strength;
    }
    let sound_ticks = app_state.digging.map(|digging| digging.sound_ticks).unwrap_or(0);
    if sound_ticks % 4 == 0 {
        let step_sound = block_id.stepSound();
        app_state.level.world_map.playSoundEffect(
            hit.pos.center(),
            step_sound.walk(),
            (step_sound.volume() + 1.0) / 8.0,
            step_sound.pitch() * 0.5,
        );
    }
    if let Some(digging) = &mut app_state.digging {
        digging.sound_ticks += 1;
    }
    let bounds = block_id.selectionBounds(app_state.level.world_map.getBlockMetadata(hit.pos));
    let tile = block_id.particleTile(app_state.level.world_map.getBlockMetadata(hit.pos));
    let tint = particle_tint(app_state, block_id, hit.pos);
    app_state.level.entities.spawnBlockHitParticle(
        app_state.gpa,
        hit.pos,
        hit.face,
        bounds,
        tile,
        tint,
        &mut app_state.level.world_map.rand,
    )?;
    if app_state.digging.map(|digging| digging.progress >= 1.0).unwrap_or(false) {
        break_block(app_state, hit.pos, block_id)?;
        apply_block_changes(app_state)?;
    }
    Ok(())
}

fn particle_tint(app_state: &AppState, id: world::Block, pos: BlockPos) -> [u8; 3] {
    if id == Block::GRASS {
        return [255, 255, 255];
    }
    let width = world::chunk::width;
    let chunk = match app_state
        .level
        .world_map
        .getChunk(pos.x.div_euclid(width), pos.z.div_euclid(width))
    {
        Some(chunk) => chunk,
        None => return [255, 255, 255],
    };
    let lx: u32 = pos.x.rem_euclid(width) as u32;
    let lz: u32 = pos.z.rem_euclid(width) as u32;
    render::chunk_mesher::blockTint(
        &app_state.colorizer,
        id,
        app_state.level.world_map.getBlockMetadata(pos),
        world::Side::up,
        chunk.getTemperature(lx, lz),
        chunk.getHumidity(lx, lz),
    )
}

fn mark_block_needs_update(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    app_state.chunks.markBlockDirty(app_state.gpa, pos.x, pos.z)
}

fn update_all_renderers(app_state: &mut AppState) -> Result<()> {
    app_state.chunks.markAllDirty(app_state.gpa)
}

fn play_note(
    app_state: &mut AppState,
    pos: BlockPos,
    _instrument: world::note::Instrument,
    pitch: u8,
) {
    let at = Vec3::new(
        pos.x as f64 + 0.5,
        pos.y as f64 + note_particle_lift,
        pos.z as f64 + 0.5,
    );
    let tone = pitch as f32 / note_tone_span;
    let particle = game::Particle::spawnNote(at, tone, &mut app_state.level.world_map.rand);
    let _ = app_state.level.entities.particles.append(app_state.gpa, particle);
}

const note_particle_lift: f64 = 1.2;
const note_tone_span: f32 = 24.0;

fn note_sink(_app_state: &mut AppState) -> world::NoteSink {
    world::NoteSink
}

fn world_access(_app_state: &mut AppState) -> world::Access {
    world::Access
}

fn click_sound(app_state: &mut AppState) {
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playSoundFx(assets::sounds::random::click, 1.0, 1.0);
    }
}

fn portal_sound(app_state: &mut AppState, name: assets::Sound) {
    let pitch = app_state.player.hurt_rand.next_float() * 0.4 + 0.8;
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playSoundFx(name, 1.0, pitch);
    }
}

fn aux_sfx_sink(_app_state: &mut AppState) -> world::AuxSfxSink {
    world::AuxSfxSink
}

fn play_aux_sfx(app_state: &mut AppState, effect: world::AuxSfx, pos: BlockPos, data: i32) {
    let world_map = &mut app_state.level.world_map;

    match effect {
        world::AuxSfx::dispenser_dispense => {
            world_map.playSoundEffect(pos.to_vec3(), assets::sounds::random::click, 1.0, 1.0)
        }
        world::AuxSfx::dispenser_fail => {
            world_map.playSoundEffect(pos.to_vec3(), assets::sounds::random::click, 1.0, 1.2)
        }
        world::AuxSfx::dispenser_launch => {
            world_map.playSoundEffect(pos.to_vec3(), assets::sounds::random::bow, 1.0, 1.2)
        }
        world::AuxSfx::door_toggle => {
            let sound = if world_map.rand.next_double() < 0.5 {
                assets::sounds::random::door_open
            } else {
                assets::sounds::random::door_close
            };
            let pitch = world_map.rand.next_float() * 0.1 + 0.9;
            world_map.playSoundEffect(pos.center(), sound, 1.0, pitch);
        }
        world::AuxSfx::fizz => world_map.playFizzAt(pos),
        world::AuxSfx::record_play => {
            let record: Option<world::Item> = if data > 0 && data <= u16::MAX as i32 {
                Some(world::Item(data as u8))
            } else {
                None
            };
            let name = record.and_then(|id| id.recordName());
            if let Some(sound) = &mut app_state.sound {
                let _ = sound.playStreaming(name, pos.to_vec3(), 1.0);
            }
        }
        world::AuxSfx::dispenser_smoke => {
            let dx: f64 = (data.rem_euclid(3) - 1) as f64;
            let dz: f64 = ((data / 3).rem_euclid(3) - 1) as f64;
            let muzzle = Vec3::new(
                pos.x as f64 + dx * 0.6 + 0.5,
                pos.y as f64 + 0.5,
                pos.z as f64 + dz * 0.6 + 0.5,
            );
            let _ = app_state.level.entities.puffDispenserSmoke(
                app_state.gpa,
                muzzle,
                dx,
                dz,
                &mut app_state.level.world_map.rand,
            );
        }
        world::AuxSfx::block_break => {
            let _ = break_effect(app_state, pos, data);
        }
    }
}

fn break_effect(app_state: &mut AppState, pos: BlockPos, data: i32) -> Result<()> {
    let broken: world::Block = world::Block::fromId(data as u8);
    let meta: u8 = (((data as u32) >> 8) & 0xF) as u8;
    if broken == world::Block::AIR {
        return Ok(());
    }

    let step_sound = broken.stepSound();
    app_state.level.world_map.playSoundEffect(
        pos.center(),
        step_sound.destroy(),
        (step_sound.volume() + 1.0) / 2.0,
        step_sound.pitch() * 0.8,
    );
    let tint = particle_tint(app_state, broken, pos);
    app_state.level.entities.spawnBlockDestroyParticles(
        app_state.gpa,
        pos,
        broken.particleTile(meta),
        tint,
        &mut app_state.level.world_map.rand,
    )?;
    Ok(())
}

fn sound_sink(_app_state: &mut AppState) -> world::SoundSink {
    world::SoundSink
}

fn within_earshot(at: Vec3, listener: Vec3, volume: f32) -> bool {
    let radius: f64 = audio::Manager::fade_distance as f64
        * (if volume > 1.0 { volume } else { 1.0 }) as f64;
    at.distance_squared_to(listener) < radius * radius
}

fn play_sound(
    app_state: &mut AppState,
    sound: assets::Sound,
    at: Vec3,
    volume: f32,
    pitch: f32,
) {
    if !within_earshot(at, listener_position(app_state), volume) {
        return;
    }
    if let Some(device) = &mut app_state.sound {
        let _ = device.playSound(sound, at, volume, pitch);
    }
}

fn play_record(app_state: &mut AppState, name: Option<&str>, pos: BlockPos) {
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playStreaming(name, pos.to_vec3(), 1.0);
    }
}

fn face_index(face: world::Side) -> u8 {
    match face {
        world::Side::down => 0,
        world::Side::up => 1,
        world::Side::north => 2,
        world::Side::south => 3,
        world::Side::west => 4,
        world::Side::east => 5,
    }
}

fn start_digging(app_state: &mut AppState, hit: game::raycast::Hit) -> Result<()> {
    if let Some(link) = app_state.link.as_mut() {
        return link
            .connection
            .reportDigStart(app_state.gpa, hit.pos, face_index(hit.face));
    }
    app_state.level.world_map.onBlockHit(hit.pos, hit.face);

    let punched = app_state.level.world_map.getBlock(hit.pos);
    if punched == world::Block::TNT && holding_flint_and_steel(app_state) {
        world::tnt::markLit(&mut app_state.level.world_map, hit.pos);
        return Ok(());
    }
    if punched != world::Block::NOTE_BLOCK {
        return Ok(());
    }
    world::note::onPunched(&mut app_state.level.world_map, hit.pos)
}

fn holding_flint_and_steel(app_state: &AppState) -> bool {
    let stack = match app_state.player.inventory.selectedStack() {
        Some(stack) => stack,
        None => return false,
    };
    stack.id.eql(world::StackId::Item(world::Item::FLINT_AND_STEEL))
}

fn break_effect_data(world_map: &world::World, pos: BlockPos, block_id: world::Block) -> i32 {
    let meta: u32 = world_map.getBlockMetadata(pos) as u32;
    (block_id.id() as u32 | meta << 8) as i32
}

fn break_block(app_state: &mut AppState, pos: BlockPos, block_id: world::Block) -> Result<()> {
    let effect_data = break_effect_data(&app_state.level.world_map, pos, block_id);
    app_state
        .level
        .world_map
        .playAuxSfx(world::AuxSfx::block_break, pos, effect_data);

    if let Some(link) = app_state.link.as_mut() {
        link.connection.reportDig(app_state.gpa, pos, 1)?;
        app_state.digging = None;
        wear_held_item(app_state, block_id)?;
        return Ok(());
    }

    let meta = app_state.level.world_map.getBlockMetadata(pos);
    let held = app_state.player.inventory.selectedStack();
    let harvested = block_id.harvestableWith(held);
    let lit_tnt = block_id == world::Block::TNT && world::tnt::isLit(meta);
    app_state
        .level
        .world_map
        .setBlockWithNotify(pos, world::Block::AIR)?;
    if lit_tnt {
        world::tnt::primeByPlayer(&mut app_state.level.world_map, pos)?;
    }
    spill_furnace(app_state, pos)?;
    spill_dispenser(app_state, pos)?;
    eject_broken_jukebox(app_state, pos)?;
    close_broken_chest(app_state, pos)?;
    let _ = app_state.level.world_map.removeSign(pos);
    let _ = app_state.level.world_map.removeNote(pos);
    app_state.digging = None;
    wear_held_item(app_state, block_id)?;

    if harvested {
        app_state.stats.mine(app_state.gpa, block_id)?;
        let dropped = if lit_tnt {
            None
        } else {
            block_id.harvestDrop(meta, held, &mut app_state.level.world_map.rand)
        };
        if let Some(dropped) = dropped {
            spawn_dropped_item(
                app_state,
                pos,
                game::ItemStack::withMeta(dropped.id, dropped.count, dropped.meta),
            )?;
        }
        if !lit_tnt {
            let mut extra: [world::Stack; 3] = [world::Stack::default(); 3];
            let drops: Vec<world::Stack> = block_id
                .bonusDrops(meta, &mut app_state.level.world_map.rand, &mut extra)
                .to_vec();
            for dropped in drops {
                spawn_dropped_item(
                    app_state,
                    pos,
                    game::ItemStack::withMeta(dropped.id, dropped.count, dropped.meta),
                )?;
            }
        }
    }
    Ok(())
}

fn spill_furnace(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let mut removed = match app_state.level.world_map.removeFurnace(pos) {
        Some(furnace) => furnace,
        None => return Ok(()),
    };

    if let Some(open) = app_state.furnace_open {
        if open.x == pos.x && open.y == pos.y && open.z == pos.z {
            close_container(app_state)?;
        }
    }

    for index in 0..world::furnace::slot_count {
        let stack = match removed.slot(index) {
            Some(stack) => *stack,
            None => continue,
        };
        spawn_dropped_item(app_state, pos, stack)?;
    }
    Ok(())
}

fn spill_dispenser(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let mut removed = match app_state.level.world_map.removeDispenser(pos) {
        Some(dispenser) => dispenser,
        None => return Ok(()),
    };

    if let Some(open) = app_state.dispenser_open {
        if open.x == pos.x && open.y == pos.y && open.z == pos.z {
            close_container(app_state)?;
        }
    }

    for index in 0..world::dispenser::slot_count {
        let stack = match removed.slot(index) {
            Some(stack) => *stack,
            None => continue,
        };
        spawn_dropped_item(app_state, pos, stack)?;
    }
    Ok(())
}

fn eject_broken_jukebox(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let removed = match app_state.level.world_map.removeJukebox(pos) {
        Some(removed) => removed,
        None => return Ok(()),
    };
    let record = match removed.record {
        Some(record) => record,
        None => return Ok(()),
    };
    app_state.level.entities.ejectRecord(
        app_state.gpa,
        pos,
        game::ItemStack::new(world::StackId::Item(record), 1),
        &mut app_state.level.world_map.rand,
    )
}

fn close_broken_chest(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let open = match app_state.chest_open {
        Some(open) => open,
        None => return Ok(()),
    };
    if pos.y != open.y {
        return Ok(());
    }
    let reach = (pos.x - open.x).abs() + (pos.z - open.z).abs();
    if reach > 1 {
        return Ok(());
    }
    close_container(app_state)
}

fn drop_selected_item(app_state: &mut AppState) -> Result<()> {
    let selected = app_state.player.inventory.selected;
    let mut stack = match app_state.player.inventory.slots[selected as usize] {
        Some(stack) => stack,
        None => return Ok(()),
    };
    app_state.level.entities.throwFromPlayer(
        app_state.gpa,
        &mut app_state.player,
        game::ItemStack::withMeta(stack.id, 1, stack.meta),
        &mut app_state.level.world_map.rand,
    )?;
    stack.count -= 1;
    app_state.player.inventory.slots[selected as usize] = if stack.count == 0 {
        None
    } else {
        Some(stack)
    };
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::drop),
        1,
    )
}

fn drop_held_stack(app_state: &mut AppState, click_type: game::Click) -> Result<()> {
    let thrown = match game::Window::throwCarried(click_type, &mut app_state.held_stack) {
        Some(thrown) => thrown,
        None => return Ok(()),
    };
    app_state.level.entities.throwFromPlayer(
        app_state.gpa,
        &mut app_state.player,
        thrown,
        &mut app_state.level.world_map.rand,
    )?;
    if app_state.link.is_none() {
        app_state.stats.add(
            app_state.gpa,
            game::stats::Stat::General(game::stats::General::drop),
            1,
        )?;
    }
    Ok(())
}

fn current_window(app_state: &mut AppState) -> game::Window {
    let mut window: game::Window = game::Window::default();

    if let Some(fire) = opened_furnace(app_state) {
        window.add(game::AddSlot::new(&fire.input));
        window.add(game::AddSlot::new(&fire.fuel));
        window.add(game::AddSlot::new(&fire.output).kind(game::SlotKind::output));
        window.store_count = window.count;
    } else if let Some(mut open) = opened_chest(app_state) {
        window.addStore(&mut open.upper.items, world::Block::CHEST);
        if let Some(mut lower) = open.lower {
            window.addStore(&mut lower.items, world::Block::CHEST);
        }
    } else if let Some(mut trap) = opened_dispenser(app_state) {
        window.addStore(&mut trap.items, world::Block::CHEST);
    } else if let Some(mut cart) = opened_minecart(app_state) {
        window.addStore(&mut cart.items, world::Block::CHEST);
    } else if app_state.workbench_open {
        window.addGrid(&mut app_state.workbench_grid, game::Window::workbench_side);
    } else {
        window.addGrid(&mut app_state.crafting_grid, game::Window::crafting_side);
        for piece in 0..game::Inventory::armor_size {
            window.add(
                game::AddSlot::new(&app_state.player.inventory.armor[piece])
                    .kind(game::SlotKind::armor)
                    .armor(world::item::ArmorSlot::fromBackingInt(piece as u8)),
            );
        }
    }

    window.addPlayer(&app_state.player.inventory);
    window
}

fn mint_crafted_map(app_state: &mut AppState, window: &mut game::Window) -> Result<()> {
    if app_state.link.is_some() {
        return Ok(());
    }
    if window.grid.is_empty() {
        return Ok(());
    }

    let result = match game::crafting::findMatch(&window.grid, window.grid_side) {
        Some(result) => result,
        None => return Ok(()),
    };
    if !result.id.eql(world::StackId::Item(world::Item::MAP)) {
        return Ok(());
    }

    let id = app_state.level.world_map.nextMapId()?;
    window.minted_map = id;

    let data = app_state.level.world_map.mapData(id)?;
    data.center_x = math_util::floor_double(app_state.player.base.position.x);
    data.center_z = math_util::floor_double(app_state.player.base.position.z);
    data.scale = world::map::default_scale;
    data.dimension = app_state.dimension;
    data.markDirty();
    Ok(())
}

fn container_click_at(
    app_state: &mut AppState,
    aimed: i16,
    click_type: game::Click,
    shift: bool,
) -> Result<()> {
    if aimed == no_window_slot {
        return Ok(());
    }

    let mut window = current_window(app_state);
    if window.count == 0 {
        return Ok(());
    }
    mint_crafted_map(app_state, &mut window)?;

    let outcome = window.click(aimed, click_type, shift, &mut app_state.held_stack);

    if let Some(stack) = outcome.thrown {
        app_state.level.entities.throwFromPlayer(
            app_state.gpa,
            &mut app_state.player,
            stack,
            &mut app_state.level.world_map.rand,
        )?;
        if app_state.link.is_none() {
            app_state.stats.add(
                app_state.gpa,
                game::stats::Stat::General(game::stats::General::drop),
                1,
            )?;
        }
    }

    if let Some(made) = outcome.crafted {
        if app_state.link.is_none() {
            app_state.stats.craft(app_state.gpa, made.id, made.count)?;
        }
        if let Some(earned) = game::achievements::forCrafted(made.id) {
            award_achievement(app_state, earned)?;
        }
    }

    if let Some(made) = outcome.smelted {
        app_state.stats.craft(app_state.gpa, made.id, made.count)?;
        if let Some(earned) = game::achievements::forSmelted(made.id) {
            award_achievement(app_state, earned)?;
        }
    }
    Ok(())
}

fn shift_held() -> bool {
    let mods = sdl3::keyboard::getModState();
    mods.left_shift || mods.right_shift
}

fn open_container_click_at(app_state: &mut AppState, click_type: game::Click) -> Result<()> {
    let shift = shift_held();
    let aimed = aimed_open_slot(app_state);
    container_click_at(app_state, aimed, click_type, shift)?;
    report_window_click(app_state, aimed, click_type, shift)
}

fn aimed_open_slot(app_state: &mut AppState) -> i16 {
    if app_state.furnace_open.is_some() {
        let layout = render::screen::furnace::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::height);
    } else if let Some(open) = opened_chest(app_state) {
        let rows = open.rows();
        let mut buffer =
            [render::screen::container::Slot::default(); render::screen::chest::max_slot_count];
        let layout = render::screen::chest::slots(rows, &mut buffer, Block::CHEST);
        let aimed = aimed_window_slot(app_state, layout, render::screen::chest::height(rows));
        return aimed;
    } else if opened_dispenser(app_state).is_some() {
        let layout = render::screen::dispenser::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::height);
    } else if opened_minecart(app_state).is_some() {
        let mut buffer =
            [render::screen::container::Slot::default(); render::screen::chest::max_slot_count];
        let layout = render::screen::chest::slots(
            game::Minecart::chest_rows,
            &mut buffer,
            Block::AIR,
        );
        let aimed =
            aimed_window_slot(app_state, layout, render::screen::chest::height(game::Minecart::chest_rows));
        return aimed;
    } else if app_state.workbench_open {
        let layout = render::screen::crafting::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::height);
    } else {
        let layout = render::screen::inventory::slots();
        return aimed_window_slot(app_state, &layout, render::screen::container::height);
    }
}

fn aimed_window_slot(
    app_state: &AppState,
    slots: &[render::screen::container::Slot],
    box_height: f32,
) -> i16 {
    let gui = gui_size(app_state);
    if let Some(index) =
        render::screen::container::slotAt(slots, app_state.mouse_x, app_state.mouse_y, gui, box_height)
    {
        return index as i16;
    }
    if render::screen::container::isOutside(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        box_height,
    ) {
        return remote::Connection::outside_slot;
    }
    no_window_slot
}

const no_window_slot: i16 = i16::MIN;

fn report_window_click(
    app_state: &mut AppState,
    slot: i16,
    click_type: game::Click,
    shift: bool,
) -> Result<()> {
    if slot == no_window_slot {
        return Ok(());
    }
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return Ok(()),
    };
    link.connection.reportWindowClick(
        app_state.gpa,
        slot,
        click_type == game::Click::right,
        shift,
        app_state.held_stack,
    )?;
    link.connection.carried = app_state.held_stack;
    link.connection.crafting = app_state.crafting_grid;
    link.connection.workbench = app_state.workbench_grid;
    Ok(())
}

fn adopt_server_window(app_state: &mut AppState) {
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return,
    };
    app_state.held_stack = link.connection.carried;
    app_state.crafting_grid = link.connection.crafting;
    app_state.workbench_grid = link.connection.workbench;
}

fn drop_grid(app_state: &mut AppState, grid: &mut [Option<game::ItemStack>]) -> Result<()> {
    for index in 0..grid.len() {
        let stack = match grid[index] {
            Some(stack) => stack,
            None => continue,
        };
        app_state.level.entities.throwFromPlayer(
            app_state.gpa,
            &mut app_state.player,
            stack,
            &mut app_state.level.world_map.rand,
        )?;
        grid[index] = None;
        app_state.stats.add(
            app_state.gpa,
            game::stats::Stat::General(game::stats::General::drop),
            1,
        )?;
    }
    Ok(())
}

fn container_open(app_state: &AppState) -> bool {
    app_state.inventory_open
        || app_state.workbench_open
        || app_state.furnace_open.is_some()
        || app_state.chest_open.is_some()
        || app_state.dispenser_open.is_some()
        || app_state.minecart_open != game::Entity::no_id
        || app_state.sign_edit.is_some()
}

fn open_sign_editor(app_state: &mut AppState, pos: BlockPos) {
    app_state.sign_edit = Some(render::screen::edit_sign::State {
        pos,
        ..Default::default()
    });
    let _ = sdl3::keyboard::startTextInput(&mut app_state.window);
    let _ = update_mouse_mode(app_state);
}

fn close_sign_editor(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        if let Some(open) = app_state.sign_edit {
            let post = app_state.level.world_map.signAt(open.pos).cloned();
            if let Some(post) = post {
                if let Some(link) = app_state.link.as_mut() {
                    let _ = link.connection.reportSign(app_state.gpa, open.pos, &post);
                }
            }
        }
    }
    app_state.sign_edit = None;
    sdl3::keyboard::stopTextInput(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn edited_sign(app_state: &mut AppState) -> Option<&mut world::sign::Sign> {
    let open = match app_state.sign_edit {
        Some(open) => open,
        None => return None,
    };
    app_state.level.world_map.signAt(open.pos)
}

fn world_focused(app_state: &AppState) -> bool {
    app_state.screen == Screen::playing
        && !container_open(app_state)
        && !app_state.paused
        && !app_state.dead
        && !app_state.options_open
        && !app_state.chat.open
}

fn update_mouse_mode(app_state: &mut AppState) -> Result<()> {
    let relative = !TOUCH_UI && world_focused(app_state);
    sdl3::mouse::setWindowRelativeMode(&mut app_state.window, relative)
}

fn close_container(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        if let Some(link) = app_state.link.as_mut() {
            let _ = link.connection.reportCloseWindow(app_state.gpa);
        }
        app_state.inventory_open = false;
        app_state.workbench_open = false;
        app_state.furnace_open = None;
        app_state.chest_open = None;
        app_state.dispenser_open = None;
        app_state.minecart_open = game::Entity::no_id;
        return update_mouse_mode(app_state);
    }

    app_state.inventory_open = false;
    app_state.workbench_open = false;
    app_state.furnace_open = None;
    app_state.chest_open = None;
    app_state.dispenser_open = None;
    app_state.minecart_open = game::Entity::no_id;
    update_mouse_mode(app_state)?;
    drop_held_stack(app_state, game::Click::left)?;
    let mut crafting_grid = app_state.crafting_grid;
    drop_grid(app_state, &mut crafting_grid)?;
    app_state.crafting_grid = crafting_grid;
    let mut workbench_grid = app_state.workbench_grid;
    drop_grid(app_state, &mut workbench_grid)?;
    app_state.workbench_grid = workbench_grid;
    Ok(())
}

fn open_workbench(app_state: &mut AppState) -> Result<()> {
    app_state.workbench_open = true;
    update_mouse_mode(app_state)
}

fn open_furnace(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let _ = app_state.level.world_map.addFurnace(pos);
    app_state.furnace_open = Some(pos);
    update_mouse_mode(app_state)
}

fn opened_furnace(app_state: &mut AppState) -> Option<world::furnace::Furnace> {
    let pos = app_state.furnace_open?;
    app_state.level.world_map.furnaceAt(pos).cloned()
}

fn opened_minecart(app_state: &mut AppState) -> Option<game::Minecart> {
    if app_state.minecart_open == game::Entity::no_id {
        return None;
    }
    app_state.level.entities.minecartById(app_state.minecart_open).cloned()
}

fn open_dispenser(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let _ = app_state.level.world_map.addDispenser(pos);
    app_state.dispenser_open = Some(pos);
    update_mouse_mode(app_state)
}

fn opened_dispenser(app_state: &mut AppState) -> Option<world::dispenser::Dispenser> {
    let pos = app_state.dispenser_open?;
    if app_state.level.world_map.getBlock(pos) != Block::DISPENSER {
        return None;
    }
    app_state.level.world_map.dispenserAt(pos).cloned()
}

fn open_chest(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    if app_state.level.world_map.chestIsBlocked(pos) {
        return Ok(());
    }

    let pair = app_state.level.world_map.chestPairAt(pos);
    let _ = app_state.level.world_map.addChest(pair.upper);
    if let Some(lower) = pair.lower {
        let _ = app_state.level.world_map.addChest(lower);
    }

    app_state.chest_open = Some(pos);
    update_mouse_mode(app_state)
}

pub struct OpenChest {
    pub upper: world::chest::Chest,
    pub lower: Option<world::chest::Chest>,
}

impl OpenChest {
    fn rows(&self) -> u8 {
        if self.lower.is_none() {
            world::chest::rows
        } else {
            world::chest::rows * 2
        }
    }
}

fn opened_chest(app_state: &mut AppState) -> Option<OpenChest> {
    let pos = app_state.chest_open?;
    let world_map = &mut app_state.level.world_map;
    if world_map.getBlock(pos) != Block::CHEST {
        return None;
    }

    let pair = world_map.chestPairAt(pos);
    let upper = world_map.chestAt(pair.upper).cloned()?;
    let half = match pair.lower {
        Some(half) => half,
        None => {
            return Some(OpenChest { upper, lower: None });
        }
    };
    let lower = world_map.chestAt(half).cloned()?;
    Some(OpenChest {
        upper,
        lower: Some(lower),
    })
}

fn toggle_inventory(app_state: &mut AppState) -> Result<()> {
    if container_open(app_state) {
        close_container(app_state)?;
        return Ok(());
    }
    app_state.inventory_open = true;
    award_achievement(app_state, game::achievements::Id::open_inventory)?;
    update_mouse_mode(app_state)
}

fn toggle_pause(app_state: &mut AppState) -> Result<()> {
    app_state.paused = !app_state.paused;
    if app_state.paused {
        app_state.pause_save_frames = 0;
        app_state.pause_ticks = 0;
        app_state.pause_saving = true;
    }
    update_mouse_mode(app_state)
}

fn step_pause_save(app_state: &mut AppState) -> Result<()> {
    if app_state.save_handle.is_none() {
        app_state.pause_saving = false;
        return Ok(());
    }
    if app_state.pause_save_frames == 0 {
        save_level(app_state)?;
        app_state.level.world_map.beginSaveRound()?;
    }
    app_state.pause_save_frames += 1;
    app_state.pause_saving = app_state
        .level
        .world_map
        .saveQueuedChunks(save_chunks_per_pass)?
        > 0;
    Ok(())
}

fn kill_player(app_state: &mut AppState) -> Result<()> {
    app_state.dead = true;
    app_state.level.setOccupantActive(false);
    if container_open(app_state) {
        close_container(app_state)?;
    }
    app_state.keys = Keys::default();
    app_state.mouse_left_down = false;
    app_state.digging = None;
    update_mouse_mode(app_state)?;

    if app_state.link.is_some() {
        return Ok(());
    }
    drop_inventory_on_death(app_state)?;
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::deaths),
        1,
    )?;
    Ok(())
}

fn drop_inventory_on_death(app_state: &mut AppState) -> Result<()> {
    for index in 0..app_state.player.inventory.slots.len() {
        let stack = app_state.player.inventory.slots[index];
        app_state.player.inventory.slots[index] = scatter_slot_on_death(app_state, stack)?;
    }
    for index in 0..game::Inventory::armor_size {
        let stack = app_state.player.inventory.armor[index];
        app_state.player.inventory.armor[index] = scatter_slot_on_death(app_state, stack)?;
    }
    Ok(())
}

fn scatter_slot_on_death(
    app_state: &mut AppState,
    stack: Option<game::ItemStack>,
) -> Result<Option<game::ItemStack>> {
    let stack = match stack {
        Some(stack) => stack,
        None => return Ok(None),
    };
    app_state.level.entities.scatterFromPlayer(
        app_state.gpa,
        &mut app_state.player,
        stack,
        &mut app_state.level.world_map.rand,
    )?;
    Ok(None)
}

fn respawn_player(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        if let Some(link) = app_state.link.as_mut() {
            link.connection.reportRespawn(app_state.gpa)?;
        }
        app_state.dead = false;
        app_state.level.setOccupantActive(true);
        return update_mouse_mode(app_state);
    }

    if let Some(bed) = app_state.player.spawn_point {
        if let Some(spot) = world::block_update::bedRespawnSpot(
            &mut app_state.level.world_map,
            BlockPos::new(bed[0], bed[1], bed[2]),
            0.0,
        ) {
            let placement = spawn_placement(&app_state.level.world_map, spot);
            app_state.player.respawn(placement);
            app_state.dead = false;
            app_state.level.setOccupantActive(true);
            return update_mouse_mode(app_state);
        }
        app_state.chat.addMessage(app_state.font, bed_not_valid_line);
        app_state.player.spawn_point = None;
    }

    adjust_spawn_location(app_state)?;
    let placement = spawn_placement(&app_state.level.world_map, app_state.level.spawn);
    app_state.player.respawn(placement);
    app_state.dead = false;
    app_state.level.setOccupantActive(true);
    update_mouse_mode(app_state)
}

fn death_screen_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let action = match render::screen::death::actionAt(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(action) => action,
        None => return Ok(()),
    };
    click_sound(app_state);
    match action {
        render::screen::death::Action::respawn => respawn_player(app_state),
        render::screen::death::Action::title_menu => quit_to_title(app_state),
    }
}

fn open_chat(app_state: &mut AppState) -> Result<()> {
    app_state.chat.openInput();
    app_state.keys = Keys::default();
    sdl3::keyboard::startTextInput(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn close_chat(app_state: &mut AppState) -> Result<()> {
    app_state.chat.closeInput();
    sdl3::keyboard::stopTextInput(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn send_chat(app_state: &mut AppState) -> Result<()> {
    let trimmed = app_state.chat.message().trim_matches(' ').to_owned();
    if !trimmed.is_empty() {
        if trimmed.starts_with('/') {
            run_command(app_state, trimmed.as_bytes())?;
        } else if app_state.link.is_some() {
            if let Some(link) = app_state.link.as_mut() {
                link.connection.say(app_state.gpa, &trimmed)?;
            }
        } else {
            let line = format!("<{}> {}", game::stats_file::default_username, trimmed);
            app_state.chat.addMessage(app_state.font, line);
        }
        app_state.chat.pushHistory(&trimmed);
    }
    close_chat(app_state)
}

fn resource_name(stack: world::Stack) -> &'static str {
    let named = stack.displayName();
    if !named.is_empty() {
        return named;
    }
    stack.id.tagName()
}

fn reply(app_state: &mut AppState, message: String) {
    app_state.chat.addMessage(app_state.font, message);
}

fn take_screenshot(app_state: &mut AppState, width: gl::sizei, height: gl::sizei) {
    let mut name_buf = [0u8; render::screenshot::max_name_len];
    match render::screenshot::save(
        app_state.gpa,
        app_state.io,
        app_state.base_dir,
        width as u32,
        height as u32,
        &mut name_buf,
    ) {
        Ok(name) => reply(
            app_state,
            format!("{}{}", render::screenshot::saved_prefix, name),
        ),
        Err(err) => reply(
            app_state,
            format!("{}{:?}", render::screenshot::failed_prefix, err),
        ),
    }
}

fn looked_at_position(app_state: &mut AppState) -> Vec3 {
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return app_state.player.base.position,
    };

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    Vec3::new(
        target.pos.x as f64 + 0.5,
        target.pos.y as f64,
        target.pos.z as f64 + 0.5,
    )
}

fn run_command(app_state: &mut AppState, line: &[u8]) -> Result<()> {
    match game::commands::parse(line) {
        game::commands::Command::nothing => {}
        game::commands::Command::help => {
            for help_line in game::commands::help_lines {
                app_state.chat.addMessage(app_state.font, *help_line);
            }
        }
        game::commands::Command::freecam => {
            if app_state.freecam.active {
                app_state.freecam.leave();
                app_state
                    .chat
                    .addMessage(app_state.font, game::commands::freecam_off_line);
            } else {
                let eye = app_state.player.eyePosition();
                app_state
                    .freecam
                    .enter(eye, app_state.player.yaw, app_state.player.pitch);
                app_state.digging = None;
                app_state.mouse_left_down = false;
                app_state
                    .chat
                    .addMessage(app_state.font, game::commands::freecam_on_line);
            }
        }
        game::commands::Command::fly => {
            app_state.player.flying = !app_state.player.flying;
            app_state.chat.addMessage(
                app_state.font,
                if app_state.player.flying {
                    game::commands::fly_on_line
                } else {
                    game::commands::fly_off_line
                },
            );
        }
        game::commands::Command::kill => {
            app_state.player.kill();
            app_state
                .chat
                .addMessage(app_state.font, game::commands::kill_line);
        }
        game::commands::Command::clear => {
            let mut removed = app_state.player.inventory.clear();
            if let Some(stack) = app_state.held_stack {
                removed += stack.count as u32;
                app_state.held_stack = None;
            }
            reply(app_state, format!("Cleared {removed} items"));
        }
        game::commands::Command::achievement(asked) => {
            let mut touched: u32 = 0;
            match asked.method {
                game::commands::AchievementMethod::grant => match asked.target {
                    game::commands::AchievementTarget::everything => {
                        for id in game::achievements::Id::values() {
                            touched += grant_achievement(app_state, *id)?;
                        }
                    }
                    game::commands::AchievementTarget::one(id) => {
                        touched += grant_achievement(app_state, id)?;
                    }
                },
                game::commands::AchievementMethod::revoke => match asked.target {
                    game::commands::AchievementTarget::everything => {
                        for id in game::achievements::Id::values() {
                            if app_state.stats.revoke(*id) {
                                touched += 1;
                            }
                        }
                    }
                    game::commands::AchievementTarget::one(id) => {
                        for other in game::achievements::Id::values() {
                            if *other != id && !other.descendsFrom(id) {
                                continue;
                            }
                            if app_state.stats.revoke(*other) {
                                touched += 1;
                            }
                        }
                    }
                },
            }
            reply(
                app_state,
                format!(
                    "{} {touched} achievements",
                    if asked.method == game::commands::AchievementMethod::grant {
                        "Granted"
                    } else {
                        "Revoked"
                    }
                ),
            );
        }
        game::commands::Command::fill(box_) => {
            let mut placed: u32 = 0;
            for y in box_.from.y..=box_.to.y {
                if y < 0 || y >= world::chunk::height {
                    continue;
                }
                for x in box_.from.x..=box_.to.x {
                    for z in box_.from.z..=box_.to.z {
                        let pos = BlockPos::new(x, y, z);
                        if app_state.level.world_map.getBlock(pos) == box_.id {
                            continue;
                        }
                        app_state.level.world_map.setBlockWithNotify(pos, box_.id)?;
                        placed += 1;
                    }
                }
            }
            reply(
                app_state,
                format!(
                    "Filled {placed} blocks with {}",
                    resource_name(world::Stack::new(world::StackId::Block(box_.id), 1))
                ),
            );
        }
        game::commands::Command::seed(seed) => {
            let world_seed = app_state.level.generator.worldSeed().to_string();
            let copy_msg = if seed.copy { " (Copied to clipboard)" } else { "" };

            if seed.copy {
                sdl3::clipboard::setText(&world_seed)?;
            }
            reply(app_state, format!("{world_seed}{copy_msg}"));
        }
        game::commands::Command::give(give) => {
            let stack: world::Stack = world::Stack::new(give.id, give.count);
            let leftover = app_state.player.inventory.addStack(stack);
            if leftover > 0 {
                app_state.level.entities.throwFromPlayer(
                    app_state.gpa,
                    &mut app_state.player,
                    game::ItemStack::new(give.id, leftover),
                    &mut app_state.level.world_map.rand,
                )?;
            }
            reply(
                app_state,
                format!("Giving you some {}", resource_name(stack)),
            );
        }
        game::commands::Command::spawn(spawn) => {
            let position = looked_at_position(app_state);
            for _ in 0..spawn.count {
                match spawn.mob {
                    game::commands::Mob::pig => {
                        app_state.level.entities.spawnPig(app_state.gpa, position)?
                    }
                    game::commands::Mob::cow => {
                        app_state.level.entities.spawnCow(app_state.gpa, position)?
                    }
                    game::commands::Mob::sheep => app_state.level.entities.spawnSheep(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::chicken => app_state.level.entities.spawnChicken(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::slime => app_state.level.entities.spawnSlime(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::wolf => app_state.level.entities.spawnWolf(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                    game::commands::Mob::ghast => {
                        app_state.level.entities.spawnGhast(app_state.gpa, position)?
                    }
                    game::commands::Mob::creeper => {
                        app_state.level.entities.spawnCreeper(app_state.gpa, position)?
                    }
                    game::commands::Mob::skeleton => {
                        app_state.level.entities.spawnSkeleton(app_state.gpa, position)?
                    }
                    game::commands::Mob::spider => {
                        app_state.level.entities.spawnSpider(app_state.gpa, position)?
                    }
                    game::commands::Mob::zombie => {
                        app_state.level.entities.spawnZombie(app_state.gpa, position)?
                    }
                    game::commands::Mob::pigzombie => {
                        app_state.level.entities.spawnPigZombie(app_state.gpa, position)?
                    }
                    game::commands::Mob::squid => app_state.level.entities.spawnSquid(
                        app_state.gpa,
                        position,
                        &mut app_state.level.world_map.rand,
                    )?,
                }
            }
            reply(
                app_state,
                format!("Spawning {} {}", spawn.count, spawn.mob.tagName()),
            );
        }
        game::commands::Command::time(time) => match time.method {
            game::commands::TimeMethod::add => {
                let now = app_state.level.world_map.time;
                app_state.level.world_map.setTime(now + time.amount);
                reply(app_state, format!("Added {} to time", time.amount));
            }
            game::commands::TimeMethod::set => {
                app_state.level.world_map.setTime(time.amount);
                reply(app_state, format!("Set time to {}", time.amount));
            }
        },
        game::commands::Command::tp(tp) => {
            app_state
                .player
                .tp(Vec3::new(tp.x, tp.y, tp.z));
        }
        game::commands::Command::weather(asked) => {
            if app_state.link.is_some() {
                let message = String::from_utf8_lossy(line).into_owned();
                if let Some(link) = app_state.link.as_mut() {
                    link.connection.say(app_state.gpa, &message)?;
                }
                return Ok(());
            }
            if !app_state.dimension.hasSky() {
                reply(app_state, game::commands::no_sky_line.to_owned());
                return Ok(());
            }
            game::commands::applyWeather(&mut app_state.level.world_map.weather, asked);
            reply(
                app_state,
                game::commands::set_weather_line.replace("{s}", asked.sky.tagName()),
            );
        }
        game::commands::Command::unparsed_item(text) => {
            reply(app_state, format!("There's no item with id {text}"))
        }
        game::commands::Command::missing_item(raw) => {
            reply(app_state, format!("There's no item with id {raw}"))
        }
        game::commands::Command::missing_block(text) => {
            reply(app_state, format!("There's no block called {text}"))
        }
        game::commands::Command::missing_achievement(text) => {
            reply(app_state, format!("There's no achievement called {text}"))
        }
        game::commands::Command::too_many_blocks(volume) => reply(
            app_state,
            format!(
                "That's {volume} blocks, more than the {} allowed",
                game::commands::max_fill_volume
            ),
        ),
        game::commands::Command::missing_mob(name) => {
            reply(app_state, format!("There's no mob called {name}"))
        }
        game::commands::Command::unparsed(text) => {
            reply(app_state, format!("Unable to parse value, {text}"))
        }
        game::commands::Command::unknown_method(text) => {
            reply(app_state, format!("Unknown method, use {text}"))
        }
        game::commands::Command::unknown(_) => {
            app_state
                .chat
                .addMessage(app_state.font, game::commands::unknown_command_line);
        }
    }
    Ok(())
}

fn quit_to_title(app_state: &mut AppState) -> Result<()> {
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::leave_game),
        1,
    )?;
    let _ = game::stats_file::save(
        app_state.gpa,
        app_state.io,
        app_state.base_dir,
        game::stats_file::default_username,
        &app_state.stats,
    );
    if app_state.save_handle.is_some() {
        save_world(app_state)?;
    }
    persist();
    close_world(app_state);
    app_state.chat.clear();
    app_state.screen = Screen::title;
    app_state.paused = false;
    app_state.dead = false;
    app_state.level.setOccupantActive(true);
    app_state.splash = pick_splash(&mut app_state.level.world_map.rand);
    update_mouse_mode(app_state)
}

fn refresh_world_list(app_state: &mut AppState) -> Result<()> {
    let summaries = std::mem::take(&mut app_state.summaries);
    world::save::freeList(app_state.gpa, summaries);
    app_state.summaries = world::save::list(app_state.gpa, app_state.io, app_state.saves_dir)?;
    app_state.selected_world = None;
    app_state.list_scroll = 0.0;
    Ok(())
}

fn open_select_world(app_state: &mut AppState) -> Result<()> {
    refresh_world_list(app_state)?;
    app_state.screen = Screen::select_world;
    update_mouse_mode(app_state)
}

fn free_texture_packs(app_state: &mut AppState) {
    for thumbnail in &app_state.pack_thumbnails {
        thumbnail.deinit();
    }
    app_state.pack_thumbnails.clear();

    let packs = std::mem::take(&mut app_state.packs);
    render::texture_pack::deinitAll(app_state.gpa, packs);
}

fn open_repository() {
    if let Err(err) = sdl3::openURL(repository_url) {
        eprintln!("could not open {repository_url}: {err:?}");
    }
}

fn open_multiplayer(app_state: &mut AppState) -> Result<()> {
    let last_server = app_state.settings.last_server.text().to_vec();
    app_state.multiplayer_state = render::screen::multiplayer::init(&last_server);
    app_state.screen = Screen::multiplayer;
    sdl3::keyboard::startTextInput(&mut app_state.window)
}

fn close_multiplayer(app_state: &mut AppState) -> Result<()> {
    sdl3::keyboard::stopTextInput(&mut app_state.window)?;
    app_state.screen = Screen::title;
    Ok(())
}

fn connect_to_server(app_state: &mut AppState) -> Result<()> {
    if !app_state.multiplayer_state.canConnect() {
        return Ok(());
    }

    let mut stored = [0u8; 128];
    let typed = app_state.multiplayer_state.address.text().to_owned();
    let stored_name =
        render::screen::multiplayer::storedName(typed.as_bytes(), &mut stored).to_vec();
    app_state.settings.last_server.set(&stored_name);
    save_options(app_state);

    let address = render::screen::multiplayer::parseAddress(typed.as_bytes());

    close_world(app_state);
    app_state.level.world_map.access = Some(world_access(app_state));
    app_state.level.world_map.sound_sink = Some(sound_sink(app_state));
    app_state.level.world_map.note_sink = Some(note_sink(app_state));
    app_state.level.world_map.aux_sfx_sink = Some(aux_sfx_sink(app_state));
    app_state.level.world_map.remote = true;
    app_state.player = player_at_spawn();
    app_state
        .level
        .enter(app_state.gpa, &mut app_state.player)?;

    app_state.link = match Link::connect(
        app_state.gpa,
        app_state.io,
        &address.host,
        address.port,
        game::stats_file::default_username,
    ) {
        Ok(link) => Some(link),
        Err(err) => {
            reply(app_state, format!("Could not reach {}: {err:?}", typed));
            close_world(app_state);
            return Ok(());
        }
    };

    app_state.dead = false;
    app_state.needs_spawn = false;
    app_state.ticks_since_save = 0;
    sdl3::keyboard::stopTextInput(&mut app_state.window)?;
    app_state.screen = Screen::playing;
    update_mouse_mode(app_state)
}

fn multiplayer_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::multiplayer::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.multiplayer_state,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    match hit {
        render::screen::multiplayer::Hit::address_field => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::multiplayer::Hit::address_field => {
            app_state.multiplayer_state.address.focused = true
        }
        render::screen::multiplayer::Hit::connect => connect_to_server(app_state)?,
        render::screen::multiplayer::Hit::cancel => close_multiplayer(app_state)?,
    }
    Ok(())
}

fn open_texture_packs(app_state: &mut AppState) -> Result<()> {
    free_texture_packs(app_state);

    app_state.packs =
        render::texture_pack::scan(app_state.gpa, app_state.io, app_state.packs_dir)?;

    let mut thumbnails = Vec::with_capacity(app_state.packs.len());
    for pack in &app_state.packs {
        let fallback: &[u8] = if render::texture_pack::isDefault(pack) {
            assets::pack_png::bytes
        } else {
            assets::gui::unknown_pack_png::bytes
        };
        let thumbnail = match render::Atlas::load(
            pack.thumbnail.as_deref().unwrap_or(fallback),
            app_state.settings.anaglyph,
        ) {
            Ok(thumbnail) => thumbnail,
            Err(_) => render::Atlas::load(
                assets::gui::unknown_pack_png::bytes,
                app_state.settings.anaglyph,
            )?,
        };
        thumbnails.push(thumbnail);
    }
    app_state.pack_thumbnails = thumbnails;

    app_state.pack_scroll = 0.0;
    app_state.screen = Screen::texture_packs;
    update_mouse_mode(app_state)
}

fn apply_fullscreen(app_state: &mut AppState) {
    if let Err(err) = app_state
        .window
        .setFullscreen(app_state.settings.fullscreen)
    {
        eprintln!("could not change the fullscreen state: {err:?}");
        app_state.settings.fullscreen = !app_state.settings.fullscreen;
    }
}

fn save_options(app_state: &mut AppState) {
    if let Err(err) = game::options_file::save(
        app_state.gpa,
        app_state.io,
        app_state.base_dir,
        &app_state.settings,
    ) {
        eprintln!(
            "could not save {}: {err:?}",
            game::options_file::file_name
        );
    }
}

fn apply_texture_filtering(app_state: &mut AppState) {
    let filtering = app_state.settings.texture_filtering;
    app_state.textures.terrain.applyFiltering(render::Filtering {
        mipmaps: filtering.usesMipmaps(),
        anisotropy: filtering.anisotropy(),
    });
}

fn refresh_textures(app_state: &mut AppState) -> Result<()> {
    let archive = render::Textures::openArchive(
        app_state.gpa,
        app_state.io,
        app_state.packs_dir,
        app_state.settings.skin.text(),
    );

    let reloaded = render::Textures::load(
        app_state.gpa,
        archive.as_deref(),
        app_state.settings.anaglyph,
    )?;
    app_state.textures.deinit();
    app_state.textures = reloaded;
    apply_texture_filtering(app_state);

    let font =
        render::Font::load(assets::font::default_png::bytes, app_state.settings.anaglyph)?;
    app_state.font.deinit();
    app_state.font = font;

    app_state.chunks.markAllDirty(app_state.gpa)
}

fn select_texture_pack(app_state: &mut AppState, index: usize) -> Result<()> {
    let name = app_state.packs[index].name.clone();
    if name.as_slice() == app_state.settings.skin.text() {
        return Ok(());
    }

    let archive = render::Textures::openArchive(
        app_state.gpa,
        app_state.io,
        app_state.packs_dir,
        &name,
    );

    let reloaded = render::Textures::load(
        app_state.gpa,
        archive.as_deref(),
        app_state.settings.anaglyph,
    )?;
    app_state.textures.deinit();
    app_state.textures = reloaded;
    apply_texture_filtering(app_state);
    app_state.settings.skin.set(&name);
    save_options(app_state);
    Ok(())
}

fn texture_packs_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::texture_packs::scrollbarAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.packs.len(),
    ) {
        app_state.dragging_scrollbar = true;
        return Ok(());
    }

    let hit = match render::screen::texture_packs::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.packs.len(),
        app_state.pack_scroll,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    match hit {
        render::screen::texture_packs::Hit::entry(_) => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::texture_packs::Hit::entry(index) => {
            select_texture_pack(app_state, index)?
        }
        render::screen::texture_packs::Hit::open_folder => open_texture_pack_folder(app_state),
        render::screen::texture_packs::Hit::done => {
            free_texture_packs(app_state);
            app_state.screen = Screen::title;
            update_mouse_mode(app_state)?;
        }
    }
    Ok(())
}

fn open_texture_pack_folder(app_state: &mut AppState) {
    let url = format!(
        "file://{}{}",
        app_state.base_path,
        render::texture_pack::folder_name
    );
    let _ = sdl3::openURL(&url);
}

fn open_create_world(app_state: &mut AppState) -> Result<()> {
    app_state.create_state =
        render::screen::create_world::init(render::screen::create_world::Mode::create);
    app_state.create_state.name.setText("New World");
    update_create_folder(app_state);
    app_state.screen = Screen::create_world;
    sdl3::keyboard::startTextInput(&mut app_state.window)?;
    update_mouse_mode(app_state)
}

fn update_create_folder(app_state: &mut AppState) {
    let mut buffer = [0u8; world::save::max_name_len];
    let name = app_state.create_state.name.text().as_bytes().to_vec();
    let sanitized = world::save::sanitizeFolderName(&mut buffer, &name).to_vec();
    app_state.create_state.setFolderName(&sanitized);
}

fn player_state(
    app_state: &mut AppState,
    entries: &mut Vec<world::save::InventoryEntry>,
) -> Result<world::save::PlayerState> {
    app_state
        .player
        .inventory
        .appendSaveEntries(app_state.gpa, entries)?;
    let position = app_state.player.base.position;
    Ok(world::save::PlayerState {
        pos: position,
        motion: app_state.player.base.motion,
        yaw: app_state.player.yaw,
        pitch: app_state.player.pitch,
        dimension: app_state.dimension,
        fall_distance: app_state.player.fall_distance,
        fire: app_state.player.fire,
        air: app_state.player.air,
        on_ground: app_state.player.base.on_ground,
        health: app_state.player.health,
        hurt_time: app_state.player.hurt_time,
        death_time: app_state.player.death_time,
        spawn: app_state.player.spawn_point,
        sleeping: app_state.player.sleeping,
        sleep_timer: app_state.player.sleep_timer,
        inventory: std::mem::take(entries),
    })
}

fn apply_player_state(app_state: &mut AppState, state: world::save::PlayerState) {
    app_state.player.base.position = state.pos;
    app_state.player.base.motion = state.motion;
    app_state.player.base.prev_position = app_state.player.base.position;
    app_state.player.yaw = state.yaw;
    app_state.player.pitch = state.pitch;
    app_state.player.prev_yaw = state.yaw;
    app_state.player.prev_pitch = state.pitch;
    app_state.player.render_yaw = state.yaw;
    app_state.player.prev_render_yaw = state.yaw;
    app_state.player.base.on_ground = state.on_ground;
    app_state.player.fall_distance = state.fall_distance;
    app_state.player.fire = state.fire;
    app_state.player.air = state.air;
    app_state.player.health = state.health;
    app_state.player.prev_health = state.health;
    app_state.player.hurt_time = state.hurt_time;
    app_state.player.death_time = state.death_time;
    app_state.player.spawn_point = state.spawn;
    app_state.player.sleep_timer = state.sleep_timer;
    if state.sleeping {
        app_state.player.sleeping = true;
        app_state.player.wake_pending = true;
        app_state.player.bed = [
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.anchorY()),
            math_util::floor_double(app_state.player.base.position.z),
        ];
    }

    app_state.player.inventory.loadSaveEntries(&state.inventory);
}

fn save_world(app_state: &mut AppState) -> Result<()> {
    if app_state.save_handle.is_none() {
        return Ok(());
    }
    app_state.level.world_map.saveDirtyMaps()?;
    app_state.level.world_map.saveLoadedChunks()?;
    save_level(app_state)?;
    persist();
    Ok(())
}

fn save_level(app_state: &mut AppState) -> Result<()> {
    if app_state.save_handle.is_none() {
        return Ok(());
    }

    let mut entries: Vec<world::save::InventoryEntry> = Vec::new();
    let player = player_state(app_state, &mut entries)?;

    let name = String::from_utf8_lossy(app_state.open_name.text()).into_owned();
    let size_on_disk = app_state
        .save_handle
        .as_ref()
        .map(|handle| handle.diskSize(app_state.io))
        .unwrap_or(0);
    let info: world::save::LevelInfo = world::save::LevelInfo {
        seed: app_state.level.generator.worldSeed(),
        spawn: app_state.level.spawn,
        time: app_state.level.world_map.time,
        raining: app_state.level.world_map.weather.raining,
        rain_time: app_state.level.world_map.weather.rain_time,
        thundering: app_state.level.world_map.weather.thundering,
        thunder_time: app_state.level.world_map.weather.thunder_time,
        last_played: world::RegionFile::unixMilliseconds(app_state.io),
        size_on_disk,
        name,
        player: Some(player),
    };
    if let Some(handle) = app_state.save_handle.as_mut() {
        handle.writeLevel(app_state.gpa, app_state.io, &info)?;
    }
    Ok(())
}

fn drop_link(app_state: &mut AppState) {
    let link = match app_state.link.take() {
        Some(link) => link,
        None => return,
    };
    link.deinit();
}

fn close_world(app_state: &mut AppState) {
    drop_link(app_state);
    app_state.level.world_map.remote = false;
    app_state.freecam.leave();
    app_state.dimension = world::Dimension::overworld;
    app_state.pending_portal = false;
    if let Some(handle) = app_state.save_handle.as_mut() {
        handle.close(app_state.gpa, app_state.io);
    }
    app_state.save_handle = None;
    app_state.level.closeWorld(app_state.gpa);
    app_state.chunks.deinit(app_state.gpa);
    app_state.chunks = render::ChunkRenderer;
}

fn start_world(
    app_state: &mut AppState,
    folder: &[u8],
    name: &[u8],
    seed: Option<i64>,
) -> Result<()> {
    close_world(app_state);

    app_state.open_folder.set(folder);
    app_state.open_name.set(name);

    let folder = String::from_utf8_lossy(folder).into_owned();
    app_state.save_handle = Some(world::save::open(app_state.io, app_state.saves_dir, &folder)?);

    let mut stored = app_state
        .save_handle
        .as_mut()
        .and_then(|handle| handle.readLevel(app_state.gpa, app_state.io).ok());

    let level_seed = match &stored {
        Some(info) => info.seed,
        None => match seed {
            Some(seed) => seed,
            None => app_state.level.world_map.rand.next_long(),
        },
    };

    app_state
        .level
        .reseed(app_state.gpa, world::Dimension::overworld, level_seed)?;

    app_state.level.world_map.persistence = Some(world::Persistence { io: app_state.io });
    app_state.level.world_map.access = Some(world_access(app_state));
    app_state.level.world_map.sound_sink = Some(sound_sink(app_state));
    app_state.level.world_map.note_sink = Some(note_sink(app_state));
    app_state.level.world_map.aux_sfx_sink = Some(aux_sfx_sink(app_state));
    app_state.player = player_at_spawn();
    app_state
        .level
        .enter(app_state.gpa, &mut app_state.player)?;

    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(if stored.is_none() {
            game::stats::General::create_world
        } else {
            game::stats::General::load_world
        }),
        1,
    )?;
    app_state.stats.add(
        app_state.gpa,
        game::stats::Stat::General(game::stats::General::start_game),
        1,
    )?;

    app_state.needs_spawn = true;
    if let Some(info) = &stored {
        app_state.open_name.set(info.name.as_bytes());
        app_state.level.world_map.time = info.time;
        app_state.level.world_map.weather = Weather {
            raining: info.raining,
            rain_time: info.rain_time,
            thundering: info.thundering,
            thunder_time: info.thunder_time,
            ..Weather::default()
        };
        app_state.level.world_map.weather.settle();
        app_state.level.spawn = info.spawn;
        if let Some(player) = &info.player {
            apply_player_state(app_state, player.clone());
            app_state.needs_spawn = false;
            if player.dimension != world::Dimension::overworld {
                enter_saved_dimension(app_state, player.dimension)?;
            }
        }
    } else {
        app_state.level.world_map.time = 0;
        app_state.level.spawn = find_initial_spawn(app_state)?;
    }

    let load_center: [i32; 2] = if app_state.needs_spawn {
        [app_state.level.spawn[0], app_state.level.spawn[2]]
    } else {
        [
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.base.position.z),
        ]
    };

    app_state.loading = Loading {
        done: 0,
        total: ((spawn_load_radius * 2 + 1) * (spawn_load_radius * 2 + 1)) as usize,
        next: 0,
        center: load_center,
        title: if stored.is_none() {
            "Generating level"
        } else {
            "Loading level"
        },
    };
    app_state.screen = Screen::loading;
    app_state.ticks_since_save = 0;
    update_mouse_mode(app_state)
}

fn enter_saved_dimension(app_state: &mut AppState, target: world::Dimension) -> Result<()> {
    app_state.level.leave(&app_state.player);
    let seed = app_state.level.generator.worldSeed();
    app_state.level.reseed(app_state.gpa, target, seed)?;
    app_state.dimension = target;

    if app_state.save_handle.is_some() {
        if let Some(handle) = app_state.save_handle.as_mut() {
            handle.useDimension(app_state.gpa, app_state.io, target)?;
        }
        app_state.level.world_map.persistence = Some(world::Persistence { io: app_state.io });
    }
    app_state.level.world_map.brightness = world::light::brightnessTable(target.ambientLight());
    app_state.level.world_map.has_sky = target.hasSky();
    app_state
        .level
        .enter(app_state.gpa, &mut app_state.player)
}

fn loading_chunk_coord(app_state: &AppState, index: i32) -> world::ChunkCoord {
    let side = spawn_load_radius * 2 + 1;
    let center_x = app_state.loading.center[0].div_euclid(world::chunk::width);
    let center_z = app_state.loading.center[1].div_euclid(world::chunk::width);
    world::ChunkCoord {
        x: center_x + index.rem_euclid(side) - spawn_load_radius,
        z: center_z + index.div_euclid(side) - spawn_load_radius,
    }
}

fn step_loading(app_state: &mut AppState) -> Result<()> {
    let started = sdl3::timer::getNanosecondsSinceInit();

    while app_state.loading.done < app_state.loading.total {
        let coord = loading_chunk_coord(app_state, app_state.loading.next);
        app_state
            .level
            .world_map
            .ensureDecorated(&mut app_state.level.generator, coord.x, coord.z)?;
        app_state.loading.next += 1;
        app_state.loading.done += 1;
        if sdl3::timer::getNanosecondsSinceInit().wrapping_sub(started) >= chunk_load_budget_ns {
            return Ok(());
        }
    }

    finish_loading(app_state)
}

fn first_uncovered_block(app_state: &mut AppState, x: i32, z: i32) -> Result<world::Block> {
    let width = world::chunk::width;
    app_state.level.world_map.ensureDecorated(
        &mut app_state.level.generator,
        x.div_euclid(width),
        z.div_euclid(width),
    )?;

    let mut y: i32 = 63;
    while app_state
        .level
        .world_map
        .getBlock(BlockPos::new(x, y + 1, z))
        != Block::AIR
    {
        y += 1;
    }
    Ok(app_state.level.world_map.getBlock(BlockPos::new(x, y, z)))
}

fn find_initial_spawn(app_state: &mut AppState) -> Result<[i32; 3]> {
    let mut x: i32 = 0;
    let mut z: i32 = 0;
    while first_uncovered_block(app_state, x, z)? != Block::SAND {
        let rand = &mut app_state.level.world_map.rand;
        let dx = rand.next_int_bound(64) - rand.next_int_bound(64);
        let dz = rand.next_int_bound(64) - rand.next_int_bound(64);
        x += dx;
        z += dz;
    }
    Ok([x, 64, z])
}

fn adjust_spawn_location(app_state: &mut AppState) -> Result<()> {
    if app_state.level.spawn[1] <= 0 {
        app_state.level.spawn[1] = 64;
    }
    while first_uncovered_block(
        app_state,
        app_state.level.spawn[0],
        app_state.level.spawn[2],
    )? == Block::AIR
    {
        let rand = &mut app_state.level.world_map.rand;
        let dx = rand.next_int_bound(8) - rand.next_int_bound(8);
        let dz = rand.next_int_bound(8) - rand.next_int_bound(8);
        app_state.level.spawn[0] += dx;
        app_state.level.spawn[2] += dz;
    }
    Ok(())
}

fn spawn_placement(world_map: &world::World, spawn: [i32; 3]) -> Vec3 {
    let mut position = Vec3::new(
        spawn[0] as f64 + 0.5,
        (spawn[1] + 1) as f64 - game::Player::eye_height,
        spawn[2] as f64 + 0.5,
    );
    while position.y + game::Player::eye_height > 0.0 {
        let entity = game::Entity::init(position, game::Player::width, game::Player::height);
        let box_ = entity.boundingBox();
        if !game::physics::isBoxObstructed(world_map, box_) {
            break;
        }
        position.y += 1.0;
    }
    position
}

fn place_player_at(app_state: &mut AppState, x: f64, y: f64, z: f64) {
    let player = &mut app_state.player;
    player.base.position = Vec3::new(x, y, z);
    player.base.prev_position = player.base.position;
    player.base.motion = Vec3::ZERO;
    player.base.on_ground = false;
}

fn use_portal(app_state: &mut AppState) -> Result<()> {
    let target = app_state.dimension.other();
    let scale = world::Dimension::nether.coordinateScale();

    let from = app_state.player.base.position;
    let x = if target == world::Dimension::nether {
        from.x / scale
    } else {
        from.x * scale
    };
    let z = if target == world::Dimension::nether {
        from.z / scale
    } else {
        from.z * scale
    };

    switch_dimension(app_state, target, x, from.y, z)
}

fn switch_dimension(
    app_state: &mut AppState,
    target: world::Dimension,
    x: f64,
    y: f64,
    z: f64,
) -> Result<()> {
    save_world(app_state)?;

    app_state.level.closeWorld(app_state.gpa);
    app_state.chunks.deinit(app_state.gpa);
    app_state.chunks = render::ChunkRenderer;

    let seed = app_state.level.generator.worldSeed();
    app_state.level.reseed(app_state.gpa, target, seed)?;
    app_state.dimension = target;

    if app_state.save_handle.is_some() {
        if let Some(handle) = app_state.save_handle.as_mut() {
            handle.useDimension(app_state.gpa, app_state.io, target)?;
        }
        app_state.level.world_map.persistence = Some(world::Persistence { io: app_state.io });
    }
    app_state.level.world_map.access = Some(world_access(app_state));
    app_state.level.world_map.sound_sink = Some(sound_sink(app_state));
    app_state.level.world_map.note_sink = Some(note_sink(app_state));
    app_state.level.world_map.aux_sfx_sink = Some(aux_sfx_sink(app_state));
    app_state.level.world_map.brightness = world::light::brightnessTable(target.ambientLight());
    app_state.level.world_map.has_sky = target.hasSky();

    place_player_at(app_state, x, y, z);
    app_state
        .level
        .enter(app_state.gpa, &mut app_state.player)?;

    app_state.pending_portal = true;
    app_state.needs_spawn = false;
    app_state.loading = Loading {
        done: 0,
        total: ((spawn_load_radius * 2 + 1) * (spawn_load_radius * 2 + 1)) as usize,
        next: 0,
        center: [math_util::floor_double(x), math_util::floor_double(z)],
        title: if target == world::Dimension::nether {
            "Entering the Nether"
        } else {
            "Leaving the Nether"
        },
    };
    app_state.screen = Screen::loading;
    update_mouse_mode(app_state)
}

fn finish_loading(app_state: &mut AppState) -> Result<()> {
    if app_state.pending_portal {
        app_state.pending_portal = false;
        let landed = world::portal::placeInto(
            &mut app_state.level.world_map,
            app_state.player.base.position,
        )?;
        place_player_at(app_state, landed.x, landed.y, landed.z);
        apply_block_changes(app_state)?;
    }

    if app_state.needs_spawn {
        app_state.player.base.position =
            spawn_placement(&app_state.level.world_map, app_state.level.spawn);
        app_state.player.base.prev_position = app_state.player.base.position;
        app_state.needs_spawn = false;
    }

    app_state.chunks.markAllDirty(app_state.gpa)?;
    app_state.screen = Screen::playing;
    save_world(app_state)?;
    update_mouse_mode(app_state)
}

fn open_options(app_state: &mut AppState, parent: OptionsParent) -> Result<()> {
    app_state.options_open = true;
    app_state.options_parent = parent;
    update_mouse_mode(app_state)
}

fn close_options(app_state: &mut AppState) -> Result<()> {
    save_options(app_state);
    app_state.options_open = false;
    app_state.video_open = false;
    app_state.controls_open = false;
    app_state.rebinding = None;
    app_state.dragging_slider = None;
    update_mouse_mode(app_state)
}

fn select_world_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::select_world::scrollbarAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.summaries.len(),
    ) {
        app_state.dragging_scrollbar = true;
        return Ok(());
    }

    let hit = match render::screen::select_world::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        app_state.summaries.len(),
        app_state.list_scroll,
        app_state.selected_world.is_some(),
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    match hit {
        render::screen::select_world::Hit::entry(_) => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::select_world::Hit::entry(index) => {
            let now = sdl3::timer::getMillisecondsSinceInit();
            let double = render::screen::select_world::isDoubleClick(
                app_state.selected_world,
                index,
                now,
                app_state.last_list_click_ms,
            );
            app_state.selected_world = Some(index);
            app_state.last_list_click_ms = now;
            if double {
                play_selected_world(app_state)?;
            }
        }
        render::screen::select_world::Hit::select => play_selected_world(app_state)?,
        render::screen::select_world::Hit::rename => open_rename_world(app_state)?,
        render::screen::select_world::Hit::delete => app_state.screen = Screen::confirm_delete,
        render::screen::select_world::Hit::create => open_create_world(app_state)?,
        render::screen::select_world::Hit::cancel => {
            app_state.screen = Screen::title;
            update_mouse_mode(app_state)?;
        }
    }
    Ok(())
}

fn play_selected_world(app_state: &mut AppState) -> Result<()> {
    let index = match app_state.selected_world {
        Some(index) => index,
        None => return Ok(()),
    };
    let folder = app_state.summaries[index].folder.clone();
    let name = app_state.summaries[index].name.clone();
    start_world(app_state, folder.as_bytes(), name.as_bytes(), None)
}

fn open_rename_world(app_state: &mut AppState) -> Result<()> {
    let index = match app_state.selected_world {
        Some(index) => index,
        None => return Ok(()),
    };
    app_state.create_state =
        render::screen::create_world::init(render::screen::create_world::Mode::rename);
    let name = app_state.summaries[index].name.clone();
    app_state.create_state.name.setText(&name);
    app_state.screen = Screen::create_world;
    sdl3::keyboard::startTextInput(&mut app_state.window)
}

fn create_world_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::create_world::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.create_state,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    match hit {
        render::screen::create_world::Hit::name_field
        | render::screen::create_world::Hit::seed_field => {}
        _ => click_sound(app_state),
    }

    match hit {
        render::screen::create_world::Hit::name_field
        | render::screen::create_world::Hit::seed_field => app_state.create_state.focus(hit),
        render::screen::create_world::Hit::confirm => confirm_create_world(app_state)?,
        render::screen::create_world::Hit::cancel => {
            sdl3::keyboard::stopTextInput(&mut app_state.window)?;
            open_select_world(app_state)?;
        }
    }
    Ok(())
}

fn confirm_create_world(app_state: &mut AppState) -> Result<()> {
    let name = app_state.create_state.name.text().to_owned();
    if name.is_empty() {
        return Ok(());
    }
    sdl3::keyboard::stopTextInput(&mut app_state.window)?;

    match app_state.create_state.mode {
        render::screen::create_world::Mode::create => {
            let folder = world::save::unusedFolderName(
                app_state.gpa,
                app_state.io,
                app_state.saves_dir,
                name.as_bytes(),
            )?;

            let random_seed = app_state.level.world_map.rand.next_long();
            let seed = render::screen::create_world::seedFromText(
                app_state.create_state.seed.text(),
                random_seed,
            );
            start_world(app_state, &folder, name.as_bytes(), Some(seed))
        }
        render::screen::create_world::Mode::rename => {
            let index = match app_state.selected_world {
                Some(index) => index,
                None => return Ok(()),
            };
            let folder = app_state.summaries[index].folder.clone();
            let mut handle = world::save::open(app_state.io, app_state.saves_dir, &folder)?;

            let mut info = handle.readLevel(app_state.gpa, app_state.io)?;

            info.name = name;
            handle.writeLevel(app_state.gpa, app_state.io, &info)?;
            handle.close(app_state.gpa, app_state.io);

            open_select_world(app_state)
        }
    }
}

fn confirm_delete_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::confirm::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        "Delete",
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    match hit {
        render::screen::confirm::Hit::confirm => {
            if let Some(index) = app_state.selected_world {
                let folder = app_state.summaries[index].folder.clone();
                world::save::deleteWorld(app_state.io, app_state.saves_dir, &folder)?;
            }
            open_select_world(app_state)?;
        }
        render::screen::confirm::Hit::cancel => app_state.screen = Screen::select_world,
    }
    Ok(())
}

fn set_slider(
    app_state: &mut AppState,
    which: render::screen::options::Slider,
    value: f32,
) {
    match which {
        render::screen::options::Slider::music => app_state.settings.music_volume = value,
        render::screen::options::Slider::sound => app_state.settings.sound_volume = value,
        render::screen::options::Slider::sensitivity => app_state.settings.sensitivity = value,
    }
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.setVolumes(
            app_state.settings.sound_volume,
            app_state.settings.music_volume,
        );
    }
}

fn drag_scrollbar(app_state: &mut AppState, dy_pixels: f32) {
    let gui = gui_size(app_state);
    let dy = dy_pixels / gui.factor;

    if app_state.stats_open {
        let value = render::screen::stats::dragScroll(gui, &app_state.stats_view, dy);
        let tab = app_state.stats_view.tab;
        app_state.stats_view.scroll.set(tab, value);
    } else if app_state.screen == Screen::select_world {
        app_state.list_scroll = render::screen::select_world::dragScroll(
            gui,
            app_state.summaries.len(),
            app_state.list_scroll,
            dy,
        );
    } else if app_state.screen == Screen::texture_packs {
        app_state.pack_scroll = render::screen::texture_packs::dragScroll(
            gui,
            app_state.packs.len(),
            app_state.pack_scroll,
            dy,
        );
    }
}

fn pause_menu_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let action = match render::menu::actionAt(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(action) => action,
        None => return Ok(()),
    };
    click_sound(app_state);
    match action {
        render::menu::Action::resume_game => toggle_pause(app_state)?,
        render::menu::Action::achievements => open_achievements(app_state)?,
        render::menu::Action::statistics => open_stats(app_state)?,
        render::menu::Action::options => open_options(app_state, OptionsParent::pause)?,
        render::menu::Action::quit_to_title => quit_to_title(app_state)?,
    }
    Ok(())
}

fn open_stats(app_state: &mut AppState) -> Result<()> {
    app_state.stats_view.deinit(app_state.gpa);
    let view = render::screen::stats::State::init(app_state.gpa, &app_state.stats)?;
    app_state.stats_view = view;
    app_state.stats_open = true;
    Ok(())
}

fn open_achievements(app_state: &mut AppState) -> Result<()> {
    app_state.achievements_view = render::screen::achievements::State::default();
    app_state.achievements_open = true;
    Ok(())
}

fn close_achievements(app_state: &mut AppState) {
    app_state.achievements_open = false;
}

fn achievements_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::achievements::hitAt(app_state.mouse_x, app_state.mouse_y, gui).is_none() {
        return Ok(());
    }
    click_sound(app_state);
    close_achievements(app_state);
    toggle_pause(app_state)
}

fn close_stats(app_state: &mut AppState) {
    app_state.stats_view.deinit(app_state.gpa);
    app_state.stats_open = false;
}

fn stats_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    if render::screen::stats::scrollbarAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.stats_view,
    ) {
        app_state.dragging_scrollbar = true;
        return Ok(());
    }

    let hit = match render::screen::stats::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
        &app_state.stats_view,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    match hit {
        render::screen::stats::Hit::done => close_stats(app_state),
        render::screen::stats::Hit::tab(tab) => app_state.stats_view.tab = tab,
        render::screen::stats::Hit::header(column) => {
            app_state.stats_view.pressed = Some(column);
            render::screen::stats::applySort(
                &mut app_state.stats_view,
                &mut app_state.stats,
                column,
            );
        }
    }
    Ok(())
}

fn options_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::options::hitAt(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    match hit {
        render::screen::options::Hit::slider(slider) => {
            app_state.dragging_slider = Some(slider);
            let value = render::screen::options::sliderValueAt(
                slider,
                app_state.mouse_x,
                gui,
            );
            set_slider(app_state, slider, value);
        }
        render::screen::options::Hit::toggle_invert => {
            app_state.settings.invert_mouse = !app_state.settings.invert_mouse;
            save_options(app_state);
        }
        render::screen::options::Hit::toggle_auto_jump => {
            app_state.settings.auto_jump = !app_state.settings.auto_jump;
            save_options(app_state);
        }
        render::screen::options::Hit::cycle_touch_scheme => {
            app_state.settings.touch_scheme = app_state.settings.touch_scheme.next();
            save_options(app_state);
        }
        render::screen::options::Hit::cycle_touch_buttons => {
            app_state.settings.touch_buttons = app_state.settings.touch_buttons.next();
            save_options(app_state);
        }
        render::screen::options::Hit::cycle_difficulty => {
            app_state.settings.difficulty = app_state.settings.difficulty.next();
            save_options(app_state);
        }
        render::screen::options::Hit::video => app_state.video_open = true,
        render::screen::options::Hit::controls => app_state.controls_open = true,
        render::screen::options::Hit::done => close_options(app_state)?,
    }
    Ok(())
}

fn video_click(app_state: &mut AppState) -> Result<()> {
    let gui = gui_size(app_state);
    let hit = match render::screen::video_settings::hitAt(
        app_state.mouse_x,
        app_state.mouse_y,
        gui,
    ) {
        Some(hit) => hit,
        None => return Ok(()),
    };
    click_sound(app_state);
    if hit == render::screen::video_settings::Hit::done {
        app_state.video_open = false;
    } else {
        render::screen::video_settings::cycle(&mut app_state.settings, hit);
        match hit {
            render::screen::video_settings::Hit::ambient_occlusion
            | render::screen::video_settings::Hit::graphics => {
                app_state.chunks.markAllDirty(app_state.gpa)?
            }
            render::screen::video_settings::Hit::anaglyph => refresh_textures(app_state)?,
            render::screen::video_settings::Hit::texture_filtering => {
                apply_texture_filtering(app_state)
            }
            render::screen::video_settings::Hit::fullscreen => apply_fullscreen(app_state),
            _ => {}
        }
        save_options(app_state);
    }
    Ok(())
}

fn controls_click(app_state: &mut AppState) {
    let gui = gui_size(app_state);
    let hit = match render::screen::controls::hitAt(app_state.mouse_x, app_state.mouse_y, gui) {
        Some(hit) => hit,
        None => return,
    };
    click_sound(app_state);
    match hit {
        render::screen::controls::Hit::binding(binding) => {
            app_state.rebinding = Some(binding)
        }
        render::screen::controls::Hit::done => {
            app_state.controls_open = false;
            app_state.rebinding = None;
        }
    }
}

fn interact_context(app_state: &mut AppState) -> game::interact::Context<'_> {
    game::interact::Context {
        gpa: app_state.gpa,
        frame: app_state.frame,
        level: &mut app_state.level,
        player: &mut app_state.player,
        stats: &mut app_state.stats,
        dimension: app_state.dimension,
    }
}

fn picked_block(app_state: &mut AppState) -> Option<game::raycast::Hit> {
    interact_context(app_state).pickedBlock()
}

fn peer_players(app_state: &mut AppState) -> Result<Vec<&mut game::Player>> {
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return Ok(Vec::new()),
    };
    let mut others = Vec::with_capacity(link.connection.peers.len());
    for peer in link.connection.peers.iter_mut() {
        others.push(&mut peer.player);
    }
    Ok(others)
}

fn picked_entity(app_state: &mut AppState) -> Result<Option<game::Target>> {
    interact_context(app_state).pickedEntity()
}

fn apply_block_changes(app_state: &mut AppState) -> Result<()> {
    interact_context(app_state).applyBlockChanges()
}

fn consume_selected_stack(app_state: &mut AppState) {
    interact_context(app_state).consumeSelectedStack();
}

fn damage_held_item(app_state: &mut AppState, cost: u16) -> Result<()> {
    interact_context(app_state).damageHeldItem(cost)
}

fn wear_held_item(app_state: &mut AppState, destroyed: world::Block) -> Result<()> {
    interact_context(app_state).wearHeldItem(destroyed)
}

fn spawn_dropped_item(
    app_state: &mut AppState,
    pos: BlockPos,
    stack: game::ItemStack,
) -> Result<()> {
    interact_context(app_state).spawnDroppedItem(pos, stack)
}

fn hold_stack(app_state: &mut AppState, held: world::Item) {
    interact_context(app_state).holdStack(held);
}

fn dismount(app_state: &mut AppState) {
    interact_context(app_state).dismount();
}

fn use_block_or_place(app_state: &mut AppState) -> Result<bool> {
    if let Some(target) = picked_entity(app_state)? {
        return interact_with_entity(app_state, target);
    }
    if app_state.link.is_some() {
        return use_block_remote(app_state);
    }
    if let Some(hit) = picked_block(app_state) {
        match app_state.level.world_map.getBlock(hit.pos) {
            Block::WORKBENCH => {
                open_workbench(app_state)?;
                return Ok(true);
            }
            Block::FURNACE | Block::BURNING_FURNACE => {
                open_furnace(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::CHEST => {
                open_chest(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::DISPENSER => {
                open_dispenser(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::DOOR_WOOD => {
                world::block_update::toggleDoor(&mut app_state.level.world_map, hit.pos)?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::DOOR_IRON => return Ok(true),
            Block::TRAPDOOR => {
                world::block_update::toggleTrapdoor(&mut app_state.level.world_map, hit.pos)?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::CAKE => {
                game::interact::eatCakeSlice(interact_context(app_state), hit.pos)?;
                return Ok(true);
            }
            Block::BED => {
                sleep_in_bed(app_state, hit.pos)?;
                return Ok(true);
            }
            Block::LEVER | Block::BUTTON | Block::REPEATER_OFF | Block::REPEATER_ON => {
                let _ = world::redstone::activate(&mut app_state.level.world_map, hit.pos)?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::NOTE_BLOCK => {
                let _ = world::note::onActivated(
                    &mut app_state.level.world_map,
                    hit.pos,
                    Block::NOTE_BLOCK,
                )?;
                apply_block_changes(app_state)?;
                return Ok(true);
            }
            Block::JUKEBOX => {
                if game::interact::ejectJukeboxRecord(interact_context(app_state), hit.pos)? {
                    return Ok(true);
                }
            }
            Block::ORE_REDSTONE | Block::ORE_REDSTONE_GLOWING => {
                game::interact::lightRedstoneOre(interact_context(app_state), hit.pos)?
            }
            id => {
                if let Some(hook) = id.def().on_activated {
                    if hook(&mut app_state.level.world_map, hit.pos, id)? {
                        apply_block_changes(app_state)?;
                        return Ok(true);
                    }
                }
            }
        }
    }
    place_block_at_target(app_state)
}

const bed_not_valid_line: &str = "Your home bed was missing or obstructed";

fn sleep_in_bed(app_state: &mut AppState, pos: BlockPos) -> Result<()> {
    let found = match world::block_update::bedPillowAt(&mut app_state.level.world_map, pos) {
        Some(found) => found,
        None => return Ok(()),
    };
    let pillow = found.at;

    if app_state.dimension == world::Dimension::nether {
        game::bed::blowUp(app_state.gpa, &mut app_state.level, pillow, found.metadata)?;
        return apply_block_changes(app_state);
    }

    if world::block::bedIsOccupied(found.metadata) {
        if app_state.player.sleeping && app_state.player.bed == pillow {
            app_state
                .chat
                .addMessage(app_state.font, game::bed::occupied_line);
            return Ok(());
        }
        world::block_update::setBedOccupied(
            &mut app_state.level.world_map,
            BlockPos::new(pillow[0], pillow[1], pillow[2]),
            false,
        )?;
    }

    match app_state.player.sleepInBedAt(
        &mut app_state.level.world_map,
        app_state.dimension,
        BlockPos::new(pillow[0], pillow[1], pillow[2]),
    ) {
        game::SleepResult::ok => {
            world::block_update::setBedOccupied(
                &mut app_state.level.world_map,
                BlockPos::new(pillow[0], pillow[1], pillow[2]),
                true,
            )?;
            apply_block_changes(app_state)?;
        }
        game::SleepResult::not_possible_now => {
            app_state
                .chat
                .addMessage(app_state.font, game::bed::no_sleep_line);
        }
        game::SleepResult::other => {}
    }
    Ok(())
}

fn interact_with_entity(app_state: &mut AppState, target: game::Target) -> Result<bool> {
    if app_state.link.is_some() {
        let id = target.id();
        if let game::Target::Minecart(id) = target {
            if let Some(link) = app_state.link.as_mut() {
                link.connection.aimAtMinecart(id);
            }
        }
        if let Some(link) = app_state.link.as_mut() {
            link.connection.reportUse(app_state.gpa, id, false)?;
        }
        return Ok(true);
    }
    if let game::Target::Boat(boat_id) = target {
        let boat = match app_state.level.entities.boatById(boat_id) {
            Some(boat) => boat,
            None => return Ok(false),
        };
        app_state.player.riding = boat.base.id;
        return Ok(true);
    }
    if let game::Target::Minecart(id) = target {
        return interact_with_minecart(app_state, id);
    }
    let entry = match app_state.level.entities.mobAt(target) {
        Some(entry) => *entry,
        None => return Ok(false),
    };
    let held: Option<world::Item> = match app_state.player.inventory.selectedStack() {
        Some(stack) => match stack.id {
            world::StackId::Item(id) => Some(id),
            world::StackId::Block(_) => None,
        },
        None => None,
    };

    if entry.type_id == game::mob::pig {
        return game::interact::interactWithPig(interact_context(app_state), entry.animal, held);
    }
    if entry.type_id == game::mob::wolf {
        return game::interact::interactWithWolf(interact_context(app_state), entry.animal, held);
    }
    if entry.type_id == game::mob::sheep {
        return game::interact::interactWithSheep(interact_context(app_state), entry.animal, held);
    }
    if entry.type_id != game::mob::cow {
        return Ok(false);
    }

    let held_item = match held {
        Some(held) => held,
        None => return Ok(false),
    };
    let milked = match game::Cow::interact(held_item) {
        Some(milked) => milked,
        None => return Ok(false),
    };
    hold_stack(app_state, milked);
    app_state
        .stats
        .use_(app_state.gpa, world::StackId::Item(held_item))?;
    Ok(true)
}

fn interact_with_minecart(app_state: &mut AppState, id: game::EntityId) -> Result<bool> {
    let kind = match app_state.level.entities.minecartById(id) {
        Some(cart) => cart.kind,
        None => return Ok(false),
    };
    match kind {
        game::MinecartKind::empty => {
            let cart_id = match app_state.level.entities.minecartById(id) {
                Some(cart) => cart.base.id,
                None => return Ok(false),
            };
            let player_id = app_state.player.base.id;
            if !app_state.level.entities.boardMinecart(cart_id, player_id) {
                return Ok(true);
            }
            app_state.player.riding = cart_id;
        }
        game::MinecartKind::chest => {
            let cart_id = match app_state.level.entities.minecartById(id) {
                Some(cart) => cart.base.id,
                None => return Ok(false),
            };
            app_state.minecart_open = cart_id;
            update_mouse_mode(app_state)?;
        }
        game::MinecartKind::furnace => {
            let held = app_state.player.inventory.selectedStack();
            let mut add_fuel = false;
            if let Some(stack) = held {
                if stack.id.eql(world::StackId::Item(world::Item::COAL)) {
                    consume_selected_stack(app_state);
                    add_fuel = true;
                }
            }
            let player_position = app_state.player.base.position;
            if let Some(cart) = app_state.level.entities.minecartById(id) {
                if add_fuel {
                    cart.fuel += game::Minecart::coal_fuel;
                }
                cart.push = Vec3::new(
                    cart.base.position.x - player_position.x,
                    0.0,
                    cart.base.position.z - player_position.z,
                );
            }
        }
    }
    Ok(true)
}

fn place_sign_at_target(app_state: &mut AppState) -> Result<bool> {
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return Ok(false),
    };
    if hit.face == world::Side::down {
        return Ok(false);
    }
    if !app_state
        .level
        .world_map
        .getBlock(hit.pos)
        .material()
        .isSolid()
    {
        return Ok(false);
    }

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    if target.pos.y < 0 || target.pos.y >= world::chunk::height {
        return Ok(false);
    }
    if !app_state
        .level
        .world_map
        .getBlock(target.pos)
        .isReplaceable()
    {
        return Ok(false);
    }

    if hit.face == world::Side::up {
        let facing = world::block::signPostFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockAndMetadataWithNotify(target.pos, Block::SIGN_POST, facing)?;
    } else {
        app_state.level.world_map.setBlockAndMetadataWithNotify(
            target.pos,
            Block::WALL_SIGN,
            hit.face.backingInt(),
        )?;
    }

    let _ = app_state.level.world_map.addSign(target.pos)?;
    app_state
        .stats
        .use_(app_state.gpa, world::StackId::Item(world::Item::SIGN))?;
    consume_selected_stack(app_state);
    apply_block_changes(app_state)?;
    open_sign_editor(app_state, target.pos);
    Ok(true)
}

fn use_fishing_rod(app_state: &mut AppState) -> Result<bool> {
    let caught = app_state.level.entities.reelHook(
        app_state.gpa,
        &mut app_state.player,
        &mut app_state.level.world_map.rand,
    )?;

    if let Some(what) = caught {
        if what == world::Item::FISH {
            app_state.stats.add(
                app_state.gpa,
                game::stats::Stat::General(game::stats::General::fish_caught),
                1,
            )?;
        }
        damage_held_item(app_state, what.backingInt())?;
        swing_arm(app_state);
        return Ok(true);
    }

    app_state.level.entities.castHook(
        app_state.gpa,
        &mut app_state.player,
        &mut app_state.level.world_map.rand,
    )?;
    swing_arm(app_state);
    Ok(true)
}

fn use_block_remote(app_state: &mut AppState) -> Result<bool> {
    let held: Option<net::packet::Stack> =
        match app_state.player.inventory.selectedStack() {
            Some(stack) => Some(net::packet::Stack {
                id: stack.id.numeric(),
                count: stack.count as i32,
                damage: stack.meta as u16,
            }),
            None => None,
        };

    let hit = picked_block(app_state);

    {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(false),
        };
        match hit {
            Some(hit) => {
                link.connection
                    .reportPlace(app_state.gpa, hit.pos, face_index(hit.face), held)?
            }
            None => link.connection.reportUseInAir(app_state.gpa, held)?,
        }
    }
    if let Some(hit) = hit {
        open_remote_sign_editor(app_state, hit)?;
    }
    Ok(true)
}

fn enter_server_dimension(app_state: &mut AppState, target: world::Dimension) -> Result<()> {
    app_state.level.closeWorld(app_state.gpa);
    app_state.chunks.deinit(app_state.gpa);
    app_state.chunks = render::ChunkRenderer;

    let seed = app_state.level.generator.worldSeed();
    app_state.level.reseed(app_state.gpa, target, seed)?;
    app_state.dimension = target;
    app_state.level.world_map.access = Some(world_access(app_state));
    app_state.level.world_map.sound_sink = Some(sound_sink(app_state));
    app_state.level.world_map.note_sink = Some(note_sink(app_state));
    app_state.level.world_map.aux_sfx_sink = Some(aux_sfx_sink(app_state));
    app_state.level.world_map.brightness = world::light::brightnessTable(target.ambientLight());
    app_state.level.world_map.has_sky = target.hasSky();

    app_state
        .level
        .enter(app_state.gpa, &mut app_state.player)?;
    app_state.held_stack = None;
    close_container(app_state)
}

fn adopt_server_screen(app_state: &mut AppState) -> Result<()> {
    let opened = match app_state.link.as_mut() {
        Some(link) => link.connection.opened,
        None => None,
    };
    let open = match opened {
        Some(open) => open,
        None => {
            if !container_open(app_state) {
                return Ok(());
            }
            if app_state.sign_edit.is_some() {
                return Ok(());
            }
            app_state.inventory_open = false;
            app_state.workbench_open = false;
            app_state.furnace_open = None;
            app_state.chest_open = None;
            app_state.dispenser_open = None;
            app_state.minecart_open = game::Entity::no_id;
            return update_mouse_mode(app_state);
        }
    };

    match open.kind {
        remote::WindowKind::workbench => {
            if app_state.workbench_open {
                return Ok(());
            }
            app_state.workbench_open = true;
        }
        remote::WindowKind::furnace => {
            if app_state.furnace_open.is_some() {
                return Ok(());
            }
            app_state.furnace_open = Some(BlockPos::new(open.at[0], open.at[1], open.at[2]));
        }
        remote::WindowKind::dispenser => {
            if app_state.dispenser_open.is_some() {
                return Ok(());
            }
            app_state.dispenser_open = Some(BlockPos::new(open.at[0], open.at[1], open.at[2]));
        }
        remote::WindowKind::chest => {
            if open.cart != game::Entity::no_id {
                if app_state.minecart_open == open.cart {
                    return Ok(());
                }
                app_state.minecart_open = open.cart;
            } else {
                if app_state.chest_open.is_some() {
                    return Ok(());
                }
                app_state.chest_open = Some(BlockPos::new(open.at[0], open.at[1], open.at[2]));
            }
        }
        _ => return Ok(()),
    }
    app_state.inventory_open = false;
    update_mouse_mode(app_state)
}

fn open_remote_sign_editor(app_state: &mut AppState, hit: game::raycast::Hit) -> Result<()> {
    let stack = match app_state.player.inventory.selectedStack() {
        Some(stack) => stack,
        None => return Ok(()),
    };
    if !stack.id.eql(world::StackId::Item(world::Item::SIGN)) {
        return Ok(());
    }
    if hit.face == world::Side::down {
        return Ok(());
    }

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    if target.pos.y < 0 || target.pos.y >= world::chunk::height {
        return Ok(());
    }
    let _ = app_state.level.world_map.addSign(target.pos)?;
    open_sign_editor(app_state, target.pos);
    Ok(())
}

fn place_block_at_target(app_state: &mut AppState) -> Result<bool> {
    let stack = match app_state.player.inventory.selectedStack() {
        Some(stack) => stack,
        None => return Ok(false),
    };
    let placed = match stack.id {
        world::StackId::Block(block) => block,
        world::StackId::Item(held) => {
            if let Some(fill) = held.bucketFill() {
                return game::interact::useBucket(interact_context(app_state), held, fill);
            }
            if held == world::Item::FLINT_AND_STEEL {
                return game::interact::strikeFlintAtTarget(interact_context(app_state));
            }
            if held == world::Item::SEEDS {
                return game::interact::plantSeedsAtTarget(interact_context(app_state));
            }
            if held == world::Item::DYE && stack.meta == world::item::dye_meta_bone {
                if game::interact::applyBoneMeal(interact_context(app_state))? {
                    return Ok(true);
                }
            }
            if let Some(tool) = held.tool() {
                if tool.kind == world::ToolKind::hoe {
                    return game::interact::tillWithHoe(interact_context(app_state), held);
                }
            }
            if held == world::Item::PAINTING {
                return game::interact::hangPaintingAtTarget(interact_context(app_state));
            }
            if held == world::Item::BED {
                return game::interact::placeBedAtTarget(interact_context(app_state));
            }
            if held == world::Item::SIGN {
                return place_sign_at_target(app_state);
            }
            if held == world::Item::BOAT {
                return game::interact::placeBoatAtTarget(interact_context(app_state));
            }
            if held == world::Item::FISHING_ROD {
                return use_fishing_rod(app_state);
            }
            if held.recordName().is_some() {
                return game::interact::insertRecordAtTarget(interact_context(app_state), held);
            }
            if let Some(kind) = held.minecartKind() {
                return game::interact::placeMinecartAtTarget(interact_context(app_state), kind);
            }
            match held.placedBlock() {
                Some(block) => block,
                None => {
                    if let Some(hook) = held.def().on_use {
                        if let Some(hit) = picked_block(app_state) {
                            if hook(
                                &mut app_state.level.world_map,
                                hit.pos,
                                hit.face,
                                held,
                                stack.meta,
                            )? {
                                apply_block_changes(app_state)?;
                                return Ok(true);
                            }
                        }
                    }
                    return game::interact::placeDoorAtTarget(interact_context(app_state), held);
                }
            }
        }
    };
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return Ok(false),
    };

    if app_state.link.is_some() {
        let packet = net::packet::Stack {
            id: stack.id.numeric(),
            count: stack.count as i32,
            damage: stack.meta as u16,
        };
        if let Some(link) = app_state.link.as_mut() {
            link.connection
                .reportPlace(app_state.gpa, hit.pos, face_index(hit.face), Some(packet))?;
        }
        consume_selected_stack(app_state);
        return Ok(true);
    }

    let target =
        world::block_update::placementTarget(&app_state.level.world_map, hit.pos, hit.face);
    let px = target.pos.x;
    let py = target.pos.y;
    let pz = target.pos.z;
    if py < 0 || py >= world::chunk::height {
        return Ok(false);
    }
    if !app_state
        .level
        .world_map
        .getBlock(BlockPos::new(px, py, pz))
        .isReplaceable()
    {
        return Ok(false);
    }
    if !world::block_update::canPlaceOnSide(
        &app_state.level.world_map,
        BlockPos::new(px, py, pz),
        placed,
        target.face,
    ) {
        return Ok(false);
    }
    if placed == Block::CHEST
        && !app_state
            .level
            .world_map
            .canPlaceChestAt(BlockPos::new(px, py, pz))
    {
        return Ok(false);
    }
    let meta = world::block_update::placementMetadata(
        &app_state.level.world_map,
        BlockPos::new(px, py, pz),
        placed,
        target.face,
        stack.blockMeta(),
    );
    app_state
        .level
        .world_map
        .setBlockAndMetadataWithNotify(BlockPos::new(px, py, pz), placed, meta)?;
    let step_sound = placed.stepSound();
    app_state.level.world_map.playSoundEffect(
        BlockPos::new(px, py, pz).center(),
        step_sound.walk(),
        (step_sound.volume() + 1.0) / 2.0,
        step_sound.pitch() * 0.8,
    );
    if placed == Block::FURNACE {
        let facing = world::block::furnaceFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
        let _ = app_state
            .level
            .world_map
            .addFurnace(BlockPos::new(px, py, pz));
    }
    if placed == Block::CHEST {
        let _ = app_state
            .level
            .world_map
            .addChest(BlockPos::new(px, py, pz));
    }
    if placed == Block::DISPENSER {
        let facing = world::block::dispenserFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
        let _ = app_state
            .level
            .world_map
            .addDispenser(BlockPos::new(px, py, pz));
    }
    if placed.isStairs() {
        let facing = world::block::stairsFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
    }
    if placed == Block::PUMPKIN || placed == Block::JACK_O_LANTERN {
        let facing = world::block::pumpkinFacingFromYaw(app_state.player.yaw);
        app_state
            .level
            .world_map
            .setBlockMetadataWithNotify(BlockPos::new(px, py, pz), facing)?;
    }
    world::redstone::onBlockPlaced(
        &mut app_state.level.world_map,
        BlockPos::new(px, py, pz),
        placed,
        app_state.player.base.position,
        app_state.player.yaw,
    )?;
    let _ = world::block_update::mergeSlabBelow(
        &mut app_state.level.world_map,
        BlockPos::new(px, py, pz),
    )?;
    app_state.stats.use_(app_state.gpa, stack.id)?;
    consume_selected_stack(app_state);
    apply_block_changes(app_state)?;
    Ok(true)
}

fn centimetres(value: f64) -> i32 {
    ((value as f32) * 100.0).round() as i32
}

const stats_sync_ticks: i32 = 100;

fn sync_stats(app_state: &mut AppState) {
    if app_state.stats.dirty && app_state.stats_sync_cooldown <= 0 {
        let _ = game::stats_file::save(
            app_state.gpa,
            app_state.io,
            app_state.base_dir,
            game::stats_file::default_username,
            &app_state.stats,
        );
        app_state.stats_sync_cooldown = stats_sync_ticks;
    }
    if app_state.stats_sync_cooldown > 0 {
        app_state.stats_sync_cooldown -= 1;
    }
}

fn award_achievement(app_state: &mut AppState, id: game::achievements::Id) -> Result<()> {
    if !app_state.stats.award(app_state.gpa, id)? {
        return Ok(());
    }
    app_state
        .achievement_toast
        .announce(id, sdl3::timer::getMillisecondsSinceInit() as f32);
    Ok(())
}

fn grant_achievement(app_state: &mut AppState, id: game::achievements::Id) -> Result<u32> {
    let mut granted: u32 = 0;
    if let Some(parent) = id.def().parent {
        granted += grant_achievement(app_state, parent)?;
    }
    if app_state.stats.hasAchievement(id) {
        return Ok(granted);
    }
    award_achievement(app_state, id)?;
    Ok(granted + 1)
}

fn drain_earned_achievements(app_state: &mut AppState) -> Result<()> {
    let mut claimed = app_state.player.takeEarned();
    while let Some(id) = claimed.next() {
        award_achievement(app_state, id)?;
    }
    Ok(())
}

fn inventory_key_name(app_state: &AppState) -> &'static str {
    render::screen::controls::keyName(app_state.settings.keys.get(game::Binding::inventory))
}

fn record_mounted_movement(
    app_state: &mut AppState,
    dx: f64,
    dy: f64,
    dz: f64,
) -> Result<()> {
    let gpa = app_state.gpa;
    let travelled = centimetres((dx * dx + dy * dy + dz * dz).sqrt());
    if travelled <= 0 {
        return Ok(());
    }

    let mount = app_state.player.riding;
    if app_state.level.entities.minecartById(mount).is_some() {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::distance_by_minecart),
            travelled,
        )?;
        let at = [
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.base.position.y),
            math_util::floor_double(app_state.player.base.position.z),
        ];
        if let Some(start) = app_state.player.minecart_start {
            if block_distance(start, at) >= minecart_ride_reach {
                award_achievement(app_state, game::achievements::Id::on_a_rail)?;
            }
        } else {
            app_state.player.minecart_start = Some(at);
        }
    } else if app_state.level.entities.boatById(mount).is_some() {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::distance_by_boat),
            travelled,
        )?;
    } else if let Some(entry) = app_state.level.entities.mobById(mount) {
        if entry.type_id == game::mob::pig {
            app_state.stats.add(
                gpa,
                game::stats::Stat::General(game::stats::General::distance_by_pig),
                travelled,
            )?;
        }
    }
    Ok(())
}

const minecart_ride_reach: f64 = 1000.0;

fn block_distance(from: [i32; 3], to: [i32; 3]) -> f64 {
    let dx: f64 = (from[0] - to[0]) as f64;
    let dy: f64 = (from[1] - to[1]) as f64;
    let dz: f64 = (from[2] - to[2]) as f64;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn record_player_tick(app_state: &mut AppState, before: Vec3) -> Result<()> {
    let gpa = app_state.gpa;

    app_state.stats.add(
        gpa,
        game::stats::Stat::General(game::stats::General::minutes_played),
        1,
    )?;
    if app_state.player.jumped {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::jump),
            1,
        )?;
    }
    if app_state.player.damage_taken > 0 {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::damage_taken),
            app_state.player.damage_taken,
        )?;
        app_state.player.damage_taken = 0;
    }
    if app_state.player.distance_fallen > 0.0 {
        app_state.stats.add(
            gpa,
            game::stats::Stat::General(game::stats::General::distance_fallen),
            centimetres(app_state.player.distance_fallen as f64),
        )?;
        app_state.player.distance_fallen = 0.0;
    }

    let dx = app_state.player.base.position.x - before.x;
    let dy = app_state.player.base.position.y - before.y;
    let dz = app_state.player.base.position.z - before.z;
    let horizontal = centimetres((dx * dx + dz * dz).sqrt());

    if app_state.player.riding != game::Entity::no_id {
        record_mounted_movement(app_state, dx, dy, dz)?;
    } else {
        app_state.player.minecart_start = None;
        if app_state.player.isSubmerged(&app_state.level.world_map) {
            let travelled = centimetres((dx * dx + dy * dy + dz * dz).sqrt());
            if travelled > 0 {
                app_state.stats.add(
                    gpa,
                    game::stats::Stat::General(game::stats::General::distance_dove),
                    travelled,
                )?;
            }
        } else if app_state.player.base.in_water {
            if horizontal > 0 {
                app_state.stats.add(
                    gpa,
                    game::stats::Stat::General(game::stats::General::distance_swum),
                    horizontal,
                )?;
            }
        } else if app_state.player.base.on_ground {
            if horizontal > 0 {
                app_state.stats.add(
                    gpa,
                    game::stats::Stat::General(game::stats::General::distance_walked),
                    horizontal,
                )?;
            }
        } else if horizontal > 25 {
            app_state.stats.add(
                gpa,
                game::stats::Stat::General(game::stats::General::distance_flown),
                horizontal,
            )?;
        }
    }

    record_flying_pig(app_state)?;
    drain_earned_achievements(app_state)?;
    if !app_state
        .stats
        .hasAchievement(game::achievements::Id::open_inventory)
    {
        app_state
            .achievement_toast
            .hint(game::achievements::Id::open_inventory, sdl3::timer::getMillisecondsSinceInit() as f32);
    }
    Ok(())
}

fn record_flying_pig(app_state: &mut AppState) -> Result<()> {
    let entry = match app_state.level.entities.mobById(app_state.player.riding) {
        Some(entry) => *entry,
        None => return Ok(()),
    };
    if entry.type_id != game::mob::pig {
        return Ok(());
    }
    if entry.animal.last_fall <= pig_flight_drop {
        return Ok(());
    }
    award_achievement(app_state, game::achievements::Id::fly_pig)
}

const pig_flight_drop: f32 = 5.0;

fn swing_arm(app_state: &mut AppState) {
    app_state.player.swingItem();
    let link = match app_state.link.as_mut() {
        Some(link) => link,
        None => return,
    };
    let _ = link.connection.reportSwing(app_state.gpa);
}

enum RemoteStep {
    Continue,
    Dimension(world::Dimension),
}

fn tick_remote(app_state: &mut AppState) -> Result<()> {
    let step: RemoteStep = 'remote: {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(()),
        };
        link.pump(&mut app_state.level)?;

        let lines = link.connection.takeChat(app_state.gpa)?;
        for line in &lines {
            app_state.chat.addMessage(app_state.font, line.text());
        }

        let awards = link.connection.takeAwards(app_state.gpa)?;
        for given in &awards {
            app_state
                .stats
                .add(app_state.gpa, given.stat, given.amount)?;
        }

        if let Some(target) = link.connection.takeDimensionChange() {
            break 'remote RemoteStep::Dimension(target);
        }

        // adoptServerWindow: the connection fields are copied back into the
        // app state (disjoint from the `link` borrow).
        app_state.held_stack = link.connection.carried;
        app_state.crafting_grid = link.connection.crafting;
        app_state.workbench_grid = link.connection.workbench;
        RemoteStep::Continue
    };

    if let RemoteStep::Dimension(target) = step {
        enter_server_dimension(app_state, target)?;
        return Ok(());
    }

    adopt_server_window(app_state);
    adopt_server_screen(app_state)?;

    {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(()),
        };
        app_state.level.tick_count += 1;
        link.connection.tickBodies(app_state.gpa, &mut app_state.level)?;
        app_state
            .level
            .applyBlockChanges(app_state.gpa, app_state.frame)?;

        link.connection
            .reportSneak(app_state.gpa, app_state.player.base.sneaking)?;
        link.connection
            .reportHeldSlot(app_state.gpa, app_state.player.inventory.selected)?;
        if link.connection.placed {
            link.connection
                .reportPosition(app_state.gpa, &app_state.player)?;
        }
        link.flush()?;
    }

    if app_state
        .link
        .as_ref()
        .map(|link| !link.isOpen())
        .unwrap_or(false)
    {
        leave_server(app_state)?;
    }
    Ok(())
}

fn leave_server(app_state: &mut AppState) -> Result<()> {
    let link = match app_state.link.take() {
        Some(link) => link,
        None => return Ok(()),
    };
    let reason = link.disconnectReason().map(|text| text.to_owned());
    if let Some(text) = reason {
        app_state.chat.addMessage(app_state.font, text);
    }

    link.deinit();

    close_world(app_state);
    app_state.screen = Screen::title;
    update_mouse_mode(app_state)
}

fn tick_sleep(app_state: &mut AppState) -> Result<()> {
    app_state.player.tickSleep();
    if app_state.link.is_some() {
        return Ok(());
    }
    if !app_state.player.tickSleepWake(&mut app_state.level.world_map)? {
        return Ok(());
    }
    apply_block_changes(app_state)
}

fn held_map_data<'a>(
    app_state: &'a mut AppState,
    stack: game::ItemStack,
) -> Result<Option<&'a mut world::map::MapData>> {
    if !stack.id.eql(world::StackId::Item(world::Item::MAP)) {
        return Ok(None);
    }
    Ok(Some(app_state.level.world_map.mapData(stack.meta as i16)?))
}

fn tick_carried_maps(app_state: &mut AppState) -> Result<()> {
    if app_state.link.is_some() {
        return Ok(());
    }

    let viewers = [world::map::ViewerState {
        id: app_state.player.base.id,
        x: app_state.player.base.position.x,
        z: app_state.player.base.position.z,
        dimension: app_state.dimension,
        alive: !app_state.player.isDead(),
        holding: true,
    }];

    let yaw = app_state.player.yaw;
    let selected = app_state.player.inventory.selected as usize;
    let position = app_state.player.base.position;
    let dimension = app_state.dimension;
    let gpa = app_state.gpa;
    for slot in 0..app_state.player.inventory.slots.len() {
        let stack = match app_state.player.inventory.slots[slot] {
            Some(stack) => stack,
            None => continue,
        };
        let data = match held_map_data(app_state, stack)? {
            Some(data) => data,
            None => continue,
        };
        data.updateMarkers(gpa, yaw, &viewers)?;
        if slot != selected {
            continue;
        }
        data.updateColors(dimension, position.x, position.z);
    }
    Ok(())
}

fn auto_jump(app_state: &AppState, strafe: f32, forward: f32) -> bool {
    if !app_state.settings.auto_jump {
        return false;
    }
    if !app_state.player.base.on_ground || app_state.keys.sneak {
        return false;
    }
    if !app_state.player.base.blocked_horizontally {
        return false;
    }
    if strafe == 0.0 && forward == 0.0 {
        return false;
    }

    game::physics::stepIsJumpable(
        &app_state.level.world_map,
        app_state.player.base.boundingBox(),
        app_state.player.moveDirection(strafe, forward),
    )
}

fn tick(app_state: &mut AppState) -> Result<()> {
    step_fog_brightness(app_state);
    if TOUCH_UI {
        touch_tick(app_state)?;
    }
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.playRandomMusicIfReady();
    }
    app_state.chat.tick();
    if let Some(open) = &mut app_state.sign_edit {
        open.tick();
    }

    tick_sleep(app_state)?;
    if app_state.freecam.active {
        app_state.freecam.beginTick();
        let x = (if app_state.keys.left { 1.0 } else { 0.0 })
            - (if app_state.keys.right { 1.0 } else { 0.0 });
        let y = (if app_state.keys.forward { 1.0 } else { 0.0 })
            - (if app_state.keys.back { 1.0 } else { 0.0 });
        let z = (if app_state.keys.jump { 1.0 } else { 0.0 })
            - (if app_state.keys.sneak { 1.0 } else { 0.0 });
        app_state.freecam.r#move(x, y, z);
    }
    let moving_allowed = !container_open(app_state)
        && !app_state.dead
        && !app_state.player.isMovementBlocked()
        && !app_state.freecam.active;
    let forward: f32 = if !moving_allowed {
        0.0
    } else {
        (if app_state.keys.forward { 1.0 } else { 0.0 })
            - (if app_state.keys.back { 1.0 } else { 0.0 })
    };
    let strafe: f32 = if !moving_allowed {
        0.0
    } else {
        (if app_state.keys.left { 1.0 } else { 0.0 })
            - (if app_state.keys.right { 1.0 } else { 0.0 })
    };
    let jumping = (moving_allowed && app_state.keys.jump) || auto_jump(app_state, strafe, forward);
    let before_move = app_state.player.base.position;
    let was_in_water = app_state.player.base.in_water;
    if app_state.player.riding != game::Entity::no_id {
        app_state
            .player
            .tickRidden(&mut app_state.level.world_map, strafe, forward);
        if moving_allowed && app_state.keys.sneak {
            dismount(app_state);
        }
    } else {
        app_state.player.tick(
            &mut app_state.level.world_map,
            strafe,
            forward,
            jumping,
            moving_allowed && app_state.keys.sneak,
        );
    }
    record_player_tick(app_state, before_move)?;
    if app_state.player.isDead() && !app_state.dead {
        kill_player(app_state)?;
    }
    if !was_in_water && app_state.player.base.in_water && app_state.level.tick_count > 0 {
        app_state.level.entities.spawnWaterSplash(
            app_state.gpa,
            &mut app_state.level.world_map,
            app_state.player.base,
        )?;
    }
    if app_state.player.drowned {
        app_state.level.entities.spawnDrowningBubbles(
            app_state.gpa,
            app_state.player.eyePosition(),
            app_state.player.base.motion,
            &mut app_state.level.world_map.rand,
        )?;
    }
    if app_state.missed_click_cooldown > 0 {
        app_state.missed_click_cooldown -= 1;
    }
    if app_state.mouse_left_down
        && app_state.level.tick_count - app_state.last_held_swing_tick >= 5
    {
        click_left(app_state)?;
        app_state.last_held_swing_tick = app_state.level.tick_count;
    }
    app_state.player.tickSwing();
    tick_carried_maps(app_state)?;
    app_state.equip.tick(app_state.player.inventory.selectedStack());
    dig_step(app_state)?;

    app_state.level.world_map.difficulty = if app_state.link.is_some() {
        game::Difficulty::hard
    } else {
        app_state.settings.difficulty
    };

    if app_state.link.is_some() {
        app_state.level.standInPortals();
        if app_state.player.tickPortal() == game::PortalTick::trigger {
            portal_sound(app_state, assets::sounds::portal::trigger);
        }
        tick_remote(app_state)?;
    } else {
        app_state.level.tick(app_state.gpa, app_state.frame)?;
        match app_state.player.tickPortal() {
            game::PortalTick::none => {}
            game::PortalTick::trigger => portal_sound(app_state, assets::sounds::portal::trigger),
            game::PortalTick::travel => {
                portal_sound(app_state, assets::sounds::portal::travel);
                use_portal(app_state)?;
                return Ok(());
            }
        }
    }

    app_state.cloud_offset += 1;

    app_state.level.entities.tickParticles(
        app_state.gpa,
        &mut app_state.level.world_map,
    )?;
    app_state.level.entities.tickPickups();
    spawn_display_particles(app_state)?;
    spawn_rain_particles(app_state)?;
    ensure_chunks_around_player(app_state)?;

    if app_state.link.is_some() {
        return Ok(());
    }

    app_state.ticks_since_save += 1;
    if app_state.ticks_since_save >= autosave_interval_ticks {
        app_state.ticks_since_save = 0;
        app_state.level.world_map.saveDirtyMaps()?;
        save_level(app_state)?;
        app_state.level.world_map.beginSaveRound()?;
        let _ = app_state
            .level
            .world_map
            .saveQueuedChunks(save_chunks_per_pass)?;
    }
    Ok(())
}

const display_particle_samples: usize = 1000;
const display_particle_range: i32 = 16;

const rain_particle_reach: i32 = 10;
const rain_particle_samples: f32 = 100.0;
const rain_sound_near: f32 = 0.2;
const rain_sound_far: f32 = 0.1;

fn spawn_rain_particles(app_state: &mut AppState) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let mut strength = app_state.level.world_map.weather.rain_strength(1.0);
    if !app_state.settings.fancy_graphics {
        strength /= 2.0;
    }
    if strength <= 0.0 {
        return Ok(());
    }

    let feet = app_state.player.base.position;
    let px = math_util::floor_double(feet.x);
    let py = math_util::floor_double(feet.y);
    let pz = math_util::floor_double(feet.z);

    let mut heard: u32 = 0;
    let mut loudest = Vec3::new(0.0, 0.0, 0.0);

    let attempts: usize = (rain_particle_samples * strength * strength) as usize;
    for _ in 0..attempts {
        let world_map = &mut app_state.level.world_map;
        let a = world_map.rand.next_int_bound(rain_particle_reach);
        let b = world_map.rand.next_int_bound(rain_particle_reach);
        let x = px + a - b;
        let c = world_map.rand.next_int_bound(rain_particle_reach);
        let d = world_map.rand.next_int_bound(rain_particle_reach);
        let z = pz + c - d;
        let top = world_map.findTopSolidBlock(x, z);
        if top > py + rain_particle_reach || top < py - rain_particle_reach {
            continue;
        }
        if !world_map.biomeAt(x, z).canSpawnLightningBolt() {
            continue;
        }

        let under = world_map.getBlock(BlockPos::new(x, top - 1, z));
        if under == Block::AIR {
            continue;
        }

        let fx = world_map.rand.next_float();
        let fz = world_map.rand.next_float();
        let at = Vec3::new(x as f64 + fx as f64, top as f64 + 0.1, z as f64 + fz as f64);

        if under == Block::FLOWING_LAVA || under == Block::STATIONARY_LAVA {
            let smoke = game::Particle::spawnSmoke(
                at,
                Vec3::new(0.0, 0.0, 0.0),
                &mut app_state.level.world_map.rand,
            );
            app_state.level.entities.particles.append(app_state.gpa, smoke)?;
            continue;
        }

        heard += 1;
        if app_state.level.world_map.rand.next_int_bound(heard as i32) == 0 {
            loudest = at;
        }
        let rain = game::Particle::spawnRain(at, &mut app_state.level.world_map.rand);
        app_state.level.entities.particles.append(app_state.gpa, rain)?;
    }

    if heard == 0 {
        return Ok(());
    }
    if app_state.level.world_map.rand.next_int_bound(3) >= app_state.rain_sound_ticks as i32 {
        app_state.rain_sound_ticks += 1;
        return Ok(());
    }
    app_state.rain_sound_ticks = 0;

    let overhead = loudest.y > feet.y + 1.0
        && app_state.level.world_map.findTopSolidBlock(px, pz) > py;
    app_state.level.world_map.playSoundEffect(
        loudest,
        assets::sounds::ambient::weather::rain,
        if overhead { rain_sound_far } else { rain_sound_near },
        if overhead { 0.5 } else { 1.0 },
    );
    Ok(())
}

const fire_sound_chance: i32 = 24;
const portal_sound_chance: i32 = 100;
const water_sound_chance: i32 = 64;

fn spawn_display_particles(app_state: &mut AppState) -> Result<()> {
    let px = math_util::floor_double(app_state.player.base.position.x);
    let py = math_util::floor_double(app_state.player.base.position.y);
    let pz = math_util::floor_double(app_state.player.base.position.z);
    for _ in 0..display_particle_samples {
        let world_map = &mut app_state.level.world_map;
        let a = world_map.rand.next_int_bound(display_particle_range);
        let b = world_map.rand.next_int_bound(display_particle_range);
        let x = px + a - b;
        let c = world_map.rand.next_int_bound(display_particle_range);
        let d = world_map.rand.next_int_bound(display_particle_range);
        let y = py + c - d;
        let e = world_map.rand.next_int_bound(display_particle_range);
        let f = world_map.rand.next_int_bound(display_particle_range);
        let z = pz + e - f;
        match app_state.level.world_map.getBlock(BlockPos::new(x, y, z)) {
            Block::FLOWING_LAVA | Block::STATIONARY_LAVA => {
                if app_state
                    .level
                    .world_map
                    .getBlock(BlockPos::new(x, y + 1, z))
                    != Block::AIR
                {
                    continue;
                }
                if app_state.level.world_map.rand.next_int_bound(100) != 0 {
                    continue;
                }
                let fx = app_state.level.world_map.rand.next_float();
                let fz = app_state.level.world_map.rand.next_float();
                let position = Vec3::new(
                    x as f64 + fx as f64,
                    y as f64 + 1.0,
                    z as f64 + fz as f64,
                );
                let lava = game::Particle::spawnLava(
                    position,
                    &mut app_state.level.world_map.rand,
                );
                app_state.level.entities.particles.append(app_state.gpa, lava)?;
            }
            Block::PORTAL => {
                if app_state.level.world_map.rand.next_int_bound(portal_sound_chance) == 0 {
                    let pitch = app_state.level.world_map.rand.next_float() * 0.4 + 0.8;
                    app_state.level.world_map.playSoundEffect(
                        BlockPos::new(x, y, z).center(),
                        assets::sounds::portal::portal,
                        1.0,
                        pitch,
                    );
                }
                let spans_x = world::portal::spansX(&app_state.level.world_map, BlockPos::new(x, y, z));
                app_state.level.entities.spawnPortalParticles(
                    app_state.gpa,
                    BlockPos::new(x, y, z),
                    spans_x,
                    &mut app_state.level.world_map.rand,
                )?;
            }
            Block::FLOWING_WATER | Block::STATIONARY_WATER => {
                if app_state.level.world_map.rand.next_int_bound(water_sound_chance) != 0 {
                    continue;
                }
                let meta = app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z));
                if meta == 0 || meta >= 8 {
                    continue;
                }
                let volume = app_state.level.world_map.rand.next_float() * 0.25 + 12.0 / 16.0;
                let pitch = app_state.level.world_map.rand.next_float() * 1.0 + 0.5;
                app_state.level.world_map.playSoundEffect(
                    BlockPos::new(x, y, z).center(),
                    assets::sounds::liquid::water,
                    volume,
                    pitch,
                );
            }
            Block::FIRE => {
                if app_state.level.world_map.rand.next_int_bound(fire_sound_chance) == 0 {
                    let volume = 1.0 + app_state.level.world_map.rand.next_float();
                    let pitch = app_state.level.world_map.rand.next_float() * 0.7 + 0.3;
                    app_state.level.world_map.playSoundEffect(
                        BlockPos::new(x, y, z).center(),
                        assets::sounds::fire::fire,
                        volume,
                        pitch,
                    );
                }
                app_state.level.entities.spawnFireParticles(
                    app_state.gpa,
                    &mut app_state.level.world_map,
                    BlockPos::new(x, y, z),
                )?;
            }
            Block::TORCH => app_state.level.entities.spawnTorchParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::REDSTONE_WIRE => app_state.level.entities.spawnWireParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::TORCH_REDSTONE_ON => app_state.level.entities.spawnRedstoneTorchParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::REPEATER_ON => app_state.level.entities.spawnRepeaterParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            Block::ORE_REDSTONE_GLOWING => app_state.level.entities.spawnRedstoneOreParticles(
                app_state.gpa,
                &mut app_state.level.world_map,
                BlockPos::new(x, y, z),
            )?,
            Block::BURNING_FURNACE => app_state.level.entities.spawnFurnaceParticles(
                app_state.gpa,
                BlockPos::new(x, y, z),
                app_state
                    .level
                    .world_map
                    .getBlockMetadata(BlockPos::new(x, y, z)),
                &mut app_state.level.world_map.rand,
            )?,
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Drawable {
    w: gl::sizei,
    h: gl::sizei,
}

fn drawable_size(app_state: &AppState) -> Drawable {
    let s = match app_state.window.getSizeInPixels() {
        Ok(s) => s,
        Err(_) => {
            return Drawable {
                w: screen_width,
                h: screen_height,
            }
        }
    };
    Drawable {
        w: s[0].max(1) as gl::sizei,
        h: s[1].max(1) as gl::sizei,
    }
}

fn refresh_rate(app_state: &AppState) -> Option<f32> {
    let display = match app_state.window.getDisplayForWindow() {
        Ok(display) => display,
        Err(_) => return None,
    };
    let mode = match display.getCurrentMode() {
        Ok(mode) => mode,
        Err(_) => return None,
    };
    mode.refresh_rate
}

fn gui_size(app_state: &AppState) -> render::gui::Scaled {
    let px = drawable_size(app_state);
    render::gui::scaledResolution(
        px.w as f32,
        px.h as f32,
        app_state.settings.gui_scale.limit(),
    )
}

fn ui_context(app_state: &AppState, res: render::gui::Scaled) -> render::Ui {
    render::Ui {
        gpa: app_state.frame,
        shader: app_state.shader,
        textures: app_state.textures,
        font: app_state.font,
        mouse_x: app_state.mouse_x,
        mouse_y: app_state.mouse_y,
        res,
    }
}

fn draw_entity_mesh(mesh: &render::MeshBuilder) {
    if mesh.vertices.is_empty() {
        return;
    }
    let mut gpu = render::GpuMesh::upload(mesh);
    gpu.draw();
    gpu.deinit();
}

const underwater_fog_color: render::sky::Color = [0.02, 0.02, 0.2];
const underwater_fog_density: f32 = 0.1;
const underwater_fov_degrees: f32 = 60.0;
const lava_fog_color: render::sky::Color = [0.6, 0.1, 0.0];
const lava_fog_density: f32 = 2.0;

fn camera_submerged(app_state: &AppState) -> bool {
    if app_state.freecam.active {
        let eye = app_state.freecam.position;
        return game::physics::isInsideWater(&app_state.level.world_map, eye.x, eye.y, eye.z);
    }
    app_state.player.isSubmerged(&app_state.level.world_map)
}

fn camera_in_lava(app_state: &AppState) -> bool {
    if app_state.freecam.active {
        let eye = app_state.freecam.position;
        return game::physics::isInsideMaterial(
            &app_state.level.world_map,
            game::physics::Material::lava,
            eye.x,
            eye.y,
            eye.z,
        );
    }
    app_state.player.isEyeInLava(&app_state.level.world_map)
}

fn camera_fog_density(app_state: &AppState) -> Option<f32> {
    if camera_submerged(app_state) {
        return Some(underwater_fog_density);
    }
    if camera_in_lava(app_state) {
        return Some(lava_fog_density);
    }
    None
}

fn fog_brightness(app_state: &AppState) -> f32 {
    let partial = app_state.timer.render_partial_ticks;
    app_state.prev_fog_brightness
        + (app_state.fog_brightness - app_state.prev_fog_brightness) * partial
}

fn step_fog_brightness(app_state: &mut AppState) {
    let position = app_state.player.base.position;
    let light = world::light::brightnessAt(
        &app_state.level.world_map,
        BlockPos::new(
            math_util::floor_double(position.x),
            math_util::floor_double(position.y),
            math_util::floor_double(position.z),
        ),
        0,
    );
    let target =
        render::sky::fogBrightnessTarget(light, app_state.settings.render_distance.backingInt());

    app_state.prev_fog_brightness = app_state.fog_brightness;
    app_state.fog_brightness += (target - app_state.fog_brightness) * render::sky::fog_brightness_step;
}

fn compass_angle(app_state: &AppState) -> f64 {
    if app_state.screen != Screen::playing {
        return 0.0;
    }
    let to_spawn_x = app_state.level.spawn[0] as f64 - app_state.player.base.position.x;
    let to_spawn_z = app_state.level.spawn[2] as f64 - app_state.player.base.position.z;
    (app_state.player.yaw - 90.0) as f64 * std::f64::consts::PI / 180.0 - to_spawn_z.atan2(to_spawn_x)
}

fn clock_angle(app_state: &AppState) -> f64 {
    if app_state.screen != Screen::playing {
        return 0.0;
    }
    -(app_state.level.world_map.celestialAngle(1.0)) * std::f64::consts::PI * 2.0
}

fn horizon_color(app_state: &AppState) -> render::sky::Color {
    let near = if camera_submerged(app_state) {
        underwater_fog_color
    } else if camera_in_lava(app_state) {
        lava_fog_color
    } else if !app_state.dimension.hasSky() {
        app_state.dimension.fogColor()
    } else {
        let temperature: f32 = app_state.level.generator.temperatureAt(
            math_util::floor_double(app_state.player.base.position.x),
            math_util::floor_double(app_state.player.base.position.z),
        ) as f32;
        let render_distance = app_state.settings.render_distance.backingInt();
        let partial = app_state.timer.render_partial_ticks;
        let angle = app_state.level.world_map.celestialAngle(partial);
        render::sky::weatheredFogColor(
            render::sky::blendedFogColor(
                render::sky::skyColor(temperature, angle),
                render::sky::fogColor(angle),
                render_distance,
            ),
            app_state.level.world_map.weather.rain_strength(partial),
            app_state.level.world_map.weather.thunder_strength(partial),
        )
    };

    render::anaglyph::color(
        app_state.settings.anaglyph,
        render::sky::dimmed(near, fog_brightness(app_state)),
    )
}

fn setup_fog(app_state: &AppState, horizon: render::sky::Color) {
    app_state
        .shader
        .setInt(render::Uniform::u_fog_enabled, 1);
    app_state
        .shader
        .setVec3(render::Uniform::u_fog_color, horizon);

    if let Some(density) = camera_fog_density(app_state) {
        app_state
            .shader
            .setInt(render::Uniform::u_fog_exponential, 1);
        app_state
            .shader
            .setFloat(render::Uniform::u_fog_density, density);
        return;
    }

    let far = render::sky::farPlaneDistance(app_state.settings.render_distance.backingInt());
    app_state
        .shader
        .setInt(render::Uniform::u_fog_exponential, 0);
    app_state.shader.setFloat(
        render::Uniform::u_fog_start,
        if app_state.dimension.hasSky() {
            far * 0.25
        } else {
            0.0
        },
    );
    app_state.shader.setFloat(render::Uniform::u_fog_end, far);
}

fn listener_position(app_state: &AppState) -> Vec3 {
    if app_state.freecam.active {
        return app_state.freecam.position;
    }
    app_state.player.base.position
}

fn update_listener(app_state: &mut AppState) {
    if app_state.sound.is_none() {
        return;
    }
    let partial = app_state.timer.render_partial_ticks;
    if app_state.freecam.active {
        let camera = app_state.freecam.renderPosition(partial);
        let camera_yaw = app_state.freecam.prev_yaw
            + (app_state.freecam.yaw - app_state.freecam.prev_yaw) * partial;
        if let Some(sound) = &mut app_state.sound {
            let _ = sound.setListener(Vec3::new(camera.x, camera.y, camera.z), camera_yaw);
        }
        return;
    }
    let position = app_state.player.base.renderPosition(partial);
    let yaw = app_state.player.prev_yaw + (app_state.player.yaw - app_state.player.prev_yaw) * partial;
    if let Some(sound) = &mut app_state.sound {
        let _ = sound.setListener(
            Vec3::new(position.x, position.y + game::Player::eye_height, position.z),
            yaw,
        );
    }
}

fn render_world(app_state: &mut AppState, horizon: render::sky::Color) -> Result<()> {
    let pass = app_state.anaglyph_pass;
    update_listener(app_state);
    if pass.is_none() || pass == Some(0) {
        let deadline = app_state
            .settings
            .framerate_limit
            .rebuildDeadlineNs(app_state.frame_started_ns);
        app_state.chunk_updates_this_second += app_state.chunks.flush(
            app_state.gpa,
            &mut app_state.level.world_map,
            &app_state.colorizer,
            render::FlushOptions {
                smooth: app_state.settings.ambient_occlusion,
                fancy: app_state.settings.fancy_graphics,
                anaglyph: app_state.settings.anaglyph,
            },
            app_state.player.base.position.x,
            app_state.player.base.position.z,
            deadline,
        )?;
    }

    let px = drawable_size(app_state);
    let aspect: f32 = px.w as f32 / px.h as f32;
    let fov = if camera_submerged(app_state) {
        underwater_fov_degrees * std::f32::consts::PI / 180.0
    } else {
        fov_y_radians
    };
    let proj = render::anaglyph::projection(
        pass,
        Mat4::perspective(fov, aspect, near_plane, far_plane),
    );
    let partial = app_state.timer.render_partial_ticks;
    let eye_rotation = app_state.player.viewRotation();
    let camera = if app_state.freecam.active {
        app_state.freecam.rotationMatrix(partial)
    } else if app_state.player.sleeping {
        app_state.player.cameraRotation(&app_state.level.world_map)
    } else if app_state.third_person {
        let distance =
            app_state
                .player
                .thirdPersonDistance(&app_state.level.world_map, partial);
        Mat4::translation(0.0, 0.0, -distance as f32).mul(eye_rotation)
    } else {
        eye_rotation
    };
    let hurt = app_state.player.hurtMatrix(partial);
    let warp = portal_warp(app_state, partial);
    let view = render::anaglyph::view(
        pass,
        if app_state.freecam.active {
            camera
        } else if app_state.settings.view_bobbing {
            hurt.mul(app_state.player.bobMatrix(partial))
                .mul(warp)
                .mul(camera)
        } else {
            hurt.mul(warp).mul(camera)
        },
    );
    let view_proj = proj.mul(view);
    let camera_eye = if app_state.freecam.active {
        app_state.freecam.renderPosition(partial)
    } else if app_state.player.sleeping {
        app_state.player.sleepEyePosition(partial)
    } else {
        app_state.player.renderEyePosition(partial)
    };

    app_state.shader.use_();
    draw_sky(app_state, proj, partial, horizon)?;

    app_state
        .shader
        .setMat4(render::Uniform::u_view_proj, view_proj.m);
    app_state
        .shader
        .setVec3(render::Uniform::u_model_offset, [0.0, 0.0, 0.0]);
    setup_fog(app_state, horizon);
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.textures.terrain.bind();
    app_state.shader.setInt(render::Uniform::u_atlas, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    app_state
        .shader
        .setVec4(render::Uniform::u_tint, [1.0, 1.0, 1.0, 1.0]);
    let frustum = Frustum::from_view_projection(view_proj);
    gl::Enable(gl::CULL_FACE);
    app_state.chunks_drawn = app_state.chunks.drawSolid(
        app_state.frame,
        app_state.shader,
        frustum,
        render::Origin {
            x: camera_eye.x as f32,
            y: camera_eye.y as f32,
            z: camera_eye.z as f32,
        },
        app_state.settings.advanced_opengl && pass.is_none(),
        app_state.cloud_offset,
    )?;

    let mut atlas_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut shadow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for item in &app_state.level.entities.items.items {
        render::entity_render::appendItem(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            item,
            partial,
        )?;
        if app_state.settings.fancy_graphics {
            render::entity_render::appendItemShadow(
                &mut shadow_mesh,
                app_state.frame,
                &app_state.level.world_map,
                item,
                camera_eye,
                partial,
            )?;
        }
    }
    if app_state.settings.fancy_graphics {
        for mob in &app_state.level.entities.mobs.items {
            render::entity_render::appendEntityShadow(
                &mut shadow_mesh,
                app_state.frame,
                &app_state.level.world_map,
                &mob.animal.base,
                render::entity_render::mobShadowSize(mob.type_id),
                render::entity_render::shadow_opacity,
                camera_eye,
                partial,
            )?;
        }
    }
    for fx in &app_state.level.entities.pickups.items {
        let swallowed = fx.swallowed(&app_state.player, partial);
        render::entity_render::appendItem(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &swallowed,
            partial,
        )?;
    }
    for block in &app_state.level.entities.falling_blocks.items {
        render::entity_render::appendFallingBlock(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            block,
            partial,
        )?;
    }
    for lit in &app_state.level.entities.primed.items {
        render::entity_render::appendPrimedTnt(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            lit,
            partial,
        )?;
    }
    for (pos, piston) in &app_state.level.world_map.pistons {
        render::entity_render::appendMovingPiston(
            &mut atlas_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &app_state.colorizer,
            pos,
            piston,
            partial,
        )?;
    }
    let basis = render::entity_render::CameraBasis::fromLook(
        app_state.player.yaw,
        app_state.player.pitch,
    );
    let mut particle_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut item_particle_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for particle in &app_state.level.entities.particles.items {
        let target = match particle.kind {
            game::ParticleKind::digging => &mut atlas_mesh,
            game::ParticleKind::slime => &mut item_particle_mesh,
            _ => &mut particle_mesh,
        };
        render::entity_render::appendParticle(
            target,
            app_state.frame,
            &app_state.level.world_map,
            particle,
            basis,
            partial,
        )?;
    }
    for hook in &app_state.level.entities.hooks.items {
        if hook.dead {
            continue;
        }
        render::entity_render::appendFishHook(
            &mut particle_mesh,
            app_state.frame,
            &app_state.level.world_map,
            hook,
            basis,
            partial,
        )?;
    }
    let mut item_billboard_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for fireball in &app_state.level.entities.fireballs.items {
        if fireball.dead {
            continue;
        }
        render::entity_render::appendFireball(
            &mut item_billboard_mesh,
            app_state.frame,
            fireball,
            basis,
            partial,
        )?;
        render::entity_render::appendEntityFire(
            &mut atlas_mesh,
            app_state.frame,
            &fireball.base,
            basis,
            partial,
        )?;
    }
    for projectile in &app_state.level.entities.thrown.items {
        if projectile.dead {
            continue;
        }
        render::entity_render::appendThrown(
            &mut item_billboard_mesh,
            app_state.frame,
            projectile,
            basis,
            partial,
        )?;
    }
    for mob in &app_state.level.entities.mobs.items {
        if mob.animal.fire <= 0 {
            continue;
        }
        render::entity_render::appendEntityFire(
            &mut atlas_mesh,
            app_state.frame,
            &mob.animal.base,
            basis,
            partial,
        )?;
    }
    draw_entity_mesh(&atlas_mesh);
    if !shadow_mesh.vertices.is_empty() {
        app_state.textures.shadow.bind();
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        gl::DepthMask(gl::FALSE);
        draw_entity_mesh(&shadow_mesh);
        gl::DepthMask(gl::TRUE);
        gl::Disable(gl::BLEND);
        app_state.textures.terrain.bind();
    }
    draw_primed_tnt_flash(app_state, camera_eye, partial)?;
    if !particle_mesh.vertices.is_empty() {
        app_state.textures.particles.bind();
        draw_entity_mesh(&particle_mesh);
        app_state.textures.terrain.bind();
    }
    if !item_particle_mesh.vertices.is_empty() {
        app_state.textures.items.bind();
        draw_entity_mesh(&item_particle_mesh);
        app_state.textures.terrain.bind();
    }
    if !item_billboard_mesh.vertices.is_empty() {
        app_state.textures.items.bind();
        draw_entity_mesh(&item_billboard_mesh);
        app_state.textures.terrain.bind();
    }

    let mut cart_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut cargo_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for cart in &app_state.level.entities.minecarts.items {
        if cart.dead {
            continue;
        }
        render::entity_render::appendMinecart(
            &mut cart_mesh,
            app_state.frame,
            &app_state.level.world_map,
            cart,
            partial,
        )?;
        render::entity_render::appendMinecartCargo(
            &mut cargo_mesh,
            app_state.frame,
            &app_state.level.world_map,
            cart,
            partial,
        )?;
    }

    let mut boat_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for boat in &app_state.level.entities.boats.items {
        if boat.dead {
            continue;
        }
        render::entity_render::appendBoat(
            &mut boat_mesh,
            app_state.frame,
            &app_state.level.world_map,
            boat,
            partial,
        )?;
    }

    let mut pig_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut saddle_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut pigs = app_state.level.entities.of::<game::Pig>(game::mob::pig);
    while let Some(pig) = pigs.next() {
        render::entity_render::appendPig(
            &mut pig_mesh,
            app_state.frame,
            &app_state.level.world_map,
            pig,
            partial,
        )?;
        if pig.saddled {
            render::entity_render::appendPigSaddle(
                &mut saddle_mesh,
                app_state.frame,
                &app_state.level.world_map,
                pig,
                partial,
            )?;
        }
    }
    let mut cow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut cows = app_state.level.entities.of::<game::Cow>(game::mob::cow);
    while let Some(cow) = cows.next() {
        render::entity_render::appendCow(
            &mut cow_mesh,
            app_state.frame,
            &app_state.level.world_map,
            cow,
            partial,
        )?;
    }
    let mut chicken_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut chickens = app_state.level.entities.of::<game::Chicken>(game::mob::chicken);
    while let Some(chicken) = chickens.next() {
        render::entity_render::appendChicken(
            &mut chicken_mesh,
            app_state.frame,
            &app_state.level.world_map,
            chicken,
            partial,
        )?;
    }
    let mut sheep_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut fleece_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut flock = app_state.level.entities.of::<game::Sheep>(game::mob::sheep);
    while let Some(sheep) = flock.next() {
        render::entity_render::appendSheep(
            &mut sheep_mesh,
            app_state.frame,
            &app_state.level.world_map,
            sheep,
            partial,
        )?;
        if !sheep.sheared {
            render::entity_render::appendSheepFur(
                &mut fleece_mesh,
                app_state.frame,
                &app_state.level.world_map,
                sheep,
                partial,
            )?;
        }
    }
    let mut slime_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut slime_shell_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut slimes = app_state.level.entities.of::<game::Slime>(game::mob::slime);
    while let Some(slime) = slimes.next() {
        render::entity_render::appendSlime(
            &mut slime_mesh,
            app_state.frame,
            &app_state.level.world_map,
            slime,
            partial,
        )?;
        render::entity_render::appendSlimeShell(
            &mut slime_shell_mesh,
            app_state.frame,
            &app_state.level.world_map,
            slime,
            partial,
        )?;
    }
    let mut squid_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut shoal = app_state.level.entities.of::<game::Squid>(game::mob::squid);
    while let Some(squid) = shoal.next() {
        render::entity_render::appendSquid(
            &mut squid_mesh,
            app_state.frame,
            &app_state.level.world_map,
            squid,
            partial,
        )?;
    }
    let mut ghast_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut ghast_fire_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut ghasts = app_state.level.entities.of::<game::Ghast>(game::mob::ghast);
    while let Some(ghast) = ghasts.next() {
        let face = if ghast.isAttacking() {
            &mut ghast_fire_mesh
        } else {
            &mut ghast_mesh
        };
        render::entity_render::appendGhast(
            face,
            app_state.frame,
            &app_state.level.world_map,
            ghast,
            partial,
        )?;
    }
    let mut wolf_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut wolf_tame_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut wolf_angry_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut pack = app_state.level.entities.of::<game::Wolf>(game::mob::wolf);
    while let Some(wolf) = pack.next() {
        let coat = if wolf.tamed {
            &mut wolf_tame_mesh
        } else if wolf.angry {
            &mut wolf_angry_mesh
        } else {
            &mut wolf_mesh
        };
        render::entity_render::appendWolf(
            coat,
            app_state.frame,
            &app_state.level.world_map,
            wolf,
            partial,
        )?;
    }
    let mut spider_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut spider_eyes_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut spiders = app_state.level.entities.of::<game::Spider>(game::mob::spider);
    while let Some(spider) = spiders.next() {
        render::entity_render::appendSpider(
            &mut spider_mesh,
            app_state.frame,
            &app_state.level.world_map,
            spider,
            partial,
        )?;
        render::entity_render::appendSpiderEyes(
            &mut spider_eyes_mesh,
            app_state.frame,
            &app_state.level.world_map,
            spider,
            partial,
        )?;
    }
    let mut skeleton_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut bow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut skeletons = app_state.level.entities.of::<game::Skeleton>(game::mob::skeleton);
    while let Some(skeleton) = skeletons.next() {
        render::entity_render::appendSkeleton(
            &mut skeleton_mesh,
            app_state.frame,
            &app_state.level.world_map,
            skeleton,
            partial,
        )?;
        render::entity_render::appendSkeletonBow(
            &mut bow_mesh,
            app_state.frame,
            &app_state.level.world_map,
            skeleton,
            partial,
        )?;
    }
    let mut creeper_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut creepers = app_state.level.entities.of::<game::Creeper>(game::mob::creeper);
    while let Some(creeper) = creepers.next() {
        render::entity_render::appendCreeper(
            &mut creeper_mesh,
            app_state.frame,
            &app_state.level.world_map,
            creeper,
            partial,
        )?;
    }
    let mut zombie_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut shamblers = app_state.level.entities.of::<game::Zombie>(game::mob::zombie);
    while let Some(zombie) = shamblers.next() {
        render::entity_render::appendZombie(
            &mut zombie_mesh,
            app_state.frame,
            &app_state.level.world_map,
            zombie,
            partial,
        )?;
    }
    let mut giants = app_state.level.entities.of::<game::Giant>(game::mob::giant);
    while let Some(giant) = giants.next() {
        render::entity_render::appendGiant(
            &mut zombie_mesh,
            app_state.frame,
            &app_state.level.world_map,
            giant,
            partial,
        )?;
    }
    let mut pig_zombie_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut horde = app_state
        .level
        .entities
        .of::<game::PigZombie>(game::mob::pig_zombie);
    while let Some(pig_zombie) = horde.next() {
        render::entity_render::appendPigZombie(
            &mut pig_zombie_mesh,
            app_state.frame,
            &app_state.level.world_map,
            pig_zombie,
            partial,
        )?;
    }
    let mut painting_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for painting in &app_state.level.entities.paintings.items {
        render::entity_render::appendPainting(
            &mut painting_mesh,
            app_state.frame,
            &app_state.level.world_map,
            painting,
        )?;
    }
    if !painting_mesh.vertices.is_empty() {
        app_state.textures.art.bind();
        draw_entity_mesh(&painting_mesh);
        app_state.textures.terrain.bind();
    }

    let mut arrow_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for arrow in &app_state.level.entities.arrows.items {
        render::entity_render::appendArrow(
            &mut arrow_mesh,
            app_state.frame,
            &app_state.level.world_map,
            arrow,
            partial,
        )?;
    }
    if !arrow_mesh.vertices.is_empty() {
        app_state.textures.arrows.bind();
        draw_entity_mesh(&arrow_mesh);
        app_state.textures.terrain.bind();
    }

    let mut sign_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    let mut sign_text_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for (pos, sign) in &app_state.level.world_map.signs {
        let id = app_state.level.world_map.getBlock(*pos);
        if !id.isSign() {
            continue;
        }
        let meta = app_state.level.world_map.getBlockMetadata(*pos);
        render::sign_render::appendBoard(
            &mut sign_mesh,
            app_state.frame,
            &app_state.level.world_map,
            id,
            meta,
            *pos,
        )?;
        render::sign_render::appendText(
            &mut sign_text_mesh,
            app_state.frame,
            app_state.font,
            id,
            meta,
            *pos,
            sign,
            None,
        )?;
    }
    if !sign_mesh.vertices.is_empty() {
        app_state.textures.sign.bind();
        draw_entity_mesh(&sign_mesh);
        app_state.textures.terrain.bind();
    }
    if !sign_text_mesh.vertices.is_empty() {
        app_state.font.bind();
        gl::Disable(gl::CULL_FACE);
        gl::DepthMask(gl::FALSE);
        draw_entity_mesh(&sign_text_mesh);
        gl::DepthMask(gl::TRUE);
        gl::Enable(gl::CULL_FACE);
        app_state.textures.terrain.bind();
    }

    let mut icon_mesh: render::MeshBuilder = render::MeshBuilder::at(camera_eye);
    for item in &app_state.level.entities.items.items {
        render::entity_render::appendItemIcon(
            &mut icon_mesh,
            app_state.frame,
            &app_state.level.world_map,
            item,
            app_state.player.yaw,
            partial,
        )?;
    }
    for fx in &app_state.level.entities.pickups.items {
        let swallowed = fx.swallowed(&app_state.player, partial);
        render::entity_render::appendItemIcon(
            &mut icon_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &swallowed,
            app_state.player.yaw,
            partial,
        )?;
    }
    if !icon_mesh.vertices.is_empty() {
        app_state.textures.items.bind();
        draw_entity_mesh(&icon_mesh);
        app_state.textures.terrain.bind();
    }

    if !boat_mesh.vertices.is_empty() {
        app_state.textures.boat.bind();
        draw_entity_mesh(&boat_mesh);
    }
    if !cargo_mesh.vertices.is_empty() {
        app_state.textures.terrain.bind();
        draw_entity_mesh(&cargo_mesh);
    }
    if !cart_mesh.vertices.is_empty() {
        app_state.textures.cart.bind();
        draw_entity_mesh(&cart_mesh);
        app_state.textures.terrain.bind();
    }
    gl::Disable(gl::CULL_FACE);
    if !pig_mesh.vertices.is_empty() {
        app_state.textures.pig.bind();
        draw_entity_mesh(&pig_mesh);
        app_state.textures.terrain.bind();
    }

    if !saddle_mesh.vertices.is_empty() {
        app_state.textures.saddle.bind();
        draw_entity_mesh(&saddle_mesh);
        app_state.textures.terrain.bind();
    }

    if !sheep_mesh.vertices.is_empty() {
        app_state.textures.sheep.bind();
        draw_entity_mesh(&sheep_mesh);
        app_state.textures.terrain.bind();
    }

    if !fleece_mesh.vertices.is_empty() {
        app_state.textures.sheep_fur.bind();
        draw_entity_mesh(&fleece_mesh);
        app_state.textures.terrain.bind();
    }

    if !cow_mesh.vertices.is_empty() {
        app_state.textures.cow.bind();
        draw_entity_mesh(&cow_mesh);
        app_state.textures.terrain.bind();
    }

    if !chicken_mesh.vertices.is_empty() {
        app_state.textures.chicken.bind();
        draw_entity_mesh(&chicken_mesh);
        app_state.textures.terrain.bind();
    }

    for (mesh, name) in [
        (&wolf_mesh, "wolf"),
        (&wolf_tame_mesh, "wolf_tame"),
        (&wolf_angry_mesh, "wolf_angry"),
    ] {
        if !mesh.vertices.is_empty() {
            app_state.textures.byName(name).bind();
            draw_entity_mesh(mesh);
            app_state.textures.terrain.bind();
        }
    }

    if !squid_mesh.vertices.is_empty() {
        app_state.textures.squid.bind();
        draw_entity_mesh(&squid_mesh);
        app_state.textures.terrain.bind();
    }

    for (mesh, name) in [(&ghast_mesh, "ghast"), (&ghast_fire_mesh, "ghast_fire")] {
        if !mesh.vertices.is_empty() {
            app_state.textures.byName(name).bind();
            draw_entity_mesh(mesh);
            app_state.textures.terrain.bind();
        }
    }

    if !spider_mesh.vertices.is_empty() {
        app_state.textures.spider.bind();
        draw_entity_mesh(&spider_mesh);
        app_state.textures.spider_eyes.bind();
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        draw_entity_mesh(&spider_eyes_mesh);
        gl::Disable(gl::BLEND);
        app_state.textures.terrain.bind();
    }

    if !skeleton_mesh.vertices.is_empty() {
        app_state.textures.skeleton.bind();
        draw_entity_mesh(&skeleton_mesh);
        app_state.textures.terrain.bind();
    }

    if !bow_mesh.vertices.is_empty() {
        app_state.textures.items.bind();
        draw_entity_mesh(&bow_mesh);
        app_state.textures.terrain.bind();
    }

    if !creeper_mesh.vertices.is_empty() {
        app_state.textures.creeper.bind();
        draw_entity_mesh(&creeper_mesh);
        app_state.textures.terrain.bind();
    }

    if !zombie_mesh.vertices.is_empty() {
        app_state.textures.zombie.bind();
        draw_entity_mesh(&zombie_mesh);
        app_state.textures.terrain.bind();
    }

    if !pig_zombie_mesh.vertices.is_empty() {
        app_state.textures.pig_zombie.bind();
        draw_entity_mesh(&pig_zombie_mesh);
        app_state.textures.terrain.bind();
    }

    if !slime_mesh.vertices.is_empty() {
        app_state.textures.slime.bind();
        draw_entity_mesh(&slime_mesh);
        gl::Enable(gl::BLEND);
        gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        draw_entity_mesh(&slime_shell_mesh);
        gl::Disable(gl::BLEND);
        app_state.textures.terrain.bind();
    }

    draw_peers(app_state, camera_eye, partial)?;
    if app_state.third_person || app_state.player.sleeping || app_state.freecam.active {
        draw_player(app_state, camera_eye, partial)?;
    }
    gl::Enable(gl::CULL_FACE);
    draw_fish_lines(app_state, camera_eye, partial)?;

    draw_selection_outline(app_state, camera_eye)?;
    draw_breaking_crack(app_state, camera_eye)?;

    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::Disable(gl::CULL_FACE);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);
    app_state.chunks.drawTranslucent(
        app_state.frame,
        app_state.shader,
        frustum,
        render::Origin {
            x: camera_eye.x as f32,
            y: camera_eye.y as f32,
            z: camera_eye.z as f32,
        },
    )?;
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    gl::Disable(gl::BLEND);

    draw_lightning(app_state, view_proj, camera_eye)?;
    draw_weather(app_state, view_proj, camera_eye, partial)?;
    draw_clouds(app_state, proj, partial)?;
    if !app_state.third_person && !app_state.player.sleeping && !app_state.freecam.active {
        if !app_state.hide_gui {
            draw_held_item(app_state, proj, partial)?;
        }
        if app_state.player.fire > 0 {
            draw_fire_overlay(app_state, proj)?;
        }
    }
    Ok(())
}

fn draw_fire_overlay(app_state: &mut AppState, proj: Mat4) -> Result<()> {
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    app_state.shader.setInt(render::Uniform::u_fog_enabled, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    app_state
        .shader
        .setVec4(render::Uniform::u_tint, [1.0, 1.0, 1.0, 1.0]);
    app_state
        .shader
        .setVec3(render::Uniform::u_model_offset, [0.0, 0.0, 0.0]);
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.shader.setInt(render::Uniform::u_atlas, 0);
    app_state.textures.terrain.bind();

    for quad in 0..render::held_item::fire_quads {
        let mut mesh: render::MeshBuilder = render::MeshBuilder::default();

        let tile: u8 = render::TextureFx::fire_tile + quad as u8 * render::Atlas::tiles_per_row;
        render::held_item::appendFire(&mut mesh, app_state.frame, tile)?;
        let view = render::anaglyph::view(
            app_state.anaglyph_pass,
            render::held_item::fireMatrix(quad),
        );
        app_state
            .shader
            .setMat4(render::Uniform::u_view_proj, proj.mul(view).m);

        let mut gpu = render::GpuMesh::upload(&mesh);
        gpu.draw();
        gpu.deinit();
    }

    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    gl::Disable(gl::BLEND);
    Ok(())
}

fn draw_peers(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    if app_state.link.is_none() {
        return Ok(());
    }
    if app_state
        .link
        .as_ref()
        .map(|link| link.connection.peers.is_empty())
        .unwrap_or(true)
    {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    let mut heads: render::MeshBuilder = render::MeshBuilder::at(origin);
    {
        let link = match app_state.link.as_mut() {
            Some(link) => link,
            None => return Ok(()),
        };
        for peer in link.connection.peers.iter_mut() {
            render::entity_render::appendPlayer(
                &mut mesh,
                app_state.frame,
                &app_state.level.world_map,
                &peer.player,
                false,
                partial,
            )?;
            if let Some(id) = worn_block(&peer.player) {
                render::entity_render::appendPlayerHeadBlock(
                    &mut heads,
                    app_state.frame,
                    &app_state.level.world_map,
                    &peer.player,
                    false,
                    partial,
                    id,
                )?;
            }
        }
    }

    app_state.textures.char.bind();
    draw_entity_mesh(&mesh);
    app_state.textures.terrain.bind();
    draw_entity_mesh(&heads);
    Ok(())
}

fn draw_player(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    let holding_item = app_state.player.inventory.selectedStack().is_some();

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    render::entity_render::appendPlayer(
        &mut mesh,
        app_state.frame,
        &app_state.level.world_map,
        &app_state.player,
        holding_item,
        partial,
    )?;
    app_state.textures.char.bind();
    draw_entity_mesh(&mesh);

    for index in 0..game::Inventory::armor_size {
        let worn = match app_state.player.inventory.armor[index] {
            Some(worn) => worn,
            None => continue,
        };
        let piece = match worn.id {
            world::StackId::Item(item) => match item.armor() {
                Some(piece) => piece,
                None => continue,
            },
            world::StackId::Block(_) => continue,
        };
        let layer = render::mob_model::bipedArmor(piece.slot);

        let mut armor_mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
        render::entity_render::appendPlayerArmor(
            &mut armor_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &app_state.player,
            holding_item,
            partial,
            layer,
        )?;
        app_state
            .textures
            .armor(piece.material, layer.second_texture)
            .bind();
        draw_entity_mesh(&armor_mesh);
    }

    app_state.textures.terrain.bind();

    if let Some(id) = worn_block(&app_state.player) {
        let mut head_mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
        render::entity_render::appendPlayerHeadBlock(
            &mut head_mesh,
            app_state.frame,
            &app_state.level.world_map,
            &app_state.player,
            holding_item,
            partial,
            id,
        )?;
        draw_entity_mesh(&head_mesh);
    }
    Ok(())
}

fn worn_block(player: &game::Player) -> Option<world::Block> {
    let worn = match player.inventory.armor[world::item::ArmorSlot::helmet.backingInt() as usize] {
        Some(worn) => worn,
        None => return None,
    };
    match worn.id {
        world::StackId::Block(id) => {
            if id == Block::AIR {
                None
            } else {
                Some(id)
            }
        }
        world::StackId::Item(_) => None,
    }
}

fn draw_map_pass(mesh: &mut render::MeshBuilder, texture: impl render::Bindable) {
    if mesh.vertices.is_empty() {
        return;
    }
    texture.bind();
    let mut gpu = render::GpuMesh::upload(mesh);
    gpu.draw();
    gpu.deinit();
}

fn hand_brightness(app_state: &AppState) -> f32 {
    let eye = app_state.player.base.position;
    world::light::brightnessAt(
        &app_state.level.world_map,
        BlockPos::new(
            math_util::floor_double(eye.x),
            math_util::floor_double(eye.y + game::Player::eye_height),
            math_util::floor_double(eye.z),
        ),
        0,
    )
}

fn hand_light_rotation(player: &game::Player, partial: f32) -> Mat4 {
    let degrees = std::f32::consts::PI / 180.0;
    let pitch = player.prev_pitch + (player.pitch - player.prev_pitch) * partial;
    let yaw = player.prev_yaw + (player.yaw - player.prev_yaw) * partial;
    Mat4::rotation_y(-yaw * degrees).mul(Mat4::rotation_x(-pitch * degrees))
}

fn draw_held_map(
    app_state: &mut AppState,
    proj: Mat4,
    partial: f32,
    stack: game::ItemStack,
) -> Result<()> {
    let brightness = hand_brightness(app_state);
    let data = app_state.level.world_map.mapData(stack.meta as i16)?;

    let bob = if app_state.settings.view_bobbing {
        app_state.player.bobMatrix(partial)
    } else {
        Mat4::IDENTITY
    };
    let swing = app_state.player.swingProgress(partial);
    let equipped = app_state.equip.interpolated(partial);
    let pitch = app_state.player.prev_pitch
        + (app_state.player.pitch - app_state.player.prev_pitch) * partial;

    let placed = render::anaglyph::view(
        app_state.anaglyph_pass,
        app_state
            .player
            .hurtMatrix(partial)
            .mul(bob)
            .mul(render::map_render::baseMatrix(swing, equipped, pitch)),
    );
    let base = proj.mul(placed);
    let lit = hand_light_rotation(&app_state.player, partial).mul(placed);

    gl::Clear(gl::DEPTH_BUFFER_BIT);
    app_state
        .shader
        .setVec3(render::Uniform::u_model_offset, [0.0, 0.0, 0.0]);
    app_state.shader.setInt(render::Uniform::u_fog_enabled, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    app_state.shader.setVec4(
        render::Uniform::u_tint,
        [brightness, brightness, brightness, 1.0],
    );
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.shader.setInt(render::Uniform::u_atlas, 0);

    for side in render::map_render::arm_sides {
        let mut arm: render::MeshBuilder = render::MeshBuilder::default();
        let arm_matrix = render::map_render::armMatrix(side);
        render::held_item::appendArm(
            &mut arm,
            app_state.frame,
            1.0,
            render::item_lighting::orientOf(lit.mul(arm_matrix)),
        )?;
        app_state
            .shader
            .setMat4(render::Uniform::u_view_proj, base.mul(arm_matrix).m);
        draw_map_pass(&mut arm, app_state.textures.char);
    }

    let board_matrix = render::map_render::boardMatrix(swing);
    let board_shade = render::item_lighting::shade(render::item_lighting::normalized(
        render::item_lighting::turned(
            render::item_lighting::orientOf(lit.mul(board_matrix)),
            render::map_render::board_normal,
        ),
    ));
    let board_tint = (brightness * board_shade).min(1.0);
    app_state.shader.setVec4(
        render::Uniform::u_tint,
        [board_tint, board_tint, board_tint, 1.0],
    );
    app_state
        .shader
        .setMat4(render::Uniform::u_view_proj, base.mul(board_matrix).m);
    gl::Disable(gl::CULL_FACE);

    let mut background: render::MeshBuilder = render::MeshBuilder::default();
    render::map_render::appendBackground(&mut background, app_state.frame)?;
    draw_map_pass(&mut background, app_state.textures.map_background);

    app_state
        .map_surface
        .upload(&data.colors, app_state.settings.anaglyph);
    let mut face: render::MeshBuilder = render::MeshBuilder::default();
    render::map_render::appendFace(&mut face, app_state.frame)?;
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);
    draw_map_pass(&mut face, app_state.map_surface);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    gl::Disable(gl::BLEND);

    let mut markers: render::MeshBuilder = render::MeshBuilder::default();
    render::map_render::appendMarkers(&mut markers, app_state.frame, &data.markers)?;
    draw_map_pass(&mut markers, app_state.textures.map_icons);

    let mut label: render::MeshBuilder = render::MeshBuilder::default();
    let mut name = [0u8; 16];
    render::map_render::appendLabel(
        &mut label,
        app_state.frame,
        app_state.font,
        render::map_render::labelText(&mut name, data.id),
    )?;
    draw_map_pass(&mut label, app_state.font);

    app_state.textures.terrain.bind();
    Ok(())
}

fn draw_held_item(app_state: &mut AppState, proj: Mat4, partial: f32) -> Result<()> {
    let brightness = hand_brightness(app_state);

    let mut mesh: render::MeshBuilder = render::MeshBuilder::default();

    let bob = if app_state.settings.view_bobbing {
        app_state.player.bobMatrix(partial)
    } else {
        Mat4::IDENTITY
    };
    let swing = app_state.player.swingProgress(partial);
    let equipped = app_state.equip.interpolated(partial);
    if let Some(shown) = app_state.equip.shown {
        if shown.id.eql(world::StackId::Item(world::Item::MAP)) {
            return draw_held_map(app_state, proj, partial, shown);
        }
    }
    let shape = render::held_item::heldShape(app_state.equip.shown);

    let placed = render::anaglyph::view(
        app_state.anaglyph_pass,
        app_state.player.hurtMatrix(partial).mul(bob),
    );
    let lamps = hand_light_rotation(&app_state.player, partial).mul(placed);
    let mut transform = proj.mul(placed);
    match shape {
        Some(held) => {
            let mut held_matrix = render::held_item::handMatrix(swing, equipped);
            if render::held_item::turnsAroundInHand(app_state.equip.shown) {
                held_matrix = held_matrix.mul(Mat4::rotation_y(std::f32::consts::PI));
            }
            transform = transform.mul(held_matrix);
            let material = render::item_lighting::material(brightness, [1.0, 1.0, 1.0]);
            match held {
                render::held_item::HeldShape::cube(id) => {
                    render::held_item::appendBlock(
                        &mut mesh,
                        app_state.frame,
                        id,
                        render::held_item::AppendOptions {
                            orient: render::item_lighting::orientOf(lamps.mul(held_matrix)),
                            material,
                        },
                    )?
                }
                render::held_item::HeldShape::sprite(sprite) => {
                    let sprite_matrix = render::held_item::spriteMatrix();
                    render::held_item::appendSprite(
                        &mut mesh,
                        app_state.frame,
                        sprite.tile,
                        render::held_item::AppendOptions {
                            orient: render::item_lighting::orientOf(
                                lamps.mul(held_matrix).mul(sprite_matrix),
                            ),
                            material,
                        },
                    )?;
                    transform = transform.mul(sprite_matrix);
                }
            }
        }
        None => {
            let arm_matrix = render::held_item::armMatrix(swing, equipped);
            transform = transform.mul(arm_matrix);
            render::held_item::appendArm(
                &mut mesh,
                app_state.frame,
                brightness,
                render::item_lighting::orientOf(lamps.mul(arm_matrix)),
            )?;
        }
    }

    gl::Clear(gl::DEPTH_BUFFER_BIT);
    app_state
        .shader
        .setMat4(render::Uniform::u_view_proj, transform.m);
    app_state
        .shader
        .setVec3(render::Uniform::u_model_offset, [0.0, 0.0, 0.0]);
    app_state.shader.setInt(render::Uniform::u_fog_enabled, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    app_state
        .shader
        .setVec4(render::Uniform::u_tint, [1.0, 1.0, 1.0, 1.0]);
    gl::ActiveTexture(gl::TEXTURE0);
    app_state.shader.setInt(render::Uniform::u_atlas, 0);
    match shape {
        Some(held) => match held {
            render::held_item::HeldShape::cube(_) => app_state.textures.terrain.bind(),
            render::held_item::HeldShape::sprite(sprite) => match sprite.atlas {
                render::held_item::SpriteAtlas::terrain => app_state.textures.terrain.bind(),
                render::held_item::SpriteAtlas::items => app_state.textures.items.bind(),
            },
        },
        None => app_state.textures.char.bind(),
    }

    let mut gpu = render::GpuMesh::upload(&mesh);
    gpu.draw();
    gpu.deinit();
    app_state.textures.terrain.bind();
    Ok(())
}

fn draw_primed_tnt_flash(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    if app_state.level.entities.primed.items.is_empty() {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    for lit in &app_state.level.entities.primed.items {
        render::entity_render::appendPrimedTntFlash(&mut mesh, app_state.frame, lit, partial)?;
    }
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    app_state.shader.setInt(render::Uniform::u_textured, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);
    app_state
        .shader
        .setVec4(render::Uniform::u_tint, [1.0, 1.0, 1.0, 1.0]);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::DST_ALPHA);

    draw_entity_mesh(&mesh);

    gl::Disable(gl::BLEND);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    Ok(())
}

fn draw_lightning(app_state: &mut AppState, view_proj: Mat4, origin: Vec3) -> Result<()> {
    if app_state.level.entities.bolts.items.is_empty() {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);

    for bolt in &app_state.level.entities.bolts.items {
        if !bolt.isVisible() {
            continue;
        }
        render::lightning::append(&mut mesh, app_state.frame, bolt.base.position, bolt.seed)?;
    }
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    app_state
        .shader
        .setMat4(render::Uniform::u_view_proj, view_proj.m);
    app_state.shader.setInt(render::Uniform::u_textured, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);
    app_state
        .shader
        .setVec4(render::Uniform::u_tint, [1.0, 1.0, 1.0, 1.0]);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE);
    gl::Disable(gl::CULL_FACE);
    gl::DepthMask(gl::FALSE);

    let mut gpu = render::GpuMesh::upload(&mesh);
    gpu.draw();
    gpu.deinit();

    gl::DepthMask(gl::TRUE);
    gl::Disable(gl::BLEND);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state.textures.terrain.bind();
    Ok(())
}

fn draw_weather(
    app_state: &mut AppState,
    view_proj: Mat4,
    origin: Vec3,
    partial: f32,
) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let strength = app_state.level.world_map.weather.rain_strength(partial);
    if strength <= 0.0 {
        return Ok(());
    }

    let eye = app_state.player.base.renderPosition(partial);
    let view: render::weather::View<'_> = render::weather::View {
        world_map: &app_state.level.world_map,
        eye: Vec3::new(eye.x, eye.y + game::Player::eye_height, eye.z),
        tick_count: app_state.level.tick_count as i64,
        partial_ticks: partial,
        strength,
        fancy: app_state.settings.fancy_graphics,
    };

    app_state
        .shader
        .setMat4(render::Uniform::u_view_proj, view_proj.m);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state
        .shader
        .setFloat(render::Uniform::u_alpha_cutoff, render::weather::alpha_cutoff);
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::Disable(gl::CULL_FACE);

    draw_weather_layer(
        app_state,
        view,
        origin,
        &app_state.textures.snow,
        render::weather::appendSnow,
    )?;
    draw_weather_layer(
        app_state,
        view,
        origin,
        &app_state.textures.rain,
        render::weather::appendRain,
    )?;

    gl::Disable(gl::BLEND);
    app_state
        .shader
        .setFloat(render::Uniform::u_alpha_cutoff, render::Shader::default_alpha_cutoff);
    app_state.textures.terrain.bind();
    Ok(())
}

fn draw_weather_layer(
    app_state: &AppState,
    view: render::weather::View<'_>,
    origin: Vec3,
    atlas: &render::Atlas,
    append: fn(&mut render::MeshBuilder, Gpa, render::weather::View<'_>) -> Result<()>,
) -> Result<()> {
    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);

    append(&mut mesh, app_state.frame, view)?;
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    atlas.bind();
    let mut gpu = render::GpuMesh::upload(&mesh);
    gpu.draw();
    gpu.deinit();
    Ok(())
}

fn draw_clouds(app_state: &mut AppState, proj: Mat4, partial: f32) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let angle = app_state.level.world_map.celestialAngle(partial);
    let player_eye = app_state.player.base.renderPosition(partial);
    let eye = if app_state.freecam.active {
        app_state.freecam.renderPosition(partial)
    } else {
        Vec3::new(
            player_eye.x,
            player_eye.y + game::Player::eye_height,
            player_eye.z,
        )
    };
    let hurt = app_state.player.hurtMatrix(partial);
    let warp = portal_warp(app_state, partial);
    let rotation = render::anaglyph::view(
        app_state.anaglyph_pass,
        if app_state.freecam.active {
            app_state.freecam.rotationMatrix(partial)
        } else if app_state.settings.view_bobbing {
            hurt.mul(app_state.player.bobMatrix(partial))
                .mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        } else {
            hurt.mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        },
    );

    let ticks: f64 = app_state.cloud_offset as f64;
    render::SkyRenderer::drawClouds(
        render::CloudDrawOptions {
            shader: app_state.shader,
            textures: app_state.textures,
            gpa: app_state.frame,
            view_proj: proj.mul(rotation),
            eye,
            scroll: (ticks + partial as f64) * render::sky::cloud_scroll_per_tick,
            color: render::sky::cloudColor(angle),
        },
        app_state.settings.fancy_graphics,
        app_state.anaglyph_pass,
    )
}

fn portal_warp(app_state: &AppState, partial: f32) -> Mat4 {
    app_state
        .player
        .portalMatrix(partial, app_state.level.tick_count)
}

fn weathered_sky(
    app_state: &AppState,
    color: render::sky::Color,
    partial: f32,
) -> render::sky::Color {
    let flash = app_state.level.world_map.weather.flash as f32 - partial;
    render::sky::weatheredSkyColor(
        color,
        app_state.level.world_map.weather.rain_strength(partial),
        app_state.level.world_map.weather.thunder_strength(partial),
        flash,
    )
}

fn draw_sky(
    app_state: &mut AppState,
    proj: Mat4,
    partial: f32,
    horizon: render::sky::Color,
) -> Result<()> {
    if !app_state.dimension.hasSky() {
        return Ok(());
    }

    let render_distance = app_state.settings.render_distance.backingInt();
    if !render::SkyRenderer::visibleAt(render_distance) {
        return Ok(());
    }

    let angle = app_state.level.world_map.celestialAngle(partial);
    let temperature: f32 = app_state.level.generator.temperatureAt(
        math_util::floor_double(app_state.player.base.position.x),
        math_util::floor_double(app_state.player.base.position.z),
    ) as f32;
    let hurt = app_state.player.hurtMatrix(partial);
    let warp = portal_warp(app_state, partial);
    let rotation = render::anaglyph::view(
        app_state.anaglyph_pass,
        if app_state.freecam.active {
            app_state.freecam.rotationMatrix(partial)
        } else if app_state.settings.view_bobbing {
            hurt.mul(app_state.player.bobMatrix(partial))
                .mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        } else {
            hurt.mul(warp)
                .mul(app_state.player.cameraRotation(&app_state.level.world_map))
        },
    );

    let sky_color = weathered_sky(app_state, render::sky::skyColor(temperature, angle), partial);
    app_state.sky.draw(render::SkyDrawOptions {
        shader: app_state.shader,
        textures: app_state.textures,
        gpa: app_state.frame,
        projection: proj,
        view_rotation: rotation,
        celestial_angle: angle,
        sky_color,
        fog_color: horizon,
        far_plane_distance: render::sky::farPlaneDistance(render_distance),
        fog_density: camera_fog_density(app_state),
        pass: app_state.anaglyph_pass,
    })
}

fn draw_breaking_crack(app_state: &mut AppState, origin: Vec3) -> Result<()> {
    let digging = match app_state.digging {
        Some(digging) => digging,
        None => return Ok(()),
    };
    if digging.progress <= 0.0 {
        return Ok(());
    }

    let id = app_state.level.world_map.getBlock(digging.pos);
    if id == Block::AIR {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    render::selection::appendCrack(
        &mut mesh,
        app_state.frame,
        &app_state.level.world_map,
        &app_state.colorizer,
        id,
        app_state.level.world_map.getBlockMetadata(digging.pos),
        digging.pos,
        digging.progress,
    )?;

    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::DST_COLOR, gl::SRC_COLOR);
    gl::PolygonOffset(-3.0, -3.0);
    gl::Enable(gl::POLYGON_OFFSET_FILL);

    let mut gpu = render::GpuMesh::upload(&mesh);
    gpu.draw();
    gpu.deinit();

    gl::Disable(gl::POLYGON_OFFSET_FILL);
    gl::PolygonOffset(0.0, 0.0);
    gl::Disable(gl::BLEND);
    Ok(())
}

fn draw_fish_lines(app_state: &mut AppState, origin: Vec3, partial: f32) -> Result<()> {
    if app_state.level.entities.hooks.items.is_empty() {
        return Ok(());
    }

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);

    let player = &app_state.player;
    let angler: game::Angler = game::Angler {
        eye: player.renderEyePosition(partial),
        yaw: player.prev_yaw + (player.yaw - player.prev_yaw) * partial,
        pitch: player.prev_pitch + (player.pitch - player.prev_pitch) * partial,
        body_yaw: player.prev_render_yaw
            + (player.render_yaw - player.prev_render_yaw) * partial,
        swing: player.swingProgress(partial),
        third_person: app_state.third_person,
    };

    for hook in &app_state.level.entities.hooks.items {
        if hook.dead || hook.angler != player.base.id {
            continue;
        }
        render::entity_render::appendFishLine(&mut mesh, app_state.frame, hook, angler, partial)?;
    }
    if mesh.vertices.is_empty() {
        return Ok(());
    }

    gl::LineWidth(2.0);
    app_state.shader.setInt(render::Uniform::u_textured, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);

    let mut gpu = render::GpuMesh::uploadLines(&mesh);
    gpu.draw();
    gpu.deinit();

    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    gl::LineWidth(1.0);
    Ok(())
}

fn draw_selection_outline(app_state: &mut AppState, origin: Vec3) -> Result<()> {
    let hit = match picked_block(app_state) {
        Some(hit) => hit,
        None => return Ok(()),
    };

    let mut mesh: render::MeshBuilder = render::MeshBuilder::at(origin);
    let id = app_state.level.world_map.getBlock(hit.pos);
    render::selection::appendOutline(
        &mut mesh,
        app_state.frame,
        id,
        app_state.level.world_map.getBlockMetadata(hit.pos),
        hit.pos,
    )?;

    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::DepthMask(gl::FALSE);
    gl::LineWidth(2.0);
    app_state.shader.setInt(render::Uniform::u_textured, 0);
    app_state.shader.setInt(render::Uniform::u_alpha_test, 0);

    let mut gpu = render::GpuMesh::uploadLines(&mesh);
    gpu.draw();
    gpu.deinit();

    app_state.shader.setInt(render::Uniform::u_alpha_test, 1);
    app_state.shader.setInt(render::Uniform::u_textured, 1);
    gl::LineWidth(1.0);
    gl::DepthMask(gl::TRUE);
    gl::Disable(gl::BLEND);
    Ok(())
}

pub fn iterate(app_state: &mut AppState) -> Result<sdl3::AppResult> {
    gl::makeProcTableCurrent(&app_state.gl_procs);
    app_state.frame.reset();
    let px = drawable_size(app_state);
    gl::Viewport(0, 0, px.w, px.h);
    let gui = gui_size(app_state);

    app_state.fps_capper.mode = match app_state
        .settings
        .framerate_limit
        .fpsCap(refresh_rate(app_state))
    {
        Some(cap) => sdl3::extras::Mode::limited(cap),
        None => sdl3::extras::Mode::unlimited,
    };
    let dt = app_state.fps_capper.delay();
    let _ = dt;

    if pad_frame(app_state)? == sdl3::AppResult::Success {
        return Ok(sdl3::AppResult::Success);
    }
    if TOUCH_UI {
        slot_press_frame(app_state)?;
    }

    app_state.frame_started_ns = sdl3::timer::getNanosecondsSinceInit();
    app_state.chunk_stream_deadline_ns = app_state
        .frame_started_ns
        .wrapping_add(chunk_stream_budget_ns);
    app_state.chunk_streamed_this_frame = false;

    if sdl3::timer::getMillisecondsSinceInit() < app_state.mojang_until_ms {
        render::screen::mojang::draw(ui_context(app_state, gui))?;
        sdl3::video::gl::swapWindow(&mut app_state.window)?;
        return Ok(sdl3::AppResult::Run);
    }

    app_state.frames_this_second += 1;
    let now_ms = sdl3::timer::getMillisecondsSinceInit();
    if now_ms.wrapping_sub(app_state.debug_latched_ms) >= 1000 {
        app_state.debug_fps = app_state.frames_this_second;
        app_state.debug_chunk_updates = app_state.chunk_updates_this_second;
        app_state.frames_this_second = 0;
        app_state.chunk_updates_this_second = 0;
        app_state.debug_latched_ms = now_ms;
    }

    let world_ticking = app_state.screen == Screen::playing && !app_state.paused;
    if world_ticking {
        app_state
            .timer
            .advance(sdl3::timer::getNanosecondsSinceInit());
    } else {
        app_state
            .timer
            .advance_holding_partial(sdl3::timer::getNanosecondsSinceInit());
    }

    let ticks_started_ns = sdl3::timer::getNanosecondsSinceInit();
    for _ in 0..app_state.timer.elapsed_ticks {
        sync_stats(app_state);
    }
    if world_ticking {
        for _ in 0..app_state.timer.elapsed_ticks {
            tick(app_state)?;
        }
    } else if app_state.screen == Screen::create_world {
        for _ in 0..app_state.timer.elapsed_ticks {
            app_state.create_state.tick();
        }
    } else if app_state.screen == Screen::multiplayer {
        for _ in 0..app_state.timer.elapsed_ticks {
            app_state.multiplayer_state.tick();
        }
    } else if app_state.screen == Screen::playing && app_state.paused {
        let elapsed = app_state.timer.elapsed_ticks.max(0) as u32;
        app_state.pause_ticks = app_state.pause_ticks.saturating_add(elapsed);
        if app_state.achievements_open {
            for _ in 0..app_state.timer.elapsed_ticks {
                app_state.achievements_view.tick();
            }
        }
        step_pause_save(app_state)?;
    }

    if !app_state.paused && app_state.timer.elapsed_ticks > 0 {
        let spins_freely =
            app_state.screen == Screen::playing && !app_state.dimension.hasSky();
        for _ in 0..app_state.timer.elapsed_ticks {
            let compass = compass_angle(app_state);
            let clock = clock_angle(app_state);
            app_state.texture_fx.tick(compass, clock, spins_freely);
        }
        app_state.texture_fx.upload(
            app_state.textures.terrain,
            app_state.textures.items,
            app_state.settings.anaglyph,
        );
    }
    let tick_ns = sdl3::timer::getNanosecondsSinceInit().wrapping_sub(ticks_started_ns);

    if app_state.screen == Screen::loading {
        step_loading(app_state)?;
    }

    let horizon = horizon_color(app_state);
    gl::Enable(gl::DEPTH_TEST);
    gl::ClearColor(horizon[0], horizon[1], horizon[2], 1.0);

    if app_state.third_person
        && app_state
            .player
            .isInsideOpaqueBlock(&app_state.level.world_map)
    {
        app_state.third_person = false;
    }

    if app_state.settings.anaglyph && app_state.screen == Screen::playing {
        for eye in 0..2 {
            app_state.anaglyph_pass = Some(eye as u8);
            render::anaglyph::beginPass(app_state.anaglyph_pass);
            gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
            render_world(app_state, horizon)?;
        }
        app_state.anaglyph_pass = None;
        render::anaglyph::endPasses();
    } else {
        render::anaglyph::beginPass(None);
        gl::Clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        if app_state.screen == Screen::playing {
            render_world(app_state, horizon)?;
        }
    }

    let ui = ui_context(app_state, gui);
    let backdrop: render::screen::options::Backdrop = if app_state.options_parent
        == OptionsParent::pause
    {
        render::gui::Backdrop::veil
    } else {
        render::gui::Backdrop::dirt
    };

    if app_state.screen == Screen::playing {
        if camera_submerged(app_state) && !app_state.player.sleeping {
            let sample = app_state.player.base.lightSamplePosition();
            let brightness = world::light::brightnessAt(
                &app_state.level.world_map,
                BlockPos::new(sample[0], sample[1], sample[2]),
                0,
            );
            render::underwater::draw(
                app_state.frame,
                app_state.shader,
                app_state.textures.water,
                app_state.player.yaw,
                app_state.player.pitch,
                brightness,
            )?;
        }
        let blurred = match worn_block(&app_state.player) {
            Some(id) => id == Block::PUMPKIN,
            None => false,
        };
        if blurred && !app_state.third_person && !app_state.freecam.active {
            render::pumpkin_blur::draw(
                app_state.frame,
                app_state.shader,
                app_state.textures.pumpkin_blur,
            )?;
        }
        let in_portal = app_state
            .player
            .portalOverlay(app_state.timer.render_partial_ticks);
        if in_portal > 0.0 {
            render::portal_overlay::draw(
                app_state.frame,
                app_state.shader,
                app_state.textures.terrain,
                in_portal,
            )?;
        }
        if !app_state.hide_gui || !world_focused(app_state) {
            render::hud::draw(
                ui,
                &app_state.player.inventory,
                &app_state.player,
                camera_submerged(app_state),
                app_state.level.tick_count as i64,
            )?;
            if TOUCH_UI && world_focused(app_state) && !app_state.pad.active {
                if let Some(atlas) = app_state.touch_atlas {
                    let held = touch_held(app_state);
                    render::touch::draw(
                        ui,
                        render::touch::DrawOptions {
                            scheme: app_state.settings.touch_scheme,
                            buttons: app_state.settings.touch_buttons,
                            origin: app_state.touch_origin,
                            move_: app_state.touch_move,
                            held,
                        },
                        atlas,
                    )?;
                }
            }
            if app_state.show_debug {
                render::debug_overlay::draw(ui, debug_stats(app_state))?;
            }
            render::chat::draw(ui, &mut app_state.chat)?;
        }
    }

    if app_state.controls_open {
        render::screen::controls::draw(ui, &app_state.settings, backdrop, app_state.rebinding)?;
    } else if app_state.video_open {
        render::screen::video_settings::draw(ui, &app_state.settings, backdrop)?;
    } else if app_state.options_open {
        render::screen::options::draw(ui, &app_state.settings, backdrop)?;
    } else if app_state.stats_open {
        {
            let tab = app_state.stats_view.tab;
            let current = app_state.stats_view.scrollOf();
            let clamped = render::screen::stats::clampScroll(gui, &app_state.stats_view, current);
            app_state.stats_view.scroll.set(tab, clamped);
        }
        render::screen::stats::draw(ui, &app_state.stats_view, &app_state.stats)?;
    } else if app_state.achievements_open {
        app_state.achievements_view.drag(
            app_state.mouse_x,
            app_state.mouse_y,
            gui,
            app_state.achievements_grabbing,
        );
        let key = inventory_key_name(app_state);
        render::screen::achievements::draw(
            ui,
            &app_state.achievements_view,
            &app_state.stats,
            1.0,
            sdl3::timer::getMillisecondsSinceInit() as f32,
            key,
        )?;
    } else if app_state.screen == Screen::title {
        render::screen::title::draw(
            ui,
            app_state.splash,
            sdl3::timer::getMillisecondsSinceInit(),
            app_state.github_icon,
        )?;
    } else if app_state.screen == Screen::select_world {
        app_state.list_scroll = render::screen::select_world::clampScroll(
            gui,
            app_state.summaries.len(),
            app_state.list_scroll,
        );
        render::screen::select_world::draw(
            ui,
            &app_state.summaries,
            app_state.selected_world,
            app_state.list_scroll,
        )?;
    } else if app_state.screen == Screen::create_world {
        render::screen::create_world::draw(ui, &app_state.create_state)?;
    } else if app_state.screen == Screen::multiplayer {
        render::screen::multiplayer::draw(ui, &mut app_state.multiplayer_state)?;
    } else if app_state.screen == Screen::texture_packs {
        app_state.pack_scroll = render::screen::texture_packs::clampScroll(
            gui,
            app_state.packs.len(),
            app_state.pack_scroll,
        );
        let selected =
            render::texture_pack::indexOf(&app_state.packs, app_state.settings.skin.text());
        render::screen::texture_packs::draw(
            ui,
            &app_state.packs,
            &app_state.pack_thumbnails,
            selected,
            app_state.pack_scroll,
        )?;
    } else if app_state.screen == Screen::confirm_delete {
        let name = match app_state.selected_world {
            Some(index) => app_state.summaries[index].name.clone(),
            None => String::new(),
        };
        let line = format!("'{name}' will be lost forever! (A long time!)");
        render::screen::confirm::draw(
            ui,
            "Are you sure you want to delete this world?",
            &line,
            "Delete",
        )?;
    } else if app_state.screen == Screen::loading {
        let total = app_state.loading.total;
        let progress: i32 = if total == 0 {
            0
        } else {
            (app_state.loading.done * 100 / total) as i32
        };
        render::screen::loading::draw(ui, app_state.loading.title, "Building terrain", progress)?;
    } else if app_state.dead {
        render::screen::death::draw(ui)?;
    } else if app_state.paused {
        render::menu::draw(
            ui,
            app_state.pause_saving,
            app_state.pause_ticks,
            app_state.timer.render_partial_ticks,
        )?;
    } else if let Some(furnace) = opened_furnace(app_state) {
        render::screen::furnace::draw(
            ui,
            &app_state.player.inventory,
            &furnace,
            app_state.held_stack,
        )?;
    } else if let Some(open) = opened_chest(app_state) {
        render::screen::chest::draw(
            ui,
            &app_state.player.inventory,
            &open.upper,
            open.lower.as_ref(),
            app_state.held_stack,
        )?;
    } else if let Some(open) = opened_dispenser(app_state) {
        render::screen::dispenser::draw(
            ui,
            &app_state.player.inventory,
            &open,
            app_state.held_stack,
        )?;
    } else if let Some(cart) = opened_minecart(app_state) {
        render::screen::chest::drawCargo(
            ui,
            &app_state.player.inventory,
            &cart.items,
            game::Minecart::inventory_name,
            app_state.held_stack,
        )?;
    } else if app_state.workbench_open {
        render::screen::crafting::draw(
            ui,
            &app_state.player.inventory,
            app_state.workbench_grid,
            app_state.held_stack,
        )?;
    } else if let Some(open) = app_state.sign_edit {
        let id = app_state.level.world_map.getBlock(open.pos);
        let meta = app_state.level.world_map.getBlockMetadata(open.pos);
        let state = app_state
            .level
            .world_map
            .signAt(open.pos)
            .cloned()
            .unwrap_or_default();
        render::screen::edit_sign::draw(ui, open, id, meta, state)?;
    } else if app_state.inventory_open {
        render::screen::inventory::draw(
            ui,
            render::mob_model::biped,
            &app_state.player.inventory,
            app_state.crafting_grid,
            app_state.held_stack,
        )?;
    }

    let now_ns = sdl3::timer::getNanosecondsSinceInit();
    if app_state.show_debug {
        app_state.debug_graph.record(now_ns, tick_ns);
        render::debug_graph::draw(
            app_state.frame,
            app_state.shader,
            &mut app_state.debug_graph,
            px.w as f32,
            px.h as f32,
        )?;
    } else {
        app_state.debug_graph.skip(now_ns);
    }

    render::achievement_toast::draw(
        ui_context(app_state, gui),
        app_state.achievement_toast,
        sdl3::timer::getMillisecondsSinceInit() as f32,
        inventory_key_name(app_state),
    )?;

    if app_state.pad.active && app_state.screen != Screen::loading && !world_focused(app_state) {
        render::hud::drawCursor(ui_context(app_state, gui))?;
    }

    if app_state.screenshot_pending {
        app_state.screenshot_pending = false;
        take_screenshot(app_state, px.w, px.h);
    }

    sdl3::video::gl::swapWindow(&mut app_state.window)?;

    Ok(sdl3::AppResult::Run)
}

fn type_text(app_state: &mut AppState, text: &[u8]) {
    if let Some(open) = app_state.sign_edit {
        if let Some(state) = edited_sign(app_state) {
            for &c in text {
                if !render::chat::isAllowed(c) {
                    continue;
                }
                state.append(open.line, c);
            }
        }
    } else if app_state.screen == Screen::create_world {
        app_state.create_state.typeText(text);
        update_create_folder(app_state);
    } else if app_state.screen == Screen::multiplayer {
        app_state.multiplayer_state.typeText(text);
    } else if app_state.chat.open {
        app_state.chat.typeText(text);
    }
}

fn typing_somewhere(app_state: &AppState) -> bool {
    app_state.sign_edit.is_some()
        || app_state.screen == Screen::create_world
        || app_state.screen == Screen::multiplayer
        || app_state.chat.open
}

fn paste_requested(key: &sdl3::events::Keyboard) -> bool {
    key.key == Some(sdl3::keycode::Keycode::v)
        && (key.mod_.left_control || key.mod_.right_control)
}

fn paste_clipboard(app_state: &mut AppState) {
    let clipped = match sdl3::clipboard::getText() {
        Ok(text) => text,
        Err(_) => return,
    };
    type_text(app_state, clipped.as_bytes());
    sdl3::free(clipped);
}

fn bound_to(
    app_state: &AppState,
    binding: game::Binding,
    key: Option<sdl3::keycode::Keycode>,
) -> bool {
    let key = match key {
        Some(key) => key,
        None => return false,
    };
    app_state.settings.keys.get(binding) == key.backingInt()
}

fn set_key_state(
    app_state: &mut AppState,
    key: Option<sdl3::keycode::Keycode>,
    down: bool,
) {
    if bound_to(app_state, game::Binding::forward, key) {
        app_state.keys.forward = down;
    }
    if bound_to(app_state, game::Binding::back, key) {
        app_state.keys.back = down;
    }
    if bound_to(app_state, game::Binding::left, key) {
        app_state.keys.left = down;
    }
    if bound_to(app_state, game::Binding::right, key) {
        app_state.keys.right = down;
    }
    if bound_to(app_state, game::Binding::jump, key) {
        app_state.keys.jump = down;
    }
    if bound_to(app_state, game::Binding::sneak, key) {
        app_state.keys.sneak = down;
    }
}

fn select_hotbar_from_key(app_state: &mut AppState, key: Option<sdl3::keycode::Keycode>) {
    let index: u8 = match key {
        Some(sdl3::keycode::Keycode::one) => 0,
        Some(sdl3::keycode::Keycode::two) => 1,
        Some(sdl3::keycode::Keycode::three) => 2,
        Some(sdl3::keycode::Keycode::four) => 3,
        Some(sdl3::keycode::Keycode::five) => 4,
        Some(sdl3::keycode::Keycode::six) => 5,
        Some(sdl3::keycode::Keycode::seven) => 6,
        Some(sdl3::keycode::Keycode::eight) => 7,
        Some(sdl3::keycode::Keycode::nine) => 8,
        _ => return,
    };
    app_state.player.inventory.selectHotbar(index);
}

fn touch_slot(app_state: &mut AppState, id: u64) -> Option<&mut Touch> {
    for touch in &mut app_state.touches {
        if touch.role != TouchRole::none && touch.id == id {
            return Some(touch);
        }
    }
    None
}

fn apply_move(app_state: &mut AppState, move_: Option<[f32; 2]>) {
    app_state.touch_move = move_;
    let value = move_.unwrap_or([0.0, 0.0]);
    app_state.keys.forward = value[1] <= -render::touch::dead_zone;
    app_state.keys.back = value[1] >= render::touch::dead_zone;
    app_state.keys.left = value[0] <= -render::touch::dead_zone;
    app_state.keys.right = value[0] >= render::touch::dead_zone;
}

fn touch_move_at(
    app_state: &mut AppState,
    gx: f32,
    gy: f32,
    res: render::gui::Scaled,
) -> [f32; 2] {
    render::touch::moveAt(
        gx,
        gy,
        app_state.settings.touch_scheme,
        app_state.touch_origin,
        res,
    )
}

fn release_touches(app_state: &mut AppState) {
    app_state.touches = [Touch::default(); max_touches];
    app_state.touch_origin = None;
    apply_move(app_state, None);
    app_state.keys.jump = false;
    app_state.keys.sneak = false;
    app_state.mouse_left_down = false;
    app_state.missed_click_cooldown = 0;
}

fn touch_tap(app_state: &mut AppState) -> Result<()> {
    if app_state.freecam.active {
        return Ok(());
    }
    if picked_entity(app_state)?.is_some() {
        return click_left(app_state);
    }
    touch_interact(app_state)
}

fn touch_interact(app_state: &mut AppState) -> Result<()> {
    if app_state.freecam.active {
        return Ok(());
    }
    if use_block_or_place(app_state)? {
        swing_arm(app_state);
    } else if app_state.link.is_none() {
        game::interact::useHeldItem(interact_context(app_state))?;
    }
    Ok(())
}

fn touch_down(app_state: &mut AppState, finger: sdl3::events::TouchFinger) -> Result<()> {
    if !world_focused(app_state) {
        return Ok(());
    }
    let res = gui_size(app_state);
    let gx = finger.x * res.width;
    let gy = finger.y * res.height;

    if let Some(control) = render::touch::controlAt(
        gx,
        gy,
        app_state.settings.touch_scheme,
        app_state.settings.touch_buttons,
        res,
    ) {
        match control {
            render::touch::Control::r#move => {
                app_state.touch_origin = Some([gx, gy]);
                let move_ = touch_move_at(app_state, gx, gy, res);
                apply_move(app_state, Some(move_));
            }
            render::touch::Control::jump => app_state.keys.jump = true,
            render::touch::Control::sneak => app_state.keys.sneak = true,
            render::touch::Control::attack => {
                app_state.mouse_left_down = true;
                app_state.last_held_swing_tick = app_state.level.tick_count;
                click_left(app_state)?;
            }
            render::touch::Control::interact => touch_interact(app_state)?,
            render::touch::Control::drop => drop_selected_item(app_state)?,
            render::touch::Control::perspective => {
                app_state.third_person = !app_state.third_person
            }
            render::touch::Control::debug => app_state.show_debug = !app_state.show_debug,
            render::touch::Control::inventory => {
                release_touches(app_state);
                return toggle_inventory(app_state);
            }
            render::touch::Control::menu => {
                release_touches(app_state);
                return toggle_pause(app_state);
            }
            render::touch::Control::chat => {
                release_touches(app_state);
                return open_chat(app_state);
            }
        }
        let slot = match free_touch(app_state) {
            Some(slot) => slot,
            None => return Ok(()),
        };
        *slot = Touch {
            id: finger.finger_id.value,
            role: if control == render::touch::Control::r#move {
                TouchRole::r#move
            } else {
                TouchRole::button
            },
            control,
            ..Touch::default()
        };
        return Ok(());
    }

    if let Some(index) = render::hud::hotbarSlotAt(gx, gy, res) {
        app_state.player.inventory.selectHotbar(index);
        return Ok(());
    }

    let slot = match free_touch(app_state) {
        Some(slot) => slot,
        None => return Ok(()),
    };
    *slot = Touch {
        id: finger.finger_id.value,
        role: TouchRole::world,
        still_since_ms: sdl3::timer::getMillisecondsSinceInit(),
        ..Touch::default()
    };
    Ok(())
}

fn free_touch(app_state: &mut AppState) -> Option<&mut Touch> {
    for touch in &mut app_state.touches {
        if touch.role == TouchRole::none {
            return Some(touch);
        }
    }
    None
}

fn touch_motion(app_state: &mut AppState, finger: sdl3::events::TouchFinger) -> Result<()> {
    let res = gui_size(app_state);
    let role = match touch_slot(app_state, finger.finger_id.value) {
        Some(slot) => slot.role,
        None => return Ok(()),
    };
    match role {
        TouchRole::r#move => {
            let move_ = touch_move_at(
                app_state,
                finger.x * res.width,
                finger.y * res.height,
                res,
            );
            apply_move(app_state, Some(move_));
        }
        TouchRole::world => {
            let px = drawable_size(app_state);
            let dx = finger.dx * px.w as f32;
            let dy = finger.dy * px.h as f32;
            if let Some(slot) = touch_slot(app_state, finger.finger_id.value) {
                slot.travel += dx.abs() + dy.abs();
                if dx.abs() + dy.abs() > 0.0 {
                    slot.still_since_ms = sdl3::timer::getMillisecondsSinceInit();
                }
            }
            if app_state.freecam.active {
                app_state.freecam.turn(
                    dx,
                    dy,
                    app_state.settings.sensitivity,
                    app_state.settings.invert_mouse,
                );
            } else {
                app_state.player.turn(
                    dx,
                    dy,
                    app_state.settings.sensitivity,
                    app_state.settings.invert_mouse,
                );
            }
        }
        TouchRole::button | TouchRole::none => {}
    }
    Ok(())
}

fn touch_up(app_state: &mut AppState, finger: sdl3::events::TouchFinger) -> Result<()> {
    let (role, control, tapped) = match touch_slot(app_state, finger.finger_id.value) {
        Some(slot) => (
            slot.role,
            slot.control,
            slot.travel < touch_drag_slop && !slot.digging,
        ),
        None => return Ok(()),
    };
    if let Some(slot) = touch_slot(app_state, finger.finger_id.value) {
        *slot = Touch::default();
    }

    match role {
        TouchRole::r#move => {
            app_state.touch_origin = None;
            apply_move(app_state, None);
        }
        TouchRole::button => match control {
            render::touch::Control::jump => app_state.keys.jump = false,
            render::touch::Control::sneak => app_state.keys.sneak = false,
            render::touch::Control::attack => {
                app_state.mouse_left_down = touch_attacking(app_state);
                if !app_state.mouse_left_down {
                    app_state.missed_click_cooldown = 0;
                }
            }
            _ => {}
        },
        TouchRole::world => {
            app_state.mouse_left_down = touch_attacking(app_state);
            if !app_state.mouse_left_down {
                app_state.missed_click_cooldown = 0;
            }
            if tapped && world_focused(app_state) {
                touch_tap(app_state)?;
            }
        }
        TouchRole::none => {}
    }
    Ok(())
}

fn touch_held(app_state: &AppState) -> render::touch::Held {
    let mut held: render::touch::Held = render::touch::Held::empty();
    for touch in &app_state.touches {
        if touch.role == TouchRole::button {
            held.insert(touch.control);
        }
        if touch.role == TouchRole::world && touch.digging {
            held.insert(render::touch::Control::attack);
        }
    }
    held
}

fn touch_attacking(app_state: &AppState) -> bool {
    for touch in &app_state.touches {
        if touch.role == TouchRole::world && touch.digging {
            return true;
        }
        if touch.role == TouchRole::button && touch.control == render::touch::Control::attack {
            return true;
        }
    }
    false
}

fn touch_tick(app_state: &mut AppState) -> Result<()> {
    if !world_focused(app_state) {
        return Ok(());
    }
    let now = sdl3::timer::getMillisecondsSinceInit();
    for index in 0..app_state.touches.len() {
        let touch = app_state.touches[index];
        if touch.role != TouchRole::world || touch.digging {
            continue;
        }
        if touch.travel >= touch_drag_slop {
            continue;
        }
        if now.wrapping_sub(touch.still_since_ms) < touch_dig_delay_ms {
            continue;
        }
        app_state.touches[index].digging = true;
        app_state.mouse_left_down = true;
        app_state.last_held_swing_tick = app_state.level.tick_count;
        click_left(app_state)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct PadMove {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
}

const max_pads: usize = 8;

struct Pad {
    opened: [Option<sdl3::gamepad::Gamepad>; max_pads],
    count: usize,
    device: Option<sdl3::gamepad::Gamepad>,
    active: bool,
    move_: PadMove,
    attacking: bool,
    using: bool,
    clicking: Option<sdl3::mouse::Button>,
    scroll: f32,
    last_frame_ns: u64,
}

impl Default for Pad {
    fn default() -> Pad {
        Pad {
            opened: [None; max_pads],
            count: 0,
            device: None,
            active: false,
            move_: PadMove::default(),
            attacking: false,
            using: false,
            clicking: None,
            scroll: 0.0,
            last_frame_ns: 0,
        }
    }
}

fn pad_axis(device: sdl3::gamepad::Gamepad, axis: sdl3::gamepad::Axis) -> f32 {
    (device.getAxis(axis) as f32 / 32767.0).clamp(-1.0, 1.0)
}

fn pad_stick(value: f32) -> f32 {
    let magnitude = value.abs();
    if magnitude < pad_dead_zone {
        return 0.0;
    }
    let t = (magnitude - pad_dead_zone) / (1.0 - pad_dead_zone);
    (t * t).copysign(value)
}

fn set_pad_active(app_state: &mut AppState, active: bool) {
    if app_state.pad.active == active {
        return;
    }
    app_state.pad.active = active;
    if TOUCH_UI {
        return;
    }
    if active {
        let _ = sdl3::mouse::hide();
    } else {
        let _ = sdl3::mouse::show();
    }
}

fn is_active_pad(app_state: &AppState, id: sdl3::joystick::Id) -> bool {
    let device = match app_state.pad.device {
        Some(device) => device,
        None => return false,
    };
    let active_id = match device.getJoystickId() {
        Ok(id) => id,
        Err(_) => return false,
    };
    active_id.value == id.value
}

fn pad_index(app_state: &AppState, id: sdl3::joystick::Id) -> Option<usize> {
    for (index, device) in app_state.pad.opened[..app_state.pad.count].iter().enumerate() {
        let device = match device {
            Some(device) => device,
            None => continue,
        };
        let device_id = match device.getJoystickId() {
            Ok(id) => id,
            Err(_) => continue,
        };
        if device_id.value == id.value {
            return Some(index);
        }
    }
    None
}

fn pad_added(app_state: &mut AppState, id: sdl3::joystick::Id) {
    if pad_index(app_state, id).is_some() || app_state.pad.count == max_pads {
        return;
    }
    let device = match sdl3::gamepad::Gamepad::init(id) {
        Ok(device) => device,
        Err(err) => {
            eprintln!("could not open the gamepad: {err:?}");
            return;
        }
    };
    app_state.pad.opened[app_state.pad.count] = Some(device);
    app_state.pad.count += 1;
    if app_state.pad.device.is_none() {
        app_state.pad.device = Some(device);
    }
}

fn pad_removed(app_state: &mut AppState, id: sdl3::joystick::Id) -> Result<()> {
    let index = match pad_index(app_state, id) {
        Some(index) => index,
        None => return Ok(()),
    };
    if is_active_pad(app_state, id) {
        release_pad(app_state)?;
        app_state.pad.device = None;
        set_pad_active(app_state, false);
    }
    if let Some(device) = app_state.pad.opened[index] {
        device.deinit();
    }
    app_state.pad.count -= 1;
    app_state.pad.opened[index] = app_state.pad.opened[app_state.pad.count];
    if app_state.pad.device.is_none() && app_state.pad.count > 0 {
        app_state.pad.device = app_state.pad.opened[0];
    }
    Ok(())
}

fn pad_select(app_state: &mut AppState, id: sdl3::joystick::Id) -> Result<bool> {
    if is_active_pad(app_state, id) {
        return Ok(true);
    }
    let index = match pad_index(app_state, id) {
        Some(index) => index,
        None => return Ok(false),
    };
    release_pad(app_state)?;
    app_state.pad.device = app_state.pad.opened[index];
    Ok(true)
}

fn release_pad(app_state: &mut AppState) -> Result<()> {
    pad_move(app_state, 0.0, 0.0);
    app_state.keys.jump = false;
    app_state.keys.sneak = false;
    if app_state.pad.attacking {
        let _ = pad_click(app_state, sdl3::mouse::Button::left, false)?;
    }
    if let Some(button) = app_state.pad.clicking {
        let _ = pad_click(app_state, button, false)?;
    }
    app_state.pad.attacking = false;
    app_state.pad.using = false;
    app_state.pad.clicking = None;
    Ok(())
}

fn pad_move(app_state: &mut AppState, x: f32, y: f32) {
    let next: PadMove = PadMove {
        forward: y < 0.0,
        back: y > 0.0,
        left: x < 0.0,
        right: x > 0.0,
    };
    let prev = app_state.pad.move_;
    if next.forward != prev.forward {
        app_state.keys.forward = next.forward;
    }
    if next.back != prev.back {
        app_state.keys.back = next.back;
    }
    if next.left != prev.left {
        app_state.keys.left = next.left;
    }
    if next.right != prev.right {
        app_state.keys.right = next.right;
    }
    app_state.pad.move_ = next;
}

fn bound_key(app_state: &AppState, binding: game::Binding) -> sdl3::keycode::Keycode {
    sdl3::keycode::Keycode::fromBackingInt(app_state.settings.keys.get(binding))
}

fn pad_key(app_state: &mut AppState, key: sdl3::keycode::Keycode) -> Result<sdl3::AppResult> {
    let mut press: sdl3::events::Keyboard = sdl3::events::Keyboard {
        common: sdl3::events::CommonEvent {
            timestamp: sdl3::timer::getNanosecondsSinceInit(),
        },
        id: None,
        scancode: None,
        key: Some(key),
        mod_: sdl3::events::Keymod::default(),
        raw: 0,
        down: true,
        repeat: false,
    };
    let result = dispatch(app_state, sdl3::events::Event::key_down(press))?;
    press.down = false;
    let _ = dispatch(app_state, sdl3::events::Event::key_up(press))?;
    Ok(result)
}

fn pad_click(
    app_state: &mut AppState,
    button: sdl3::mouse::Button,
    down: bool,
) -> Result<sdl3::AppResult> {
    let click: sdl3::events::MouseButton = sdl3::events::MouseButton {
        common: sdl3::events::CommonEvent {
            timestamp: sdl3::timer::getNanosecondsSinceInit(),
        },
        id: None,
        button,
        down,
        clicks: 1,
        x: app_state.mouse_x,
        y: app_state.mouse_y,
    };
    dispatch(
        app_state,
        if down {
            sdl3::events::Event::mouse_button_down(click)
        } else {
            sdl3::events::Event::mouse_button_up(click)
        },
    )
}

fn pad_escape(app_state: &mut AppState) -> Result<sdl3::AppResult> {
    if app_state.rebinding.is_some() {
        app_state.rebinding = None;
        return Ok(sdl3::AppResult::Run);
    }
    pad_key(app_state, sdl3::keycode::Keycode::escape)
}

fn pad_button_down(
    app_state: &mut AppState,
    button: sdl3::gamepad::Button,
) -> Result<sdl3::AppResult> {
    use sdl3::gamepad::Button;
    if world_focused(app_state) {
        return match button {
            Button::south => {
                app_state.keys.jump = true;
                Ok(sdl3::AppResult::Run)
            }
            Button::east => {
                app_state.keys.sneak = true;
                Ok(sdl3::AppResult::Run)
            }
            Button::west => pad_key(app_state, bound_key(app_state, game::Binding::drop)),
            Button::north => pad_key(app_state, bound_key(app_state, game::Binding::inventory)),
            Button::dpad_up => pad_key(app_state, bound_key(app_state, game::Binding::chat)),
            Button::left_shoulder | Button::dpad_left => {
                app_state.player.inventory.cycleHotbar(1);
                Ok(sdl3::AppResult::Run)
            }
            Button::right_shoulder | Button::dpad_right => {
                app_state.player.inventory.cycleHotbar(-1);
                Ok(sdl3::AppResult::Run)
            }
            Button::back => pad_key(app_state, sdl3::keycode::Keycode::func5),
            Button::start => pad_key(app_state, sdl3::keycode::Keycode::escape),
            _ => Ok(sdl3::AppResult::Run),
        };
    }
    match button {
        Button::south | Button::west => {
            if app_state.pad.clicking.is_some() {
                return Ok(sdl3::AppResult::Run);
            }
            let mouse_button = if button == Button::south {
                sdl3::mouse::Button::left
            } else {
                sdl3::mouse::Button::right
            };
            app_state.pad.clicking = Some(mouse_button);
            pad_click(app_state, mouse_button, true)
        }
        Button::east | Button::start => pad_escape(app_state),
        Button::north => pad_key(app_state, bound_key(app_state, game::Binding::inventory)),
        _ => Ok(sdl3::AppResult::Run),
    }
}

fn pad_button_up(
    app_state: &mut AppState,
    button: sdl3::gamepad::Button,
) -> Result<sdl3::AppResult> {
    use sdl3::gamepad::Button;
    match button {
        Button::south | Button::west => {
            if button == Button::south {
                app_state.keys.jump = false;
            }
            let mouse_button = if button == Button::south {
                sdl3::mouse::Button::left
            } else {
                sdl3::mouse::Button::right
            };
            if app_state.pad.clicking == Some(mouse_button) {
                app_state.pad.clicking = None;
                return pad_click(app_state, mouse_button, false);
            }
        }
        Button::east => app_state.keys.sneak = false,
        _ => {}
    }
    Ok(sdl3::AppResult::Run)
}

fn pad_trigger(
    app_state: &mut AppState,
    held: &mut bool,
    button: sdl3::mouse::Button,
    value: f32,
) -> Result<sdl3::AppResult> {
    if !*held && value >= pad_trigger_press && world_focused(app_state) {
        *held = true;
        set_pad_active(app_state, true);
        return pad_click(app_state, button, true);
    }
    if *held && value <= pad_trigger_release {
        *held = false;
        return pad_click(app_state, button, false);
    }
    Ok(sdl3::AppResult::Run)
}

fn pad_cursor(app_state: &mut AppState, dx: f32, dy: f32) -> Result<sdl3::AppResult> {
    let px = drawable_size(app_state);
    let x = (app_state.mouse_x + dx).clamp(0.0, (px.w - 1) as f32);
    let y = (app_state.mouse_y + dy).clamp(0.0, (px.h - 1) as f32);
    dispatch(
        app_state,
        sdl3::events::Event::mouse_motion(sdl3::events::MouseMotion {
            common: sdl3::events::CommonEvent {
                timestamp: sdl3::timer::getNanosecondsSinceInit(),
            },
            id: None,
            state: sdl3::events::MouseButtonState {
                left: app_state.pad.clicking == Some(sdl3::mouse::Button::left),
                middle: false,
                right: app_state.pad.clicking == Some(sdl3::mouse::Button::right),
                side1: false,
                side2: false,
            },
            x,
            y,
            x_rel: x - app_state.mouse_x,
            y_rel: y - app_state.mouse_y,
        }),
    )
}

fn pad_frame(app_state: &mut AppState) -> Result<sdl3::AppResult> {
    let now = sdl3::timer::getNanosecondsSinceInit();
    let seconds = ((now.wrapping_sub(app_state.pad.last_frame_ns) as f32) / 1_000_000_000.0)
        .min(0.1);
    app_state.pad.last_frame_ns = now;
    let device = match app_state.pad.device {
        Some(device) => device,
        None => return Ok(sdl3::AppResult::Run),
    };

    let lx = pad_stick(pad_axis(device, sdl3::gamepad::Axis::left_x));
    let ly = pad_stick(pad_axis(device, sdl3::gamepad::Axis::left_y));
    let rx = pad_stick(pad_axis(device, sdl3::gamepad::Axis::right_x));
    let ry = pad_stick(pad_axis(device, sdl3::gamepad::Axis::right_y));
    if lx != 0.0 || ly != 0.0 || rx != 0.0 || ry != 0.0 {
        set_pad_active(app_state, true);
    }

    let mut attacking = app_state.pad.attacking;
    let result = pad_trigger(
        app_state,
        &mut attacking,
        sdl3::mouse::Button::left,
        pad_axis(device, sdl3::gamepad::Axis::right_trigger),
    )?;
    app_state.pad.attacking = attacking;
    if result == sdl3::AppResult::Success {
        return Ok(sdl3::AppResult::Success);
    }
    let mut using = app_state.pad.using;
    let result = pad_trigger(
        app_state,
        &mut using,
        sdl3::mouse::Button::right,
        pad_axis(device, sdl3::gamepad::Axis::left_trigger),
    )?;
    app_state.pad.using = using;
    if result == sdl3::AppResult::Success {
        return Ok(sdl3::AppResult::Success);
    }

    if world_focused(app_state) {
        pad_move(app_state, lx, ly);
        app_state.pad.scroll = 0.0;
        if rx == 0.0 && ry == 0.0 {
            return Ok(sdl3::AppResult::Run);
        }
        let dx = rx * pad_look_speed * seconds;
        let dy = ry * pad_look_speed * seconds;
        if app_state.freecam.active {
            app_state.freecam.turn(
                dx,
                dy,
                app_state.settings.sensitivity,
                app_state.settings.invert_mouse,
            );
        } else {
            app_state.player.turn(
                dx,
                dy,
                app_state.settings.sensitivity,
                app_state.settings.invert_mouse,
            );
        }
        return Ok(sdl3::AppResult::Run);
    }

    pad_move(app_state, 0.0, 0.0);
    if lx != 0.0 || ly != 0.0 {
        let speed = pad_cursor_speed * drawable_size(app_state).h as f32 * seconds;
        if pad_cursor(app_state, lx * speed, ly * speed)? == sdl3::AppResult::Success {
            return Ok(sdl3::AppResult::Success);
        }
    }
    if ry == 0.0 {
        app_state.pad.scroll = 0.0;
        return Ok(sdl3::AppResult::Run);
    }
    app_state.pad.scroll -= ry * pad_scroll_speed * seconds;
    let notches = app_state.pad.scroll.trunc();
    if notches == 0.0 {
        return Ok(sdl3::AppResult::Run);
    }
    app_state.pad.scroll -= notches;
    dispatch(
        app_state,
        sdl3::events::Event::mouse_wheel(sdl3::events::MouseWheel {
            common: sdl3::events::CommonEvent { timestamp: now },
            scroll_x: 0.0,
            scroll_y: notches,
            direction: sdl3::events::WheelDirection::normal,
            x: app_state.mouse_x,
            y: app_state.mouse_y,
        }),
    )
}

fn back_as_escape(current: &mut sdl3::events::Event) {
    match current {
        sdl3::events::Event::key_down(k) | sdl3::events::Event::key_up(k) => {
            if k.key == Some(sdl3::keycode::Keycode::ac_back) {
                k.key = Some(sdl3::keycode::Keycode::escape);
            }
        }
        _ => {}
    }
}

fn from_touch_mouse(curr_event: &sdl3::events::Event) -> bool {
    let id = match curr_event {
        sdl3::events::Event::mouse_motion(m) => m.id,
        sdl3::events::Event::mouse_button_down(m) | sdl3::events::Event::mouse_button_up(m) => m.id,
        _ => return false,
    };
    let id = match id {
        Some(id) => id,
        None => return false,
    };
    id.value == sdl3::mouse::Id::touch.value
}

pub fn event(
    app_state: &mut AppState,
    curr_event: sdl3::events::Event,
) -> Result<sdl3::AppResult> {
    gl::makeProcTableCurrent(&app_state.gl_procs);
    match curr_event {
        sdl3::events::Event::gamepad_added(d) => pad_added(app_state, d.id),
        sdl3::events::Event::gamepad_removed(d) => pad_removed(app_state, d.id)?,
        sdl3::events::Event::gamepad_button_down(b) => {
            if pad_select(app_state, b.id)? {
                set_pad_active(app_state, true);
                return pad_button_down(app_state, b.button);
            }
        }
        sdl3::events::Event::gamepad_button_up(b) => {
            if is_active_pad(app_state, b.id) {
                return pad_button_up(app_state, b.button);
            }
        }
        sdl3::events::Event::gamepad_axis_motion(a) => {
            if (a.value as f32 / 32767.0).abs() >= pad_dead_zone {
                let _ = pad_select(app_state, a.id)?;
            }
        }
        sdl3::events::Event::mouse_motion(m) => {
            if m.x_rel != 0.0 || m.y_rel != 0.0 {
                set_pad_active(app_state, false);
            }
        }
        sdl3::events::Event::finger_down(_) => set_pad_active(app_state, false),
        _ => {}
    }
    if TOUCH_UI && world_focused(app_state) && from_touch_mouse(&curr_event) {
        return Ok(sdl3::AppResult::Run);
    }
    if TOUCH_UI && from_touch_mouse(&curr_event) {
        if let Some(result) = slot_press_event(app_state, curr_event)? {
            return Ok(result);
        }
    }
    dispatch(app_state, curr_event)
}

fn slot_touch_active(app_state: &AppState) -> bool {
    container_open(app_state)
        && app_state.sign_edit.is_none()
        && !app_state.controls_open
        && !app_state.video_open
        && !app_state.options_open
        && !app_state.stats_open
        && !app_state.achievements_open
        && !app_state.paused
        && !app_state.dead
        && !app_state.chat.open
}

fn slot_press_event(
    app_state: &mut AppState,
    curr_event: sdl3::events::Event,
) -> Result<Option<sdl3::AppResult>> {
    match curr_event {
        sdl3::events::Event::mouse_button_down(m) => {
            if m.button != sdl3::mouse::Button::left || !slot_touch_active(app_state) {
                return Ok(None);
            }
            app_state.mouse_x = m.x;
            app_state.mouse_y = m.y;
            app_state.slot_paint = None;
            app_state.slot_press_since_ms = Some(sdl3::timer::getMillisecondsSinceInit());
            Ok(Some(sdl3::AppResult::Run))
        }
        sdl3::events::Event::mouse_button_up(m) => {
            if m.button != sdl3::mouse::Button::left {
                return Ok(None);
            }
            app_state.slot_paint = None;
            if app_state.slot_press_since_ms.is_none() {
                return Ok(None);
            }
            app_state.slot_press_since_ms = None;
            if !slot_touch_active(app_state) {
                return Ok(None);
            }
            let mut press = m;
            press.down = true;
            let result =
                dispatch(app_state, sdl3::events::Event::mouse_button_down(press))?;
            if result != sdl3::AppResult::Run {
                return Ok(Some(result));
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

fn slot_press_frame(app_state: &mut AppState) -> Result<()> {
    if !slot_touch_active(app_state) {
        app_state.slot_press_since_ms = None;
        app_state.slot_paint = None;
        return Ok(());
    }
    if app_state.slot_paint.is_some() {
        return slot_paint_frame(app_state);
    }

    let since = match app_state.slot_press_since_ms {
        Some(since) => since,
        None => return Ok(()),
    };
    if sdl3::timer::getMillisecondsSinceInit().wrapping_sub(since) < touch_split_hold_ms {
        return Ok(());
    }
    app_state.slot_press_since_ms = None;

    if let Some(index) = slot_takes_one(app_state) {
        let mut painted: SlotPaint = SlotPaint::empty();
        painted.set(index);
        app_state.slot_paint = Some(painted);
    }
    open_container_click_at(app_state, game::Click::right)
}

fn slot_takes_one(app_state: &mut AppState) -> Option<usize> {
    let held = app_state.held_stack?;
    let aimed = aimed_open_slot(app_state);
    if aimed < 0 || aimed >= game::Window::max_slots as i16 {
        return None;
    }
    let index: usize = aimed as usize;
    let window = current_window(app_state);
    if index >= window.count {
        return None;
    }
    let kind = window.slots[index].kind;
    if kind == game::SlotKind::craft_result || kind == game::SlotKind::output {
        return None;
    }
    if let Some(existing) = window.stackAt(index) {
        if !existing.id.eql(held.id) || existing.meta != held.meta {
            return None;
        }
    }
    Some(index)
}

fn slot_paint_frame(app_state: &mut AppState) -> Result<()> {
    if app_state.slot_paint.is_none() {
        return Ok(());
    }
    if app_state.held_stack.is_none() {
        app_state.slot_paint = None;
        return Ok(());
    }
    let index = match slot_takes_one(app_state) {
        Some(index) => index,
        None => return Ok(()),
    };
    if app_state.slot_paint.map(|painted| painted.isSet(index)).unwrap_or(false) {
        return Ok(());
    }
    if let Some(painted) = &mut app_state.slot_paint {
        painted.set(index);
    }
    open_container_click_at(app_state, game::Click::right)
}

fn dispatch(
    app_state: &mut AppState,
    curr_event: sdl3::events::Event,
) -> Result<sdl3::AppResult> {
    let mut current = curr_event;
    if TOUCH_UI {
        back_as_escape(&mut current);
    }
    match current {
        sdl3::events::Event::quit | sdl3::events::Event::terminating => {
            return Ok(sdl3::AppResult::Success)
        }
        sdl3::events::Event::finger_down(f) => {
            if TOUCH_UI {
                touch_down(app_state, f)?;
            }
        }
        sdl3::events::Event::finger_motion(f) => {
            if TOUCH_UI {
                touch_motion(app_state, f)?;
            }
        }
        sdl3::events::Event::finger_up(f) | sdl3::events::Event::finger_canceled(f) => {
            if TOUCH_UI {
                touch_up(app_state, f)?;
            }
        }
        sdl3::events::Event::key_down(k) => {
            if !WASM && !ANDROID && !IOS && k.key == Some(sdl3::keycode::Keycode::func11) && !k.repeat {
                app_state.settings.fullscreen = !app_state.settings.fullscreen;
                apply_fullscreen(app_state);
                save_options(app_state);
            } else if k.key == Some(sdl3::keycode::Keycode::func2) && !k.repeat {
                app_state.screenshot_pending = true;
            } else if paste_requested(&k) && typing_somewhere(app_state) {
                paste_clipboard(app_state);
            } else if app_state.controls_open {
                if let Some(binding) = app_state.rebinding {
                    if let Some(key) = k.key {
                        app_state.settings.keys.set(binding, key.backingInt());
                        save_options(app_state);
                        app_state.rebinding = None;
                    }
                } else if k.key == Some(sdl3::keycode::Keycode::escape) {
                    app_state.controls_open = false;
                }
            } else if app_state.video_open {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    app_state.video_open = false;
                }
            } else if app_state.options_open {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    close_options(app_state)?;
                }
            } else if app_state.stats_open {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    close_stats(app_state);
                    toggle_pause(app_state)?;
                }
            } else if app_state.achievements_open {
                if k.key == Some(sdl3::keycode::Keycode::escape)
                    || bound_to(app_state, game::Binding::inventory, k.key)
                {
                    close_achievements(app_state);
                    toggle_pause(app_state)?;
                }
            } else if app_state.screen == Screen::select_world {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    app_state.screen = Screen::title;
                }
            } else if app_state.screen == Screen::create_world {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    sdl3::keyboard::stopTextInput(&mut app_state.window)?;
                    open_select_world(app_state)?;
                } else if k.key == Some(sdl3::keycode::Keycode::backspace) {
                    app_state.create_state.backspace();
                    update_create_folder(app_state);
                } else if k.key == Some(sdl3::keycode::Keycode::tab) {
                    app_state.create_state.focus(
                        if app_state.create_state.name.focused {
                            render::screen::create_world::Hit::seed_field
                        } else {
                            render::screen::create_world::Hit::name_field
                        },
                    );
                } else if k.key == Some(sdl3::keycode::Keycode::return_key)
                    || k.key == Some(sdl3::keycode::Keycode::kp_enter)
                {
                    confirm_create_world(app_state)?;
                }
            } else if app_state.screen == Screen::multiplayer {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    close_multiplayer(app_state)?;
                } else if k.key == Some(sdl3::keycode::Keycode::backspace) {
                    app_state.multiplayer_state.backspace();
                } else if k.key == Some(sdl3::keycode::Keycode::return_key)
                    || k.key == Some(sdl3::keycode::Keycode::kp_enter)
                {
                    connect_to_server(app_state)?;
                }
            } else if app_state.screen == Screen::texture_packs {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    free_texture_packs(app_state);
                    app_state.screen = Screen::title;
                    update_mouse_mode(app_state)?;
                }
            } else if app_state.screen == Screen::confirm_delete {
                if k.key == Some(sdl3::keycode::Keycode::escape) {
                    app_state.screen = Screen::select_world;
                }
            } else if app_state.sign_edit.is_some() {
                if k.key == Some(sdl3::keycode::Keycode::up) {
                    if let Some(open) = &mut app_state.sign_edit {
                        open.previousLine();
                    }
                } else if k.key == Some(sdl3::keycode::Keycode::down)
                    || k.key == Some(sdl3::keycode::Keycode::return_key)
                    || k.key == Some(sdl3::keycode::Keycode::kp_enter)
                {
                    if let Some(open) = &mut app_state.sign_edit {
                        open.nextLine();
                    }
                } else if k.key == Some(sdl3::keycode::Keycode::backspace) {
                    let line = app_state.sign_edit.map(|open| open.line).unwrap_or(0);
                    if let Some(state) = edited_sign(app_state) {
                        state.backspace(line);
                    }
                }
            } else if app_state.screen == Screen::playing {
                if app_state.dead {
                } else if app_state.chat.open {
                    if k.key == Some(sdl3::keycode::Keycode::escape) {
                        close_chat(app_state)?;
                    } else if k.key == Some(sdl3::keycode::Keycode::return_key)
                        || k.key == Some(sdl3::keycode::Keycode::kp_enter)
                    {
                        send_chat(app_state)?;
                    } else if k.key == Some(sdl3::keycode::Keycode::backspace) {
                        app_state.chat.backspace(k.mod_.left_control);
                    } else if k.key == Some(sdl3::keycode::Keycode::up) {
                        app_state.chat.setTextFromHistory(-1);
                    } else if k.key == Some(sdl3::keycode::Keycode::down) {
                        app_state.chat.setTextFromHistory(1);
                    }
                } else if k.key == Some(sdl3::keycode::Keycode::escape) {
                    if container_open(app_state) {
                        close_container(app_state)?;
                    } else {
                        toggle_pause(app_state)?;
                    }
                } else if k.key == Some(sdl3::keycode::Keycode::func1) && !k.repeat {
                    app_state.hide_gui = !app_state.hide_gui;
                } else if k.key == Some(sdl3::keycode::Keycode::func3) {
                    app_state.show_debug = !app_state.show_debug;
                } else if k.key == Some(sdl3::keycode::Keycode::func5) && !k.repeat {
                    app_state.third_person = !app_state.third_person;
                } else if bound_to(app_state, game::Binding::inventory, k.key)
                    && !app_state.paused
                {
                    toggle_inventory(app_state)?;
                } else if bound_to(app_state, game::Binding::drop, k.key)
                    && world_focused(app_state)
                    && !k.repeat
                {
                    drop_selected_item(app_state)?;
                } else if bound_to(app_state, game::Binding::chat, k.key)
                    && world_focused(app_state)
                    && !k.repeat
                {
                    open_chat(app_state)?;
                } else {
                    set_key_state(app_state, k.key, true);
                    select_hotbar_from_key(app_state, k.key);
                }
            }
        }
        sdl3::events::Event::key_up(k) => set_key_state(app_state, k.key, false),
        sdl3::events::Event::mouse_motion(m) => {
            app_state.mouse_x = m.x;
            app_state.mouse_y = m.y;
            if app_state.dragging_scrollbar {
                drag_scrollbar(app_state, m.y_rel);
            } else if let Some(slider) = app_state.dragging_slider {
                let gui = gui_size(app_state);
                let value = render::screen::options::sliderValueAt(slider, m.x, gui);
                set_slider(app_state, slider, value);
            } else if world_focused(app_state) {
                if app_state.freecam.active {
                    app_state.freecam.turn(
                        m.x_rel,
                        m.y_rel,
                        app_state.settings.sensitivity,
                        app_state.settings.invert_mouse,
                    );
                } else {
                    app_state.player.turn(
                        m.x_rel,
                        m.y_rel,
                        app_state.settings.sensitivity,
                        app_state.settings.invert_mouse,
                    );
                }
            }
        }
        sdl3::events::Event::mouse_wheel(w) => {
            if world_focused(app_state) {
                app_state.player.inventory.cycleHotbar(
                    if w.scroll_y > 0.0 {
                        1
                    } else if w.scroll_y < 0.0 {
                        -1
                    } else {
                        0
                    },
                );
            } else if app_state.chat.open {
                app_state.chat.scrollBy(w.scroll_y as i32 * 3);
            } else if app_state.stats_open {
                let tab = app_state.stats_view.tab;
                let current = app_state.stats_view.scrollOf();
                let step = render::screen::stats::scrollStep(tab);
                let clamped = render::screen::stats::clampScroll(
                    gui_size(app_state),
                    &app_state.stats_view,
                    current - w.scroll_y * step,
                );
                app_state.stats_view.scroll.set(tab, clamped);
            } else if app_state.screen == Screen::select_world {
                let step = w.scroll_y * render::screen::select_world::entry_height;
                let gui = gui_size(app_state);
                app_state.list_scroll = render::screen::select_world::clampScroll(
                    gui,
                    app_state.summaries.len(),
                    app_state.list_scroll - step,
                );
            } else if app_state.screen == Screen::texture_packs {
                let step = w.scroll_y * render::screen::texture_packs::entry_height;
                let gui = gui_size(app_state);
                app_state.pack_scroll = render::screen::texture_packs::clampScroll(
                    gui,
                    app_state.packs.len(),
                    app_state.pack_scroll - step,
                );
            }
        }
        sdl3::events::Event::text_input(t) => type_text(app_state, t.text()),
        sdl3::events::Event::mouse_button_down(m) => match m.button {
            sdl3::mouse::Button::left => {
                if app_state.controls_open {
                    controls_click(app_state);
                } else if app_state.video_open {
                    video_click(app_state)?;
                } else if app_state.options_open {
                    options_click(app_state)?;
                } else if app_state.stats_open {
                    stats_click(app_state)?;
                } else if app_state.achievements_open {
                    app_state.achievements_grabbing = true;
                    achievements_click(app_state)?;
                } else if app_state.screen == Screen::title {
                    let gui = gui_size(app_state);
                    if let Some(action) = render::screen::title::actionAt(
                        app_state.mouse_x,
                        app_state.mouse_y,
                        gui,
                    ) {
                        click_sound(app_state);
                        match action {
                            render::screen::title::Action::singleplayer => {
                                open_select_world(app_state)?
                            }
                            render::screen::title::Action::multiplayer => {
                                open_multiplayer(app_state)?
                            }
                            render::screen::title::Action::texture_packs => {
                                open_texture_packs(app_state)?
                            }
                            render::screen::title::Action::options => {
                                open_options(app_state, OptionsParent::title)?
                            }
                            render::screen::title::Action::github => open_repository(),
                            render::screen::title::Action::quit => {
                                return Ok(sdl3::AppResult::Success)
                            }
                        }
                    }
                } else if app_state.screen == Screen::select_world {
                    select_world_click(app_state)?;
                } else if app_state.screen == Screen::create_world {
                    create_world_click(app_state)?;
                } else if app_state.screen == Screen::multiplayer {
                    multiplayer_click(app_state)?;
                } else if app_state.screen == Screen::texture_packs {
                    texture_packs_click(app_state)?;
                } else if app_state.screen == Screen::confirm_delete {
                    confirm_delete_click(app_state)?;
                } else if app_state.screen == Screen::loading {
                } else if app_state.dead {
                    death_screen_click(app_state)?;
                } else if app_state.paused {
                    pause_menu_click(app_state)?;
                } else if app_state.chat.open {
                } else if app_state.sign_edit.is_some() {
                    let gui = gui_size(app_state);
                    if let Some(hit) = render::screen::edit_sign::hitAt(
                        app_state.mouse_x,
                        app_state.mouse_y,
                        gui,
                    ) {
                        click_sound(app_state);
                        match hit {
                            render::screen::edit_sign::Hit::done => close_sign_editor(app_state)?,
                        }
                    }
                } else if container_open(app_state) {
                    open_container_click_at(app_state, game::Click::left)?;
                } else {
                    app_state.mouse_left_down = true;
                    app_state.last_held_swing_tick = app_state.level.tick_count;
                    click_left(app_state)?;
                }
            }
            sdl3::mouse::Button::right => {
                if app_state.controls_open
                    || app_state.video_open
                    || app_state.options_open
                    || app_state.stats_open
                    || app_state.screen == Screen::title
                    || app_state.paused
                    || app_state.dead
                    || app_state.chat.open
                {
                } else if container_open(app_state) {
                    open_container_click_at(app_state, game::Click::right)?;
                } else if !app_state.freecam.active {
                    if use_block_or_place(app_state)? {
                        swing_arm(app_state);
                    } else if app_state.link.is_none() {
                        game::interact::useHeldItem(interact_context(app_state))?;
                    }
                }
            }
            _ => {}
        },
        sdl3::events::Event::mouse_button_up(m) => match m.button {
            sdl3::mouse::Button::left => {
                app_state.mouse_left_down = false;
                app_state.missed_click_cooldown = 0;
                if app_state.dragging_slider.is_some() {
                    save_options(app_state);
                }
                app_state.dragging_slider = None;
                app_state.dragging_scrollbar = false;
                app_state.stats_view.pressed = None;
                app_state.achievements_grabbing = false;
            }
            _ => {}
        },
        _ => {}
    }
    Ok(sdl3::AppResult::Run)
}

pub fn quit(app_state: Option<&mut AppState>, _result: sdl3::AppResult) {
    if let Some(state) = app_state {
        gl::makeProcTableCurrent(&state.gl_procs);
        let _ = game::stats_file::save(
            state.gpa,
            state.io,
            state.base_dir,
            game::stats_file::default_username,
            &state.stats,
        );
        state.stats_view.deinit(state.gpa);
        state.stats.deinit(state.gpa);
        if state.save_handle.is_some() {
            let _ = save_world(state);
        }
        persist();
        if let Some(handle) = state.save_handle.as_mut() {
            handle.close(state.gpa, state.io);
        }
        let summaries = std::mem::take(&mut state.summaries);
        world::save::freeList(state.gpa, summaries);
        free_texture_packs(state);
        state.saves_dir.close(state.io);
        state.packs_dir.close(state.io);
        state.base_dir.close(state.io);
        state.chunks.deinit(state.gpa);
        state.level.deinit(state.gpa);
        if let Some(sound) = &mut state.sound {
            sound.deinit(state.gpa);
        }
        for device in &state.pad.opened[..state.pad.count] {
            if let Some(device) = device {
                device.deinit();
            }
        }
        state.sky.deinit();
        state.colorizer.deinit(state.gpa);
        state.shader.deinit();
        state.textures.deinit();
        if let Some(icon) = state.github_icon {
            icon.deinit();
        }
        if let Some(atlas) = state.touch_atlas {
            atlas.deinit();
        }
        state.font.deinit();
        let _ = state.gl_context.deinit();
        state.window.deinit();
    }
    sdl3::quit(init_flags);
    sdl3::shutdown();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_outside_the_fade_distance_never_reaches_the_sound_system() {
        let listener = Vec3::new(0.0, 0.0, 0.0);

        assert!(within_earshot(Vec3::new(15.9, 0.0, 0.0), listener, 1.0));
        assert!(!within_earshot(Vec3::new(16.0, 0.0, 0.0), listener, 1.0));
        assert!(!within_earshot(Vec3::new(0.0, 0.0, 72.5), listener, 1.0));

        assert!(within_earshot(Vec3::new(31.9, 0.0, 0.0), listener, 2.0));
        assert!(!within_earshot(Vec3::new(32.0, 0.0, 0.0), listener, 2.0));

        assert!(within_earshot(Vec3::new(15.9, 0.0, 0.0), listener, 0.15));
    }
}
