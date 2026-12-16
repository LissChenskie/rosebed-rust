// PORT-STUB: the `sdl3` bindings are external and not ported. Only the two
// calls the controls screen makes are modelled: `Keycode.fromSdl` and
// `keyboard.getKeyName`.

pub mod keycode {
    /// `sdl3.keycode.Keycode`, reduced to its SDL keycode value.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct Keycode(pub u32);

    impl Keycode {
        /// `Keycode.fromSdl`: SDL keycodes are already the canonical key
        /// values rosebed binds, so everything but `SDLK_UNKNOWN` maps
        /// straight through.
        pub fn from_sdl(code: u32) -> Option<Keycode> {
            if code == 0 { None } else { Some(Keycode(code)) }
        }
    }
}

pub mod keyboard {
    use super::keycode::Keycode;

    const LETTER_NAMES: [&str; 26] = [
        "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
        "S", "T", "U", "V", "W", "X", "Y", "Z",
    ];

    /// `keyboard.getKeyName`: names for the printable ASCII keys, space and
    /// left shift; anything else is unnamed.
    pub fn get_key_name(key: Keycode) -> Option<&'static str> {
        let code = key.0;
        if code == u32::from(b' ') {
            return Some("Space");
        }
        if code >= u32::from(b'a') && code <= u32::from(b'z') {
            // SDL names letters by their shifted (uppercase) form.
            return Some(LETTER_NAMES[(code - u32::from(b'a')) as usize]);
        }
        // SDL keycodes for modifiers carry the scancode mask.
        const SCANCODE_MASK: u32 = 1 << 30;
        if code == SCANCODE_MASK | 225 {
            return Some("Left Shift");
        }
        None
    }
}
