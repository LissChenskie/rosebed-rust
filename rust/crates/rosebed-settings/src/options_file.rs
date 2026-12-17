//! Port of `src/game/options_file.zig`: the `options.txt` reader/writer.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use crate::settings::{
    Binding, Difficulty, FramerateLimit, GuiScale, RenderDistance, Settings, TextureFiltering,
    TouchButtons, TouchScheme,
};

pub const FILE_NAME: &str = "options.txt";

const MAX_FILE_BYTES: u64 = 1 << 16;
const KEY_PREFIX: &str = "key_";

fn binding_key(binding: Binding) -> &'static str {
    match binding {
        Binding::Forward => "key.forward",
        Binding::Left => "key.left",
        Binding::Back => "key.back",
        Binding::Right => "key.right",
        Binding::Jump => "key.jump",
        Binding::Sneak => "key.sneak",
        Binding::Drop => "key.drop",
        Binding::Inventory => "key.inventory",
        Binding::Chat => "key.chat",
        Binding::Fog => "key.fog",
    }
}

fn bool_text(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn parse_bool(value: &[u8]) -> bool {
    value == b"true"
}

fn parse_float(value: &[u8]) -> Option<f32> {
    if value == b"true" {
        return Some(1.0);
    }
    if value == b"false" {
        return Some(0.0);
    }
    std::str::from_utf8(value).ok()?.parse().ok()
}

trait Choice: Sized {
    const COUNT: usize;

    fn from_ordinal(ordinal: u8) -> Option<Self>;
}

fn parse_choice<C: Choice>(value: &[u8]) -> Option<C> {
    let ordinal: u8 = std::str::from_utf8(value).ok()?.parse().ok()?;
    if ordinal as usize >= C::COUNT {
        return None;
    }
    C::from_ordinal(ordinal)
}

macro_rules! impl_choice {
    ($($choice:ty),* $(,)?) => {
        $(
            impl Choice for $choice {
                const COUNT: usize = <$choice>::ALL.len();

                fn from_ordinal(ordinal: u8) -> Option<Self> {
                    <$choice>::from_ordinal(ordinal)
                }
            }
        )*
    };
}

impl Choice for Difficulty {
    const COUNT: usize = Difficulty::Hard as usize + 1;

    fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Difficulty::Peaceful),
            1 => Some(Difficulty::Easy),
            2 => Some(Difficulty::Normal),
            3 => Some(Difficulty::Hard),
            _ => None,
        }
    }
}

impl_choice!(
    RenderDistance,
    GuiScale,
    TouchScheme,
    TextureFiltering,
    FramerateLimit,
    TouchButtons,
);

fn float_text(value: f32) -> String {
    if value.is_nan() {
        "nan".to_owned()
    } else if value == f32::INFINITY {
        "inf".to_owned()
    } else if value == f32::NEG_INFINITY {
        "-inf".to_owned()
    } else {
        format!("{value}")
    }
}

fn write_bytes(out: &mut Vec<u8>, name: &str, value: &[u8]) {
    out.extend_from_slice(name.as_bytes());
    out.push(b':');
    out.extend_from_slice(value);
    out.push(b'\n');
}

fn write_text(out: &mut Vec<u8>, name: &str, value: &str) {
    write_bytes(out, name, value.as_bytes());
}

fn write_int(out: &mut Vec<u8>, name: &str, value: u32) {
    write_text(out, name, &value.to_string());
}

fn write_float(out: &mut Vec<u8>, name: &str, value: f32) {
    let text = float_text(value);
    out.extend_from_slice(name.as_bytes());
    out.push(b':');
    out.extend_from_slice(text.as_bytes());
    if !text.bytes().any(|byte| matches!(byte, b'.' | b'e' | b'E' | b'n')) {
        out.extend_from_slice(b".0");
    }
    out.push(b'\n');
}

