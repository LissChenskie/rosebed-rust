//! Port of `src/audio/Manager.zig`.
//!
//! The manager owns the SDL mixer, a fixed bank of 28 voices plus dedicated
//! streaming and music voices, and three [`Pool`]s of sound sources.
//!
//! # Port notes
//!
//! * The Zig allocator parameter is gone: `Vec`/`HashMap` own their memory and
//!   dropping a [`Manager`] replaces `deinit`. The fields are declared in the
//!   order the Zig `deinit` cleans up (pools, decoded audios, voice tracks,
//!   streaming voice, music voice, mixer), so Rust's drop order matches it.
//! * Zig lends out `*Voice`/`*Pool` pointers into `self`; a `&mut self` method
//!   cannot do that under Rust's borrow rules, so the same logic runs on voice
//!   indices and a small pool selector instead. Observable behavior is
//!   identical.
//! * `sdl3` and the generated `assets` module have no Rust ports yet; the
//!   `PORT-STUB` shims below cover exactly what this file uses. The SDL audio
//!   objects sit behind traits so a real SDL3_mixer backend can implement
//!   them: [`crate::sdl_mixer`] does that over `rosebed_sdl3::mixer` behind
//!   the `sdl-mixer` feature.

#![allow(non_upper_case_globals)]

use std::path::Path;

use rosebed_core::math::util;
use rosebed_core::math::Vec3;
use rosebed_runtime::audio_pool::{DefaultPrng, Pool, Random as PoolRandom, Source};

use self::sdl3::mixer::{Stream, Track};

pub const folder_name: &str = "resources";

const voice_count: usize = 28;
pub const fade_distance: f32 = 16.0;
const streaming_fade_distance: f32 = fade_distance * 4.0;
const streaming_gain: f32 = 0.5;
const interface_gain: f32 = 0.25;
const music_interval: i32 = 12000;

/// PORT-STUB: stands in for the `anyerror` set the Zig file propagates: the
/// sdl3 bindings' `error.SdlError` plus the `std.Io` errors from
/// `loadResources`.
#[derive(Debug)]
pub enum Error {
    /// An SDL3_mixer call failed. The real bindings carry SDL's last error
    /// string.
    Sdl(String),
    /// A filesystem error from [`Manager::load_resources`].
    Io(std::io::Error),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Error {
        Error::Io(error)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Sdl(message) => write!(f, "SDL error: {message}"),
            Error::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

/// PORT-STUB: minimal `sdl3` shim, extracted from the zig-sdl3 bindings
/// (`src/audio.zig`, `src/io_stream.zig` and `src/mixer.zig`).
///
/// The audio objects are described by traits. The real backend
/// ([`crate::sdl_mixer`], behind the `sdl-mixer` feature) implements
/// [`mixer::Mixer`] (and its associated track, audio and stream types) on top
/// of SDL3_mixer; everything here is exactly the surface `Manager.zig` calls.
pub mod sdl3 {
    pub mod audio {
        /// PORT-STUB: `audio.Format`. Only the format the offline tests ask
        /// for is named; the real enum is SDL's bit-encoded audio format.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Format {
            /// `SDL_AUDIO_S16LE`.
            Signed16BitLittleEndian,
        }

        /// PORT-STUB: `audio.Spec` (format, channels and sample rate).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Spec {
            pub format: Format,
            pub num_channels: usize,
            pub sample_rate: usize,
        }
    }

    pub mod mixer {
        use std::path::Path;

        use super::super::Error;

        /// PORT-STUB: `mixer.Point3d`, a right-handed coordinate (negative x
        /// left, positive y up, negative z forward).
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct Point3d {
            pub x: f32,
            pub y: f32,
            pub z: f32,
        }

        /// PORT-STUB: `mixer.Mixer`, the top-level SDL_mixer object.
        ///
        /// The Zig wrapper also needs a global `sdl3.mixer.init()` before a
        /// mixer can be created and `sdl3.mixer.quit()` after it is destroyed;
        /// a backend performs those around [`Mixer::init_device`] /
        /// [`Mixer::init_offline`] and its `Drop`.
        pub trait Mixer {
            /// `mixer.Track`.
            type Track: Track<Audio = Self::Audio, Stream = Self::Stream>;
            /// `mixer.Audio`.
            type Audio: Audio;
            /// `io_stream.Stream`.
            type Stream: Stream;

