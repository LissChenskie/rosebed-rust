//! Platform helpers, mirroring `sdl3.openURL` and the Android storage path.
//!
//! PORT-STUB: requires the `runtime` feature; no-link builds have no SDL
//! platform layer to call.

#[cfg(feature = "runtime")]
use crate::Result;

/// Opens a URL with the system handler (`sdl3.openURL`).
#[cfg(feature = "runtime")]
pub fn open_url(url: &str) -> Result<()> {
    let url = crate::cstring(url)?;
    // SAFETY: url is NUL-terminated for the call.
    if unsafe { sdl3_sys::misc::SDL_OpenURL(url.as_ptr()) } {
        Ok(())
    } else {
        Err(crate::last_error())
    }
}

/// The Android internal storage path
/// (`SDL_GetAndroidInternalStoragePath`, Zig `error.NoInternalStorage` when
/// null). Returns `None` on every other platform.
#[cfg(all(feature = "runtime", target_os = "android"))]
pub fn android_internal_storage_path() -> Result<Option<&'static std::ffi::CStr>> {
    // SAFETY: plain SDL call; the returned string is static.
    let ptr = unsafe { sdl3_sys::system::SDL_GetAndroidInternalStoragePath() };
    if ptr.is_null() {
        Err(crate::Error::NoInternalStorage)
    } else {
        // SAFETY: SDL returns a static NUL-terminated string.
        Ok(Some(unsafe { std::ffi::CStr::from_ptr(ptr) }))
    }
}

/// Non-Android platforms have no internal storage path.
#[cfg(all(feature = "runtime", not(target_os = "android")))]
pub fn android_internal_storage_path() -> Result<Option<&'static std::ffi::CStr>> {
    Ok(None)
}

/// Whether this build targets Android (`builtin.os` in the Zig code).
pub fn is_android() -> bool {
    cfg!(target_os = "android")
}

#[cfg(test)]
mod tests {
    #[test]
    fn android_detection_matches_target() {
        assert_eq!(super::is_android(), std::env::consts::OS == "android");
    }
}
