//! Port of `src/game/Settings.zig`: the persisted game options and the small
//! enums the options screen cycles through.

use std::fmt;

// PORT-STUB: the `world` re-export module is not ported yet. This is the
// smallest local shim of `world.Difficulty` as defined in `src/world/World.zig`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful = 0,
    Easy = 1,
    Normal = 2,
    Hard = 3,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [Self::Peaceful, Self::Easy, Self::Normal, Self::Hard];

    pub fn from_ordinal(ordinal: u8) -> Option<Difficulty> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Peaceful => "Peaceful",
            Self::Easy => "Easy",
            Self::Normal => "Normal",
            Self::Hard => "Hard",
        }
    }

    pub fn next(self) -> Difficulty {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn at_least(self, floor: Difficulty) -> bool {
        self as u8 >= floor as u8
    }

    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Self::Peaceful => 0,
            Self::Easy => amount / 3 + 1,
            Self::Normal => amount,
            Self::Hard => amount * 3 / 2,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderDistance {
    Far = 0,
    Normal = 1,
    Short = 2,
    Tiny = 3,
}

impl RenderDistance {
    pub const ALL: [RenderDistance; 4] = [Self::Far, Self::Normal, Self::Short, Self::Tiny];

    pub fn from_ordinal(ordinal: u8) -> Option<RenderDistance> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Far => "Far",
            Self::Normal => "Normal",
            Self::Short => "Short",
            Self::Tiny => "Tiny",
        }
    }

    pub fn next(self) -> RenderDistance {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramerateLimit {
    Max = 0,
    Balanced = 1,
    PowerSaver = 2,
}

impl FramerateLimit {
    pub const ALL: [FramerateLimit; 3] = [Self::Max, Self::Balanced, Self::PowerSaver];

    pub fn from_ordinal(ordinal: u8) -> Option<FramerateLimit> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Max => "Max FPS",
            Self::Balanced => "Balanced",
            Self::PowerSaver => "Power saver",
        }
    }

    pub fn next(self) -> FramerateLimit {
        match self {
            Self::Max => Self::Balanced,
            Self::Balanced => Self::PowerSaver,
            Self::PowerSaver => Self::Max,
        }
    }

    fn target_fps(self) -> u32 {
        match self {
            Self::Max => 200,
            Self::Balanced => 120,
            Self::PowerSaver => 40,
        }
    }

    pub fn rebuild_deadline_ns(self, frame_end_ns: u64) -> u64 {
        if self == Self::Max {
            return 0;
        }
        frame_end_ns.wrapping_add(NS_PER_S / u64::from(self.target_fps()))
    }

    pub fn fps_cap(self, refresh_rate: Option<f32>) -> Option<f32> {
        match self {
            Self::Max => None,
            Self::Balanced => refresh_rate,
            Self::PowerSaver => Some(self.target_fps() as f32),
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuiScale {
    Auto = 0,
    Small = 1,
    Normal = 2,
    Large = 3,
}

impl GuiScale {
    pub const ALL: [GuiScale; 4] = [Self::Auto, Self::Small, Self::Normal, Self::Large];

    pub fn from_ordinal(ordinal: u8) -> Option<GuiScale> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Small => "Small",
            Self::Normal => "Normal",
            Self::Large => "Large",
        }
    }

    pub fn next(self) -> GuiScale {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn limit(self) -> f32 {
        if self == Self::Auto {
            1000.0
        } else {
            self as u8 as f32
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchScheme {
    Joystick = 0,
    Dpad = 1,
    Floating = 2,
}

impl TouchScheme {
    pub const ALL: [TouchScheme; 3] = [Self::Joystick, Self::Dpad, Self::Floating];

    pub fn from_ordinal(ordinal: u8) -> Option<TouchScheme> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Joystick => "Joystick",
            Self::Dpad => "D-Pad",
            Self::Floating => "Floating",
        }
    }

    pub fn next(self) -> TouchScheme {
        match self {
            Self::Joystick => Self::Floating,
            Self::Floating => Self::Dpad,
            Self::Dpad => Self::Joystick,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureFiltering {
    Off = 0,
    Mipmaps = 1,
    Anisotropic4x = 2,
    Anisotropic16x = 3,
}

impl TextureFiltering {
    pub const ALL: [TextureFiltering; 4] = [
        Self::Off,
        Self::Mipmaps,
        Self::Anisotropic4x,
        Self::Anisotropic16x,
    ];

    pub fn from_ordinal(ordinal: u8) -> Option<TextureFiltering> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::Mipmaps => "ON",
            Self::Anisotropic4x => "4x AF",
            Self::Anisotropic16x => "16x AF",
        }
    }

    pub fn next(self) -> TextureFiltering {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn uses_mipmaps(self) -> bool {
        self != Self::Off
    }

    pub fn anisotropy(self) -> f32 {
        match self {
            Self::Off | Self::Mipmaps => 1.0,
            Self::Anisotropic4x => 4.0,
            Self::Anisotropic16x => 16.0,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchButtons {
    Full = 0,
    Minimal = 1,
}

impl TouchButtons {
    pub const ALL: [TouchButtons; 2] = [Self::Full, Self::Minimal];

    pub fn from_ordinal(ordinal: u8) -> Option<TouchButtons> {
        Self::ALL.get(ordinal as usize).copied()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Full => "Full",
            Self::Minimal => "Minimal",
        }
    }

    pub fn next(self) -> TouchButtons {
        if self == Self::Full {
            Self::Minimal
        } else {
            Self::Full
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Forward = 0,
    Left = 1,
    Back = 2,
    Right = 3,
    Jump = 4,
    Sneak = 5,
    Drop = 6,
    Inventory = 7,
    Chat = 8,
    Fog = 9,
}

impl Binding {
    pub const ALL: [Binding; 10] = [
        Self::Forward,
        Self::Left,
        Self::Back,
        Self::Right,
        Self::Jump,
        Self::Sneak,
        Self::Drop,
        Self::Inventory,
        Self::Chat,
        Self::Fog,
    ];

    pub const COUNT: usize = Self::ALL.len();

    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "Forward",
            Self::Left => "Left",
            Self::Back => "Back",
            Self::Right => "Right",
            Self::Jump => "Jump",
            Self::Sneak => "Sneak",
            Self::Drop => "Drop",
            Self::Inventory => "Inventory",
            Self::Chat => "Chat",
            Self::Fog => "Toggle Fog",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyBindings {
    values: [u32; Binding::COUNT],
}

impl KeyBindings {
    pub const fn new(values: [u32; Binding::COUNT]) -> KeyBindings {
        KeyBindings { values }
    }

    pub fn get(&self, binding: Binding) -> u32 {
        self.values[binding as usize]
    }

    pub fn set(&mut self, binding: Binding, value: u32) {
        self.values[binding as usize] = value;
    }
}

impl Default for KeyBindings {
    fn default() -> KeyBindings {
        KeyBindings::new([
            b'w' as u32,
            b'a' as u32,
            b's' as u32,
            b'd' as u32,
            b' ' as u32,
            LEFT_SHIFT,
            b'q' as u32,
            b'e' as u32,
            b't' as u32,
            b'f' as u32,
        ])
    }
}

pub const DEFAULT_SKIN: &str = "Default";

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Name {
    bytes: [u8; 128],
    len: usize,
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

impl Default for Name {
    fn default() -> Name {
        Name {
            bytes: [0; 128],
            len: 0,
        }
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Name")
            .field("text", &String::from_utf8_lossy(self.text()))
            .finish()
    }
}

const SCANCODE_MASK: u32 = 1 << 30;
const LEFT_SHIFT: u32 = SCANCODE_MASK | 225;

const NS_PER_S: u64 = 1_000_000_000;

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
            skin: Name::init(DEFAULT_SKIN.as_bytes()),
            last_server: Name::default(),
            keys: KeyBindings::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_fps_leaves_no_time_for_distant_chunks_the_others_budget_a_frame() {
        assert_eq!(0, FramerateLimit::Max.rebuild_deadline_ns(1_000));
        assert_eq!(
            1_000 + 1_000_000_000 / 120,
            FramerateLimit::Balanced.rebuild_deadline_ns(1_000)
        );
        assert_eq!(
            1_000 + 1_000_000_000 / 40,
            FramerateLimit::PowerSaver.rebuild_deadline_ns(1_000)
        );
    }
}