            /// `Mixer.initDevice(sdl3.audio.Device.default_playback, null)`.
            fn init_device() -> Result<Self, Error>
            where
                Self: Sized;

            /// `Mixer.init(spec)`.
            fn init_offline(spec: super::audio::Spec) -> Result<Self, Error>
            where
                Self: Sized;

            /// `mixer.Track.init(self)`.
            fn create_track(&self) -> Result<Self::Track, Error>;

            /// `mixer.Audio.initIo(self, stream, predecode, close_when_done)`.
            fn load_audio_io(
                &self,
                stream: Self::Stream,
                predecode: bool,
                close_when_done: bool,
            ) -> Result<Self::Audio, Error>;

            /// `Mixer.generate(buffer)`: mixes into `buffer` and returns the
            /// part of it that holds real audio.
            fn generate<'a>(&self, buffer: &'a mut [u8]) -> Result<&'a [u8], Error>;
        }

        /// PORT-STUB: `mixer.Track`, one mixing input.
        pub trait Track {
            /// `mixer.Audio`.
            type Audio: Audio;
            /// `io_stream.Stream`.
            type Stream: Stream;

            /// `Track.isPlaying`.
            fn is_playing(&self) -> bool;

            /// `Track.play(null)`.
            fn play(&self) -> Result<(), Error>;

            /// `Track.stop(fade_out_frames)`.
            fn stop(&self, fade_out_frames: usize) -> Result<(), Error>;

            /// `Track.setAudio(audio)`.
            fn set_audio(&self, audio: Option<Self::Audio>) -> Result<(), Error>;

            /// `Track.setIoStream(io, close_io)`.
            fn set_io_stream(&self, io: Option<Self::Stream>, close_io: bool) -> Result<(), Error>;

            /// `Track.setFrequencyRatio(ratio)`.
            fn set_frequency_ratio(&self, ratio: f32) -> Result<(), Error>;

            /// `Track.setGain(gain)`.
            fn set_gain(&self, gain: f32) -> Result<(), Error>;

            /// `Track.set3dPosition(position)`.
            fn set_3d_position(&self, position: Option<Point3d>) -> Result<(), Error>;
        }

        /// PORT-STUB: `mixer.Audio`, an opaque, shareable handle to audio data.
        /// Zig's `Audio.deinit` is `Drop` in a real backend; handles are
        /// copyable, hence [`Clone`].
        pub trait Audio: Clone {}

        /// PORT-STUB: `io_stream.Stream`, an opaque SDL I/O handle used as a
        /// track input. Zig passes `[:0]const u8` paths; Rust file APIs take
        /// ordinary [`Path`]s.
        pub trait Stream: Sized {
            /// `io_stream.Stream.initFromConstMem(data)`.
            fn init_from_const_mem(data: &'static [u8]) -> Result<Self, Error>;

            /// `io_stream.Stream.initFromFile(path, .read_binary)`.
            fn init_from_file(path: &Path) -> Result<Self, Error>;
        }
    }
}

/// PORT-STUB: stands in for the generated `assets` module
/// (`src/assets/root.zig`, written by `tools/fetch_assets.zig`).
///
/// The asset pipeline is not ported and the real tree has hundreds of sounds;
/// only the sounds `Manager.zig` names are declared here, one variant each,
/// with empty bytes. `Asset.path` is the resource path and `Asset.bytes` is
/// what `@embedFile` would return.
pub mod assets {
    #![allow(non_upper_case_globals)]

