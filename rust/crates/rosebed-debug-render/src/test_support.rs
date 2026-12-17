//! Test scaffolding shared by the two debug renderer tests.
//!
//! The renderers now talk to the real workspace ports, so the tests need the
//! same inputs the game hands them: a `Gl` context (here one that records the
//! calls and otherwise does nothing), a compiled `Shader` and a `Ui` with the
//! real `Font`/`Textures` types.

use rosebed_atlas::atlas::{Atlas, TileSet};
use rosebed_font::font::Font;
use rosebed_gl::{GLbitfield, GLboolean, GLenum, GLfloat, Gl, GLint, GLsizei, GLuint, NullGl};
use rosebed_gui::gui::{Scaled, Ui};
use rosebed_render_gl::shader::Shader;
use rosebed_textures::textures::Textures;

/// One recorded GL call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Enable(GLenum),
    Disable(GLenum),
    BlendFunc { sfactor: GLenum, dfactor: GLenum },
    BindTexture { target: GLenum, texture: GLuint },
    UseProgram(GLuint),
    DrawElements { mode: GLenum, count: GLsizei },
}

/// A [`Gl`] that records the calls the debug renderers make and delegates
/// everything else to [`NullGl`]. Shader compilation and linking report
/// success so the real [`Shader`] can be built without a GL context.
#[derive(Default)]
pub struct MockGl {
    null: NullGl,
    pub calls: Vec<Call>,
}

macro_rules! forward_to_null {
    ($($name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {
        $(
            fn $name(&mut self, $($arg: $ty),*) $(-> $ret)? {
                self.null.$name($($arg),*)
            }
        )*
    };
}

impl Gl for MockGl {
    fn enable(&mut self, cap: GLenum) {
        self.calls.push(Call::Enable(cap));
        self.null.enable(cap);
    }

    fn disable(&mut self, cap: GLenum) {
        self.calls.push(Call::Disable(cap));
        self.null.disable(cap);
    }

    fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
        self.calls.push(Call::BlendFunc { sfactor, dfactor });
        self.null.blend_func(sfactor, dfactor);
    }

    fn bind_texture(&mut self, target: GLenum, texture: GLuint) {
        self.calls.push(Call::BindTexture { target, texture });
        self.null.bind_texture(target, texture);
    }

    fn use_program(&mut self, program: GLuint) {
        self.calls.push(Call::UseProgram(program));
        self.null.use_program(program);
    }

    fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
        self.calls.push(Call::DrawElements { mode, count });
        self.null.draw_elements(mode, count, ty, offset);
    }

    // The shader is built against this context, so compile and link succeed.
    fn get_shader_iv(&mut self, _shader: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }

    fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }

    forward_to_null! {
        depth_func(func: GLenum);
        depth_mask(flag: GLboolean);
        color_mask(red: GLboolean, green: GLboolean, blue: GLboolean, alpha: GLboolean);
        line_width(width: GLfloat);
        polygon_offset(factor: GLfloat, units: GLfloat);
        scissor(x: GLint, y: GLint, width: GLsizei, height: GLsizei);
        viewport(x: GLint, y: GLint, width: GLsizei, height: GLsizei);
        clear_color(red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat);
        clear(mask: GLbitfield);
        pixel_store_i(pname: GLenum, param: GLint);

        gen_textures(textures: &mut [GLuint]);
        delete_textures(textures: &[GLuint]);
        active_texture(texture: GLenum);
        tex_parameter_i(target: GLenum, pname: GLenum, param: GLint);
        tex_parameter_f(target: GLenum, pname: GLenum, param: GLfloat);
        tex_image_2d(
            target: GLenum,
            level: GLint,
            internal_format: GLint,
            width: GLsizei,
            height: GLsizei,
            border: GLint,
            format: GLenum,
            ty: GLenum,
            pixels: Option<&[u8]>
        );
        tex_sub_image_2d(
            target: GLenum,
            level: GLint,
            x_offset: GLint,
            y_offset: GLint,
            width: GLsizei,
            height: GLsizei,
            format: GLenum,
            ty: GLenum,
            pixels: &[u8]
        );
        read_pixels(
            x: GLint,
            y: GLint,
            width: GLsizei,
            height: GLsizei,
            format: GLenum,
            ty: GLenum,
            pixels: &mut [u8]
        );

        gen_buffers(buffers: &mut [GLuint]);
        delete_buffers(buffers: &[GLuint]);
        bind_buffer(target: GLenum, buffer: GLuint);
        buffer_data(target: GLenum, data: &[u8], usage: GLenum);
        gen_vertex_arrays(arrays: &mut [GLuint]);
        delete_vertex_arrays(arrays: &[GLuint]);
        bind_vertex_array(array: GLuint);
        enable_vertex_attrib_array(index: GLuint);
        vertex_attrib_pointer(
            index: GLuint,
            size: GLint,
            ty: GLenum,
            normalized: GLboolean,
            stride: GLsizei,
            offset: usize
        );

        gen_queries(ids: &mut [GLuint]);
        delete_queries(ids: &[GLuint]);
        begin_query(target: GLenum, id: GLuint);
        end_query(target: GLenum);
        get_query_object_uiv(id: GLuint, pname: GLenum, params: &mut GLuint);

        create_shader(kind: GLenum) -> GLuint;
        shader_source(shader: GLuint, source: &str);
        compile_shader(shader: GLuint);
        get_shader_info_log(shader: GLuint, log: &mut [u8]) -> GLsizei;
        delete_shader(shader: GLuint);
        create_program() -> GLuint;
        attach_shader(program: GLuint, shader: GLuint);
        link_program(program: GLuint);
        get_program_info_log(program: GLuint, log: &mut [u8]) -> GLsizei;
        get_uniform_location(program: GLuint, name: &str) -> GLint;
        delete_program(program: GLuint);

        uniform_1f(location: GLint, v0: GLfloat);
        uniform_1i(location: GLint, v0: GLint);
        uniform_3f(location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat);
        uniform_4f(location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat, v3: GLfloat);
        uniform_matrix_4fv(
            location: GLint,
            count: GLsizei,
            transpose: GLboolean,
            value: &[GLfloat]
        );

        get_integerv(pname: GLenum, data: &mut [GLint]);
        get_floatv(pname: GLenum, data: &mut [GLfloat]);
        get_string_i(name: GLenum, index: GLuint) -> Option<String>;
    }
}

/// A compiled [`Shader`] backed by [`MockGl`].
pub fn shader() -> Shader {
    let mut gl = MockGl::default();
    Shader::init(&mut gl, "", "").expect("the mock GL compiles and links")
}

/// Every atlas at its default handle: the debug renderers only bind them.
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

/// A UI whose font advances every glyph by six pixels.
pub fn ui(width: f32, height: f32) -> Ui {
    Ui {
        shader: shader(),
        textures: textures(),
        font: Font {
            texture: 0,
            char_width: [6; 256],
        },
        mouse_x: 0.0,
        mouse_y: 0.0,
        res: Scaled {
            factor: 1.0,
            ortho_width: width,
            ortho_height: height,
            width,
            height,
        },
    }
}
