//! Window, display and OpenGL context, mirroring `sdl3.video` and
//! `sdl3.video.gl`.
//!
//! Pure parts ([`WindowOptions`], [`gl::Attr`], [`gl::Profile`],
//! [`DisplayMode::refresh_rate`]) are always available; the SDL-backed types
//! need the `runtime` feature.

#[cfg(feature = "runtime")]
use crate::Result;
use sdl3_sys::pixels::SDL_PixelFormat;
use sdl3_sys::video::{SDL_DisplayID, SDL_WindowFlags};

/// Options passed to [`Window::new`], mirroring the Zig anonymous struct
/// `{ .open_gl, .resizable, .fill_document, .fullscreen }`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WindowOptions {
    pub open_gl: bool,
    pub resizable: bool,
    pub fill_document: bool,
    pub fullscreen: bool,
}

impl WindowOptions {
    pub fn to_flags(self) -> SDL_WindowFlags {
        let mut flags = SDL_WindowFlags(0);
        if self.open_gl {
            flags = SDL_WindowFlags(flags.0 | SDL_WindowFlags::OPENGL.0);
        }
        if self.resizable {
            flags = SDL_WindowFlags(flags.0 | SDL_WindowFlags::RESIZABLE.0);
        }
        if self.fill_document {
            flags = SDL_WindowFlags(flags.0 | SDL_WindowFlags::FILL_DOCUMENT.0);
        }
        if self.fullscreen {
            flags = SDL_WindowFlags(flags.0 | SDL_WindowFlags::FULLSCREEN.0);
        }
        flags
    }

    pub fn from_flags(flags: SDL_WindowFlags) -> Self {
        let has = |flag: SDL_WindowFlags| flags.0 & flag.0 != 0;
        Self {
            open_gl: has(SDL_WindowFlags::OPENGL),
            resizable: has(SDL_WindowFlags::RESIZABLE),
            fill_document: has(SDL_WindowFlags::FILL_DOCUMENT),
            fullscreen: has(SDL_WindowFlags::FULLSCREEN),
        }
    }
}

/// A display's current mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisplayMode {
    pub format: SDL_PixelFormat,
    pub width: i32,
    pub height: i32,
    /// Refresh rate in Hz, or `None` when SDL reports it as unspecified (0).
    pub refresh_rate: Option<f32>,
}

impl DisplayMode {
    /// SDL reports "unspecified" as 0.0; the Zig code passes the optional
    /// value straight into the framerate limit logic.
    pub fn refresh_rate(raw: f32) -> Option<f32> {
        if raw > 0.0 { Some(raw) } else { None }
    }

    #[cfg(feature = "runtime")]
    fn from_raw(raw: &sdl3_sys::video::SDL_DisplayMode) -> Self {
        DisplayMode {
            format: raw.format,
            width: raw.w,
            height: raw.h,
            refresh_rate: Self::refresh_rate(raw.refresh_rate),
        }
    }
}

/// An SDL window. Destroyed on drop.
#[cfg(feature = "runtime")]
pub struct Window {
    raw: *mut sdl3_sys::video::SDL_Window,
}