    /// PORT-STUB: `assets.Asset`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Asset {
        pub path: &'static str,
        pub bytes: &'static [u8],
    }

    /// PORT-STUB: `assets.Sound`, a group key plus its variants.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sound {
        pub key: &'static str,
        pub variants: &'static [Asset],
    }

    pub mod sounds {
        pub mod step {
            use super::super::{Asset, Sound};

            pub const grass: Sound = Sound {
                key: "step/grass",
                variants: &[Asset {
                    path: "step/grass1.ogg",
                    bytes: &[],
                }],
            };
        }

        pub mod ambient {
            pub mod cave {
                use super::super::super::{Asset, Sound};

                pub const cave: Sound = Sound {
                    key: "ambient/cave/cave",
                    variants: &[Asset {
                        path: "ambient/cave/cave1.ogg",
                        bytes: &[],
                    }],
                };
            }
        }

        pub mod note {
            use super::super::{Asset, Sound};

            pub const bd: Sound = Sound {
                key: "note/bd",
                variants: &[Asset {
                    path: "note/bd.ogg",
                    bytes: &[],
                }],
            };
        }
    }
}

/// `Manager.collectGroups` walks the generated namespace at comptime; with the
/// static shim tree there is nothing to reflect, so the same list is written
/// out in declaration order.
pub const sound_groups: &[assets::Sound] = &[
    assets::sounds::step::grass,
    assets::sounds::ambient::cave::cave,
    assets::sounds::note::bd,
];

/// `Manager.embeddedSoundCount`.
pub const embedded_sound_count: usize = {
    let mut total: usize = 0;
    let mut group = 0;
    while group < sound_groups.len() {
        total += sound_groups[group].variants.len();
        group += 1;
    }
    total
};

/// `Manager.embeddedBytes`: every variant's bytes, flattened in group order.
const embedded_bytes: [&'static [u8]; embedded_sound_count] = {
    let mut list: [&'static [u8]; embedded_sound_count] = [&[]; embedded_sound_count];
    let mut at: usize = 0;
    let mut group = 0;
    while group < sound_groups.len() {
        let mut variant = 0;
        while variant < sound_groups[group].variants.len() {
            list[at] = sound_groups[group].variants[variant].bytes;
            at += 1;
            variant += 1;
        }
        group += 1;
    }
    list
};

/// One track plus the spatial state the manager keeps for it.
struct Voice<M: sdl3::mixer::Mixer> {
    track: M::Track,
    position: Option<Vec3>,
    gain: f32,
    fade: f32,
    priority: bool,
}

impl<M: sdl3::mixer::Mixer> Voice<M> {
    fn new(track: M::Track) -> Voice<M> {
        Voice {
            track,
            position: None,
            gain: 0.0,
            fade: fade_distance,
            priority: false,
        }
    }
}

/// Where a resource path should be loaded. `targetFor` returns a `*Pool` in
/// Zig, which Rust cannot lend out of `&mut self`, so the pool is named by a
/// selector instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Sounds,
    Streaming,
    Music,
}

/// The game's audio front end.
pub struct Manager<M: sdl3::mixer::Mixer> {
    // Declared in `deinit` order so dropping a Manager tears down SDL audio the
    // way the Zig `deinit` does: pools first, the mixer last.
    sounds: Pool,
    streaming: Pool,
    music: Pool,
    audios: Vec<Option<M::Audio>>,
    voices: [Voice<M>; voice_count],
    streaming_voice: Voice<M>,
    music_voice: Voice<M>,
    mixer: M,
    next_voice: usize,
    listener: Vec3,
    yaw: f32,
    sound_volume: f32,
    music_volume: f32,
    prng: DefaultPrng,
    ticks_before_music: i32,
}

impl<M: sdl3::mixer::Mixer> Manager<M> {
    /// `Manager.init`: a mixer on the default playback device.
    pub fn init(seed: u64) -> Result<Manager<M>, Error> {
        let mixer = M::init_device()?;
        create(seed, mixer)
    }

    /// `Manager.initOffline`: a mixer that renders into buffers.
    pub fn init_offline(seed: u64, spec: sdl3::audio::Spec) -> Result<Manager<M>, Error> {
        let mixer = M::init_offline(spec)?;
        create(seed, mixer)
    }

