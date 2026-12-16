//! Audio formats, specs and device ids, mirroring `sdl3.audio`.

use sdl3_sys::audio::{SDL_AudioDeviceID, SDL_AudioFormat, SDL_AudioSpec};

/// Sample format of an audio stream (`SDL_AudioFormat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioFormat {
    U8,
    S8,
    S16LittleEndian,
    S16BigEndian,
    S32LittleEndian,
    S32BigEndian,
    F32LittleEndian,
    F32BigEndian,
}

impl AudioFormat {
    pub fn to_sdl(self) -> SDL_AudioFormat {
        match self {
            AudioFormat::U8 => SDL_AudioFormat::U8,
            AudioFormat::S8 => SDL_AudioFormat::S8,
            AudioFormat::S16LittleEndian => SDL_AudioFormat::S16LE,
            AudioFormat::S16BigEndian => SDL_AudioFormat::S16BE,
            AudioFormat::S32LittleEndian => SDL_AudioFormat::S32LE,
            AudioFormat::S32BigEndian => SDL_AudioFormat::S32BE,
            AudioFormat::F32LittleEndian => SDL_AudioFormat::F32LE,
            AudioFormat::F32BigEndian => SDL_AudioFormat::F32BE,
        }
    }

    pub fn from_sdl(raw: SDL_AudioFormat) -> Option<Self> {
        Some(match raw {
            f if f == SDL_AudioFormat::U8 => AudioFormat::U8,
            f if f == SDL_AudioFormat::S8 => AudioFormat::S8,
            f if f == SDL_AudioFormat::S16LE => AudioFormat::S16LittleEndian,
            f if f == SDL_AudioFormat::S16BE => AudioFormat::S16BigEndian,
            f if f == SDL_AudioFormat::S32LE => AudioFormat::S32LittleEndian,
            f if f == SDL_AudioFormat::S32BE => AudioFormat::S32BigEndian,
            f if f == SDL_AudioFormat::F32LE => AudioFormat::F32LittleEndian,
            f if f == SDL_AudioFormat::F32BE => AudioFormat::F32BigEndian,
            _ => return None,
        })
    }

    /// Bytes per sample.
    pub fn bytes_per_sample(self) -> usize {
        (sdl3_sys::audio::SDL_AUDIO_BITSIZE(self.to_sdl()) / 8) as usize
    }
}

/// A playback/recording format (Zig: `sdl3.audio.Spec`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Spec {
    pub format: AudioFormat,
    pub num_channels: u8,
    pub sample_rate: i32,
}

impl Spec {
    /// The stereo 44.1 kHz signed-16-bit spec the Zig audio tests use.
    pub const STEREO_44100_S16: Spec = Spec {
        format: AudioFormat::S16LittleEndian,
        num_channels: 2,
        sample_rate: 44_100,
    };

    pub fn to_sdl(self) -> SDL_AudioSpec {
        SDL_AudioSpec {
            format: self.format.to_sdl(),
            channels: self.num_channels as i32,
            freq: self.sample_rate,
        }
    }

    pub fn from_sdl(raw: SDL_AudioSpec) -> Option<Self> {
        Some(Spec {
            format: AudioFormat::from_sdl(raw.format)?,
            num_channels: u8::try_from(raw.channels).ok()?,
            sample_rate: raw.freq,
        })
    }

    /// Bytes in one sample frame (all channels of one sample).
    pub fn frame_size(self) -> usize {
        self.format.bytes_per_sample() * self.num_channels as usize
    }
}

/// An audio device id (`sdl3.audio.Device`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeviceId(pub SDL_AudioDeviceID);

impl DeviceId {
    /// The system default playback device
    /// (`sdl3.audio.Device.default_playback`).
    pub const DEFAULT_PLAYBACK: DeviceId = DeviceId(SDL_AudioDeviceID::DEFAULT_PLAYBACK);
    /// The system default recording device.
    pub const DEFAULT_RECORDING: DeviceId = DeviceId(SDL_AudioDeviceID::DEFAULT_RECORDING);

    pub fn raw(self) -> SDL_AudioDeviceID {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_roundtrips() {
        let spec = Spec::STEREO_44100_S16;
        assert_eq!(Spec::from_sdl(spec.to_sdl()), Some(spec));
        assert_eq!(spec.frame_size(), 4);
    }

    #[test]
    fn formats_roundtrip() {
        for format in [
            AudioFormat::U8,
            AudioFormat::S16LittleEndian,
            AudioFormat::F32LittleEndian,
        ] {
            assert_eq!(AudioFormat::from_sdl(format.to_sdl()), Some(format));
        }
        assert_eq!(AudioFormat::S16LittleEndian.bytes_per_sample(), 2);
        assert_eq!(AudioFormat::U8.bytes_per_sample(), 1);
    }

    #[test]
    fn default_playback_is_sdl_default() {
        assert_eq!(
            DeviceId::DEFAULT_PLAYBACK.raw(),
            SDL_AudioDeviceID::DEFAULT_PLAYBACK
        );
        assert_ne!(DeviceId::DEFAULT_PLAYBACK, DeviceId::DEFAULT_RECORDING);
    }
}
