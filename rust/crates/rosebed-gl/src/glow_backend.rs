//! [`GlowGl`]: the real [`Gl`] implementation, backed by `glow` 0.18.
//!
//! Loading approach: the crate opens the platform OpenGL library at runtime
//! with `libloading` ([`PlatformLoader`]), then hands a resolver closure to
//! `glow::Context::from_loader_function`; `glow` stores one function pointer
//! per GL entry point. No GL symbols are linked at build time.
//!
//! `glow`'s entry points are `unsafe fn`s (they call into the driver), so every
//! call below is wrapped in an `unsafe` block with the same invariant: a GL
//! context is current on this thread. [`GlowGl::load`] checks that with
//! `glGetString(GL_VERSION)` before creating the context, and the caller must
//! keep the context current for as long as the `GlowGl` is used. Callers of
//! this crate never see that `unsafe`: the [`Gl`] trait is a safe interface.

use std::num::NonZeroU32;

use glow::{
    HasContext, NativeBuffer, NativeProgram, NativeQuery, NativeShader, NativeTexture,
    NativeUniformLocation, NativeVertexArray,
};

use crate::constants;
use crate::gl::Gl;
use crate::loader::{LoadError, PlatformLoader};
use crate::types::{GLbitfield, GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint};

/// Calls one `glow` entry point inside the crate's single safety invariant.
macro_rules! gl_call {
    ($self:ident, $method:ident ( $($arg:expr),* $(,)? )) => {
        // SAFETY: `GlowGl` is only constructed by `load`, which requires a
        // current GL context on this thread; see the module documentation.
        unsafe { $self.context.$method($($arg),*) }
    };
}

fn as_texture(id: GLuint) -> Option<NativeTexture> {
    NonZeroU32::new(id).map(NativeTexture)
}

fn as_buffer(id: GLuint) -> Option<NativeBuffer> {
    NonZeroU32::new(id).map(NativeBuffer)
}

fn as_vertex_array(id: GLuint) -> Option<NativeVertexArray> {
    NonZeroU32::new(id).map(NativeVertexArray)
}

fn as_query(id: GLuint) -> Option<NativeQuery> {
    NonZeroU32::new(id).map(NativeQuery)
}

fn as_shader(id: GLuint) -> Option<NativeShader> {
    NonZeroU32::new(id).map(NativeShader)
}

fn as_program(id: GLuint) -> Option<NativeProgram> {
    NonZeroU32::new(id).map(NativeProgram)
}

fn as_uniform_location(location: GLint) -> Option<NativeUniformLocation> {
    if location < 0 {
        None
    } else {
        Some(NativeUniformLocation(location as u32))
    }
}

fn as_i32(value: bool) -> GLint {
    if value { 1 } else { 0 }
}

/// Bytes per client pixel for the format/type pairs the game uses.
fn pixel_size(format: GLenum, ty: GLenum) -> Option<usize> {
    let channels = match format {
        constants::RGB => 3,
        constants::RGBA => 4,
        _ => return None,
    };
    let bytes = match ty {
        constants::UNSIGNED_BYTE => 1,
        constants::UNSIGNED_INT | constants::FLOAT => 4,
        _ => return None,
    };
    Some(channels * bytes)
}

/// The shortest slice the driver can touch for a `width` x `height` pixel
/// transfer, honouring the row `alignment` (`GL_PACK_ALIGNMENT` on reads,
/// `GL_UNPACK_ALIGNMENT` on uploads).
///
/// `None` when the format/type pair is not one this crate can size; the
/// check is then skipped rather than rejecting a valid driver combination.
fn required_pixels(
    width: GLsizei,
    height: GLsizei,
    format: GLenum,
    ty: GLenum,
    alignment: GLint,
) -> Option<usize> {
    if width <= 0 || height <= 0 {
        return Some(0);
    }
    let pixel = pixel_size(format, ty)?;
    let row = width as usize * pixel;
    let alignment = alignment.max(1) as usize;
    let stride = row.div_ceil(alignment) * alignment;
    Some(stride * (height as usize - 1) + row)
}

/// Copy a driver log into the caller's buffer, zero-filling the rest.
fn copy_log(message: &str, log: &mut [u8]) -> GLsizei {
    let bytes = message.as_bytes();
    let len = bytes.len().min(log.len());
    log[..len].copy_from_slice(&bytes[..len]);
    log[len..].fill(0);
    len as GLsizei
}

