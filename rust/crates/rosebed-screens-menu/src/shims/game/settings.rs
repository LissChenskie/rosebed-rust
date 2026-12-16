//! PORT-STUB: minimal stand-in for `src/game/Settings.zig`.
//!
//! Only the fields and enum methods the options and video settings screens
//! read are kept. The full port lives in `rosebed-settings`, which this crate
//! is not allowed to depend on yet.

use crate::shims::world::Difficulty;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RenderDistance {
    Far = 0,
    Normal = 1,
    Short = 2,
    Tiny = 3,
}

impl RenderDistance {
    pub const ALL: [RenderDistance; 4] = [
        RenderDistance::Far,
        RenderDistance::Normal,
        RenderDistance::Short,
        RenderDistance::Tiny,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RenderDistance::Far => "Far",
            RenderDistance::Normal => "Normal",
            RenderDistance::Short => "Short",
            RenderDistance::Tiny => "Tiny",
        }
    }

    pub fn next(self) -> RenderDistance {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum FramerateLimit {
    Max = 0,
    Balanced = 1,
    PowerSaver = 2,
}

impl FramerateLimit {
    pub const ALL: [FramerateLimit; 3] = [
        FramerateLimit::Max,
        FramerateLimit::Balanced,
        FramerateLimit::PowerSaver,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FramerateLimit::Max => "Max FPS",
            FramerateLimit::Balanced => "Balanced",
            FramerateLimit::PowerSaver => "Power saver",
        }
    }

    pub fn next(self) -> FramerateLimit {
        match self {
            FramerateLimit::Max => FramerateLimit::Balanced,
            FramerateLimit::Balanced => FramerateLimit::PowerSaver,
            FramerateLimit::PowerSaver => FramerateLimit::Max,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GuiScale {
    Auto = 0,
    Small = 1,
    Normal = 2,
    Large = 3,
}

impl GuiScale {
    pub const ALL: [GuiScale; 4] = [
        GuiScale::Auto,
        GuiScale::Small,
        GuiScale::Normal,
        GuiScale::Large,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GuiScale::Auto => "Auto",
            GuiScale::Small => "Small",
            GuiScale::Normal => "Normal",
            GuiScale::Large => "Large",
        }
    }

    pub fn next(self) -> GuiScale {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn limit(self) -> f32 {
        if self == GuiScale::Auto {
            1000.0
        } else {
            self as u8 as f32
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchScheme {
    Joystick = 0,
    Dpad = 1,
    Floating = 2,
}

impl TouchScheme {
    pub fn label(self) -> &'static str {
        match self {
            TouchScheme::Joystick => "Joystick",
            TouchScheme::Dpad => "D-Pad",
            TouchScheme::Floating => "Floating",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TextureFiltering {
    Off = 0,
    Mipmaps = 1,
    Anisotropic4x = 2,
    Anisotropic16x = 3,
}

impl TextureFiltering {
    pub const ALL: [TextureFiltering; 4] = [
        TextureFiltering::Off,
        TextureFiltering::Mipmaps,
        TextureFiltering::Anisotropic4x,
        TextureFiltering::Anisotropic16x,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TextureFiltering::Off => "OFF",
            TextureFiltering::Mipmaps => "ON",
            TextureFiltering::Anisotropic4x => "4x AF",
            TextureFiltering::Anisotropic16x => "16x AF",
        }
    }

    pub fn next(self) -> TextureFiltering {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TouchButtons {
    Full = 0,
    Minimal = 1,
}

impl TouchButtons {
    pub fn label(self) -> &'static str {
        match self {
            TouchButtons::Full => "Full",
            TouchButtons::Minimal => "Minimal",
        }
    }

    pub fn next(self) -> TouchButtons {
        if self == TouchButtons::Full {
            TouchButtons::Minimal
        } else {
            TouchButtons::Full
        }
    }
}

const TOUCH: bool = cfg!(any(target_os = "android", target_os = "ios"));

#[derive(Clone, Copy, Debug, PartialEq)]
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
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            music_volume: 1.0,
            sound_volume: 1.0,
            sensitivity: 0.5,
            invert_mouse: false,
            difficulty: Difficulty::Normal,
            fancy_graphics: true,
            render_distance: RenderDistance::Far,
            ambient_occlusion: true,
            framerate_limit: FramerateLimit::Balanced,
            anaglyph: false,
            view_bobbing: true,
            gui_scale: GuiScale::Auto,
            advanced_opengl: false,
            texture_filtering: TextureFiltering::Off,
            fullscreen: false,
            auto_jump: TOUCH,
            touch_scheme: TouchScheme::Joystick,
            touch_buttons: TouchButtons::Full,
        }
    }
}
