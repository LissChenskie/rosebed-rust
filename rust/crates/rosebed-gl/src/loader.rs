//! Opening the platform OpenGL library and resolving entry points.
//!
//! This is the only module that knows about dynamic libraries. It is internal
//! to the crate: callers go through the safe [`GlowGl::load`](crate::GlowGl)
//! constructor, so no raw pointers or `unsafe` leak out.

use std::ffi::{CString, c_char, c_void};

use crate::constants;
use crate::types::{GLenum, GLint, GLuint};

/// Something that prevented the GL function table from being loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The platform OpenGL library could not be opened.
    Library(String),
    /// A symbol required to resolve GL entry points is missing.
    MissingSymbol(&'static str),
    /// No OpenGL context is current on this thread.
    NoCurrentContext,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Library(message) => write!(f, "could not open the OpenGL library: {message}"),
            LoadError::MissingSymbol(name) => write!(f, "the OpenGL library is missing {name}"),
            LoadError::NoCurrentContext => {
                write!(f, "no OpenGL context is current on this thread")
            }
        }
    }
}

impl std::error::Error for LoadError {}

/// `wglGetProcAddress` / `glXGetProcAddress` shape. The GL library returns an
/// opaque code address; the calling convention only matters to the driver.
type ProcAddressFn = unsafe extern "system" fn(*const c_char) -> *const c_void;

/// One opened GL library plus its `GetProcAddress`-style hook, if it has one.
pub(crate) struct PlatformLoader {
    // Kept alive for as long as the function pointers resolved from it are.
    library: libloading::Library,
    get_proc_address: Option<ProcAddressFn>,
}

/// Some drivers report failure from `wglGetProcAddress` with small sentinel
/// values instead of null.
fn is_invalid_proc_address(address: *const c_void) -> bool {
    address.is_null() || matches!(address as usize, 1 | 2 | 3 | usize::MAX)
}

/// `glGetShaderiv` shape:
/// `void glGetShaderiv(GLuint shader, GLenum pname, GLint *params)`.
type GetShaderIvFn = unsafe extern "system" fn(GLuint, GLenum, *mut GLint);

/// `glGetStringi` shape:
/// `const GLubyte *glGetStringi(GLenum name, GLuint index)`.
type GetStringIFn = unsafe extern "system" fn(GLenum, GLuint) -> *const u8;

/// The driver text behind a `glGetString`-family pointer.
///
/// GL strings are NUL-terminated ASCII/UTF-8 owned by the driver; a null
/// pointer means the query failed (invalid name or index), which callers see
/// as `None`.
fn gl_string(pointer: *const u8) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: a non-null GL string pointer is NUL-terminated and stays valid
    // while the context that returned it is current.
    let text = unsafe { std::ffi::CStr::from_ptr(pointer.cast()) };
    Some(text.to_string_lossy().into_owned())
}

impl PlatformLoader {
    /// Open the platform GL library.
    pub(crate) fn open() -> Result<PlatformLoader, LoadError> {
        platform::open()
    }

    /// Resolve one GL entry point, falling back to the library's own exports.
    pub(crate) fn get_proc_address(&self, name: &str) -> *const c_void {
        let Ok(c_name) = CString::new(name) else {
            return std::ptr::null();
        };

        if let Some(get_proc_address) = self.get_proc_address {
            // SAFETY: the driver's GetProcAddress accepts a NUL-terminated
            // name and returns an opaque code address.
            let address = unsafe { get_proc_address(c_name.as_ptr()) };
            if !is_invalid_proc_address(address) {
                return address;
            }
        }

        // GL 1.1 entry points (and most core functions on Unix) are exported
        // directly by the library, so fall back to a plain symbol lookup.
        // SAFETY: the symbol is looked up by name and only ever cast back to
        // the GL function signature it was exported with.
        unsafe {
            match self
                .library
                .get::<unsafe extern "system" fn()>(c_name.as_bytes_with_nul())
            {
                Ok(symbol) => *symbol as *const c_void,
                Err(_) => std::ptr::null(),
            }
        }
    }

    /// Whether a GL context is current, probed with `glGetString(GL_VERSION)`.
    pub(crate) fn has_current_context(&self) -> bool {
        let address = self.get_proc_address("glGetString");
        if address.is_null() {
            return false;
        }
        // SAFETY: `glGetString` has exactly this signature (`const GLubyte *
        // glGetString(GLenum)`), and we only call it while a context may be
        // current; it returns null when there is none.
        let get_string: unsafe extern "system" fn(GLenum) -> *const u8 =
            unsafe { std::mem::transmute(address) };
        !unsafe { get_string(constants::VERSION) }.is_null()
    }

    /// `glGetShaderiv`: query one shader parameter.
    ///
    /// `None` when the driver does not export shader objects at all, which
    /// callers treat like a zeroed parameter.
    pub(crate) fn get_shader_iv(&self, shader: GLuint, pname: GLenum) -> Option<GLint> {
        let address = self.get_proc_address("glGetShaderiv");
        if address.is_null() {
            return None;
        }
        // SAFETY: the driver exports `glGetShaderiv` with exactly this
        // signature; `get_proc_address` only returns addresses for functions
        // the GL library provides.
        let get_shader_iv: GetShaderIvFn = unsafe { std::mem::transmute(address) };
        let mut value: GLint = 0;
        // SAFETY: a GL context is current (the caller holds a loaded
        // `GlowGl`), `shader` is its object name and `value` is a valid out
        // pointer.
        unsafe { get_shader_iv(shader, pname, &mut value) };
        Some(value)
    }

