//! Errors, mirroring the error names the Zig code switches on
//! (`error.SdlError`, `error.NoInternalStorage`, `error.GlInitFailed`).

use std::fmt;

/// Result alias used by every fallible operation in the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Anything that can go wrong in the SDL layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// SDL reported an error; the string is `SDL_GetError()`.
    Sdl(String),
    /// `SDL_GetAndroidInternalStoragePath()` returned null
    /// (`error.NoInternalStorage` in the Zig code).
    NoInternalStorage,
    /// The OpenGL proc table could not be filled in
    /// (`error.GlInitFailed` in the Zig code).
    GlInitFailed,
    /// A string handed to SDL contained an interior NUL byte.
    NulByte,
    /// A path could not be represented as UTF-8 for SDL.
    InvalidPath,
    /// SDL returned a null pointer where a value was expected.
    Null,
    /// The bytes SDL returned were not valid UTF-8.
    Utf8,
}

impl Error {
    /// Builds [`Error::Sdl`] from a static message. Used in no-link builds
    /// where `SDL_GetError()` is unavailable.
    pub fn sdl(message: impl Into<String>) -> Self {
        Error::Sdl(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Sdl(message) => write!(f, "SDL error: {message}"),
            Error::NoInternalStorage => f.write_str("no Android internal storage path"),
            Error::GlInitFailed => f.write_str("OpenGL proc table could not be initialized"),
            Error::NulByte => f.write_str("string contains an interior NUL byte"),
            Error::InvalidPath => f.write_str("path is not valid UTF-8"),
            Error::Null => f.write_str("SDL returned a null pointer"),
            Error::Utf8 => f.write_str("SDL returned invalid UTF-8"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::ffi::NulError> for Error {
    fn from(_: std::ffi::NulError) -> Self {
        Error::NulByte
    }
}

impl From<std::str::Utf8Error> for Error {
    fn from(_: std::str::Utf8Error) -> Self {
        Error::Utf8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_names_each_variant() {
        assert_eq!(Error::Sdl("boom".into()).to_string(), "SDL error: boom");
        assert_eq!(Error::NoInternalStorage.to_string(), "no Android internal storage path");
        assert_eq!(
            Error::GlInitFailed.to_string(),
            "OpenGL proc table could not be initialized"
        );
        assert_eq!(Error::NulByte.to_string(), "string contains an interior NUL byte");
    }

    #[test]
    fn nul_error_converts() {
        let err: Error = std::ffi::CString::new(b"a\0b".as_slice()).unwrap_err().into();
        assert_eq!(err, Error::NulByte);
    }
}
