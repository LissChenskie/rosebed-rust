//! Filesystem paths, mirroring `sdl3.filesystem`.
//!
//! PORT-STUB: requires the `runtime` feature; no-link builds have no SDL
//! filesystem to query.

#[cfg(feature = "runtime")]
use crate::Result;
#[cfg(feature = "runtime")]
use std::path::PathBuf;

/// The directory the application was run from
/// (`sdl3.filesystem.getBasePath`).
#[cfg(feature = "runtime")]
pub fn get_base_path() -> Result<PathBuf> {
    // SAFETY: plain SDL call; the returned string is SDL-owned.
    let ptr = unsafe { sdl3_sys::filesystem::SDL_GetBasePath() };
    copy_and_free(ptr)
}

/// The per-user writable directory for the app
/// (`sdl3.filesystem.getPrefPath(org, app)`).
#[cfg(feature = "runtime")]
pub fn get_pref_path(org: &str, app: &str) -> Result<PathBuf> {
    let org = crate::cstring(org)?;
    let app = crate::cstring(app)?;
    // SAFETY: both strings are NUL-terminated for the call.
    let ptr = unsafe { sdl3_sys::filesystem::SDL_GetPrefPath(org.as_ptr(), app.as_ptr()) };
    copy_and_free(ptr)
}

/// Copies an SDL-owned path into a `PathBuf` and frees it with `SDL_free`.
#[cfg(feature = "runtime")]
fn copy_and_free(ptr: *const std::ffi::c_char) -> Result<PathBuf> {
    if ptr.is_null() {
        return Err(crate::last_error());
    }
    // SAFETY: non-null NUL-terminated string returned by SDL.
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    // SAFETY: SDL_GetBasePath/SDL_GetPrefPath document SDL_free-able results.
    unsafe { sdl3_sys::stdinc::SDL_free(ptr as *mut std::ffi::c_void) };
    Ok(PathBuf::from(text))
}