    /// `glGetStringi`: one indexed string.
    ///
    /// `None` when the entry point is missing (contexts before GL 3.0) or the
    /// driver returns null for the index, mirroring the Zig `orelse`.
    pub(crate) fn get_string_i(&self, name: GLenum, index: GLuint) -> Option<String> {
        let address = self.get_proc_address("glGetStringi");
        if address.is_null() {
            return None;
        }
        // SAFETY: the driver exports `glGetStringi` with exactly this
        // signature; `get_proc_address` only returns addresses for functions
        // the GL library provides.
        let get_string_i: GetStringIFn = unsafe { std::mem::transmute(address) };
        // SAFETY: a GL context is current (the caller holds a loaded
        // `GlowGl`), and the returned pointer is either null or a
        // driver-owned NUL-terminated string.
        gl_string(unsafe { get_string_i(name, index) })
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;

    pub(super) fn open() -> Result<PlatformLoader, LoadError> {
        // SAFETY: opening a system library by a static name is safe; all
        // symbol uses below are checked.
        let library = unsafe { libloading::Library::new("opengl32.dll") }
            .map_err(|error| LoadError::Library(error.to_string()))?;
        // SAFETY: `wglGetProcAddress` is exported by opengl32.dll with this
        // exact signature.
        let get_proc_address = unsafe {
            *library
                .get::<ProcAddressFn>(b"wglGetProcAddress\0")
                .map_err(|_| LoadError::MissingSymbol("wglGetProcAddress"))?
        };
        Ok(PlatformLoader {
            library,
            get_proc_address: Some(get_proc_address),
        })
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    pub(super) fn open() -> Result<PlatformLoader, LoadError> {
        // SAFETY: the OpenGL framework is a system library at a fixed path.
        let library = unsafe {
            libloading::Library::new("/System/Library/Frameworks/OpenGL.framework/OpenGL")
        }
        .map_err(|error| LoadError::Library(error.to_string()))?;
        // macOS resolves every entry point through dlsym on the framework.
        Ok(PlatformLoader {
            library,
            get_proc_address: None,
        })
    }
}

#[cfg(target_os = "android")]
mod platform {
    use super::*;

    pub(super) fn open() -> Result<PlatformLoader, LoadError> {
        // Android has no desktop libGL: the game uses OpenGL ES, whose
        // entry points are exported by the system's libGLESv2. It is already
        // loaded by the SDL activity, so the plain dlsym fallback in
        // `get_proc_address` resolves everything.
        // SAFETY: opening a system library by a static name is safe.
        let library = unsafe { libloading::Library::new("libGLESv2.so") }
            .map_err(|error| LoadError::Library(error.to_string()))?;
        Ok(PlatformLoader {
            library,
            get_proc_address: None,
        })
    }
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod platform {
    use super::*;

    pub(super) fn open() -> Result<PlatformLoader, LoadError> {
        let mut last_error = String::new();
        let mut library = None;
        for name in ["libGL.so.1", "libGL.so", "libOpenGL.so.0"] {
            // SAFETY: opening a system library by a static name is safe.
            match unsafe { libloading::Library::new(name) } {
                Ok(opened) => {
                    library = Some(opened);
                    break;
                }
                Err(error) => last_error = error.to_string(),
            }
        }
        let library = library.ok_or(LoadError::Library(last_error))?;
        // SAFETY: `glXGetProcAddressARB` (or the non-ARB alias) is exported by
        // libGL with this exact signature.
        let get_proc_address = unsafe {
            library
                .get::<ProcAddressFn>(b"glXGetProcAddressARB\0")
                .or_else(|_| library.get::<ProcAddressFn>(b"glXGetProcAddress\0"))
                .map(|symbol| *symbol)
                .ok()
        };
        Ok(PlatformLoader {
            library,
            get_proc_address,
        })
    }
}

#[cfg(not(any(
    target_os = "windows",
    target_os = "macos",
    target_os = "android",
    all(unix, not(any(target_os = "macos", target_os = "android")))
)))]
mod platform {
    use super::*;

    pub(super) fn open() -> Result<PlatformLoader, LoadError> {
        Err(LoadError::Library(format!(
            "no OpenGL loader for this platform ({})",
            std::env::consts::OS
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentinel_proc_addresses_are_treated_as_failures() {
        assert!(is_invalid_proc_address(std::ptr::null()));
        assert!(is_invalid_proc_address(1 as *const c_void));
        assert!(is_invalid_proc_address(2 as *const c_void));
        assert!(is_invalid_proc_address(3 as *const c_void));
        assert!(is_invalid_proc_address(usize::MAX as *const c_void));
        assert!(!is_invalid_proc_address(0x1000 as *const c_void));
    }

    #[test]
    fn error_messages_name_the_problem() {
        assert!(
            LoadError::NoCurrentContext
                .to_string()
                .contains("no OpenGL context")
        );
        assert!(
            LoadError::MissingSymbol("wglGetProcAddress")
                .to_string()
                .contains("wglGetProcAddress")
        );
    }

    #[test]
    fn gl_strings_are_read_as_optional_text() {
        assert_eq!(gl_string(std::ptr::null()), None);

        let name = CString::new("GL_ARB_texture_filter_anisotropic").unwrap();
        assert_eq!(
            gl_string(name.as_ptr().cast()),
            Some("GL_ARB_texture_filter_anisotropic".to_string())
        );
    }
}