    /// `Manager.loadResources`: walks `root` and adds every sound file the
    /// pools recognize. A missing `root` is silently ignored.
    pub fn load_resources(&mut self, root: &Path) -> Result<(), Error> {
        // `std.Io.Dir.cwd().openDir(io, root, .{ .iterate = true }) catch return`.
        if std::fs::read_dir(root).is_err() {
            return Ok(());
        }
        self.load_resources_in(root, Path::new(""))
    }

    fn load_resources_in(&mut self, root: &Path, relative_dir: &Path) -> Result<(), Error> {
        for entry in std::fs::read_dir(root.join(relative_dir))? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let entry_relative = relative_dir.join(entry.file_name());

            if file_type.is_dir() {
                self.load_resources_in(root, &entry_relative)?;
                continue;
            }
            if !file_type.is_file() {
                continue;
            }

            let relative = entry_relative
                .to_string_lossy()
                .replace(std::path::MAIN_SEPARATOR, "/");
            let Some((target, name)) = target_for(&relative) else {
                continue;
            };
            let path = root.join(&entry_relative);
            let pool = match target {
                Target::Sounds => &mut self.sounds,
                Target::Streaming => &mut self.streaming,
                Target::Music => &mut self.music,
            };
            pool.add(name, Source::File(path.to_string_lossy().into_owned()));
        }
        Ok(())
    }

    /// `Manager.setListener`.
    pub fn set_listener(&mut self, position: Vec3, yaw: f32) -> Result<(), Error> {
        if self.sound_volume == 0.0 {
            return Ok(());
        }
        self.listener = position;
        self.yaw = yaw;
        for voice in &mut self.voices {
            apply_voice(voice, self.listener, self.yaw)?;
        }
        apply_voice(&mut self.streaming_voice, self.listener, self.yaw)?;
        Ok(())
    }

    /// `Manager.setVolumes`.
    pub fn set_volumes(&mut self, sound: f32, music: f32) -> Result<(), Error> {
        self.sound_volume = sound;
        self.music_volume = music;
        if music == 0.0 {
            self.music_voice.track.stop(0)?;
        } else {
            self.music_voice.gain = music;
            self.music_voice.track.set_gain(music)?;
        }
        Ok(())
    }

    /// `Manager.playSound`: a positional sound effect with a 3D fade.
    pub fn play_sound(
        &mut self,
        sound: assets::Sound,
        at: Vec3,
        volume: f32,
        pitch: f32,
    ) -> Result<(), Error> {
        if self.sound_volume == 0.0 {
            return Ok(());
        }
        // Zig copies the `Source` union by value out of the pool.
        let source = match self.sounds.pick(sound.key, self.prng.random()) {
            Some(source) => source.clone(),
            None => return Ok(()),
        };
        if volume <= 0.0 {
            return Ok(());
        }

        let Some(index) = self.next_voice() else {
            return Ok(());
        };
        let voice = &mut self.voices[index];
        voice.priority = volume > 1.0;
        voice.position = Some(at);
        voice.fade = if volume > 1.0 {
            fade_distance * volume
        } else {
            fade_distance
        };
        voice.gain = volume.min(1.0) * self.sound_volume;
        start(
            &self.mixer,
            &mut self.audios,
            voice,
            &source,
            pitch,
            self.listener,
            self.yaw,
        )
    }

    /// `Manager.playSoundFx`: a non-positional interface sound.
    pub fn play_sound_fx(
        &mut self,
        sound: assets::Sound,
        volume: f32,
        pitch: f32,
    ) -> Result<(), Error> {
        if self.sound_volume == 0.0 {
            return Ok(());
        }
        let source = match self.sounds.pick(sound.key, self.prng.random()) {
            Some(source) => source.clone(),
            None => return Ok(()),
        };

        let Some(index) = self.next_voice() else {
            return Ok(());
        };
        let voice = &mut self.voices[index];
        voice.priority = false;
        voice.position = None;
        voice.gain = volume.min(1.0) * interface_gain * self.sound_volume;
        start(
            &self.mixer,
            &mut self.audios,
            voice,
            &source,
            pitch,
            self.listener,
            self.yaw,
        )
    }

    /// `Manager.playStreaming`: a positional long sound (records, portals).
    pub fn play_streaming(
        &mut self,
        name: Option<&str>,
        at: Vec3,
        volume: f32,
    ) -> Result<(), Error> {
        if self.sound_volume == 0.0 {
            return Ok(());
        }
        self.streaming_voice.track.stop(0)?;

        let Some(key) = name else {
            return Ok(());
        };
        let source = match self.streaming.pick(key, self.prng.random()) {
            Some(source) => source.clone(),
            None => return Ok(()),
        };
        if volume <= 0.0 {
            return Ok(());
        }

        self.music_voice.track.stop(0)?;
        self.streaming_voice.position = Some(at);
        self.streaming_voice.fade = streaming_fade_distance;
        self.streaming_voice.gain = streaming_gain * self.sound_volume;
        start(
            &self.mixer,
            &mut self.audios,
            &mut self.streaming_voice,
            &source,
            1.0,
            self.listener,
            self.yaw,
        )
    }

    /// `Manager.playRandomMusicIfReady`.
    pub fn play_random_music_if_ready(&mut self) -> Result<(), Error> {
        if self.music_volume == 0.0 {
            return Ok(());
        }
        if self.music_voice.track.is_playing() || self.streaming_voice.track.is_playing() {
            return Ok(());
        }
        if self.ticks_before_music > 0 {
            self.ticks_before_music -= 1;
            return Ok(());
        }

        let source = match self.music.pick_any(self.prng.random()) {
            Some(source) => source.clone(),
            None => return Ok(()),
        };
        // `prng.random().intRangeLessThan(i32, 0, music_interval)` for the
        // non-negative range is `uintLessThan` over the span.
        self.ticks_before_music =
            self.prng.uint_less_than(music_interval as usize) as i32 + music_interval;
        self.music_voice.position = None;
        self.music_voice.gain = self.music_volume;
        start(
            &self.mixer,
            &mut self.audios,
            &mut self.music_voice,
            &source,
            1.0,
            self.listener,
            self.yaw,
        )
    }

    /// `Manager.nextVoice`: the first free voice, else the first non-priority
    /// one. Returns the voice index instead of a pointer.
    fn next_voice(&mut self) -> Option<usize> {
        for offset in 0..voice_count {
            let index = (self.next_voice + offset) % voice_count;
            if !self.voices[index].track.is_playing() {
                return Some(self.claim_voice(index));
            }
        }
        for offset in 0..voice_count {
            let index = (self.next_voice + offset) % voice_count;
            if !self.voices[index].priority {
                return Some(self.claim_voice(index));
            }
        }
        None
    }

    /// `Manager.claimVoice`.
    fn claim_voice(&mut self, index: usize) -> usize {
        self.next_voice = (index + 1) % voice_count;
        index
    }
}

