//! Real SDL3_mixer backend for the mixer traits in [`crate::manager`].
//!
//! Compiled with the `sdl-mixer` feature, which enables `rosebed-sdl3`'s
//! `runtime` and `mixer` modules. Everything here is a thin adapter:
//!
//! * The trait surface takes `&self` (the manager hands out one voice while it
//!   mutates another), while SDL's wrappers need `&mut`, so the mixer and each
//!   track live behind a [`RefCell`].
//! * The traits model Zig's copyable `Audio` handle, while the SDL audio
//!   object is destroyed on drop, so decoded audio is shared through an
//!   [`Rc`].
//!
//! Linking needs native SDL3 and SDL3_mixer; `cargo check --features sdl-mixer`
//! works without either. `MIX_Init`/`MIX_Quit` bracket the mixer through a
//! guard declared after it, so quitting happens after the mixer is destroyed.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use rosebed_sdl3::audio::{AudioFormat, DeviceId, Spec as NativeSpec};
use rosebed_sdl3::iostream::{FileMode, Stream as NativeStream};
use rosebed_sdl3::mixer::{
    self as native, Audio as NativeAudio, Mixer as NativeMixer, Point3d as NativePoint3d,
    Track as NativeTrack,
};

use crate::manager::sdl3::audio::{Format, Spec};
use crate::manager::sdl3::mixer::{Audio, Mixer, Point3d, Stream, Track};
use crate::manager::Error;

impl From<rosebed_sdl3::Error> for Error {
    fn from(error: rosebed_sdl3::Error) -> Error {
        match error {
            rosebed_sdl3::Error::Sdl(message) => Error::Sdl(message),
            other => Error::Sdl(other.to_string()),
        }
    }
}

/// An [`Audio`] handle backed by SDL3_mixer, shared like Zig's copyable
/// `Audio`.
#[derive(Clone)]
pub struct SdlAudio(Rc<NativeAudio>);

impl Audio for SdlAudio {}

/// A [`Mixer`] backed by SDL3_mixer.
pub struct SdlMixer {
    mixer: RefCell<NativeMixer>,
    // Declared after the mixer: fields drop in declaration order, so
    // `MIX_Quit` runs once the mixer (and its tracks) are gone.
    _guard: MixerGuard,
}

/// Calls `MIX_Quit` when the owning [`SdlMixer`] is dropped.
struct MixerGuard;

impl Drop for MixerGuard {
    fn drop(&mut self) {
        native::quit();
    }
}

impl SdlMixer {
    /// Wraps an already-created mixer and the guard owning its `MIX_Quit`.
    fn new(mixer: NativeMixer, guard: MixerGuard) -> SdlMixer {
        SdlMixer {
            mixer: RefCell::new(mixer),
            _guard: guard,
        }
    }
}

impl Mixer for SdlMixer {
    type Track = SdlTrack;
    type Audio = SdlAudio;
    type Stream = NativeStream;

    fn init_device() -> Result<SdlMixer, Error> {
        native::init()?;
        // The guard quits on the error path; on success it moves into the mixer.
        let guard = MixerGuard;
        let mixer = NativeMixer::init_device(DeviceId::DEFAULT_PLAYBACK, None)?;
        Ok(SdlMixer::new(mixer, guard))
    }

    fn init_offline(spec: Spec) -> Result<SdlMixer, Error> {
        native::init()?;
        let guard = MixerGuard;
        let mixer = NativeMixer::init(to_native_spec(spec)?)?;
        Ok(SdlMixer::new(mixer, guard))
    }

    fn create_track(&self) -> Result<SdlTrack, Error> {
        let mixer = self.mixer.borrow();
        let track = NativeTrack::new(&mixer)?;
        Ok(SdlTrack {
            track: RefCell::new(track),
        })
    }

    fn load_audio_io(
        &self,
        stream: NativeStream,
        predecode: bool,
        close_when_done: bool,
    ) -> Result<SdlAudio, Error> {
        let mixer = self.mixer.borrow();
        let audio = NativeAudio::from_io(&mixer, stream, predecode, close_when_done)?;
        Ok(SdlAudio(Rc::new(audio)))
    }

    fn generate<'a>(&self, buffer: &'a mut [u8]) -> Result<&'a [u8], Error> {
        let mut mixer = self.mixer.borrow_mut();
        let mixed = mixer.generate(buffer)?;
        Ok(mixed)
    }
}

/// A [`Track`] backed by SDL3_mixer.
pub struct SdlTrack {
    track: RefCell<NativeTrack>,
}

