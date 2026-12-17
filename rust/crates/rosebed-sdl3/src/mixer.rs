//! SDL3_mixer surface, mirroring `sdl3.mixer`.
//!
//! The 3D point math used for spatialization is pure Rust and tested here.
//! The mixer/track/audio handles wrap `sdl3-mixer-sys` and are only compiled
//! with `--features runtime,mixer`: SDL3_mixer is a separate native library
//! that must be present at link time, so it is not part of the default build.
//!
//! PORT-STUB: `Mixer`, `Track` and `Audio` handles are unavailable unless the
//! `mixer` feature (plus `runtime`) is enabled. SDL3_mixer is a separate
//! native library exposed here as an optional dependency, so the handles are
//! runtime-gated by design; only the 3D math above is available to no-link
//! builds and tests.

#[cfg(all(feature = "runtime", feature = "mixer"))]
use crate::Result;

/// A point in 3D space (`MIX_Point3D`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point3d {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Point3d {
    pub const ZERO: Point3d = Point3d { x: 0.0, y: 0.0, z: 0.0 };

    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn distance(self, other: Point3d) -> f32 {
        (self.x - other.x)
            .hypot(self.y - other.y)
            .hypot(self.z - other.z)
    }

    /// Unit vector, or [`Point3d::ZERO`] for a zero-length point. This is what
    /// the audio manager feeds SDL when a source is exactly at the listener.
    pub fn normalized_or_zero(self) -> Point3d {
        let length = self.length();
        if length <= 0.0 {
            Point3d::ZERO
        } else {
            Point3d {
                x: self.x / length,
                y: self.y / length,
                z: self.z / length,
            }
        }
    }

    /// Converts to the SDL_mixer struct (only with the `mixer` feature).
    #[cfg(feature = "mixer")]
    pub fn to_raw(self) -> sdl3_mixer_sys::mixer::MIX_Point3D {
        sdl3_mixer_sys::mixer::MIX_Point3D { x: self.x, y: self.y, z: self.z }
    }
}