/// The OpenGL implementation loaded from the platform driver.
pub struct GlowGl {
    context: glow::Context,
    // Keeps the GL library loaded while `context`'s function pointers exist.
    _platform: PlatformLoader,
}

impl std::fmt::Debug for GlowGl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GlowGl")
    }
}

impl GlowGl {
    /// Open the platform GL library and resolve every entry point.
    ///
    /// An OpenGL context must be current on the calling thread, otherwise
    /// [`LoadError::NoCurrentContext`] is returned. The context must stay
    /// current on this thread while the returned value is used.
    pub fn load() -> Result<GlowGl, LoadError> {
        let platform = PlatformLoader::open()?;
        if !platform.has_current_context() {
            return Err(LoadError::NoCurrentContext);
        }
        // SAFETY: a GL context is current (checked above), and the resolver
        // only returns addresses of functions exported by the GL library.
        let context =
            unsafe { glow::Context::from_loader_function(|name| platform.get_proc_address(name)) };
        Ok(GlowGl {
            context,
            _platform: platform,
        })
    }
}

impl Gl for GlowGl {
    fn enable(&mut self, cap: GLenum) {
        gl_call!(self, enable(cap));
    }

    fn disable(&mut self, cap: GLenum) {
        gl_call!(self, disable(cap));
    }

    fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
        gl_call!(self, blend_func(sfactor, dfactor));
    }

    fn depth_func(&mut self, func: GLenum) {
        gl_call!(self, depth_func(func));
    }

    fn depth_mask(&mut self, flag: GLboolean) {
        gl_call!(self, depth_mask(flag != 0));
    }

    fn color_mask(&mut self, red: GLboolean, green: GLboolean, blue: GLboolean, alpha: GLboolean) {
        gl_call!(self, color_mask(red != 0, green != 0, blue != 0, alpha != 0));
    }

    fn line_width(&mut self, width: GLfloat) {
        gl_call!(self, line_width(width));
    }

    fn polygon_offset(&mut self, factor: GLfloat, units: GLfloat) {
        gl_call!(self, polygon_offset(factor, units));
    }

    fn scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
        gl_call!(self, scissor(x, y, width, height));
    }

    fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
        gl_call!(self, viewport(x, y, width, height));
    }

    fn clear_color(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat) {
        gl_call!(self, clear_color(red, green, blue, alpha));
    }

    fn clear(&mut self, mask: GLbitfield) {
        gl_call!(self, clear(mask));
    }

    fn pixel_store_i(&mut self, pname: GLenum, param: GLint) {
        gl_call!(self, pixel_store_i32(pname, param));
    }

    fn gen_textures(&mut self, textures: &mut [GLuint]) {
        for slot in textures {
            *slot = match gl_call!(self, create_texture()) {
                Ok(texture) => texture.0.get(),
                Err(_) => 0,
            };
        }
    }

    fn delete_textures(&mut self, textures: &[GLuint]) {
        for &id in textures {
            if let Some(texture) = as_texture(id) {
                gl_call!(self, delete_texture(texture));
            }
        }
    }

    fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
        gl_call!(self, bind_texture(target, as_texture(texture)));
    }

    fn active_texture(&mut self, texture: GLenum) {
        gl_call!(self, active_texture(texture));
    }

    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint) {
        gl_call!(self, tex_parameter_i32(target, pname, param));
    }

    fn tex_parameter_f(&mut self, target: GLenum, pname: GLenum, param: GLfloat) {
        gl_call!(self, tex_parameter_f32(target, pname, param));
    }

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
    ) {
        if let Some(pixels) = pixels {
            let alignment = gl_call!(self, get_parameter_i32(constants::UNPACK_ALIGNMENT));
            if let Some(required) = required_pixels(width, height, format, ty, alignment) {
                assert!(
                    pixels.len() >= required,
                    "tex_image_2d needs {required} bytes for {width}x{height} but got {}",
                    pixels.len(),
                );
            }
        }
        gl_call!(
            self,
            tex_image_2d(
                target,
                level,
                internal_format,
                width,
                height,
                border,
                format,
                ty,
                glow::PixelUnpackData::Slice(pixels),
            )
        );
    }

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
    ) {
        let alignment = gl_call!(self, get_parameter_i32(constants::UNPACK_ALIGNMENT));
        if let Some(required) = required_pixels(width, height, format, ty, alignment) {
            assert!(
                pixels.len() >= required,
                "tex_sub_image_2d needs {required} bytes for {width}x{height} but got {}",
                pixels.len(),
            );
        }
        gl_call!(
            self,
            tex_sub_image_2d(
                target,
                level,
                x_offset,
                y_offset,
                width,
                height,
                format,
                ty,
                glow::PixelUnpackData::Slice(Some(pixels)),
            )
        );
    }

    fn read_pixels(
        &mut self,
        x: GLint,
        y: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        ty: GLenum,
        pixels: &mut [u8],
    ) {
        let alignment = gl_call!(self, get_parameter_i32(constants::PACK_ALIGNMENT));
        if let Some(required) = required_pixels(width, height, format, ty, alignment) {
            assert!(
                pixels.len() >= required,
                "read_pixels needs {required} bytes for {width}x{height} but got {}",
                pixels.len(),
            );
        }
        gl_call!(
            self,
            read_pixels(
                x,
                y,
                width,
                height,
                format,
                ty,
                glow::PixelPackData::Slice(Some(pixels)),
            )
        );
    }

    fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
        for slot in buffers {
            *slot = match gl_call!(self, create_buffer()) {
                Ok(buffer) => buffer.0.get(),
                Err(_) => 0,
            };
        }
    }

    fn delete_buffers(&mut self, buffers: &[GLuint]) {
        for &id in buffers {
            if let Some(buffer) = as_buffer(id) {
                gl_call!(self, delete_buffer(buffer));
            }
        }
    }

    fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
        gl_call!(self, bind_buffer(target, as_buffer(buffer)));
    }

    fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
        gl_call!(self, buffer_data_u8_slice(target, data, usage));
    }

    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
        for slot in arrays {
            *slot = match gl_call!(self, create_vertex_array()) {
                Ok(array) => array.0.get(),
                Err(_) => 0,
            };
        }
    }

    fn delete_vertex_arrays(&mut self, arrays: &[GLuint]) {
        for &id in arrays {
            if let Some(array) = as_vertex_array(id) {
                gl_call!(self, delete_vertex_array(array));
            }
        }
    }

    fn bind_vertex_array(&mut self, array: GLuint) {
        gl_call!(self, bind_vertex_array(as_vertex_array(array)));
    }

    fn enable_vertex_attrib_array(&mut self, index: GLuint) {
        gl_call!(self, enable_vertex_attrib_array(index));
    }

    fn vertex_attrib_pointer(
        &mut self,
        index: GLuint,
        size: GLint,
        ty: GLenum,
        normalized: GLboolean,
        stride: GLsizei,
        offset: usize,
    ) {
        // GL takes the attribute offset as a pointer-sized integer.
        gl_call!(
            self,
            vertex_attrib_pointer_f32(index, size, ty, normalized != 0, stride, offset as GLint)
        );
    }

    fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
        gl_call!(self, draw_elements(mode, count, ty, offset as GLint));
    }

    fn gen_queries(&mut self, ids: &mut [GLuint]) {
        for slot in ids {
            *slot = match gl_call!(self, create_query()) {
                Ok(query) => query.0.get(),
                Err(_) => 0,
            };
        }
    }

    fn delete_queries(&mut self, ids: &[GLuint]) {
        for &id in ids {
            if let Some(query) = as_query(id) {
                gl_call!(self, delete_query(query));
            }
        }
    }

    fn begin_query(&mut self, target: GLenum, id: GLuint) {
        if let Some(query) = as_query(id) {
            gl_call!(self, begin_query(target, query));
        }
    }

    fn end_query(&mut self, target: GLenum) {
        gl_call!(self, end_query(target));
    }

    fn get_query_object_uiv(&mut self, id: GLuint, pname: GLenum, params: &mut GLuint) {
        if let Some(query) = as_query(id) {
            *params = gl_call!(self, get_query_parameter_u32(query, pname));
        }
    }

    fn create_shader(&mut self, kind: GLenum) -> GLuint {
        gl_call!(self, create_shader(kind))
            .map(|shader| shader.0.get())
            .unwrap_or(0)
    }

    fn shader_source(&mut self, shader: GLuint, source: &str) {
        if let Some(shader) = as_shader(shader) {
            gl_call!(self, shader_source(shader, source));
        }
    }

    fn compile_shader(&mut self, shader: GLuint) {
        if let Some(shader) = as_shader(shader) {
            gl_call!(self, compile_shader(shader));
        }
    }

    fn get_shader_iv(&mut self, shader: GLuint, pname: GLenum, params: &mut GLint) {
        let Some(shader) = as_shader(shader) else {
            *params = 0;
            return;
        };
        *params = match pname {
            constants::COMPILE_STATUS => as_i32(gl_call!(self, get_shader_compile_status(shader))),
            // PORT-STUB: glow 0.18 only exposes compile and completion status
            // for shader objects; any other pname cannot be queried through it.
            _ => 0,
        };
    }

    fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei {
        let Some(shader) = as_shader(shader) else {
            log.fill(0);
            return 0;
        };
        copy_log(&gl_call!(self, get_shader_info_log(shader)), log)
    }

    fn delete_shader(&mut self, shader: GLuint) {
        if let Some(shader) = as_shader(shader) {
            gl_call!(self, delete_shader(shader));
        }
    }

    fn create_program(&mut self) -> GLuint {
        gl_call!(self, create_program())
            .map(|program| program.0.get())
            .unwrap_or(0)
    }

    fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
        if let (Some(program), Some(shader)) = (as_program(program), as_shader(shader)) {
            gl_call!(self, attach_shader(program, shader));
        }
    }

    fn link_program(&mut self, program: GLuint) {
        if let Some(program) = as_program(program) {
            gl_call!(self, link_program(program));
        }
    }

    fn get_program_iv(&mut self, program: GLuint, pname: GLenum, params: &mut GLint) {
        let Some(program) = as_program(program) else {
            *params = 0;
            return;
        };
        *params = gl_call!(self, get_program_parameter_i32(program, pname));
    }

    fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei {
        let Some(program) = as_program(program) else {
            log.fill(0);
            return 0;
        };
        copy_log(&gl_call!(self, get_program_info_log(program)), log)
    }

    fn get_uniform_location(&mut self, program: GLuint, name: &str) -> GLint {
        let Some(program) = as_program(program) else {
            return -1;
        };
        if name.contains('\0') {
            // glow turns the name into a C string; an interior NUL can never
            // name a uniform, so reject it instead of letting it panic.
            return -1;
        }
        match gl_call!(self, get_uniform_location(program, name)) {
            Some(location) => location.0 as GLint,
            None => -1,
        }
    }

    fn use_program(&mut self, program: GLuint) {
        gl_call!(self, use_program(as_program(program)));
    }

    fn delete_program(&mut self, program: GLuint) {
        if let Some(program) = as_program(program) {
            gl_call!(self, delete_program(program));
        }
    }

    fn uniform_1f(&mut self, location: GLint, v0: GLfloat) {
        gl_call!(self, uniform_1_f32(as_uniform_location(location).as_ref(), v0));
    }

    fn uniform_1i(&mut self, location: GLint, v0: GLint) {
        gl_call!(self, uniform_1_i32(as_uniform_location(location).as_ref(), v0));
    }

    fn uniform_3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat) {
        gl_call!(
            self,
            uniform_3_f32(as_uniform_location(location).as_ref(), v0, v1, v2)
        );
    }

    fn uniform_4f(
        &mut self,
        location: GLint,
        v0: GLfloat,
        v1: GLfloat,
        v2: GLfloat,
        v3: GLfloat,
    ) {
        gl_call!(
            self,
            uniform_4_f32(as_uniform_location(location).as_ref(), v0, v1, v2, v3)
        );
    }

    fn uniform_matrix_4fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    ) {
        if count <= 0 || value.is_empty() {
            return;
        }
        debug_assert_eq!(
            value.len(),
            count as usize * 16,
            "uniform_matrix_4fv expects 16 floats per matrix",
        );
        gl_call!(
            self,
            uniform_matrix_4_f32_slice(
                as_uniform_location(location).as_ref(),
                transpose != 0,
                value,
            )
        );
    }

    fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]) {
        if data.is_empty() {
            return;
        }
        gl_call!(self, get_parameter_i32_slice(pname, data));
    }

    fn get_floatv(&mut self, pname: GLenum, data: &mut [GLfloat]) {
        if data.is_empty() {
            return;
        }
        gl_call!(self, get_parameter_f32_slice(pname, data));
    }

    fn get_string_i(&mut self, name: GLenum, index: GLuint) -> Option<String> {
        if name == constants::EXTENSIONS {
            let count = gl_call!(self, get_parameter_i32(constants::NUM_EXTENSIONS));
            if count <= 0 || index >= count as GLuint {
                return None;
            }
        }
        // PORT-STUB: glow 0.18's `get_parameter_indexed_string` panics when
        // the driver returns a null string. GL only does that for an invalid
        // index, and the EXTENSIONS case is range-checked above; for other
        // names the caller must pass a valid index.
        Some(gl_call!(self, get_parameter_indexed_string(name, index)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{COLOR_BUFFER_BIT, DEPTH_BUFFER_BIT};

    #[test]
    fn loading_without_a_current_context_reports_an_error() {
        match GlowGl::load() {
            // The normal outcome in a test process: no GL context is current.
            Err(LoadError::NoCurrentContext) => {}
            // A machine without any GL library at all.
            Err(LoadError::Library(_)) => {}
            Ok(_) => panic!("a GL context should not be current during cargo test"),
            Err(other) => panic!("unexpected load error: {other}"),
        }
    }

    #[test]
    fn converting_ids_keeps_zero_as_none() {
        assert!(as_texture(0).is_none());
        assert!(as_buffer(0).is_none());
        assert!(as_shader(0).is_none());
        assert!(as_program(0).is_none());
        assert!(as_query(0).is_none());
        assert!(as_vertex_array(0).is_none());
        assert!(as_uniform_location(-1).is_none());
        assert!(as_uniform_location(3).is_some());
        assert_eq!(as_texture(7).map(|texture| texture.0.get()), Some(7));
    }

    #[test]
    fn copying_a_log_truncates_to_the_buffer_and_zero_fills() {
        let mut log = [0xAAu8; 8];
        assert_eq!(copy_log("compile failed", &mut log), 8);
        assert_eq!(&log, b"compile ");

        let mut log = [0xAAu8; 16];
        assert_eq!(copy_log("link failed", &mut log), 11);
        assert_eq!(&log[..11], b"link failed");
        assert_eq!(&log[11..], &[0; 5]);
    }

    #[test]
    fn required_pixels_honours_the_row_alignment() {
        // 2x2 RGBA8: rows are 8 bytes, already aligned to 4.
        assert_eq!(
            required_pixels(2, 2, constants::RGBA, constants::UNSIGNED_BYTE, 4),
            Some(16)
        );
        // 3x2 RGB8: each row is 9 bytes, padded to 12 by the default alignment.
        assert_eq!(
            required_pixels(3, 2, constants::RGB, constants::UNSIGNED_BYTE, 4),
            Some(21)
        );
        // With alignment 1 there is no padding.
        assert_eq!(
            required_pixels(3, 2, constants::RGB, constants::UNSIGNED_BYTE, 1),
            Some(18)
        );
        // The last row does not need its trailing padding.
        assert_eq!(
            required_pixels(1, 1, constants::RGB, constants::UNSIGNED_BYTE, 4),
            Some(3)
        );
        // Degenerate sizes need no storage.
        assert_eq!(
            required_pixels(0, 5, constants::RGBA, constants::UNSIGNED_BYTE, 4),
            Some(0)
        );
        // Unknown format/type pairs cannot be sized, so they are not checked.
        assert_eq!(
            required_pixels(2, 2, 0x1234, constants::UNSIGNED_BYTE, 4),
            None
        );
        assert_eq!(pixel_size(constants::RGBA, constants::FLOAT), Some(16));
    }

    /// Needs a real GL context; see the module docs for how the app creates one.
    #[test]
    #[ignore = "needs a current OpenGL context (window + GL context)"]
    fn load_with_a_context_and_clear_the_default_framebuffer() {
        let mut gl = GlowGl::load().expect("a GL context must be current");
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
    }
}