/// `Manager.create`: builds the mixer-backed manager and registers every
/// embedded sound variant in the sounds pool.
fn create<M: sdl3::mixer::Mixer>(seed: u64, mixer: M) -> Result<Manager<M>, Error> {
    let mut prng = DefaultPrng::init(seed);
    let ticks_before_music = prng.uint_less_than(music_interval as usize) as i32;

    let mut voices = Vec::with_capacity(voice_count);
    for _ in 0..voice_count {
        voices.push(Voice::new(mixer.create_track()?));
    }
    // `errdefer` in Zig: already-created tracks are dropped by `Vec` on error.
    let voices: [Voice<M>; voice_count] = match voices.try_into() {
        Ok(voices) => voices,
        Err(_) => unreachable!("exactly voice_count voices were pushed"),
    };
    let streaming_voice = Voice::new(mixer.create_track()?);
    let music_voice = Voice::new(mixer.create_track()?);

    let mut manager = Manager {
        sounds: Pool::default(),
        streaming: Pool {
            strip_digits: false,
            ..Pool::default()
        },
        music: Pool::default(),
        audios: vec![None; embedded_sound_count],
        voices,
        streaming_voice,
        music_voice,
        mixer,
        next_voice: 0,
        listener: Vec3::new(0.0, 0.0, 0.0),
        yaw: 0.0,
        sound_volume: 1.0,
        music_volume: 1.0,
        prng,
        ticks_before_music,
    };

    let mut loaded: usize = 0;
    for group in sound_groups {
        for _ in group.variants {
            manager.sounds.add_keyed(group.key, Source::Embedded(loaded as u32));
            loaded += 1;
        }
    }

    Ok(manager)
}

