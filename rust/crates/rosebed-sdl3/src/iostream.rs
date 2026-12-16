//! SDL I/O streams, mirroring `sdl3.io_stream.Stream`.

#[cfg(feature = "runtime")]
use crate::Result;
use std::ffi::CStr;

/// Mode used to open a file stream (Zig: `.read_binary` and friends).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FileMode {
    #[default]
    ReadBinary,
    Read,
    WriteBinary,
    Write,
    AppendBinary,
    Append,
    ReadWriteBinary,
    ReadWrite,
}

impl FileMode {
    /// The mode string SDL expects.
    pub fn as_str(self) -> &'static CStr {
        match self {
            FileMode::ReadBinary => c"rb",
            FileMode::Read => c"r",
            FileMode::WriteBinary => c"wb",
            FileMode::Write => c"w",
            FileMode::AppendBinary => c"ab",
            FileMode::Append => c"a",
            FileMode::ReadWriteBinary => c"r+b",
            FileMode::ReadWrite => c"r+",
        }
    }
}

/// An SDL I/O stream. Closed on drop.
#[cfg(feature = "runtime")]
pub struct Stream {
    raw: *mut sdl3_sys::iostream::SDL_IOStream,
}

#[cfg(feature = "runtime")]
impl Stream {
    /// A read-only stream over static memory
    /// (`Stream.initFromConstMem(bytes)`).
    ///
    /// The slice must live for `'static` because SDL keeps the pointer until
    /// the stream is closed.
    pub fn from_const_mem(data: &'static [u8]) -> Result<Self> {
        // SAFETY: the pointer stays valid for 'static and the length is exact.
        let raw = unsafe {
            sdl3_sys::iostream::SDL_IOFromConstMem(
                data.as_ptr() as *const std::ffi::c_void,
                data.len(),
            )
        };
        Self::from_raw(raw)
    }

    /// A resizable in-memory stream (`Stream.initFromDynamicMem`).
    pub fn from_dynamic_mem() -> Result<Self> {
        // SAFETY: plain SDL call.
        Self::from_raw(unsafe { sdl3_sys::iostream::SDL_IOFromDynamicMem() })
    }

    /// Opens a file (`Stream.initFromFile(path, mode)`).
    pub fn from_file(path: impl AsRef<std::path::Path>, mode: FileMode) -> Result<Self> {
        let path = path.as_ref().to_str().ok_or(crate::Error::InvalidPath)?;
        let path = crate::cstring(path)?;
        // SAFETY: path is NUL-terminated; mode is a static C string.
        let raw = unsafe { sdl3_sys::iostream::SDL_IOFromFile(path.as_ptr(), mode.as_str().as_ptr()) };
        Self::from_raw(raw)
    }

    fn from_raw(raw: *mut sdl3_sys::iostream::SDL_IOStream) -> Result<Self> {
        if raw.is_null() {
            Err(crate::last_error())
        } else {
            Ok(Self { raw })
        }
    }

    /// Current size of the stream in bytes (`stream.getSize()`).
    pub fn size(&self) -> Result<u64> {
        // SAFETY: self.raw is a live stream.
        let size = unsafe { sdl3_sys::iostream::SDL_GetIOSize(self.raw) };
        if size < 0 {
            Err(crate::last_error())
        } else {
            Ok(size as u64)
        }
    }

    /// The memory backing a dynamic-memory stream, if this is one
    /// (Zig: `(try stream.getProperties()).dynamic_memory`).
    pub fn dynamic_memory(&self) -> Option<&[u8]> {
        // SAFETY: self.raw is a live stream; the property query is read-only.
        let props = unsafe { sdl3_sys::iostream::SDL_GetIOProperties(self.raw) };
        if props.0 == 0 {
            return None;
        }
        // SAFETY: property name is a static C string; the default is null.
        let ptr = unsafe {
            sdl3_sys::properties::SDL_GetPointerProperty(
                props,
                sdl3_sys::iostream::SDL_PROP_IOSTREAM_DYNAMIC_MEMORY_POINTER,
                std::ptr::null_mut(),
            )
        };
        if ptr.is_null() {
            return None;
        }
        let len = self.size().ok()? as usize;
        // SAFETY: for a dynamic-memory stream SDL owns `len` bytes at `ptr` for
        // as long as the stream lives, which is at least the `&self` borrow.
        Some(unsafe { std::slice::from_raw_parts(ptr.cast::<u8>(), len) })
    }

    pub fn raw(&self) -> *mut sdl3_sys::iostream::SDL_IOStream {
        self.raw
    }

    /// Releases the stream without closing it (the caller then owns it).
    pub(crate) fn into_raw(self) -> *mut sdl3_sys::iostream::SDL_IOStream {
        let raw = self.raw;
        std::mem::forget(self);
        raw
    }
}

#[cfg(feature = "runtime")]
impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: self.raw came from an SDL_IO* constructor and is closed once.
        unsafe { sdl3_sys::iostream::SDL_CloseIO(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_modes_match_c_stdio() {
        assert_eq!(FileMode::ReadBinary.as_str().to_bytes(), b"rb");
        assert_eq!(FileMode::Write.as_str().to_bytes(), b"w");
        assert_eq!(FileMode::AppendBinary.as_str().to_bytes(), b"ab");
        assert_eq!(FileMode::ReadWriteBinary.as_str().to_bytes(), b"r+b");
        assert_eq!(FileMode::default(), FileMode::ReadBinary);
    }
}
