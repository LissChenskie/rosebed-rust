//! Port of `src/render/screen/mojang.zig`.
//!
//! The Mojang splash shown before the title screen: a full-screen rectangle
//! stretched from one texel of the logo texture, the 256x256 logo centred on
//! top, drawn with depth testing off.

#![allow(non_upper_case_globals)]

use rosebed_atlas::atlas::Uv;
use rosebed_gl::{Gl, constants as gl};
use rosebed_gui::gui::{self, Ui};
use rosebed_render_core::mesh_builder::MeshBuilder;

pub const logo_size: f32 = 256.0;
pub const hold_ms: u64 = 1000;
const texture_size: f32 = 128.0;
const corner_texel: Uv = Uv {
    u0: 0.5 / texture_size,
    v0: 0.5 / texture_size,
    u1: 0.5 / texture_size,
    v1: 0.5 / texture_size,
};
const full_texture: Uv = Uv {
    u0: 0.0,
    v0: 0.0,
    u1: 1.0,
    v1: 1.0,
};

/// `mojang.draw`.
pub fn draw(gl: &mut dyn Gl, ui: Ui) {
    gl.disable(gl::DEPTH_TEST);

    let mut mesh = MeshBuilder::default();

    gui::append_rect(
        &mut mesh,
        0.0,
        0.0,
        ui.res.width,
        ui.res.height,
        corner_texel,
        ui.res,
    );
    let x = ((ui.res.width - logo_size) / 2.0).floor();
    let y = ((ui.res.height - logo_size) / 2.0).floor();
    gui::append_rect(&mut mesh, x, y, logo_size, logo_size, full_texture, ui.res);
    gui::draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.mojang);

    gl.enable(gl::DEPTH_TEST);
}

#[cfg(test)]
mod tests {
    use rosebed_atlas::atlas::{Atlas, TileSet};
    use rosebed_font::font::Font;
    use rosebed_gl::{GLbitfield, GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint, NullGl};
    use rosebed_gui::gui::Scaled;
    use rosebed_render_gl::shader::Shader;
    use rosebed_textures::textures::Textures;

    use super::*;

    #[derive(Default)]
    struct RecordingGl {
        null: NullGl,
        calls: Vec<(&'static str, u32, u32)>,
    }

    impl Gl for RecordingGl {
        // --- the calls the test records ------------------------------------
        fn disable(&mut self, cap: GLenum) {
            self.calls.push(("disable", cap, 0));
        }

        fn enable(&mut self, cap: GLenum) {
            self.calls.push(("enable", cap, 0));
        }

        fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
            self.calls.push(("blend_func", sfactor, dfactor));
        }

        fn active_texture(&mut self, texture: GLenum) {
            self.calls.push(("active_texture", texture, 0));
        }

        fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
            self.calls.push(("bind_texture", target, texture));
        }

        // The shader is built against this context, so compile and link
        // report success.
        fn get_shader_iv(&mut self, _shader: GLuint, _pname: GLenum, params: &mut GLint) {
            *params = 1;
        }

        fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, params: &mut GLint) {
            *params = 1;
        }

        // --- the rest of the trait: no-ops the test never reaches ----------
        fn depth_func(&mut self, func: GLenum) {
            self.null.depth_func(func)
        }
        fn depth_mask(&mut self, flag: GLboolean) {
            self.null.depth_mask(flag)
        }
        fn color_mask(
            &mut self,
            red: GLboolean,
            green: GLboolean,
            blue: GLboolean,
            alpha: GLboolean,
        ) {
            self.null.color_mask(red, green, blue, alpha)
        }
        fn line_width(&mut self, width: GLfloat) {
            self.null.line_width(width)
        }
        fn polygon_offset(&mut self, factor: GLfloat, units: GLfloat) {
            self.null.polygon_offset(factor, units)
        }
        fn scissor(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
            self.null.scissor(x, y, width, height)
        }
        fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei) {
            self.null.viewport(x, y, width, height)
        }
        fn clear_color(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat) {
            self.null.clear_color(red, green, blue, alpha)
        }
        fn clear(&mut self, mask: GLbitfield) {
            self.null.clear(mask)
        }
        fn pixel_store_i(&mut self, pname: GLenum, param: GLint) {
            self.null.pixel_store_i(pname, param)
        }

        fn gen_textures(&mut self, textures: &mut [GLuint]) {
            self.null.gen_textures(textures)
        }
        fn delete_textures(&mut self, textures: &[GLuint]) {
            self.null.delete_textures(textures)
        }
        fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint) {
            self.null.tex_parameter_i(target, pname, param)
        }
        fn tex_parameter_f(&mut self, target: GLenum, pname: GLenum, param: GLfloat) {
            self.null.tex_parameter_f(target, pname, param)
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
            )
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
            )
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
                .read_pixels(x, y, width, height, format, ty, pixels)
        }

        fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
            self.null.gen_buffers(buffers)
        }
        fn delete_buffers(&mut self, buffers: &[GLuint]) {
            self.null.delete_buffers(buffers)
        }
        fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
            self.null.bind_buffer(target, buffer)
        }
        fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
            self.null.buffer_data(target, data, usage)
        }
        fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
            self.null.gen_vertex_arrays(arrays)
        }
        fn delete_vertex_arrays(&mut self, arrays: &[GLuint]) {
            self.null.delete_vertex_arrays(arrays)
        }
        fn bind_vertex_array(&mut self, array: GLuint) {
            self.null.bind_vertex_array(array)
        }
        fn enable_vertex_attrib_array(&mut self, index: GLuint) {
            self.null.enable_vertex_attrib_array(index)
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
                .vertex_attrib_pointer(index, size, ty, normalized, stride, offset)
        }
        fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
            self.null.draw_elements(mode, count, ty, offset)
        }

        fn gen_queries(&mut self, ids: &mut [GLuint]) {
            self.null.gen_queries(ids)
        }
        fn delete_queries(&mut self, ids: &[GLuint]) {
            self.null.delete_queries(ids)
        }
        fn begin_query(&mut self, target: GLenum, id: GLuint) {
            self.null.begin_query(target, id)
        }
        fn end_query(&mut self, target: GLenum) {
            self.null.end_query(target)
        }
        fn get_query_object_uiv(&mut self, id: GLuint, pname: GLenum, params: &mut GLuint) {
            self.null.get_query_object_uiv(id, pname, params)
        }

        fn create_shader(&mut self, kind: GLenum) -> GLuint {
            self.null.create_shader(kind)
        }
        fn shader_source(&mut self, shader: GLuint, source: &str) {
            self.null.shader_source(shader, source)
        }
        fn compile_shader(&mut self, shader: GLuint) {
            self.null.compile_shader(shader)
        }
        fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei {
            self.null.get_shader_info_log(shader, log)
        }
        fn delete_shader(&mut self, shader: GLuint) {
            self.null.delete_shader(shader)
        }
        fn create_program(&mut self) -> GLuint {
            self.null.create_program()
        }
        fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
            self.null.attach_shader(program, shader)
        }
        fn link_program(&mut self, program: GLuint) {
            self.null.link_program(program)
        }
        fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei {
            self.null.get_program_info_log(program, log)
        }
        fn get_uniform_location(&mut self, program: GLuint, name: &str) -> GLint {
            self.null.get_uniform_location(program, name)
        }
        fn use_program(&mut self, program: GLuint) {
            self.null.use_program(program)
        }
        fn delete_program(&mut self, program: GLuint) {
            self.null.delete_program(program)
        }

        fn uniform_1f(&mut self, location: GLint, v0: GLfloat) {
            self.null.uniform_1f(location, v0)
        }
        fn uniform_1i(&mut self, location: GLint, v0: GLint) {
            self.null.uniform_1i(location, v0)
        }
        fn uniform_3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat) {
            self.null.uniform_3f(location, v0, v1, v2)
        }
        fn uniform_4f(
            &mut self,
            location: GLint,
            v0: GLfloat,
            v1: GLfloat,
            v2: GLfloat,
            v3: GLfloat,
        ) {
            self.null.uniform_4f(location, v0, v1, v2, v3)
        }
        fn uniform_matrix_4fv(
            &mut self,
            location: GLint,
            count: GLsizei,
            transpose: GLboolean,
            value: &[GLfloat],
        ) {
            self.null
                .uniform_matrix_4fv(location, count, transpose, value)
        }

        fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]) {
            self.null.get_integerv(pname, data)
        }
        fn get_floatv(&mut self, pname: GLenum, data: &mut [GLfloat]) {
            self.null.get_floatv(pname, data)
        }
        fn get_string_i(&mut self, name: GLenum, index: GLuint) -> Option<String> {
            self.null.get_string_i(name, index)
        }
    }

    /// Every atlas at its default handle: the screens only bind them.
    fn textures() -> Textures {
        let atlas = Atlas {
            texture: 0,
            free_tiles: TileSet::EMPTY,
            mip_levels: 0,
        };
        Textures {
            terrain: atlas,
            gui: atlas,
            icons: atlas,
            items: atlas,
            inventory: atlas,
            crafting: atlas,
            furnace: atlas,
            container: atlas,
            trap: atlas,
            slot: atlas,
            dirt: atlas,
            logo: atlas,
            mojang: atlas,
            particles: atlas,
            art: atlas,
            achievement: atlas,
            arrows: atlas,
            boat: atlas,
            cart: atlas,
            sign: atlas,
            pig: atlas,
            saddle: atlas,
            sheep: atlas,
            sheep_fur: atlas,
            cow: atlas,
            chicken: atlas,
            slime: atlas,
            squid: atlas,
            ghast: atlas,
            ghast_fire: atlas,
            wolf: atlas,
            wolf_tame: atlas,
            wolf_angry: atlas,
            creeper: atlas,
            skeleton: atlas,
            spider: atlas,
            spider_eyes: atlas,
            zombie: atlas,
            pig_zombie: atlas,
            char: atlas,
            armor_cloth_1: atlas,
            armor_cloth_2: atlas,
            armor_chain_1: atlas,
            armor_chain_2: atlas,
            armor_iron_1: atlas,
            armor_iron_2: atlas,
            armor_diamond_1: atlas,
            armor_diamond_2: atlas,
            armor_gold_1: atlas,
            armor_gold_2: atlas,
            sun: atlas,
            moon: atlas,
            clouds: atlas,
            rain: atlas,
            snow: atlas,
            water: atlas,
            map_background: atlas,
            map_icons: atlas,
            pumpkin_blur: atlas,
            shadow: atlas,
        }
    }

    fn ui() -> Ui {
        Ui {
            shader: Shader::init(&mut RecordingGl::default(), "", "").unwrap(),
            textures: textures(),
            font: Font {
                texture: 0,
                char_width: [0; 256],
            },
            mouse_x: 0.0,
            mouse_y: 0.0,
            res: Scaled {
                factor: 1.0,
                ortho_width: 320.0,
                ortho_height: 240.0,
                width: 320.0,
                height: 240.0,
            },
        }
    }

    #[test]
    fn draw_turns_depth_testing_off_and_back_on_around_the_logo() {
        let mut context = RecordingGl::default();

        draw(&mut context, ui());

        assert_eq!(
            vec![
                ("disable", gl::DEPTH_TEST, 0),
                ("active_texture", gl::TEXTURE0, 0),
                ("bind_texture", gl::TEXTURE_2D, 0),
                ("enable", gl::DEPTH_TEST, 0),
            ],
            context.calls
        );
    }
}
