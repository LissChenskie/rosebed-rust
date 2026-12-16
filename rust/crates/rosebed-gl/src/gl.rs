//! The unified [`Gl`] trait: every OpenGL entry point the Zig sources call.
//!
//! The signatures keep the GL semantics but use Rust shapes: object names are
//! [`GLuint`], counts are [`GLsizei`], pointers-plus-lengths become slices, and
//! byte offsets are `usize`. Entry points are named in snake_case after the C
//! function (`glBindTexture` -> [`Gl::bind_texture`]).
//!
//! Implementations are the runtime-loaded [`GlowGl`](crate::GlowGl) and test
//! doubles such as [`NullGl`](crate::NullGl). Nothing in this trait is unsafe:
//! implementations own whatever unsafe the real GL driver needs.

use crate::types::{
    GLbitfield, GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint,
};

/// The OpenGL entry points surveyed from `rosebed-rust/src`.
///
/// Methods take `&mut self` so implementations can keep mutable state (a
/// function-pointer table, a call recorder in tests); the real GL state lives
/// in the driver and is thread-global, not per-object.
pub trait Gl {
    // --- rasterizer state -------------------------------------------------

    /// `glEnable`.
    fn enable(&mut self, cap: GLenum);
    /// `glDisable`.
    fn disable(&mut self, cap: GLenum);
    /// `glBlendFunc`.
    fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum);
    /// `glDepthFunc`.
    fn depth_func(&mut self, func: GLenum);
    /// `glDepthMask`.
    fn depth_mask(&mut self, flag: GLboolean);
    /// `glColorMask`.
    fn color_mask(&mut self, red: GLboolean, green: GLboolean, blue: GLboolean, alpha: GLboolean);
    /// `glLineWidth`.
    fn line_width(&mut self, width: GLfloat);
    /// `glPolygonOffset`.
    fn polygon_offset(&mut self, factor: GLfloat, units: GLfloat);
    /// `glScissor`.
    fn scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei);
    /// `glViewport`.
    fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei);
    /// `glClearColor`.
    fn clear_color(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat);
    /// `glClear`.
    fn clear(&mut self, mask: GLbitfield);
    /// `glPixelStorei`.
    fn pixel_store_i(&mut self, pname: GLenum, param: GLint);

    // --- textures ---------------------------------------------------------

    /// `glGenTextures` for `textures.len()` names.
    fn gen_textures(&mut self, textures: &mut [GLuint]);
    /// `glDeleteTextures`.
    fn delete_textures(&mut self, textures: &[GLuint]);
    /// `glBindTexture`.
    fn bind_texture(&mut self, target: GLenum, texture: GLuint);
    /// `glActiveTexture`.
    fn active_texture(&mut self, texture: GLenum);
    /// `glTexParameteri`.
    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint);
    /// `glTexParameterf`.
    fn tex_parameter_f(&mut self, target: GLenum, pname: GLenum, param: GLfloat);
    /// `glTexImage2D`. `pixels` is `None` for an allocation without data;
    /// when present it must hold `width * height` pixels (the runtime backend
    /// honours `GL_UNPACK_ALIGNMENT` and panics rather than read past it).
    #[allow(clippy::too_many_arguments)]
    fn tex_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        internal_format: GLint,
        width: GLsizei,
        height: GLsizei,
        border: GLint,
        format: GLenum,
        ty: GLenum,
        pixels: Option<&[u8]>,
    );
    /// `glTexSubImage2D`. `pixels` must hold `width * height` pixels; the
    /// runtime backend panics rather than read past the slice.
    #[allow(clippy::too_many_arguments)]
    fn tex_sub_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        x_offset: GLint,
        y_offset: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        ty: GLenum,
        pixels: &[u8],
    );
    /// `glReadPixels`. `pixels` must be large enough for `width * height`
    /// pixels; the runtime backend panics rather than write past the slice.
    #[allow(clippy::too_many_arguments)]
    fn read_pixels(
        &mut self,
        x: GLint,
        y: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        ty: GLenum,
        pixels: &mut [u8],
    );

    // --- buffers and vertex arrays ---------------------------------------

    /// `glGenBuffers` for `buffers.len()` names.
    fn gen_buffers(&mut self, buffers: &mut [GLuint]);
    /// `glDeleteBuffers`.
    fn delete_buffers(&mut self, buffers: &[GLuint]);
    /// `glBindBuffer`.
    fn bind_buffer(&mut self, target: GLenum, buffer: GLuint);
    /// `glBufferData` with the bytes in `data`.
    fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum);
    /// `glGenVertexArrays` for `arrays.len()` names.
    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]);
    /// `glDeleteVertexArrays`.
    fn delete_vertex_arrays(&mut self, arrays: &[GLuint]);
    /// `glBindVertexArray`.
    fn bind_vertex_array(&mut self, array: GLuint);
    /// `glEnableVertexAttribArray`.
    fn enable_vertex_attrib_array(&mut self, index: GLuint);
    /// `glVertexAttribPointer` for floating-point attribute data.
    #[allow(clippy::too_many_arguments)]
    fn vertex_attrib_pointer(
        &mut self,
        index: GLuint,
        size: GLint,
        ty: GLenum,
        normalized: GLboolean,
        stride: GLsizei,
        offset: usize,
    );
    /// `glDrawElements`; `offset` is a byte offset into the element buffer.
    fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize);

    // --- occlusion queries ------------------------------------------------

    /// `glGenQueries` for `ids.len()` names.
    fn gen_queries(&mut self, ids: &mut [GLuint]);
    /// `glDeleteQueries`.
    fn delete_queries(&mut self, ids: &[GLuint]);
    /// `glBeginQuery`.
    fn begin_query(&mut self, target: GLenum, id: GLuint);
    /// `glEndQuery`.
    fn end_query(&mut self, target: GLenum);
    /// `glGetQueryObjectuiv`.
    fn get_query_object_uiv(&mut self, id: GLuint, pname: GLenum, params: &mut GLuint);

    // --- shaders and programs --------------------------------------------

    /// `glCreateShader`. Returns 0 on failure, like a failed GL allocation.
    fn create_shader(&mut self, kind: GLenum) -> GLuint;
    /// `glShaderSource` with a single source string.
    fn shader_source(&mut self, shader: GLuint, source: &str);
    /// `glCompileShader`.
    fn compile_shader(&mut self, shader: GLuint);
    /// `glGetShaderiv`.
    fn get_shader_iv(&mut self, shader: GLuint, pname: GLenum, params: &mut GLint);
    /// `glGetShaderInfoLog`, copied into `log`; returns the copied length.
    fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei;
    /// `glDeleteShader`.
    fn delete_shader(&mut self, shader: GLuint);
    /// `glCreateProgram`. Returns 0 on failure.
    fn create_program(&mut self) -> GLuint;
    /// `glAttachShader`.
    fn attach_shader(&mut self, program: GLuint, shader: GLuint);
    /// `glLinkProgram`.
    fn link_program(&mut self, program: GLuint);
    /// `glGetProgramiv`.
    fn get_program_iv(&mut self, program: GLuint, pname: GLenum, params: &mut GLint);
    /// `glGetProgramInfoLog`, copied into `log`; returns the copied length.
    fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei;
    /// `glGetUniformLocation`. Returns -1 when the name is not an active
    /// uniform, exactly like GL.
    fn get_uniform_location(&mut self, program: GLuint, name: &str) -> GLint;
    /// `glUseProgram`.
    fn use_program(&mut self, program: GLuint);
    /// `glDeleteProgram`.
    fn delete_program(&mut self, program: GLuint);

    // --- uniforms ---------------------------------------------------------

    /// `glUniform1f`.
    fn uniform_1f(&mut self, location: GLint, v0: GLfloat);
    /// `glUniform1i`.
    fn uniform_1i(&mut self, location: GLint, v0: GLint);
    /// `glUniform3f`.
    fn uniform_3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat);
    /// `glUniform4f`.
    fn uniform_4f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat, v3: GLfloat);
    /// `glUniformMatrix4fv` for `count` column-major matrices in `value`.
    fn uniform_matrix_4fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    );

    // --- parameter queries ------------------------------------------------

    /// `glGetIntegerv`.
    fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]);
    /// `glGetFloatv`.
    fn get_floatv(&mut self, pname: GLenum, data: &mut [GLfloat]);
    /// `glGetStringi`. `None` when the index is out of range / the string is
    /// null, mirroring the Zig `orelse continue`.
    fn get_string_i(&mut self, name: GLenum, index: GLuint) -> Option<String>;
}
