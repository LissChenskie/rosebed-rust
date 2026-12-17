//! Exercises `rosebed-overlays` from outside the crate: the draw entry points
//! are called with the real `rosebed-gl`/`rosebed-render-gl`/`rosebed-atlas`
//! types and a recording [`Gl`], with no shim trait in sight.

use rosebed_atlas::atlas::{Atlas, TileSet};
use rosebed_gl::constants::{BLEND, DEPTH_TEST, FALSE, ONE_MINUS_SRC_ALPHA, SRC_ALPHA, TRUE};
use rosebed_gl::{GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint, Gl, NullGl};
use rosebed_overlays::{overlay, portal_overlay, pumpkin_blur, underwater};
use rosebed_render_gl::shader::Shader;

/// Records the state changes the overlay path makes and delegates the rest of
/// the GL surface to [`NullGl`].
#[derive(Default)]
struct Recorder {
    null: NullGl,
    enabled: Vec<GLenum>,
    disabled: Vec<GLenum>,
    depth_masks: Vec<GLboolean>,
    blend_funcs: Vec<(GLenum, GLenum)>,
    active_textures: Vec<GLenum>,
    texture_binds: Vec<GLuint>,
    draws: usize,
    deleted_vaos: usize,
}

impl Recorder {
    fn reset(&mut self) {
        *self = Recorder::default();
    }
}

impl Gl for Recorder {
    fn enable(&mut self, cap: GLenum) {
        self.enabled.push(cap);
    }

    fn disable(&mut self, cap: GLenum) {
        self.disabled.push(cap);
    }

    fn depth_mask(&mut self, flag: GLboolean) {
        self.depth_masks.push(flag);
    }

    fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
        self.blend_funcs.push((sfactor, dfactor));
    }

    fn active_texture(&mut self, texture: GLenum) {
        self.active_textures.push(texture);
    }

    fn bind_texture(&mut self, _target: GLenum, texture: GLuint) {
        self.texture_binds.push(texture);
    }

    fn draw_elements(&mut self, _mode: GLenum, _count: GLsizei, _ty: GLenum, _offset: usize) {
        self.draws += 1;
    }

    fn delete_vertex_arrays(&mut self, _arrays: &[GLuint]) {
        self.deleted_vaos += 1;
    }

    // --- enough shader support to build a real `Shader` -------------------

    fn create_shader(&mut self, _kind: GLenum) -> GLuint {
        1
    }

    fn get_shader_iv(&mut self, _shader: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }

    fn create_program(&mut self) -> GLuint {
        100
    }

    fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }

    fn get_uniform_location(&mut self, _program: GLuint, _name: &str) -> GLint {
        0
    }

    // --- the rest of the trait: swallowed by the no-op implementation -----

    fn depth_func(&mut self, func: GLenum) {
        self.null.depth_func(func);
    }

    fn color_mask(&mut self, red: GLboolean, green: GLboolean, blue: GLboolean, alpha: GLboolean) {
        self.null.color_mask(red, green, blue, alpha);
    }

    fn line_width(&mut self, width: GLfloat) {
        self.null.line_width(width);
    }

    fn polygon_offset(&mut self, factor: GLfloat, units: GLfloat) {
        self.null.polygon_offset(factor, units);
    }

    fn scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
        self.null.scissor(x, y, width, height);
    }

    fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
        self.null.viewport(x, y, width, height);
    }

    fn clear_color(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat) {
        self.null.clear_color(red, green, blue, alpha);
    }

    fn clear(&mut self, mask: rosebed_gl::GLbitfield) {
        self.null.clear(mask);
    }

    fn pixel_store_i(&mut self, pname: GLenum, param: GLint) {
        self.null.pixel_store_i(pname, param);
    }

    fn gen_textures(&mut self, textures: &mut [GLuint]) {
        self.null.gen_textures(textures);
    }

    fn delete_textures(&mut self, textures: &[GLuint]) {
        self.null.delete_textures(textures);
    }

    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint) {
        self.null.tex_parameter_i(target, pname, param);
    }

    fn tex_parameter_f(&mut self, target: GLenum, pname: GLenum, param: GLfloat) {
        self.null.tex_parameter_f(target, pname, param);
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
        self.null.tex_image_2d(
            target,
            level,
            internal_format,
            width,
            height,
            border,
            format,
            ty,
            pixels,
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
        self.null.tex_sub_image_2d(
            target, level, x_offset, y_offset, width, height, format, ty, pixels,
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
        self.null
            .read_pixels(x, y, width, height, format, ty, pixels);
    }

    fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
        self.null.gen_buffers(buffers);
    }

    fn delete_buffers(&mut self, buffers: &[GLuint]) {
        self.null.delete_buffers(buffers);
    }

    fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
        self.null.bind_buffer(target, buffer);
    }

    fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
        self.null.buffer_data(target, data, usage);
    }

    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
        self.null.gen_vertex_arrays(arrays);
    }

    fn bind_vertex_array(&mut self, array: GLuint) {
        self.null.bind_vertex_array(array);
    }

    fn enable_vertex_attrib_array(&mut self, index: GLuint) {
        self.null.enable_vertex_attrib_array(index);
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
        self.null
            .vertex_attrib_pointer(index, size, ty, normalized, stride, offset);
    }

    fn gen_queries(&mut self, ids: &mut [GLuint]) {
        self.null.gen_queries(ids);
    }

    fn delete_queries(&mut self, ids: &[GLuint]) {
        self.null.delete_queries(ids);
    }

    fn begin_query(&mut self, target: GLenum, id: GLuint) {
        self.null.begin_query(target, id);
    }

    fn end_query(&mut self, target: GLenum) {
        self.null.end_query(target);
    }

    fn get_query_object_uiv(&mut self, id: GLuint, pname: GLenum, params: &mut GLuint) {
        self.null.get_query_object_uiv(id, pname, params);
    }

    fn shader_source(&mut self, shader: GLuint, source: &str) {
        self.null.shader_source(shader, source);
    }

    fn compile_shader(&mut self, shader: GLuint) {
        self.null.compile_shader(shader);
    }

    fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei {
        self.null.get_shader_info_log(shader, log)
    }

    fn delete_shader(&mut self, shader: GLuint) {
        self.null.delete_shader(shader);
    }

    fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
        self.null.attach_shader(program, shader);
    }

    fn link_program(&mut self, program: GLuint) {
        self.null.link_program(program);
    }

    fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei {
        self.null.get_program_info_log(program, log)
    }

    fn use_program(&mut self, program: GLuint) {
        self.null.use_program(program);
    }

    fn delete_program(&mut self, program: GLuint) {
        self.null.delete_program(program);
    }

    fn uniform_1f(&mut self, location: GLint, v0: GLfloat) {
        self.null.uniform_1f(location, v0);
    }

    fn uniform_1i(&mut self, location: GLint, v0: GLint) {
        self.null.uniform_1i(location, v0);
    }

    fn uniform_3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat) {
        self.null.uniform_3f(location, v0, v1, v2);
    }

    fn uniform_4f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat, v3: GLfloat) {
        self.null.uniform_4f(location, v0, v1, v2, v3);
    }

    fn uniform_matrix_4fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    ) {
        self.null
            .uniform_matrix_4fv(location, count, transpose, value);
    }

    fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]) {
        self.null.get_integerv(pname, data);
    }

    fn get_floatv(&mut self, pname: GLenum, data: &mut [GLfloat]) {
        self.null.get_floatv(pname, data);
    }

    fn get_string_i(&mut self, name: GLenum, index: GLuint) -> Option<String> {
        self.null.get_string_i(name, index)
    }
}