/// `Manager.targetFor`: which pool a resource path belongs to, plus the name
/// inside that pool.
fn target_for(path: &str) -> Option<(Target, &str)> {
    let (prefix, name) = path.split_once('/')?;
    let target = match prefix {
        "sound" | "newsound" => Target::Sounds,
        "streaming" => Target::Streaming,
        "music" | "newmusic" => Target::Music,
        _ => return None,
    };
    Some((target, name))
}

/// `Manager.listenerSpace`: rotates a world-space delta into the listener's
/// space. (An associated function of `Manager` in Zig; free here because it
/// never touches manager state.)
pub fn listener_space(delta: Vec3, yaw: f32) -> Vec3 {
    let angle = -yaw * (std::f32::consts::PI / 180.0) - std::f32::consts::PI;
    let cos = util::cos(angle) as f64;
    let sin = util::sin(angle) as f64;
    let forward = Vec3::new(-sin, 0.0, -cos);
    let right = Vec3::new(cos, 0.0, -sin);
    Vec3::new(delta.dot(right), delta.y, -delta.dot(forward))
}

/// `Manager.attenuation`: linear falloff over `fade`.
pub fn attenuation(distance: f32, fade: f32) -> f32 {
    if distance <= 0.0 {
        return 1.0;
    }
    if distance >= fade {
        return 0.0;
    }
    1.0 - distance / fade
}

/// `Manager.apply`: pushes a voice's spatial position and attenuated gain to
/// its track.
fn apply_voice<M: sdl3::mixer::Mixer>(
    voice: &mut Voice<M>,
    listener: Vec3,
    yaw: f32,
) -> Result<(), Error> {
    let Some(position) = voice.position else {
        voice.track.set_3d_position(None)?;
        voice.track.set_gain(voice.gain)?;
        return Ok(());
    };

    let local = listener_space(position.sub(listener), yaw);
    let distance = local.length();
    let direction = if distance <= 0.0 {
        sdl3::mixer::Point3d {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        }
    } else {
        sdl3::mixer::Point3d {
            x: (local.x / distance) as f32,
            y: (local.y / distance) as f32,
            z: (local.z / distance) as f32,
        }
    };

    voice.track.set_3d_position(Some(direction))?;
    voice.track.set_gain(attenuation(distance as f32, voice.fade) * voice.gain)?;
    Ok(())
}

/// `Manager.decodedAudio`: the cached decode of an embedded sound, decoded on
/// first use.
fn decoded_audio<M: sdl3::mixer::Mixer>(
    mixer: &M,
    audios: &mut [Option<M::Audio>],
    index: u32,
) -> Result<M::Audio, Error> {
    let index = index as usize;
    if let Some(audio) = &audios[index] {
        return Ok(audio.clone());
    }
    let stream = M::Stream::init_from_const_mem(embedded_bytes[index])?;
    let audio = mixer.load_audio_io(stream, true, true)?;
    audios[index] = Some(audio.clone());
    Ok(audio)
}

/// `Manager.start`: points a voice at a source, applies its 3D state and plays
/// it.
fn start<M: sdl3::mixer::Mixer>(
    mixer: &M,
    audios: &mut [Option<M::Audio>],
    voice: &mut Voice<M>,
    source: &Source,
    pitch: f32,
    listener: Vec3,
    yaw: f32,
) -> Result<(), Error> {
    voice.track.stop(0)?;
    match source {
        Source::Embedded(index) => {
            let audio = decoded_audio(mixer, audios, *index)?;
            voice.track.set_audio(Some(audio))?;
        }
        Source::File(path) => {
            let stream = M::Stream::init_from_file(Path::new(path))?;
            voice.track.set_io_stream(Some(stream), true)?;
        }
    }
    voice.track.set_frequency_ratio(pitch)?;
    apply_voice(voice, listener, yaw)?;
    voice.track.play()?;
    Ok(())
}