pub fn encode(settings: &Settings) -> Vec<u8> {
    let mut out = Vec::new();

    write_float(&mut out, "music", settings.music_volume);
    write_float(&mut out, "sound", settings.sound_volume);
    write_text(&mut out, "invertYMouse", bool_text(settings.invert_mouse));
    write_float(&mut out, "mouseSensitivity", settings.sensitivity);
    write_int(&mut out, "viewDistance", settings.render_distance as u32);
    write_int(&mut out, "guiScale", settings.gui_scale as u32);
    write_text(&mut out, "bobView", bool_text(settings.view_bobbing));
    write_text(&mut out, "anaglyph3d", bool_text(settings.anaglyph));
    write_text(&mut out, "advancedOpengl", bool_text(settings.advanced_opengl));
    write_text(&mut out, "fullscreen", bool_text(settings.fullscreen));
    write_text(&mut out, "autoJump", bool_text(settings.auto_jump));
    write_int(&mut out, "touchScheme", settings.touch_scheme as u32);
    write_int(&mut out, "touchButtons", settings.touch_buttons as u32);
    write_int(&mut out, "textureFiltering", settings.texture_filtering as u32);
    write_int(&mut out, "fpsLimit", settings.framerate_limit as u32);
    write_int(&mut out, "difficulty", settings.difficulty as u32);
    write_text(&mut out, "fancyGraphics", bool_text(settings.fancy_graphics));
    write_text(&mut out, "ao", bool_text(settings.ambient_occlusion));
    write_bytes(&mut out, "skin", settings.skin.text());
    write_bytes(&mut out, "lastServer", settings.last_server.text());

    for binding in Binding::ALL {
        out.extend_from_slice(KEY_PREFIX.as_bytes());
        out.extend_from_slice(binding_key(binding).as_bytes());
        out.push(b':');
        out.extend_from_slice(settings.keys.get(binding).to_string().as_bytes());
        out.push(b'\n');
    }

    out
}

fn apply_choice<C: Choice>(slot: &mut C, value: &[u8]) {
    if let Some(choice) = parse_choice(value) {
        *slot = choice;
    }
}

fn apply_option(settings: &mut Settings, name: &[u8], value: &[u8]) {
    if let Some(description) = name.strip_prefix(KEY_PREFIX.as_bytes()) {
        for binding in Binding::ALL {
            if description != binding_key(binding).as_bytes() {
                continue;
            }
            let key = match std::str::from_utf8(value)
                .ok()
                .and_then(|text| text.parse::<u32>().ok())
            {
                Some(key) => key,
                None => return,
            };
            settings.keys.set(binding, key);
            return;
        }
        return;
    }

    if name == b"music" {
        if let Some(value) = parse_float(value) {
            settings.music_volume = value;
        }
    } else if name == b"sound" {
        if let Some(value) = parse_float(value) {
            settings.sound_volume = value;
        }
    } else if name == b"mouseSensitivity" {
        if let Some(value) = parse_float(value) {
            settings.sensitivity = value;
        }
    } else if name == b"invertYMouse" {
        settings.invert_mouse = parse_bool(value);
    } else if name == b"viewDistance" {
        apply_choice(&mut settings.render_distance, value);
    } else if name == b"guiScale" {
        apply_choice(&mut settings.gui_scale, value);
    } else if name == b"bobView" {
        settings.view_bobbing = parse_bool(value);
    } else if name == b"anaglyph3d" {
        settings.anaglyph = parse_bool(value);
    } else if name == b"autoJump" {
        settings.auto_jump = parse_bool(value);
    } else if name == b"touchScheme" {
        apply_choice(&mut settings.touch_scheme, value);
    } else if name == b"touchButtons" {
        apply_choice(&mut settings.touch_buttons, value);
    } else if name == b"advancedOpengl" {
        settings.advanced_opengl = parse_bool(value);
    } else if name == b"fullscreen" {
        settings.fullscreen = parse_bool(value);
    } else if name == b"textureFiltering" {
        apply_choice(&mut settings.texture_filtering, value);
    } else if name == b"fpsLimit" {
        apply_choice(&mut settings.framerate_limit, value);
    } else if name == b"difficulty" {
        apply_choice(&mut settings.difficulty, value);
    } else if name == b"fancyGraphics" {
        settings.fancy_graphics = parse_bool(value);
    } else if name == b"ao" {
        settings.ambient_occlusion = parse_bool(value);
    } else if name == b"skin" {
        settings.skin.set(value);
    } else if name == b"lastServer" {
        settings.last_server.set(value);
    }
}