fn atlas() -> Atlas {
    Atlas {
        texture: 7,
        free_tiles: TileSet::EMPTY,
        mip_levels: 0,
    }
}

const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

#[test]
fn draw_quad_runs_on_the_real_gl_and_render_types() {
    let mut gl = Recorder::default();
    let shader = Shader::init(&mut gl, "vertex source", "fragment source").expect("shader");
    let atlas = atlas();

    overlay::draw_quad(&mut gl, &shader, &atlas, UV, [255, 255, 255, 255], false);

    assert_eq!(vec![BLEND, DEPTH_TEST], gl.enabled);
    assert!(gl.disabled.contains(&DEPTH_TEST));
    assert_eq!(vec![FALSE, TRUE], gl.depth_masks);
    assert_eq!(vec![(SRC_ALPHA, ONE_MINUS_SRC_ALPHA)], gl.blend_funcs);
    assert_eq!(vec![rosebed_gl::constants::TEXTURE0], gl.active_textures);
    assert_eq!(vec![atlas.texture], gl.texture_binds);
    assert_eq!(1, gl.draws);
    assert_eq!(1, gl.deleted_vaos);
}

#[test]
fn every_overlay_entry_point_is_callable_from_outside() {
    let mut gl = Recorder::default();
    let shader = Shader::init(&mut gl, "vertex source", "fragment source").expect("shader");
    let atlas = atlas();

    pumpkin_blur::draw(&mut gl, &shader, &atlas);
    portal_overlay::draw(&mut gl, &shader, &atlas, 0.5);
    underwater::draw(&mut gl, &shader, &atlas, 0.0, 0.0, 1.0);

    assert_eq!(3, gl.draws);
    // Pumpkin and portal restore the depth mask; underwater writes depth.
    assert_eq!(vec![FALSE, TRUE, FALSE, TRUE], gl.depth_masks);
    assert_eq!(3, gl.texture_binds.len());
    assert_eq!(3, gl.deleted_vaos);

    gl.reset();
    overlay::draw_quad(&mut gl, &shader, &atlas, UV, [255; 4], true);
    assert!(gl.depth_masks.is_empty());
    assert_eq!(1, gl.draws);
}