#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::*;
    use sdl3::audio::{Format, Spec};
    use sdl3::mixer::{Audio, Mixer, Point3d, Stream, Track};

    const spec: Spec = Spec {
        format: Format::Signed16BitLittleEndian,
        num_channels: 2,
        sample_rate: 44100,
    };

    #[derive(Clone)]
    struct FakeAudio {
        id: usize,
    }

    impl Audio for FakeAudio {}

    struct FakeStream;

    impl Stream for FakeStream {
        fn init_from_const_mem(_data: &'static [u8]) -> Result<FakeStream, Error> {
            Ok(FakeStream)
        }

        fn init_from_file(_path: &Path) -> Result<FakeStream, Error> {
            Ok(FakeStream)
        }
    }

    #[derive(Default)]
    struct FakeTrack {
        playing: Cell<bool>,
        gain: Cell<f32>,
        position: Cell<Option<Point3d>>,
        frequency_ratio: Cell<f32>,
        stopped: Cell<usize>,
        audio: Cell<Option<usize>>,
    }

    impl Track for FakeTrack {
        type Audio = FakeAudio;
        type Stream = FakeStream;

        fn is_playing(&self) -> bool {
            self.playing.get()
        }

        fn play(&self) -> Result<(), Error> {
            self.playing.set(true);
            Ok(())
        }

        fn stop(&self, _fade_out_frames: usize) -> Result<(), Error> {
            self.playing.set(false);
            self.stopped.set(self.stopped.get() + 1);
            Ok(())
        }

        fn set_audio(&self, audio: Option<FakeAudio>) -> Result<(), Error> {
            self.audio.set(audio.map(|audio| audio.id));
            Ok(())
        }

        fn set_io_stream(&self, _io: Option<FakeStream>, _close_io: bool) -> Result<(), Error> {
            Ok(())
        }

        fn set_frequency_ratio(&self, ratio: f32) -> Result<(), Error> {
            self.frequency_ratio.set(ratio);
            Ok(())
        }

        fn set_gain(&self, gain: f32) -> Result<(), Error> {
            self.gain.set(gain);
            Ok(())
        }

        fn set_3d_position(&self, position: Option<Point3d>) -> Result<(), Error> {
            self.position.set(position);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeMixer {
        decoded: RefCell<usize>,
    }

    impl Mixer for FakeMixer {
        type Track = FakeTrack;
        type Audio = FakeAudio;
        type Stream = FakeStream;

        fn init_device() -> Result<FakeMixer, Error> {
            Ok(FakeMixer::default())
        }

        fn init_offline(_spec: Spec) -> Result<FakeMixer, Error> {
            Ok(FakeMixer::default())
        }

        fn create_track(&self) -> Result<FakeTrack, Error> {
            Ok(FakeTrack::default())
        }

        fn load_audio_io(
            &self,
            _stream: FakeStream,
            _predecode: bool,
            _close_when_done: bool,
        ) -> Result<FakeAudio, Error> {
            let mut decoded = self.decoded.borrow_mut();
            *decoded += 1;
            Ok(FakeAudio { id: *decoded })
        }

        fn generate<'a>(&self, buffer: &'a mut [u8]) -> Result<&'a [u8], Error> {
            buffer.fill(0);
            Ok(buffer)
        }
    }

    #[test]
    #[ignore = "needs real SDL3_mixer output and the embedded OGG assets; the asset pipeline is not ported, the shim assets are empty, and the default build has no SDL backend"]
    fn an_embedded_sound_decodes_and_reaches_the_mix() {
        let mut manager: Manager<FakeMixer> = match Manager::init_offline(0, spec) {
            Ok(manager) => manager,
            Err(_) => return,
        };

        let mut buffer = [0u8; 16384];
        let silence = manager.mixer.generate(&mut buffer).unwrap();
        assert!(silence.iter().all(|&byte| byte == 0));

        manager
            .play_sound(assets::sounds::step::grass, Vec3::new(0.0, 0.0, 0.0), 1.0, 1.0)
            .unwrap();

        let mut loudest: i16 = 0;
        for _ in 0..8 {
            let mixed = manager.mixer.generate(&mut buffer).unwrap();
            // Zig reinterprets the mixed bytes as i16 samples.
            for sample in mixed.chunks_exact(2) {
                let sample = i16::from_le_bytes([sample[0], sample[1]]);
                let magnitude = (sample as i32).abs() as i16;
                loudest = loudest.max(magnitude);
            }
        }
        assert!(loudest > 0);
    }

    #[test]
    #[ignore = "needs real SDL3_mixer track durations: it relies on the cave ambient outlasting the notes while the short notes finish, which the fake backend (tracks never end) cannot model"]
    fn a_sound_still_playing_is_left_alone_while_another_voice_is_free() {
        let mut manager: Manager<FakeMixer> = match Manager::init_offline(0, spec) {
            Ok(manager) => manager,
            Err(_) => return,
        };

        let origin = Vec3::new(0.0, 0.0, 0.0);
        manager
            .play_sound(assets::sounds::ambient::cave::cave, origin, 1.0, 1.0)
            .unwrap();
        for _ in 1..voice_count {
            manager
                .play_sound(assets::sounds::note::bd, origin, 1.0, 1.0)
                .unwrap();
        }
        assert_eq!(0, manager.next_voice);

        let mut buffer = [0u8; 16384];
        for _ in 0..8 {
            let _ = manager.mixer.generate(&mut buffer).unwrap();
        }

        manager
            .play_sound(assets::sounds::note::bd, origin, 1.0, 1.0)
            .unwrap();
        assert!(manager.voices[0].track.is_playing());
        assert_eq!(2, manager.next_voice);
    }

    #[test]
    fn with_every_voice_busy_the_quiet_one_gives_way_and_nothing_cuts_a_loud_one() {
        let mut manager: Manager<FakeMixer> = Manager::init_offline(0, spec).unwrap();

        let origin = Vec3::new(0.0, 0.0, 0.0);
        manager
            .play_sound(assets::sounds::ambient::cave::cave, origin, 1.0, 1.0)
            .unwrap();
        for _ in 1..voice_count {
            manager
                .play_sound(assets::sounds::ambient::cave::cave, origin, 2.0, 1.0)
                .unwrap();
        }

        manager
            .play_sound(assets::sounds::note::bd, origin, 2.0, 1.0)
            .unwrap();
        assert_eq!(1, manager.next_voice);

        manager
            .play_sound(assets::sounds::note::bd, origin, 1.0, 1.0)
            .unwrap();
        assert_eq!(1, manager.next_voice);
    }

    #[test]
    fn an_embedded_sound_is_decoded_once_and_the_decode_is_reused() {
        let mut manager: Manager<FakeMixer> = Manager::init_offline(0, spec).unwrap();

        let origin = Vec3::new(0.0, 0.0, 0.0);
        assert_eq!(0, decoded_sounds(&manager));

        manager
            .play_sound(assets::sounds::note::bd, origin, 1.0, 1.0)
            .unwrap();
        assert_eq!(1, decoded_sounds(&manager));

        manager
            .play_sound(assets::sounds::note::bd, origin, 1.0, 1.0)
            .unwrap();
        assert_eq!(1, decoded_sounds(&manager));
    }

    fn decoded_sounds<M: Mixer>(manager: &Manager<M>) -> usize {
        manager.audios.iter().filter(|audio| audio.is_some()).count()
    }

    #[test]
    fn turning_the_listener_swings_a_fixed_source_across_the_stereo_field() {
        let east = Vec3::new(4.0, 0.0, 0.0);

        let facing_north = listener_space(east, 0.0);
        assert!(facing_north.x < -3.9);

        let facing_east = listener_space(east, -90.0);
        assert!(facing_east.z < -3.9);
        assert!(facing_east.x.abs() < 0.01);

        let turned_around = listener_space(east, 180.0);
        assert!(turned_around.x > 3.9);
    }
}