fn trim_end_cr(mut line: &[u8]) -> &[u8] {
    while let [rest @ .., b'\r'] = line {
        line = rest;
    }
    line
}

pub fn decode(settings: &mut Settings, text: &[u8]) {
    for raw in text.split(|&byte| byte == b'\n') {
        let line = trim_end_cr(raw);
        let Some(colon) = line.iter().position(|&byte| byte == b':') else {
            continue;
        };
        apply_option(settings, &line[..colon], &line[colon + 1..]);
    }
}

pub fn load(base: &Path) -> Settings {
    let mut settings = Settings::default();

    let mut file = match File::open(base.join(FILE_NAME)) {
        Ok(file) => file,
        Err(_) => return settings,
    };

    let size = match file.metadata() {
        Ok(metadata) => metadata.len(),
        Err(_) => return settings,
    };
    if size == 0 || size > MAX_FILE_BYTES {
        return settings;
    }

    let mut text = vec![0u8; size as usize];
    if file.read_exact(&mut text).is_err() {
        return settings;
    }

    decode(&mut settings, &text);
    settings
}

pub fn save(base: &Path, settings: &Settings) -> io::Result<()> {
    let text = encode(settings);

    let mut file = File::create(base.join(FILE_NAME))?;
    file.write_all(&text)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::settings::{DEFAULT_SKIN, Name};

    static NEXT_TEMP: AtomicU32 = AtomicU32::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> TempDir {
            let unique = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "rosebed-settings-{tag}-{}-{unique}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).expect("create temp dir");
            TempDir(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    #[test]
    fn the_defaults_round_trip_through_the_file_the_original_writes() {
        let defaults = Settings::default();

        let text = encode(&defaults);

        assert!(text.starts_with(
            b"music:1.0\nsound:1.0\ninvertYMouse:false\nmouseSensitivity:0.5\n"
        ));
        assert!(find(&text, b"\nviewDistance:0\n").is_some());
        assert!(find(&text, b"\nfpsLimit:1\n").is_some());
        assert!(find(&text, b"\ndifficulty:2\n").is_some());
        assert!(find(&text, b"\nskin:Default\n").is_some());
        assert!(find(&text, b"\nlastServer:\n").is_some());

        let mut loaded = Settings {
            difficulty: Difficulty::Hard,
            anaglyph: true,
            ..Default::default()
        };
        decode(&mut loaded, &text);
        assert_eq!(defaults.difficulty, loaded.difficulty);
        assert_eq!(defaults.anaglyph, loaded.anaglyph);
        assert_eq!(DEFAULT_SKIN.as_bytes(), loaded.skin.text());
    }

    #[test]
    fn every_field_survives_a_round_trip() {
        let mut written = Settings {
            music_volume: 0.25,
            sound_volume: 0.0,
            sensitivity: 0.875,
            invert_mouse: true,
            difficulty: Difficulty::Peaceful,
            fancy_graphics: false,
            render_distance: RenderDistance::Tiny,
            ambient_occlusion: false,
            framerate_limit: FramerateLimit::PowerSaver,
            anaglyph: true,
            view_bobbing: false,
            gui_scale: GuiScale::Large,
            advanced_opengl: true,
            texture_filtering: TextureFiltering::Anisotropic4x,
            fullscreen: true,
            auto_jump: !Settings::default().auto_jump,
            touch_scheme: TouchScheme::Floating,
            touch_buttons: TouchButtons::Minimal,
            skin: Name::init(b"Fancy Pack.zip"),
            last_server: Name::init(b"localhost_25565"),
            ..Default::default()
        };
        written.keys.set(Binding::Forward, 1234);
        written.keys.set(Binding::Fog, 7);

        let text = encode(&written);

        let mut read = Settings::default();
        decode(&mut read, &text);

        assert_eq!(written.music_volume, read.music_volume);
        assert_eq!(written.sound_volume, read.sound_volume);
        assert_eq!(written.sensitivity, read.sensitivity);
        assert_eq!(written.invert_mouse, read.invert_mouse);
        assert_eq!(written.difficulty, read.difficulty);
        assert_eq!(written.fancy_graphics, read.fancy_graphics);
        assert_eq!(written.render_distance, read.render_distance);
        assert_eq!(written.ambient_occlusion, read.ambient_occlusion);
        assert_eq!(written.framerate_limit, read.framerate_limit);
        assert_eq!(written.anaglyph, read.anaglyph);
        assert_eq!(written.view_bobbing, read.view_bobbing);
        assert_eq!(written.gui_scale, read.gui_scale);
        assert_eq!(written.advanced_opengl, read.advanced_opengl);
        assert_eq!(written.texture_filtering, read.texture_filtering);
        assert_eq!(written.fullscreen, read.fullscreen);
        assert_eq!(written.auto_jump, read.auto_jump);
        assert_eq!(written.touch_scheme, read.touch_scheme);
        assert_eq!(written.touch_buttons, read.touch_buttons);
        assert_eq!(written.skin.text(), read.skin.text());
        assert_eq!(written.last_server.text(), read.last_server.text());
        assert_eq!(1234, read.keys.get(Binding::Forward));
        assert_eq!(7, read.keys.get(Binding::Fog));
        assert_eq!(written.keys.get(Binding::Jump), read.keys.get(Binding::Jump));
    }

    #[test]
    fn a_bad_line_leaves_the_setting_at_its_default_and_the_rest_still_loads() {
        let mut settings = Settings::default();
        decode(
            &mut settings,
            b"music:not-a-number\nviewDistance:9\nfpsLimit:3\ndifficulty:banana\nguiScale:\nunknownOption:true\nno-colon-here\nanaglyph3d:true",
        );

        assert_eq!(1.0, settings.music_volume);
        assert_eq!(RenderDistance::Far, settings.render_distance);
        assert_eq!(FramerateLimit::Balanced, settings.framerate_limit);
        assert_eq!(Difficulty::Normal, settings.difficulty);
        assert_eq!(GuiScale::Auto, settings.gui_scale);
        assert!(settings.anaglyph);
    }

    #[test]
    fn the_file_is_written_where_the_original_writes_it_and_read_back() {
        let tmp = TempDir::new("options-file");

        assert_eq!(load(tmp.path()), Settings::default());

        let mut written = Settings {
            anaglyph: true,
            gui_scale: GuiScale::Normal,
            skin: Name::init(b"Pack.zip"),
            ..Default::default()
        };
        written.keys.set(Binding::Jump, 99);
        save(tmp.path(), &written).unwrap();

        let stored = std::fs::read(tmp.path().join(FILE_NAME)).unwrap();
        assert!(find(&stored, b"\nanaglyph3d:true\n").is_some());
        assert!(find(&stored, b"\nkey_key.jump:99\n").is_some());

        let reloaded = load(tmp.path());
        assert!(reloaded.anaglyph);
        assert_eq!(GuiScale::Normal, reloaded.gui_scale);
        assert_eq!(b"Pack.zip", reloaded.skin.text());
        assert_eq!(99, reloaded.keys.get(Binding::Jump));
    }
}