impl Track for SdlTrack {
    type Audio = SdlAudio;
    type Stream = NativeStream;

    fn is_playing(&self) -> bool {
        self.track.borrow_mut().is_playing()
    }

    fn play(&self) -> Result<(), Error> {
        self.track.borrow_mut().play(None)?;
        Ok(())
    }

    fn stop(&self, fade_out_frames: usize) -> Result<(), Error> {
        let frames = i64::try_from(fade_out_frames).unwrap_or(i64::MAX);
        self.track.borrow_mut().stop(frames)?;
        Ok(())
    }

    fn set_audio(&self, audio: Option<SdlAudio>) -> Result<(), Error> {
        match audio {
            Some(audio) => self.track.borrow_mut().set_audio(&audio.0)?,
            None => {
                // The safe wrapper cannot clear a track's input; stopping the
                // track is the closest behaviour it exposes.
                self.track.borrow_mut().stop(0)?;
            }
        }
        Ok(())
    }

    fn set_io_stream(&self, io: Option<NativeStream>, close_io: bool) -> Result<(), Error> {
        match io {
            Some(io) => self.track.borrow_mut().set_io_stream(io, close_io)?,
            None => {
                // See `set_audio`: a null stream would clear the input, but the
                // safe wrapper has no null-stream call.
                self.track.borrow_mut().stop(0)?;
            }
        }
        Ok(())
    }

    fn set_frequency_ratio(&self, ratio: f32) -> Result<(), Error> {
        self.track.borrow_mut().set_frequency_ratio(ratio)?;
        Ok(())
    }

    fn set_gain(&self, gain: f32) -> Result<(), Error> {
        self.track.borrow_mut().set_gain(gain)?;
        Ok(())
    }

    fn set_3d_position(&self, position: Option<Point3d>) -> Result<(), Error> {
        let position = position.map(|point| NativePoint3d {
            x: point.x,
            y: point.y,
            z: point.z,
        });
        self.track.borrow_mut().set_3d_position(position)?;
        Ok(())
    }
}

impl Stream for NativeStream {
    fn init_from_const_mem(data: &'static [u8]) -> Result<NativeStream, Error> {
        Ok(NativeStream::from_const_mem(data)?)
    }

    fn init_from_file(path: &Path) -> Result<NativeStream, Error> {
        Ok(NativeStream::from_file(path, FileMode::ReadBinary)?)
    }
}

/// Converts the shim's audio spec into the SDL one.
fn to_native_spec(spec: Spec) -> Result<NativeSpec, Error> {
    let format = match spec.format {
        Format::Signed16BitLittleEndian => AudioFormat::S16LittleEndian,
    };
    let num_channels = u8::try_from(spec.num_channels).map_err(|_| {
        Error::Sdl(format!(
            "{} channels do not fit in SDL's u8 channel count",
            spec.num_channels
        ))
    })?;
    let sample_rate = i32::try_from(spec.sample_rate).map_err(|_| {
        Error::Sdl(format!(
            "sample rate {} does not fit in SDL's i32 rate",
            spec.sample_rate
        ))
    })?;
    Ok(NativeSpec {
        format,
        num_channels,
        sample_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stereo_s16_spec_converts_to_sdl() {
        let spec = to_native_spec(Spec {
            format: Format::Signed16BitLittleEndian,
            num_channels: 2,
            sample_rate: 44_100,
        })
        .unwrap();
        assert_eq!(spec, NativeSpec::STEREO_44100_S16);
    }

    #[test]
    fn a_channel_count_that_does_not_fit_is_an_error() {
        let spec = Spec {
            format: Format::Signed16BitLittleEndian,
            num_channels: 256,
            sample_rate: 44_100,
        };
        assert!(matches!(to_native_spec(spec), Err(Error::Sdl(_))));
    }

    #[test]
    #[ignore = "requires native SDL3_mixer and a linked SDL3"]
    fn an_offline_mixer_creates_a_track_and_renders_silence() {
        let mixer = SdlMixer::init_offline(Spec {
            format: Format::Signed16BitLittleEndian,
            num_channels: 2,
            sample_rate: 44_100,
        })
        .unwrap();
        let track = mixer.create_track().unwrap();
        assert!(!track.is_playing());

        let mut buffer = [0u8; 4096];
        let mixed = mixer.generate(&mut buffer).unwrap();
        assert!(mixed.iter().all(|&byte| byte == 0));
    }
}
