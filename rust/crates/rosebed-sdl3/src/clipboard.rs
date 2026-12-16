//! Clipboard access, mirroring `sdl3.clipboard`.
//!
//! PORT-STUB: requires the `runtime` feature; no-link builds have no SDL
//! clipboard to talk to.

#[cfg(feature = "runtime")]
use crate::Result;

/// Reads the clipboard text (`sdl3.clipboard.getText`).
///
/// The SDL-owned buffer is freed internally (the Zig code calls `sdl3.free`).
#[cfg(feature = "runtime")]
pub fn get_text() -> Result<String> {
    // SAFETY: plain SDL call; the returned buffer is SDL-owned.
    let ptr = unsafe { sdl3_sys::clipboard::SDL_GetClipboardText() };
    if ptr.is_null() {
        return Err(crate::last_error());
    }
    // SAFETY: non-null NUL-terminated string returned by SDL.
    let text = unsafe { std::ffi::CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    // SAFETY: SDL_GetClipboardText documents the result as SDL_free-able.
    unsafe { sdl3_sys::stdinc::SDL_free(ptr.cast()) };
    Ok(text)
}

/// Writes the clipboard text (`sdl3.clipboard.setText`).
#[cfg(feature = "runtime")]
pub fn set_text(text: &str) -> Result<()> {
    let text = crate::cstring(text)?;
    // SAFETY: text is NUL-terminated for the call.
    if unsafe { sdl3_sys::clipboard::SDL_SetClipboardText(text.as_ptr()) } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}