#[cfg(feature = "runtime")]
impl Window {
    /// Creates a window (`sdl3.video.Window.init`). The OpenGL flag must be
    /// set before creating a GL context.
    pub fn new(title: &str, width: u32, height: u32, options: WindowOptions) -> Result<Self> {
        let title = crate::cstring(title)?;
        // SAFETY: title is NUL-terminated for the call and the size is clamped.
        let raw = unsafe {
            sdl3_sys::video::SDL_CreateWindow(
                title.as_ptr(),
                width.min(i32::MAX as u32) as i32,
                height.min(i32::MAX as u32) as i32,
                options.to_flags(),
            )
        };
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Sets the window icon from a surface (`window.setIcon(icon)`).
    pub fn set_icon(&mut self, icon: &crate::surface::Surface) -> Result<()> {
        // SAFETY: both handles are live for the borrow.
        if unsafe { sdl3_sys::video::SDL_SetWindowIcon(self.raw, icon.raw()) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Enters or leaves fullscreen (`window.setFullscreen`).
    pub fn set_fullscreen(&mut self, fullscreen: bool) -> Result<()> {
        // SAFETY: self.raw is a live window handle.
        if unsafe { sdl3_sys::video::SDL_SetWindowFullscreen(self.raw, fullscreen) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Drawable size in pixels (`window.getSizeInPixels`).
    pub fn size_in_pixels(&self) -> Result<(u32, u32)> {
        let mut width = 0i32;
        let mut height = 0i32;
        // SAFETY: out pointers are valid; self.raw is live.
        if unsafe { sdl3_sys::video::SDL_GetWindowSizeInPixels(self.raw, &mut width, &mut height) } {
            Ok((width.max(0) as u32, height.max(0) as u32))
        } else {
            Err(crate::last_error())
        }
    }

    /// The display the window is on (`window.getDisplayForWindow`).
    pub fn display_for_window(&self) -> Result<Display> {
        // SAFETY: self.raw is a live window handle.
        let id = unsafe { sdl3_sys::video::SDL_GetDisplayForWindow(self.raw) };
        if id.0 == 0 {
            Err(crate::last_error())
        } else {
            Ok(Display(id))
        }
    }

    pub fn raw(&self) -> *mut sdl3_sys::video::SDL_Window {
        self.raw
    }
}

#[cfg(feature = "runtime")]
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: self.raw came from SDL_CreateWindow and is destroyed once.
        unsafe { sdl3_sys::video::SDL_DestroyWindow(self.raw) }
    }
}

/// A display handle (`window.getDisplayForWindow()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Display(pub SDL_DisplayID);

impl Display {
    /// The display's current mode (`display.getCurrentMode()`).
    #[cfg(feature = "runtime")]
    pub fn current_mode(&self) -> Result<DisplayMode> {
        // SAFETY: plain SDL query; the returned pointer is owned by SDL and
        // only read while it is valid.
        let mode = unsafe { sdl3_sys::video::SDL_GetCurrentDisplayMode(self.0) };
        if mode.is_null() {
            Err(crate::last_error())
        } else {
            // SAFETY: non-null pointer as checked above.
            Ok(DisplayMode::from_raw(unsafe { &*mode }))
        }
    }
}

/// OpenGL context creation, mirroring `sdl3.video.gl`.
pub mod gl {
    #[cfg(feature = "runtime")]
    use crate::Result;

    /// An OpenGL attribute (`sdl3.video.gl.setAttribute`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Attr {
        DepthSize,
        ContextMajorVersion,
        ContextMinorVersion,
        ContextProfileMask,
        DoubleBuffer,
        RedSize,
        GreenSize,
        BlueSize,
        AlphaSize,
        StencilSize,
        MultisampleCount,
    }

    impl Attr {
        pub fn to_sdl(self) -> sdl3_sys::video::SDL_GLAttr {
            use sdl3_sys::video::SDL_GLAttr;
            match self {
                Attr::DepthSize => SDL_GLAttr::DEPTH_SIZE,
                Attr::ContextMajorVersion => SDL_GLAttr::CONTEXT_MAJOR_VERSION,
                Attr::ContextMinorVersion => SDL_GLAttr::CONTEXT_MINOR_VERSION,
                Attr::ContextProfileMask => SDL_GLAttr::CONTEXT_PROFILE_MASK,
                Attr::DoubleBuffer => SDL_GLAttr::DOUBLEBUFFER,
                Attr::RedSize => SDL_GLAttr::RED_SIZE,
                Attr::GreenSize => SDL_GLAttr::GREEN_SIZE,
                Attr::BlueSize => SDL_GLAttr::BLUE_SIZE,
                Attr::AlphaSize => SDL_GLAttr::ALPHA_SIZE,
                Attr::StencilSize => SDL_GLAttr::STENCIL_SIZE,
                Attr::MultisampleCount => SDL_GLAttr::MULTISAMPLEBUFFERS,
            }
        }
    }

    /// OpenGL context profile (`sdl3.video.gl.Profile`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Profile {
        Core,
        Compatibility,
        Es,
    }

    impl Profile {
        /// The value stored in `SDL_GL_CONTEXT_PROFILE_MASK`.
        pub fn value(self) -> i32 {
            match self {
                Profile::Core => sdl3_sys::video::SDL_GL_CONTEXT_PROFILE_CORE.0,
                Profile::Compatibility => {
                    sdl3_sys::video::SDL_GL_CONTEXT_PROFILE_COMPATIBILITY.0
                }
                Profile::Es => sdl3_sys::video::SDL_GL_CONTEXT_PROFILE_ES.0,
            }
        }
    }

    /// Sets an OpenGL attribute (`gl.setAttribute`).
    #[cfg(feature = "runtime")]
    pub fn set_attribute(attr: Attr, value: i32) -> Result<()> {
        // SAFETY: plain SDL call.
        if unsafe { sdl3_sys::video::SDL_GL_SetAttribute(attr.to_sdl(), value) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// An OpenGL context. Destroyed on drop.
    #[cfg(feature = "runtime")]
    pub struct Context {
        raw: sdl3_sys::video::SDL_GLContext,
    }

    #[cfg(feature = "runtime")]
    impl Context {
        /// Creates and makes current a GL context for the window
        /// (`sdl3.video.gl.Context.init(window)`).
        pub fn init(window: &super::Window) -> Result<Self> {
            // SAFETY: the window has the OpenGL flag and is live for the borrow.
            let raw = unsafe { sdl3_sys::video::SDL_GL_CreateContext(window.raw()) };
            if raw.is_null() {
                Err(crate::last_error())
            } else {
                Ok(Self { raw })
            }
        }

        pub fn raw(&self) -> sdl3_sys::video::SDL_GLContext {
            self.raw
        }
    }

    #[cfg(feature = "runtime")]
    impl Drop for Context {
        fn drop(&mut self) {
            // SAFETY: self.raw came from SDL_GL_CreateContext and is destroyed once.
            unsafe { sdl3_sys::video::SDL_GL_DestroyContext(self.raw) };
        }
    }

    /// Presents the back buffer (`gl.swapWindow(window)`).
    #[cfg(feature = "runtime")]
    pub fn swap_window(window: &super::Window) -> Result<()> {
        // SAFETY: window is live for the borrow.
        if unsafe { sdl3_sys::video::SDL_GL_SwapWindow(window.raw()) } {
            Ok(())
        } else {
            Err(crate::last_error())
        }
    }

    /// Loads an OpenGL function by name (`SDL_GL_GetProcAddress`).
    #[cfg(feature = "runtime")]
    pub fn get_proc_address(name: &std::ffi::CStr) -> Option<*mut std::ffi::c_void> {
        // SAFETY: name is NUL-terminated; the returned pointer is only used as
        // an opaque address.
        let proc = unsafe { sdl3_sys::video::SDL_GL_GetProcAddress(name.as_ptr()) }?;
        Some(proc as usize as *mut std::ffi::c_void)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_options_roundtrip() {
        let options = WindowOptions {
            open_gl: true,
            resizable: true,
            fill_document: false,
            fullscreen: true,
        };
        assert_eq!(WindowOptions::from_flags(options.to_flags()), options);
        assert_eq!(WindowOptions::default().to_flags().0, 0);
    }

    #[test]
    fn window_flags_match_sdl_bits() {
        let flags = WindowOptions {
            open_gl: true,
            resizable: false,
            fill_document: true,
            fullscreen: false,
        }
        .to_flags();
        assert_eq!(flags.0, SDL_WindowFlags::OPENGL.0 | SDL_WindowFlags::FILL_DOCUMENT.0);
    }

    #[test]
    fn gl_profile_values_match_sdl() {
        assert_eq!(gl::Profile::Core.value(), 0x0001);
        assert_eq!(gl::Profile::Compatibility.value(), 0x0002);
        assert_eq!(gl::Profile::Es.value(), 0x0004);
    }

    #[test]
    fn gl_attributes_map_to_sdl() {
        use sdl3_sys::video::SDL_GLAttr;
        assert_eq!(gl::Attr::DepthSize.to_sdl(), SDL_GLAttr::DEPTH_SIZE);
        assert_eq!(
            gl::Attr::ContextMajorVersion.to_sdl(),
            SDL_GLAttr::CONTEXT_MAJOR_VERSION
        );
        assert_eq!(
            gl::Attr::ContextProfileMask.to_sdl(),
            SDL_GLAttr::CONTEXT_PROFILE_MASK
        );
    }

    #[test]
    fn refresh_rate_zero_is_unspecified() {
        assert_eq!(DisplayMode::refresh_rate(0.0), None);
        assert_eq!(DisplayMode::refresh_rate(59.94), Some(59.94));
    }

    #[test]
    #[ignore = "requires a display and a linked SDL3 (run with --no-default-features --features runtime)"]
    #[cfg(feature = "runtime")]
    fn opens_a_window_and_gl_context() {
        use crate::init::{InitFlags, init, quit};

        let flags = InitFlags { video: true, ..Default::default() };
        init(flags).unwrap();
        gl::set_attribute(gl::Attr::ContextMajorVersion, 3).unwrap();
        gl::set_attribute(gl::Attr::ContextMinorVersion, 3).unwrap();
        gl::set_attribute(gl::Attr::ContextProfileMask, gl::Profile::Core.value()).unwrap();
        let window = Window::new(
            "rosebed-sdl3 test",
            64,
            64,
            WindowOptions { open_gl: true, ..Default::default() },
        )
        .unwrap();
        let context = gl::Context::init(&window).unwrap();
        gl::swap_window(&window).unwrap();
        assert!(gl::get_proc_address(c"glGetError").is_some());
        drop(context);
        drop(window);
        quit(flags);
    }
}
