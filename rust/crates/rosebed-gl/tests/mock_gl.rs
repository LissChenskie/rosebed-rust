//! Uses `rosebed-gl` the way a ported crate would: implement [`Gl`] with a
//! mock, pass it as `&mut dyn Gl`, and check the calls that reach the driver.

use rosebed_gl::constants::{
    ARRAY_BUFFER, COMPILE_STATUS, FALSE, FLOAT, STATIC_DRAW, TRIANGLES, UNSIGNED_INT,
    VERTEX_SHADER,
};
use rosebed_gl::{GLenum, GLint, GLsizei, GLuint, Gl, NullGl};

#[derive(Debug, PartialEq)]
enum Call {
    Enable(GLenum),
    Disable(GLenum),
    GenBuffers(usize),
    BindBuffer(GLenum, GLuint),
    BufferData(GLenum, usize, GLenum),
    DrawElements(GLenum, GLsizei, GLenum, usize),
    ShaderSource(GLuint, String),
    Uniform1i(GLint, GLint),
    UseProgram(GLuint),
}

#[derive(Default)]
struct MockGl {
    next_object: GLuint,
    calls: Vec<Call>,
}

impl MockGl {
    fn new() -> MockGl {
        MockGl::default()
    }

    fn next(&mut self) -> GLuint {
        self.next_object += 1;
        self.next_object
    }
}

impl Gl for MockGl {
    fn enable(&mut self, cap: GLenum) {
        self.calls.push(Call::Enable(cap));
    }
    fn disable(&mut self, cap: GLenum) {
        self.calls.push(Call::Disable(cap));
    }
    fn blend_func(&mut self, _sfactor: GLenum, _dfactor: GLenum) {}
    fn depth_func(&mut self, _func: GLenum) {}
    fn depth_mask(&mut self, _flag: rosebed_gl::GLboolean) {}
    fn color_mask(
        &mut self,
        _red: rosebed_gl::GLboolean,
        _green: rosebed_gl::GLboolean,
        _blue: rosebed_gl::GLboolean,
        _alpha: rosebed_gl::GLboolean,
    ) {
    }
    fn line_width(&mut self, _width: f32) {}
    fn polygon_offset(&mut self, _factor: f32, _units: f32) {}
    fn scissor(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
    fn viewport(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
    fn clear_color(&mut self, _red: f32, _green: f32, _blue: f32, _alpha: f32) {}
    fn clear(&mut self, _mask: rosebed_gl::GLbitfield) {}
    fn pixel_store_i(&mut self, _pname: GLenum, _param: GLint) {}

    fn gen_textures(&mut self, textures: &mut [GLuint]) {
        for slot in textures {
            *slot = self.next();
        }
    }
    fn delete_textures(&mut self, _textures: &[GLuint]) {}
    fn bind_texture(&mut self, _target: GLenum, _texture: GLuint) {}
    fn active_texture(&mut self, _texture: GLenum) {}
    fn tex_parameter_i(&mut self, _target: GLenum, _pname: GLenum, _param: GLint) {}
    fn tex_parameter_f(&mut self, _target: GLenum, _pname: GLenum, _param: f32) {}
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
        _pixels: &mut [u8],
    ) {
    }

    fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
        self.calls.push(Call::GenBuffers(buffers.len()));
        for slot in buffers {
            *slot = self.next();
        }
    }
    fn delete_buffers(&mut self, _buffers: &[GLuint]) {}
    fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
        self.calls.push(Call::BindBuffer(target, buffer));
    }
    fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
        self.calls.push(Call::BufferData(target, data.len(), usage));
    }
    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
        for slot in arrays {
            *slot = self.next();
        }
    }
    fn delete_vertex_arrays(&mut self, _arrays: &[GLuint]) {}
    fn bind_vertex_array(&mut self, _array: GLuint) {}
    fn enable_vertex_attrib_array(&mut self, _index: GLuint) {}
    fn vertex_attrib_pointer(
        &mut self,
        _index: GLuint,
        _size: GLint,
        _ty: GLenum,
        _normalized: rosebed_gl::GLboolean,
        _stride: GLsizei,
        _offset: usize,
    ) {
    }
    fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
        self.calls.push(Call::DrawElements(mode, count, ty, offset));
    }

    fn gen_queries(&mut self, ids: &mut [GLuint]) {
        for slot in ids {
            *slot = self.next();
        }
    }
    fn delete_queries(&mut self, _ids: &[GLuint]) {}
    fn begin_query(&mut self, _target: GLenum, _id: GLuint) {}
    fn end_query(&mut self, _target: GLenum) {}
    fn get_query_object_uiv(&mut self, _id: GLuint, _pname: GLenum, params: &mut GLuint) {
        *params = 1;
    }

    fn create_shader(&mut self, _kind: GLenum) -> GLuint {
        self.next()
    }
    fn shader_source(&mut self, shader: GLuint, source: &str) {
        self.calls.push(Call::ShaderSource(shader, source.to_string()));
    }
    fn compile_shader(&mut self, _shader: GLuint) {}
    fn get_shader_iv(&mut self, _shader: GLuint, pname: GLenum, params: &mut GLint) {
        assert_eq!(pname, COMPILE_STATUS);
        *params = 1;
    }
    fn get_shader_info_log(&mut self, _shader: GLuint, log: &mut [u8]) -> GLsizei {
        log.fill(0);
        0
    }
    fn delete_shader(&mut self, _shader: GLuint) {}
    fn create_program(&mut self) -> GLuint {
        self.next()
    }
    fn attach_shader(&mut self, _program: GLuint, _shader: GLuint) {}
    fn link_program(&mut self, _program: GLuint) {}
    fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }
    fn get_program_info_log(&mut self, _program: GLuint, log: &mut [u8]) -> GLsizei {
        log.fill(0);
        0
    }
    fn get_uniform_location(&mut self, _program: GLuint, _name: &str) -> GLint {
        0
    }
    fn use_program(&mut self, program: GLuint) {
        self.calls.push(Call::UseProgram(program));
    }
    fn delete_program(&mut self, _program: GLuint) {}

    fn uniform_1f(&mut self, _location: GLint, _v0: f32) {}
    fn uniform_1i(&mut self, location: GLint, v0: GLint) {
        self.calls.push(Call::Uniform1i(location, v0));
    }
    fn uniform_3f(&mut self, _location: GLint, _v0: f32, _v1: f32, _v2: f32) {}
    fn uniform_4f(&mut self, _location: GLint, _v0: f32, _v1: f32, _v2: f32, _v3: f32) {}
    fn uniform_matrix_4fv(
        &mut self,
        _location: GLint,
        _count: GLsizei,
        _transpose: rosebed_gl::GLboolean,
        _value: &[f32],
    ) {
    }

    fn get_integerv(&mut self, _pname: GLenum, data: &mut [GLint]) {
        data.fill(0);
    }
    fn get_floatv(&mut self, _pname: GLenum, data: &mut [f32]) {
        data.fill(0.0);
    }
    fn get_string_i(&mut self, _name: GLenum, _index: GLuint) -> Option<String> {
        None
    }
}