/// Initializes SDL3_mixer (`sdl3.mixer.init`).
#[cfg(all(feature = "runtime", feature = "mixer"))]
pub fn init() -> Result<()> {
    // SAFETY: plain SDL_mixer call.
    if unsafe { sdl3_mixer_sys::mixer::MIX_Init() } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// Deinitializes SDL3_mixer (`sdl3.mixer.quit`).
#[cfg(all(feature = "runtime", feature = "mixer"))]
pub fn quit() {
    // SAFETY: plain SDL_mixer call.
    unsafe { sdl3_mixer_sys::mixer::MIX_Quit() }
}

/// A mixer. Destroyed on drop.
#[cfg(all(feature = "runtime", feature = "mixer"))]
pub struct Mixer {
    raw: *mut sdl3_mixer_sys::mixer::MIX_Mixer,
}

#[cfg(all(feature = "runtime", feature = "mixer"))]
impl Mixer {
    /// Opens a mixer on an audio device
    /// (`Mixer.initDevice(Device.default_playback, null)`).
    pub fn init_device(device: crate::audio::DeviceId, spec: Option<crate::audio::Spec>) -> Result<Self> {
        let spec = spec.map(|spec| spec.to_sdl());
        // SAFETY: the optional spec pointer lives for the call.
        let raw = unsafe {
            sdl3_mixer_sys::mixer::MIX_CreateMixerDevice(
                device.raw(),
                spec.as_ref().map_or(std::ptr::null(), |spec| spec as *const _),
            )
        };
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Creates an offline mixer with the given format
    /// (`Mixer.init(spec)`).
    pub fn init(spec: crate::audio::Spec) -> Result<Self> {
        let spec = spec.to_sdl();
        // SAFETY: spec is a valid SDL_AudioSpec for the call.
        let raw = unsafe { sdl3_mixer_sys::mixer::MIX_CreateMixer(&spec) };
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Mixes into `buffer` (`mixer.generate(&buffer)`), returning the filled
    /// prefix.
    pub fn generate<'a>(&mut self, buffer: &'a mut [u8]) -> Result<&'a mut [u8]> {
        let length = i32::try_from(buffer.len()).map_err(|_| crate::Error::Null)?;
        // SAFETY: buffer is valid for `length` bytes and the mixer is live.
        let filled = unsafe {
            sdl3_mixer_sys::mixer::MIX_Generate(self.raw, buffer.as_mut_ptr().cast(), length)
        };
        if filled < 0 {
            Err(crate::last_error())
        } else {
            Ok(&mut buffer[..filled as usize])
        }
    }

    pub fn raw(&self) -> *mut sdl3_mixer_sys::mixer::MIX_Mixer {
        self.raw
    }
}

#[cfg(all(feature = "runtime", feature = "mixer"))]
impl Drop for Mixer {
    fn drop(&mut self) {
        // SAFETY: self.raw came from MIX_CreateMixer* and is destroyed once.
        unsafe { sdl3_mixer_sys::mixer::MIX_DestroyMixer(self.raw) }
    }
}

/// Decoded audio. Destroyed on drop.
#[cfg(all(feature = "runtime", feature = "mixer"))]
pub struct Audio {
    raw: *mut sdl3_mixer_sys::mixer::MIX_Audio,
}

#[cfg(all(feature = "runtime", feature = "mixer"))]
impl Audio {
    /// Decodes audio from an I/O stream (`Audio.initIo(mixer, stream, true, true)`).
    ///
    /// When `close_io` is true SDL takes ownership of the stream.
    pub fn from_io(
        mixer: &Mixer,
        stream: crate::iostream::Stream,
        predecode: bool,
        close_io: bool,
    ) -> Result<Self> {
        let raw_stream = if close_io { stream.into_raw() } else { stream.raw() };
        // SAFETY: mixer and stream are live for the call.
        let raw = unsafe {
            sdl3_mixer_sys::mixer::MIX_LoadAudio_IO(mixer.raw, raw_stream, predecode, close_io)
        };
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    pub fn raw(&self) -> *mut sdl3_mixer_sys::mixer::MIX_Audio {
        self.raw
    }
}

#[cfg(all(feature = "runtime", feature = "mixer"))]
impl Drop for Audio {
    fn drop(&mut self) {
        // SAFETY: self.raw came from MIX_LoadAudio_IO and is destroyed once.
        unsafe { sdl3_mixer_sys::mixer::MIX_DestroyAudio(self.raw) }
    }
}

/// A playback track. Destroyed on drop.
#[cfg(all(feature = "runtime", feature = "mixer"))]
pub struct Track {
    raw: *mut sdl3_mixer_sys::mixer::MIX_Track,
}

#[cfg(all(feature = "runtime", feature = "mixer"))]
impl Track {
    /// Creates a track on the mixer (`Track.init(mixer)`).
    pub fn new(mixer: &Mixer) -> Result<Self> {
        // SAFETY: the mixer is live for the borrow.
        let raw = unsafe { sdl3_mixer_sys::mixer::MIX_CreateTrack(mixer.raw) };
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Sets or clears the 3D position (`track.set3dPosition(point)`).
    pub fn set_3d_position(&mut self, position: Option<Point3d>) -> Result<()> {
        let raw = position.map(Point3d::to_raw);
        // SAFETY: the optional point lives for the call; null disables 3D.
        let ok = unsafe {
            sdl3_mixer_sys::mixer::MIX_SetTrack3DPosition(
                self.raw,
                raw.as_ref().map_or(std::ptr::null(), |point| point as *const _),
            )
        };
        if ok { Ok(()) } else { Err(crate::last_error()) }
    }

    /// Sets the gain (`track.setGain(gain)`).
    pub fn set_gain(&mut self, gain: f32) -> Result<()> {
        // SAFETY: self.raw is a live track.
        if unsafe { sdl3_mixer_sys::mixer::MIX_SetTrackGain(self.raw, gain) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Stops playback, fading over `fade_frames` sample frames
    /// (`track.stop(0)`).
    pub fn stop(&mut self, fade_frames: i64) -> Result<()> {
        // SAFETY: self.raw is a live track.
        if unsafe { sdl3_mixer_sys::mixer::MIX_StopTrack(self.raw, fade_frames) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Sets the audio source (`track.setAudio(audio)`).
    pub fn set_audio(&mut self, audio: &Audio) -> Result<()> {
        // SAFETY: both handles are live for the borrows.
        if unsafe { sdl3_mixer_sys::mixer::MIX_SetTrackAudio(self.raw, audio.raw) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Plays an I/O stream as the source (`track.setIoStream(stream, true)`).
    ///
    /// When `close_io` is true SDL takes ownership of the stream.
    pub fn set_io_stream(
        &mut self,
        stream: crate::iostream::Stream,
        close_io: bool,
    ) -> Result<()> {
        let raw_stream = if close_io { stream.into_raw() } else { stream.raw() };
        // SAFETY: track and stream are live for the call.
        if unsafe { sdl3_mixer_sys::mixer::MIX_SetTrackIOStream(self.raw, raw_stream, close_io) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Changes playback pitch/speed (`track.setFrequencyRatio(ratio)`).
    pub fn set_frequency_ratio(&mut self, ratio: f32) -> Result<()> {
        // SAFETY: self.raw is a live track.
        if unsafe { sdl3_mixer_sys::mixer::MIX_SetTrackFrequencyRatio(self.raw, ratio) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Starts playback (`track.play(null)`); `loops` replays that many extra
    /// times when given.
    pub fn play(&mut self, loops: Option<i32>) -> Result<()> {
        // SDL properties: 0 means "no options". Looping is a property, so the
        // common no-loop path passes 0 and the looping path builds a property
        // set.
        let props = match loops {
            None => sdl3_sys::properties::SDL_PropertiesID(0),
            Some(loops) => {
                // SAFETY: property API on a fresh id.
                unsafe {
                    let props = sdl3_sys::properties::SDL_CreateProperties();
                    if props.0 == 0 {
                        return Err(crate::last_error());
                    }
                    if !sdl3_sys::properties::SDL_SetNumberProperty(
                        props,
                        sdl3_mixer_sys::mixer::MIX_PROP_PLAY_LOOPS_NUMBER,
                        loops as i64,
                    ) {
                        sdl3_sys::properties::SDL_DestroyProperties(props);
                        return Err(crate::last_error());
                    }
                    props
                }
            }
        };
        // SAFETY: self.raw is a live track; props is valid or 0.
        let ok = unsafe { sdl3_mixer_sys::mixer::MIX_PlayTrack(self.raw, props) };
        if props.0 != 0 {
            // SAFETY: props was created above and is no longer needed.
            unsafe { sdl3_sys::properties::SDL_DestroyProperties(props) };
        }
        if ok { Ok(()) } else { Err(crate::last_error()) }
    }

    /// Whether the track is currently playing (`track.isPlaying()`).
    pub fn is_playing(&mut self) -> bool {
        // SAFETY: self.raw is a live track.
        unsafe { sdl3_mixer_sys::mixer::MIX_TrackPlaying(self.raw) }
    }

    pub fn raw(&self) -> *mut sdl3_mixer_sys::mixer::MIX_Track {
        self.raw
    }
}

#[cfg(all(feature = "runtime", feature = "mixer"))]
impl Drop for Track {
    fn drop(&mut self) {
        // SAFETY: self.raw came from MIX_CreateTrack and is destroyed once.
        unsafe { sdl3_mixer_sys::mixer::MIX_DestroyTrack(self.raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_length_and_normalization() {
        let point = Point3d::new(3.0, 4.0, 0.0);
        assert_eq!(point.length(), 5.0);
        let unit = point.normalized_or_zero();
        assert!((unit.length() - 1.0).abs() < 1e-6);
        assert_eq!(Point3d::ZERO.normalized_or_zero(), Point3d::ZERO);
    }

    #[test]
    fn distance_is_symmetric() {
        let a = Point3d::new(1.0, 2.0, 3.0);
        let b = Point3d::new(4.0, 6.0, 3.0);
        assert_eq!(a.distance(b), 5.0);
        assert_eq!(b.distance(a), 5.0);
        assert_eq!(a.distance(a), 0.0);
    }

    #[test]
    #[cfg(feature = "mixer")]
    fn raw_layout_matches_sdl_mixer() {
        let point = Point3d::new(1.0, -2.0, 3.5);
        let raw = point.to_raw();
        assert_eq!((raw.x, raw.y, raw.z), (1.0, -2.0, 3.5));
        assert_eq!(
            std::mem::size_of::<Point3d>(),
            std::mem::size_of::<sdl3_mixer_sys::mixer::MIX_Point3D>()
        );
    }

    #[test]
    #[ignore = "requires SDL3_mixer, an audio device and a linked SDL3"]
    #[cfg(all(feature = "runtime", feature = "mixer"))]
    fn opens_a_mixer_and_mixes_silence() {
        init().unwrap();
        let mut mixer = Mixer::init_device(
            crate::audio::DeviceId::DEFAULT_PLAYBACK,
            Some(crate::audio::Spec::STEREO_44100_S16),
        )
        .unwrap();
        let mut buffer = [0u8; 1024];
        mixer.generate(&mut buffer).unwrap();
        drop(mixer);
        quit();
    }
}
