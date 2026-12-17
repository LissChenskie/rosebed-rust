//! Port of `src/render/anaglyph.zig`.
//!
//! Anaglyph stereo: the red/cyan tint for colors and pixels, the small
//! per-eye projection and view shifts, and the GL color masks each pass
//! writes through.

use rosebed_core::math::Mat4;
use rosebed_gl::Gl;
use rosebed_gl::constants::{FALSE, TRUE};

/// `?u1` in the original: `None` is the plain pass, `Some(0)`/`Some(1)` one
/// eye. Only 0 and 1 are meaningful, as the original stores a `u1`.
pub type Pass = Option<u8>;

const PROJECTION_SHIFT: f32 = 0.07;
const VIEW_SHIFT: f32 = 0.1;

fn eye_sign(eye: u8) -> f32 {
    if eye == 0 { -1.0 } else { 1.0 }
}

pub fn tint(enabled: bool, rgb: [u8; 3]) -> [u8; 3] {
    if !enabled {
        return rgb;
    }
    let r = u32::from(rgb[0]);
    let g = u32::from(rgb[1]);
    let b = u32::from(rgb[2]);
    [
        ((r * 30 + g * 59 + b * 11) / 100) as u8,
        ((r * 30 + g * 70) / 100) as u8,
        ((r * 30 + b * 70) / 100) as u8,
    ]
}

pub fn color(enabled: bool, rgb: [f32; 3]) -> [f32; 3] {
    if !enabled {
        return rgb;
    }
    [
        (rgb[0] * 30.0 + rgb[1] * 59.0 + rgb[2] * 11.0) / 100.0,
        (rgb[0] * 30.0 + rgb[1] * 70.0) / 100.0,
        (rgb[0] * 30.0 + rgb[2] * 70.0) / 100.0,
    ]
}

pub fn pixels(enabled: bool, rgba: &mut [u8]) {
    if !enabled {
        return;
    }
    let mut offset: usize = 0;
    while offset + 4 <= rgba.len() {
        let tinted = tint(true, [rgba[offset], rgba[offset + 1], rgba[offset + 2]]);
        rgba[offset..offset + 3].copy_from_slice(&tinted);
        offset += 4;
    }
}

pub fn projection(pass: Pass, proj: Mat4) -> Mat4 {
    let Some(eye) = pass else {
        return proj;
    };
    Mat4::translation(-eye_sign(eye) * PROJECTION_SHIFT, 0.0, 0.0).mul(proj)
}

pub fn view(pass: Pass, model: Mat4) -> Mat4 {
    let Some(eye) = pass else {
        return model;
    };
    Mat4::translation(eye_sign(eye) * VIEW_SHIFT, 0.0, 0.0).mul(model)
}

pub fn begin_pass(gl: &mut dyn Gl, pass: Pass) {
    let Some(eye) = pass else {
        gl.color_mask(TRUE, TRUE, TRUE, TRUE);
        return;
    };
    if eye == 0 {
        gl.color_mask(FALSE, TRUE, TRUE, FALSE);
    } else {
        gl.color_mask(TRUE, FALSE, FALSE, FALSE);
    }
}

pub fn restore_mask(gl: &mut dyn Gl, pass: Pass) {
    let Some(eye) = pass else {
        gl.color_mask(TRUE, TRUE, TRUE, TRUE);
        return;
    };
    if eye == 0 {
        gl.color_mask(FALSE, TRUE, TRUE, TRUE);
    } else {
        gl.color_mask(TRUE, FALSE, FALSE, TRUE);
    }
}

