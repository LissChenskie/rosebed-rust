//! OpenGL scalar types.
//!
//! These are plain aliases over Rust primitives, matching the C typedefs the
//! Zig bindings expose (`gl.uint`, `gl.int`, `gl.sizei`, ...). They carry no
//! invariants, so any value of the underlying primitive is a valid GL value.

/// `GLenum`: a GL token / constant (`gl.@"enum"` in the Zig bindings).
pub type GLenum = u32;
/// `GLboolean`: GL's 8-bit boolean (`gl.TRUE` / `gl.FALSE`).
pub type GLboolean = u8;
/// `GLbitfield`: a mask of `GL_*_BUFFER_BIT` style bits.
pub type GLbitfield = u32;
/// `GLbyte`.
pub type GLbyte = i8;
/// `GLubyte`.
pub type GLubyte = u8;
/// `GLshort`.
pub type GLshort = i16;
/// `GLushort`.
pub type GLushort = u16;
/// `GLint`.
pub type GLint = i32;
/// `GLuint`: object names, e.g. textures, buffers, shaders.
pub type GLuint = u32;
/// `GLsizei`.
pub type GLsizei = i32;
/// `GLfloat`.
pub type GLfloat = f32;
/// `GLclampf`.
pub type GLclampf = f32;
/// `GLdouble`.
pub type GLdouble = f64;
/// `GLintptr`: a byte offset into a buffer object.
pub type GLintptr = isize;
/// `GLsizeiptr`: a byte size of buffer object data.
pub type GLsizeiptr = isize;

/// `gl.int`: the Zig bindings' short name for [`GLint`].
pub type Int = GLint;
/// `gl.uint`: the Zig bindings' short name for [`GLuint`].
pub type Uint = GLuint;
/// `gl.sizei`: the Zig bindings' short name for [`GLsizei`].
pub type Sizei = GLsizei;
/// `gl.@"enum"`: the Zig bindings' short name for [`GLenum`].
pub type Enum = GLenum;
/// `gl.Boolean`: the Zig bindings' short name for [`GLboolean`].
pub type Boolean = GLboolean;
/// `gl.float`: the Zig bindings' short name for [`GLfloat`].
pub type Float = GLfloat;
/// `gl.bitfield`: the Zig bindings' short name for [`GLbitfield`].
pub type Bitfield = GLbitfield;
