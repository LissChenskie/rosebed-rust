//! Virtual key codes, mirroring `sdl3.keycode.Keycode`.
//!
//! `Keycode` is a transparent wrapper around SDL's `SDL_Keycode`. Only the
//! constants the rosebed sources reference (directly, or as default bindings)
//! are named; everything else can be built from its SDL value.

use sdl3_sys::keycode::SDL_Keycode;

/// A virtual key code.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Keycode(pub SDL_Keycode);

macro_rules! keycodes {
    ($($name:ident => $sdl:ident),* $(,)?) => {
        impl Keycode {
            $(
                #[allow(non_upper_case_globals)]
                pub const $name: Keycode = Keycode(SDL_Keycode::$sdl);
            )*

            /// Every constant named by this crate, for tests and UI listings.
            pub const NAMED: &'static [(Keycode, &'static str)] = &[
                $((Keycode:: $name, stringify!($name))),*
            ];
        }
    };
}

keycodes! {
    unknown => UNKNOWN,
    escape => ESCAPE,
    return_key => RETURN,
    kp_enter => KP_ENTER,
    tab => TAB,
    backspace => BACKSPACE,
    space => SPACE,
    delete => DELETE,
    insert => INSERT,
    home => HOME,
    end => END,
    page_up => PAGEUP,
    page_down => PAGEDOWN,
    left => LEFT,
    right => RIGHT,
    up => UP,
    down => DOWN,
    ac_back => AC_BACK,
    func1 => F1,
    func2 => F2,
    func3 => F3,
    func4 => F4,
    func5 => F5,
    func6 => F6,
    func7 => F7,
    func8 => F8,
    func9 => F9,
    func10 => F10,
    func11 => F11,
    func12 => F12,
    a => A,
    b => B,
    c => C,
    d => D,
    e => E,
    f => F,
    g => G,
    h => H,
    i => I,
    j => J,
    k => K,
    l => L,
    m => M,
    n => N,
    o => O,
    p => P,
    q => Q,
    r => R,
    s => S,
    t => T,
    u => U,
    v => V,
    w => W,
    x => X,
    y => Y,
    z => Z,
    num0 => _0,
    num1 => _1,
    num2 => _2,
    num3 => _3,
    num4 => _4,
    num5 => _5,
    num6 => _6,
    num7 => _7,
    num8 => _8,
    num9 => _9,
    left_shift => LSHIFT,
    right_shift => RSHIFT,
    left_control => LCTRL,
    right_control => RCTRL,
    minus => MINUS,
    equals => EQUALS,
    semicolon => SEMICOLON,
    apostrophe => APOSTROPHE,
    comma => COMMA,
    period => PERIOD,
    slash => SLASH,
    backslash => BACKSLASH,
    grave => GRAVE,
}

impl Keycode {
    /// Builds a key code from the raw value stored in settings
    /// (`Keycode.fromSdl`); `None` for SDL's "unknown" key.
    pub fn from_sdl(code: u32) -> Option<Self> {
        if code == SDL_Keycode::UNKNOWN.0 {
            None
        } else {
            Some(Keycode(SDL_Keycode(code)))
        }
    }

    /// The raw value, for settings files and comparisons.
    pub fn to_sdl(self) -> u32 {
        self.0.0
    }

    pub fn raw(self) -> SDL_Keycode {
        self.0
    }

    /// True for keys this crate gives no name to.
    pub fn is_unknown(self) -> bool {
        self == Keycode::unknown
    }
}

impl std::fmt::Debug for Keycode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match Self::NAMED.iter().find(|(key, _)| *key == *self) {
            Some((_, name)) => write!(f, "Keycode::{name}"),
            None => write!(f, "Keycode({})", self.0.0),
        }
    }
}

impl From<SDL_Keycode> for Keycode {
    fn from(raw: SDL_Keycode) -> Self {
        Keycode(raw)
    }
}

impl From<Keycode> for SDL_Keycode {
    fn from(key: Keycode) -> Self {
        key.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_sdl_rejects_unknown() {
        assert_eq!(Keycode::from_sdl(0), None);
        assert_eq!(Keycode::from_sdl(Keycode::escape.to_sdl()), Some(Keycode::escape));
    }

    #[test]
    fn named_constants_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (key, name) in Keycode::NAMED {
            assert!(seen.insert(*key), "duplicate keycode constant: {name}");
        }
    }

    #[test]
    fn matches_sdl_values() {
        assert_eq!(Keycode::escape.raw(), SDL_Keycode::ESCAPE);
        assert_eq!(Keycode::func11.raw(), SDL_Keycode::F11);
        assert_eq!(Keycode::ac_back.raw(), SDL_Keycode::AC_BACK);
        assert!(Keycode::unknown.is_unknown());
    }

    #[test]
    fn debug_shows_names() {
        assert_eq!(format!("{:?}", Keycode::escape), "Keycode::escape");
        assert_eq!(format!("{:?}", Keycode::from_sdl(1234).unwrap()), "Keycode(1234)");
    }
}