/// A ported function that only knows the trait, not the backend.
fn upload_and_draw(gl: &mut dyn Gl) -> GLuint {
    let mut vao = [0];
    let mut vbo = [0];
    gl.gen_vertex_arrays(&mut vao);
    gl.bind_vertex_array(vao[0]);
    gl.gen_buffers(&mut vbo);
    gl.bind_buffer(ARRAY_BUFFER, vbo[0]);
    gl.buffer_data(ARRAY_BUFFER, &[0u8; 32], STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer(0, 3, FLOAT, FALSE, 20, 0);
    gl.draw_elements(TRIANGLES, 3, UNSIGNED_INT, 0);
    gl.bind_vertex_array(0);
    vao[0]
}

fn compile_vertex_shader(gl: &mut dyn Gl, source: &str) -> GLuint {
    let shader = gl.create_shader(VERTEX_SHADER);
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    let mut status = 0;
    gl.get_shader_iv(shader, COMPILE_STATUS, &mut status);
    assert_eq!(status, 1, "the mock always compiles");
    shader
}

#[test]
fn a_mock_backend_receives_the_calls_in_order() {
    let mut gl = MockGl::new();

    let vao = upload_and_draw(&mut gl);

    assert_eq!(vao, 1);
    assert_eq!(
        gl.calls,
        vec![
            Call::GenBuffers(1),
            Call::BindBuffer(ARRAY_BUFFER, 2),
            Call::BufferData(ARRAY_BUFFER, 32, STATIC_DRAW),
            Call::DrawElements(TRIANGLES, 3, UNSIGNED_INT, 0),
        ]
    );
}

#[test]
fn shader_calls_go_through_the_same_trait() {
    let mut gl = MockGl::new();

    let shader = compile_vertex_shader(&mut gl, "void main() {}");

    assert_eq!(shader, 1);
    assert_eq!(
        gl.calls,
        vec![Call::ShaderSource(1, "void main() {}".to_string())]
    );
}

#[test]
fn the_null_backend_is_a_safe_default() {
    let mut gl: Box<dyn Gl> = Box::new(NullGl);

    let mut texture = [7u32];
    gl.gen_textures(&mut texture);
    assert_eq!(texture, [0]);

    let mut status = 1;
    gl.get_shader_iv(0, COMPILE_STATUS, &mut status);
    assert_eq!(status, 0);

    assert_eq!(gl.create_shader(VERTEX_SHADER), 0);
    assert_eq!(gl.create_program(), 0);
    assert_eq!(gl.get_uniform_location(0, "u_atlas"), -1);
    assert_eq!(gl.get_string_i(rosebed_gl::constants::EXTENSIONS, 0), None);

    let mut log = [0xAAu8; 4];
    assert_eq!(gl.get_shader_info_log(0, &mut log), 0);
    assert_eq!(log, [0; 4]);
}

#[test]
fn a_gl_implementation_can_be_used_as_a_trait_object() {
    fn takes_trait_object(gl: &mut dyn Gl) -> GLuint {
        gl.create_shader(VERTEX_SHADER)
    }

    let mut null = NullGl;
    assert_eq!(takes_trait_object(&mut null), 0);

    let mut mock = MockGl::new();
    assert_eq!(takes_trait_object(&mut mock), 1);
}