pub fn end_passes(gl: &mut dyn Gl) {
    gl.color_mask(TRUE, TRUE, TRUE, FALSE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_reads_the_red_channel_from_luminance_and_keeps_red_and_blue_pure() {
        assert_eq!([200, 100, 50], tint(false, [200, 100, 50]));
        assert_eq!([124, 130, 95], tint(true, [200, 100, 50]));
        assert_eq!([255, 255, 255], tint(true, [255, 255, 255]));
        assert_eq!([0, 0, 0], tint(true, [0, 0, 0]));
    }

    #[test]
    fn color_matches_tint_in_floating_point() {
        assert_eq!([1.0, 0.5, 0.25], color(false, [1.0, 0.5, 0.25]));
        let c = color(true, [1.0, 0.5, 0.25]);
        assert!((0.6225f32 - c[0]).abs() < 1.0e-6);
        assert!((0.65f32 - c[1]).abs() < 1.0e-6);
        assert!((0.475f32 - c[2]).abs() < 1.0e-6);
    }

    #[test]
    fn pixels_tints_rgb_of_whole_pixels_and_leaves_alpha_and_the_tail_alone() {
        let mut rgba = [200u8, 100, 50, 128, 10, 20, 30, 40, 7, 8, 9];

        pixels(false, &mut rgba);
        assert_eq!([200, 100, 50, 128, 10, 20, 30, 40, 7, 8, 9], rgba);

        pixels(true, &mut rgba);
        assert_eq!([124, 130, 95, 128, 18, 17, 24, 40, 7, 8, 9], rgba);
    }

    #[test]
    fn each_eye_shifts_projection_and_view_in_opposite_directions() {
        assert_eq!(Mat4::IDENTITY, projection(None, Mat4::IDENTITY));
        assert_eq!(Mat4::IDENTITY, view(None, Mat4::IDENTITY));

        let left = projection(Some(0), Mat4::IDENTITY);
        let right = projection(Some(1), Mat4::IDENTITY);
        assert!((0.07f32 - left.m[12]).abs() < 1.0e-6);
        assert!((-0.07f32 - right.m[12]).abs() < 1.0e-6);

        let left = view(Some(0), Mat4::IDENTITY);
        let right = view(Some(1), Mat4::IDENTITY);
        assert!((-0.1f32 - left.m[12]).abs() < 1.0e-6);
        assert!((0.1f32 - right.m[12]).abs() < 1.0e-6);
    }

    #[derive(Default)]
    struct Recorder {
        calls: Vec<[u8; 4]>,
        null: rosebed_gl::NullGl,
    }

    impl Gl for Recorder {
        fn color_mask(
            &mut self,
            red: rosebed_gl::GLboolean,
            green: rosebed_gl::GLboolean,
            blue: rosebed_gl::GLboolean,
            alpha: rosebed_gl::GLboolean,
        ) {
            self.calls.push([red, green, blue, alpha]);
        }

        fn enable(&mut self, cap: rosebed_gl::GLenum) {
            self.null.enable(cap);
        }
        fn disable(&mut self, cap: rosebed_gl::GLenum) {
            self.null.disable(cap);
        }
        fn blend_func(&mut self, sfactor: rosebed_gl::GLenum, dfactor: rosebed_gl::GLenum) {
            self.null.blend_func(sfactor, dfactor);
        }
        fn depth_func(&mut self, func: rosebed_gl::GLenum) {
            self.null.depth_func(func);
        }
        fn depth_mask(&mut self, flag: rosebed_gl::GLboolean) {
            self.null.depth_mask(flag);
        }
        fn line_width(&mut self, width: rosebed_gl::GLfloat) {
            self.null.line_width(width);
        }
        fn polygon_offset(&mut self, factor: rosebed_gl::GLfloat, units: rosebed_gl::GLfloat) {
            self.null.polygon_offset(factor, units);
        }
        fn scissor(
            &mut self,
            x: rosebed_gl::GLint,
            y: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
        ) {
            self.null.scissor(x, y, width, height);
        }
        fn viewport(
            &mut self,
            x: rosebed_gl::GLint,
            y: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
        ) {
            self.null.viewport(x, y, width, height);
        }
        fn clear_color(
            &mut self,
            red: rosebed_gl::GLfloat,
            green: rosebed_gl::GLfloat,
            blue: rosebed_gl::GLfloat,
            alpha: rosebed_gl::GLfloat,
        ) {
            self.null.clear_color(red, green, blue, alpha);
        }
        fn clear(&mut self, mask: rosebed_gl::GLbitfield) {
            self.null.clear(mask);
        }
        fn pixel_store_i(&mut self, pname: rosebed_gl::GLenum, param: rosebed_gl::GLint) {
            self.null.pixel_store_i(pname, param);
        }
        fn gen_textures(&mut self, textures: &mut [rosebed_gl::GLuint]) {
            self.null.gen_textures(textures);
        }
        fn delete_textures(&mut self, textures: &[rosebed_gl::GLuint]) {
            self.null.delete_textures(textures);
        }
        fn bind_texture(&mut self, target: rosebed_gl::GLenum, texture: rosebed_gl::GLuint) {
            self.null.bind_texture(target, texture);
        }
        fn active_texture(&mut self, texture: rosebed_gl::GLenum) {
            self.null.active_texture(texture);
        }
        fn tex_parameter_i(
            &mut self,
            target: rosebed_gl::GLenum,
            pname: rosebed_gl::GLenum,
            param: rosebed_gl::GLint,
        ) {
            self.null.tex_parameter_i(target, pname, param);
        }
        fn tex_parameter_f(
            &mut self,
            target: rosebed_gl::GLenum,
            pname: rosebed_gl::GLenum,
            param: rosebed_gl::GLfloat,
        ) {
            self.null.tex_parameter_f(target, pname, param);
        }
        fn tex_image_2d(
            &mut self,
            target: rosebed_gl::GLenum,
            level: rosebed_gl::GLint,
            internal_format: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
            border: rosebed_gl::GLint,
            format: rosebed_gl::GLenum,
            ty: rosebed_gl::GLenum,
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
            target: rosebed_gl::GLenum,
            level: rosebed_gl::GLint,
            x_offset: rosebed_gl::GLint,
            y_offset: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
            format: rosebed_gl::GLenum,
            ty: rosebed_gl::GLenum,
            pixels: &[u8],
        ) {
            self.null.tex_sub_image_2d(
                target, level, x_offset, y_offset, width, height, format, ty, pixels,
            );
        }
        fn read_pixels(
            &mut self,
            x: rosebed_gl::GLint,
            y: rosebed_gl::GLint,
            width: rosebed_gl::GLsizei,
            height: rosebed_gl::GLsizei,
            format: rosebed_gl::GLenum,
            ty: rosebed_gl::GLenum,
            pixels: &mut [u8],
        ) {
            self.null
                .read_pixels(x, y, width, height, format, ty, pixels);
        }
        fn gen_buffers(&mut self, buffers: &mut [rosebed_gl::GLuint]) {
            self.null.gen_buffers(buffers);
        }
        fn delete_buffers(&mut self, buffers: &[rosebed_gl::GLuint]) {
            self.null.delete_buffers(buffers);
        }
        fn bind_buffer(&mut self, target: rosebed_gl::GLenum, buffer: rosebed_gl::GLuint) {
            self.null.bind_buffer(target, buffer);
        }
        fn buffer_data(
            &mut self,
            target: rosebed_gl::GLenum,
            data: &[u8],
            usage: rosebed_gl::GLenum,
        ) {
            self.null.buffer_data(target, data, usage);
        }
        fn gen_vertex_arrays(&mut self, arrays: &mut [rosebed_gl::GLuint]) {
            self.null.gen_vertex_arrays(arrays);
        }
        fn delete_vertex_arrays(&mut self, arrays: &[rosebed_gl::GLuint]) {
            self.null.delete_vertex_arrays(arrays);
        }
        fn bind_vertex_array(&mut self, array: rosebed_gl::GLuint) {
            self.null.bind_vertex_array(array);
        }
        fn enable_vertex_attrib_array(&mut self, index: rosebed_gl::GLuint) {
            self.null.enable_vertex_attrib_array(index);
        }
        fn vertex_attrib_pointer(
            &mut self,
            index: rosebed_gl::GLuint,
            size: rosebed_gl::GLint,
            ty: rosebed_gl::GLenum,
            normalized: rosebed_gl::GLboolean,
            stride: rosebed_gl::GLsizei,
            offset: usize,
        ) {
            self.null
                .vertex_attrib_pointer(index, size, ty, normalized, stride, offset);
        }
        fn draw_elements(
            &mut self,
            mode: rosebed_gl::GLenum,
            count: rosebed_gl::GLsizei,
            ty: rosebed_gl::GLenum,
            offset: usize,
        ) {
            self.null.draw_elements(mode, count, ty, offset);
        }
        fn gen_queries(&mut self, ids: &mut [rosebed_gl::GLuint]) {
            self.null.gen_queries(ids);
        }
        fn delete_queries(&mut self, ids: &[rosebed_gl::GLuint]) {
            self.null.delete_queries(ids);
        }
        fn begin_query(&mut self, target: rosebed_gl::GLenum, id: rosebed_gl::GLuint) {
            self.null.begin_query(target, id);
        }
        fn end_query(&mut self, target: rosebed_gl::GLenum) {
            self.null.end_query(target);
        }
        fn get_query_object_uiv(
            &mut self,
            id: rosebed_gl::GLuint,
            pname: rosebed_gl::GLenum,
            params: &mut rosebed_gl::GLuint,
        ) {
            self.null.get_query_object_uiv(id, pname, params);
        }
        fn create_shader(&mut self, kind: rosebed_gl::GLenum) -> rosebed_gl::GLuint {
            self.null.create_shader(kind)
        }
        fn shader_source(&mut self, shader: rosebed_gl::GLuint, source: &str) {
            self.null.shader_source(shader, source);
        }
        fn compile_shader(&mut self, shader: rosebed_gl::GLuint) {
            self.null.compile_shader(shader);
        }
        fn get_shader_iv(
            &mut self,
            shader: rosebed_gl::GLuint,
            pname: rosebed_gl::GLenum,
            params: &mut rosebed_gl::GLint,
        ) {
            self.null.get_shader_iv(shader, pname, params);
        }
        fn get_shader_info_log(
            &mut self,
            shader: rosebed_gl::GLuint,
            log: &mut [u8],
        ) -> rosebed_gl::GLsizei {
            self.null.get_shader_info_log(shader, log)
        }
        fn delete_shader(&mut self, shader: rosebed_gl::GLuint) {
            self.null.delete_shader(shader);
        }
        fn create_program(&mut self) -> rosebed_gl::GLuint {
            self.null.create_program()
        }
        fn attach_shader(&mut self, program: rosebed_gl::GLuint, shader: rosebed_gl::GLuint) {
            self.null.attach_shader(program, shader);
        }
        fn link_program(&mut self, program: rosebed_gl::GLuint) {
            self.null.link_program(program);
        }
        fn get_program_iv(
            &mut self,
            program: rosebed_gl::GLuint,
            pname: rosebed_gl::GLenum,
            params: &mut rosebed_gl::GLint,
        ) {
            self.null.get_program_iv(program, pname, params);
        }
        fn get_program_info_log(
            &mut self,
            program: rosebed_gl::GLuint,
            log: &mut [u8],
        ) -> rosebed_gl::GLsizei {
            self.null.get_program_info_log(program, log)
        }
        fn get_uniform_location(
            &mut self,
            program: rosebed_gl::GLuint,
            name: &str,
        ) -> rosebed_gl::GLint {
            self.null.get_uniform_location(program, name)
        }
        fn use_program(&mut self, program: rosebed_gl::GLuint) {
            self.null.use_program(program);
        }
        fn delete_program(&mut self, program: rosebed_gl::GLuint) {
            self.null.delete_program(program);
        }
        fn uniform_1f(&mut self, location: rosebed_gl::GLint, v0: rosebed_gl::GLfloat) {
            self.null.uniform_1f(location, v0);
        }
        fn uniform_1i(&mut self, location: rosebed_gl::GLint, v0: rosebed_gl::GLint) {
            self.null.uniform_1i(location, v0);
        }
        fn uniform_3f(
            &mut self,
            location: rosebed_gl::GLint,
            v0: rosebed_gl::GLfloat,
            v1: rosebed_gl::GLfloat,
            v2: rosebed_gl::GLfloat,
        ) {
            self.null.uniform_3f(location, v0, v1, v2);
        }
        fn uniform_4f(
            &mut self,
            location: rosebed_gl::GLint,
            v0: rosebed_gl::GLfloat,
            v1: rosebed_gl::GLfloat,
            v2: rosebed_gl::GLfloat,
            v3: rosebed_gl::GLfloat,
        ) {
            self.null.uniform_4f(location, v0, v1, v2, v3);
        }
        fn uniform_matrix_4fv(
            &mut self,
            location: rosebed_gl::GLint,
            count: rosebed_gl::GLsizei,
            transpose: rosebed_gl::GLboolean,
            value: &[rosebed_gl::GLfloat],
        ) {
            self.null
                .uniform_matrix_4fv(location, count, transpose, value);
        }
        fn get_integerv(&mut self, pname: rosebed_gl::GLenum, data: &mut [rosebed_gl::GLint]) {
            self.null.get_integerv(pname, data);
        }
        fn get_floatv(&mut self, pname: rosebed_gl::GLenum, data: &mut [rosebed_gl::GLfloat]) {
            self.null.get_floatv(pname, data);
        }
        fn get_string_i(
            &mut self,
            name: rosebed_gl::GLenum,
            index: rosebed_gl::GLuint,
        ) -> Option<String> {
            self.null.get_string_i(name, index)
        }
    }

    #[test]
    fn the_eye_passes_mask_out_the_other_eyes_channels() {
        let mut gl = Recorder::default();
        begin_pass(&mut gl, None);
        begin_pass(&mut gl, Some(0));
        begin_pass(&mut gl, Some(1));
        restore_mask(&mut gl, Some(0));
        restore_mask(&mut gl, Some(1));
        end_passes(&mut gl);
        assert_eq!(
            vec![
                [1, 1, 1, 1],
                [0, 1, 1, 0],
                [1, 0, 0, 0],
                [0, 1, 1, 1],
                [1, 0, 0, 1],
                [1, 1, 1, 0],
            ],
            gl.calls
        );
    }
}
