//! [`NullGl`]: a [`Gl`] implementation that performs no GL calls.
//!
//! Useful for code paths that only need the non-GL side of a screen, and as a
//! base for tests. Output parameters are zeroed so callers never read
//! uninitialized memory; object creation returns 0 and
//! [`get_uniform_location`](Gl::get_uniform_location) returns -1, the same
//! failure values GL uses.

use crate::gl::Gl;
use crate::types::{GLbitfield, GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint};

/// A [`Gl`] that swallows every call.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullGl;

impl Gl for NullGl {
    fn enable(&mut self, _cap: GLenum) {}
    fn disable(&mut self, _cap: GLenum) {}
    fn blend_func(&mut self, _sfactor: GLenum, _dfactor: GLenum) {}
    fn depth_func(&mut self, _func: GLenum) {}
    fn depth_mask(&mut self, _flag: GLboolean) {}
    fn color_mask(&mut self, _red: GLboolean, _green: GLboolean, _blue: GLboolean, _alpha: GLboolean) {}
    fn line_width(&mut self, _width: GLfloat) {}
    fn polygon_offset(&mut self, _factor: GLfloat, _units: GLfloat) {}
    fn scissor(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
    fn viewport(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
    fn clear_color(&mut self, _red: GLfloat, _green: GLfloat, _blue: GLfloat, _alpha: GLfloat) {}
    fn clear(&mut self, _mask: GLbitfield) {}
    fn pixel_store_i(&mut self, _pname: GLenum, _param: GLint) {}

    fn gen_textures(&mut self, textures: &mut [GLuint]) {
        textures.fill(0);
    }
    fn delete_textures(&mut self, _textures: &[GLuint]) {}
    fn bind_texture(&mut self, _target: GLenum, _texture: GLuint) {}
    fn active_texture(&mut self, _texture: GLenum) {}
    fn tex_parameter_i(&mut self, _target: GLenum, _pname: GLenum, _param: GLint) {}
    fn tex_parameter_f(&mut self, _target: GLenum, _pname: GLenum, _param: GLfloat) {}
    fn tex_image_2d(
        &mut self,
        _target: GLenum,
        _level: GLint,
        _internal_format: GLint,
        _width: GLsizei,
        _height: GLsizei,
        _border: GLint,
        _format: GLenum,
        _ty: GLenum,
        _pixels: Option<&[u8]>,
    ) {
    }
    fn tex_sub_image_2d(
        &mut self,
        _target: GLenum,
        _level: GLint,
        _x_offset: GLint,
        _y_offset: GLint,
        _width: GLsizei,
        _height: GLsizei,
        _format: GLenum,
        _ty: GLenum,
        _pixels: &[u8],
    ) {
    }
    fn read_pixels(
        &mut self,
        _x: GLint,
        _y: GLint,
        _width: GLsizei,
        _height: GLsizei,
        _format: GLenum,
        _ty: GLenum,
        pixels: &mut [u8],
    ) {
        pixels.fill(0);
    }

    fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
        buffers.fill(0);
    }
    fn delete_buffers(&mut self, _buffers: &[GLuint]) {}
    fn bind_buffer(&mut self, _target: GLenum, _buffer: GLuint) {}
    fn buffer_data(&mut self, _target: GLenum, _data: &[u8], _usage: GLenum) {}
    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
        arrays.fill(0);
    }
    fn delete_vertex_arrays(&mut self, _arrays: &[GLuint]) {}
    fn bind_vertex_array(&mut self, _array: GLuint) {}
    fn enable_vertex_attrib_array(&mut self, _index: GLuint) {}
    fn vertex_attrib_pointer(
        &mut self,
        _index: GLuint,
        _size: GLint,
        _ty: GLenum,
        _normalized: GLboolean,
        _stride: GLsizei,
        _offset: usize,
    ) {
    }
    fn draw_elements(&mut self, _mode: GLenum, _count: GLsizei, _ty: GLenum, _offset: usize) {}

    fn gen_queries(&mut self, ids: &mut [GLuint]) {
        ids.fill(0);
    }
    fn delete_queries(&mut self, _ids: &[GLuint]) {}
    fn begin_query(&mut self, _target: GLenum, _id: GLuint) {}
    fn end_query(&mut self, _target: GLenum) {}
    fn get_query_object_uiv(&mut self, _id: GLuint, _pname: GLenum, params: &mut GLuint) {
        *params = 0;
    }

    fn create_shader(&mut self, _kind: GLenum) -> GLuint {
        0
    }
    fn shader_source(&mut self, _shader: GLuint, _source: &str) {}
    fn compile_shader(&mut self, _shader: GLuint) {}
    fn get_shader_iv(&mut self, _shader: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 0;
    }
    fn get_shader_info_log(&mut self, _shader: GLuint, log: &mut [u8]) -> GLsizei {
        log.fill(0);
        0
    }
    fn delete_shader(&mut self, _shader: GLuint) {}
    fn create_program(&mut self) -> GLuint {
        0
    }
    fn attach_shader(&mut self, _program: GLuint, _shader: GLuint) {}
    fn link_program(&mut self, _program: GLuint) {}
    fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 0;
    }
    fn get_program_info_log(&mut self, _program: GLuint, log: &mut [u8]) -> GLsizei {
        log.fill(0);
        0
    }
    fn get_uniform_location(&mut self, _program: GLuint, _name: &str) -> GLint {
        -1
    }
    fn use_program(&mut self, _program: GLuint) {}
    fn delete_program(&mut self, _program: GLuint) {}

    fn uniform_1f(&mut self, _location: GLint, _v0: GLfloat) {}
    fn uniform_1i(&mut self, _location: GLint, _v0: GLint) {}
    fn uniform_3f(&mut self, _location: GLint, _v0: GLfloat, _v1: GLfloat, _v2: GLfloat) {}
    fn uniform_4f(
        &mut self,
        _location: GLint,
        _v0: GLfloat,
        _v1: GLfloat,
        _v2: GLfloat,
        _v3: GLfloat,
    ) {
    }
    fn uniform_matrix_4fv(
        &mut self,
        _location: GLint,
        _count: GLsizei,
        _transpose: GLboolean,
        _value: &[GLfloat],
    ) {
    }

    fn get_integerv(&mut self, _pname: GLenum, data: &mut [GLint]) {
        data.fill(0);
    }
    fn get_floatv(&mut self, _pname: GLenum, data: &mut [GLfloat]) {
        data.fill(0.0);
    }
    fn get_string_i(&mut self, _name: GLenum, _index: GLuint) -> Option<String> {
        None
    }
}
