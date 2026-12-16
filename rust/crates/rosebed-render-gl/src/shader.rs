//! Port of `src/render/Shader.zig`.
//!
//! The original talks to the generated `gl` OpenGL bindings; here the GL entry
//! points come from the workspace [`rosebed_gl::Gl`] trait. Everything else -
//! uniform layout, compile/link error handling, the alpha-cutoff default -
//! mirrors the Zig original.

use rosebed_gl::constants::{COMPILE_STATUS, FALSE, FRAGMENT_SHADER, LINK_STATUS, VERTEX_SHADER};
use rosebed_gl::{GLenum, GLint, GLuint, Gl};

pub const DEFAULT_ALPHA_CUTOFF: f32 = 0.1;

/// Uniform names, in declaration order: the variant's index is its backing
/// integer, exactly like the Zig enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Uniform {
    UAlphaCutoff,
    UAlphaTest,
    UAtlas,
    UFogColor,
    UFogDensity,
    UFogEnabled,
    UFogEnd,
    UFogExponential,
    UFogStart,
    UModelOffset,
    UTextured,
    UTint,
    UViewProj,
}

impl Uniform {
    pub const ALL: [Uniform; 13] = [
        Uniform::UAlphaCutoff,
        Uniform::UAlphaTest,
        Uniform::UAtlas,
        Uniform::UFogColor,
        Uniform::UFogDensity,
        Uniform::UFogEnabled,
        Uniform::UFogEnd,
        Uniform::UFogExponential,
        Uniform::UFogStart,
        Uniform::UModelOffset,
        Uniform::UTextured,
        Uniform::UTint,
        Uniform::UViewProj,
    ];

    /// The GLSL name queried with `glGetUniformLocation`.
    pub fn name(self) -> &'static str {
        match self {
            Uniform::UAlphaCutoff => "u_alpha_cutoff",
            Uniform::UAlphaTest => "u_alpha_test",
            Uniform::UAtlas => "u_atlas",
            Uniform::UFogColor => "u_fog_color",
            Uniform::UFogDensity => "u_fog_density",
            Uniform::UFogEnabled => "u_fog_enabled",
            Uniform::UFogEnd => "u_fog_end",
            Uniform::UFogExponential => "u_fog_exponential",
            Uniform::UFogStart => "u_fog_start",
            Uniform::UModelOffset => "u_model_offset",
            Uniform::UTextured => "u_textured",
            Uniform::UTint => "u_tint",
            Uniform::UViewProj => "u_view_proj",
        }
    }
}

/// Number of members of [`Uniform`], i.e. `uniform_count` in the original.
pub const UNIFORM_COUNT: usize = Uniform::ALL.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderError {
    ShaderCompileFailed,
    ProgramLinkFailed,
}

impl std::fmt::Display for ShaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShaderError::ShaderCompileFailed => f.write_str("shader compile failed"),
            ShaderError::ProgramLinkFailed => f.write_str("program link failed"),
        }
    }
}

impl std::error::Error for ShaderError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shader {
    pub program: GLuint,
    locations: [GLint; UNIFORM_COUNT],
}

fn compile(gl: &mut dyn Gl, kind: GLenum, source: &str) -> Result<GLuint, ShaderError> {
    let shader = gl.create_shader(kind);
    gl.shader_source(shader, source);
    gl.compile_shader(shader);

    let mut status: GLint = 0;
    gl.get_shader_iv(shader, COMPILE_STATUS, &mut status);
    if status == FALSE as GLint {
        let mut log = [0u8; 1024];
        let len = gl.get_shader_info_log(shader, &mut log);
        let len = (len.max(0) as usize).min(log.len());
        eprintln!(
            "shader compile error: {}",
            String::from_utf8_lossy(&log[..len])
        );
        return Err(ShaderError::ShaderCompileFailed);
    }
    Ok(shader)
}

pub fn init(
    gl: &mut dyn Gl,
    vertex_source: &str,
    fragment_source: &str,
) -> Result<Shader, ShaderError> {
    let vertex = compile(gl, VERTEX_SHADER, vertex_source)?;
    let fragment = match compile(gl, FRAGMENT_SHADER, fragment_source) {
        Ok(fragment) => fragment,
        Err(error) => {
            gl.delete_shader(vertex);
            return Err(error);
        }
    };

    let program = gl.create_program();
    gl.attach_shader(program, vertex);
    gl.attach_shader(program, fragment);
    gl.link_program(program);
    gl.delete_shader(vertex);
    gl.delete_shader(fragment);

    let mut status: GLint = 0;
    gl.get_program_iv(program, LINK_STATUS, &mut status);
    if status == FALSE as GLint {
        let mut log = [0u8; 1024];
        let len = gl.get_program_info_log(program, &mut log);
        let len = (len.max(0) as usize).min(log.len());
        eprintln!("program link error: {}", String::from_utf8_lossy(&log[..len]));
        return Err(ShaderError::ProgramLinkFailed);
    }

    let mut locations: [GLint; UNIFORM_COUNT] = [0; UNIFORM_COUNT];
    for (index, uniform) in Uniform::ALL.iter().enumerate() {
        locations[index] = gl.get_uniform_location(program, uniform.name());
    }

    Ok(Shader { program, locations })
}

impl Shader {
    pub fn init(
        gl: &mut dyn Gl,
        vertex_source: &str,
        fragment_source: &str,
    ) -> Result<Shader, ShaderError> {
        init(gl, vertex_source, fragment_source)
    }

    fn location_of(&self, name: Uniform) -> GLint {
        self.locations[name as usize]
    }

    /// `Shader.use`: binds the program and resets the alpha cutoff.
    pub fn use_program(&self, gl: &mut dyn Gl) {
        gl.use_program(self.program);
        self.set_float(gl, Uniform::UAlphaCutoff, DEFAULT_ALPHA_CUTOFF);
    }

    /// `Shader.setMat4`. The value is the column-major array; `Mat4::m` from
    /// `rosebed_core::math` is exactly this `[f32; 16]`.
    pub fn set_mat4(&self, gl: &mut dyn Gl, name: Uniform, value: [f32; 16]) {
        let location = self.location_of(name);
        gl.uniform_matrix_4fv(location, 1, FALSE, &value);
    }

    pub fn set_int(&self, gl: &mut dyn Gl, name: Uniform, value: GLint) {
        let location = self.location_of(name);
        gl.uniform_1i(location, value);
    }

    pub fn set_float(&self, gl: &mut dyn Gl, name: Uniform, value: f32) {
        let location = self.location_of(name);
        gl.uniform_1f(location, value);
    }

    pub fn set_vec3(&self, gl: &mut dyn Gl, name: Uniform, value: [f32; 3]) {
        let location = self.location_of(name);
        gl.uniform_3f(location, value[0], value[1], value[2]);
    }

    pub fn set_vec4(&self, gl: &mut dyn Gl, name: Uniform, value: [f32; 4]) {
        let location = self.location_of(name);
        gl.uniform_4f(location, value[0], value[1], value[2], value[3]);
    }

    pub fn deinit(&self, gl: &mut dyn Gl) {
        gl.delete_program(self.program);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_gl::{GLbitfield, GLboolean, GLfloat, GLsizei};

    #[derive(Default)]
    struct MockGl {
        next_shader: GLuint,
        next_program: GLuint,
        created_shaders: Vec<GLenum>,
        sources: Vec<(GLuint, String)>,
        compiled: Vec<GLuint>,
        attached: Vec<(GLuint, GLuint)>,
        linked: Vec<GLuint>,
        deleted_shaders: Vec<GLuint>,
        deleted_programs: Vec<GLuint>,
        used_programs: Vec<GLuint>,
        uniform_names: Vec<String>,
        ints: Vec<(GLint, GLint)>,
        floats: Vec<(GLint, f32)>,
        vec3s: Vec<(GLint, [f32; 3])>,
        vec4s: Vec<(GLint, [f32; 4])>,
        mat4s: Vec<(GLint, [f32; 16])>,
        fail_compile: bool,
        fail_link: bool,
    }

    impl MockGl {
        fn new() -> MockGl {
            MockGl {
                next_shader: 1,
                next_program: 100,
                ..MockGl::default()
            }
        }
    }

    fn write_log(dst: &mut [u8], message: &[u8]) -> GLsizei {
        let len = message.len().min(dst.len());
        dst[..len].copy_from_slice(&message[..len]);
        len as GLsizei
    }

    impl Gl for MockGl {
        // --- the rest of the trait: no-ops the shader tests never reach -----

        fn enable(&mut self, _cap: GLenum) {}
        fn disable(&mut self, _cap: GLenum) {}
        fn blend_func(&mut self, _sfactor: GLenum, _dfactor: GLenum) {}
        fn depth_func(&mut self, _func: GLenum) {}
        fn depth_mask(&mut self, _flag: GLboolean) {}
        fn color_mask(
            &mut self,
            _red: GLboolean,
            _green: GLboolean,
            _blue: GLboolean,
            _alpha: GLboolean,
        ) {
        }
        fn line_width(&mut self, _width: GLfloat) {}
        fn polygon_offset(&mut self, _factor: GLfloat, _units: GLfloat) {}
        fn scissor(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
        fn viewport(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
        fn clear_color(&mut self, _red: GLfloat, _green: GLfloat, _blue: GLfloat, _alpha: GLfloat) {
        }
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

        // --- the shader calls the tests record ------------------------------

        fn create_shader(&mut self, kind: GLenum) -> GLuint {
            self.created_shaders.push(kind);
            let shader = self.next_shader;
            self.next_shader += 1;
            shader
        }

        fn shader_source(&mut self, shader: GLuint, source: &str) {
            self.sources.push((shader, source.to_string()));
        }

        fn compile_shader(&mut self, shader: GLuint) {
            self.compiled.push(shader);
        }

        fn get_shader_iv(&mut self, _shader: GLuint, pname: GLenum, params: &mut GLint) {
            assert_eq!(pname, COMPILE_STATUS);
            *params = if self.fail_compile { FALSE as GLint } else { 1 };
        }

        fn get_shader_info_log(&mut self, _shader: GLuint, log: &mut [u8]) -> GLsizei {
            write_log(log, b"compile failed")
        }

        fn delete_shader(&mut self, shader: GLuint) {
            self.deleted_shaders.push(shader);
        }

        fn create_program(&mut self) -> GLuint {
            let program = self.next_program;
            self.next_program += 1;
            program
        }

        fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
            self.attached.push((program, shader));
        }

        fn link_program(&mut self, program: GLuint) {
            self.linked.push(program);
        }

        fn get_program_iv(&mut self, _program: GLuint, pname: GLenum, params: &mut GLint) {
            assert_eq!(pname, LINK_STATUS);
            *params = if self.fail_link { FALSE as GLint } else { 1 };
        }

        fn get_program_info_log(&mut self, _program: GLuint, log: &mut [u8]) -> GLsizei {
            write_log(log, b"link failed")
        }

        fn get_uniform_location(&mut self, _program: GLuint, name: &str) -> GLint {
            self.uniform_names.push(name.to_string());
            Uniform::ALL
                .iter()
                .position(|uniform| uniform.name() == name)
                .expect("unknown uniform") as GLint
        }

        fn use_program(&mut self, program: GLuint) {
            self.used_programs.push(program);
        }

        fn delete_program(&mut self, program: GLuint) {
            self.deleted_programs.push(program);
        }

        fn uniform_1f(&mut self, location: GLint, value: f32) {
            self.floats.push((location, value));
        }

        fn uniform_1i(&mut self, location: GLint, value: GLint) {
            self.ints.push((location, value));
        }

        fn uniform_3f(&mut self, location: GLint, v0: f32, v1: f32, v2: f32) {
            self.vec3s.push((location, [v0, v1, v2]));
        }

        fn uniform_4f(&mut self, location: GLint, v0: f32, v1: f32, v2: f32, v3: f32) {
            self.vec4s.push((location, [v0, v1, v2, v3]));
        }

        fn uniform_matrix_4fv(
            &mut self,
            location: GLint,
            count: GLsizei,
            transpose: GLboolean,
            value: &[GLfloat],
        ) {
            assert_eq!(count, 1);
            assert_eq!(transpose, FALSE);
            let matrix: [f32; 16] = value.try_into().expect("one 4x4 matrix");
            self.mat4s.push((location, matrix));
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

    #[test]
    fn init_compiles_attaches_links_and_queries_every_uniform_in_order() {
        let mut gl = MockGl::new();
        let shader = Shader::init(&mut gl, "vertex", "fragment").unwrap();

        assert_eq!(shader.program, 100);
        assert_eq!(gl.created_shaders, vec![VERTEX_SHADER, FRAGMENT_SHADER]);
        assert_eq!(
            gl.sources,
            vec![(1, "vertex".to_string()), (2, "fragment".to_string())]
        );
        assert_eq!(gl.compiled, vec![1, 2]);
        assert_eq!(gl.attached, vec![(100, 1), (100, 2)]);
        assert_eq!(gl.linked, vec![100]);
        assert_eq!(gl.deleted_shaders, vec![1, 2]);

        let expected: Vec<String> = Uniform::ALL
            .iter()
            .map(|uniform| uniform.name().to_string())
            .collect();
        assert_eq!(gl.uniform_names, expected);
    }

    #[test]
    fn use_binds_the_program_then_resets_the_alpha_cutoff() {
        let mut gl = MockGl::new();
        let shader = Shader::init(&mut gl, "vertex", "fragment").unwrap();
        shader.use_program(&mut gl);

        assert_eq!(gl.used_programs, vec![100]);
        assert_eq!(
            gl.floats,
            vec![(Uniform::UAlphaCutoff as GLint, DEFAULT_ALPHA_CUTOFF)]
        );
    }

    #[test]
    fn setters_dispatch_to_the_location_of_their_uniform() {
        let mut gl = MockGl::new();
        let shader = Shader::init(&mut gl, "vertex", "fragment").unwrap();

        shader.set_int(&mut gl, Uniform::UFogEnabled, 1);
        shader.set_float(&mut gl, Uniform::UFogDensity, 0.5);
        shader.set_vec3(&mut gl, Uniform::UFogColor, [1.0, 2.0, 3.0]);
        shader.set_vec4(&mut gl, Uniform::UTint, [4.0, 5.0, 6.0, 7.0]);
        let mut matrix = [0.0f32; 16];
        for (index, value) in matrix.iter_mut().enumerate() {
            *value = index as f32;
        }
        shader.set_mat4(&mut gl, Uniform::UViewProj, matrix);

        assert_eq!(gl.ints, vec![(Uniform::UFogEnabled as GLint, 1)]);
        assert_eq!(gl.floats, vec![(Uniform::UFogDensity as GLint, 0.5)]);
        assert_eq!(
            gl.vec3s,
            vec![(Uniform::UFogColor as GLint, [1.0, 2.0, 3.0])]
        );
        assert_eq!(
            gl.vec4s,
            vec![(Uniform::UTint as GLint, [4.0, 5.0, 6.0, 7.0])]
        );
        assert_eq!(gl.mat4s, vec![(Uniform::UViewProj as GLint, matrix)]);
    }

    #[test]
    fn a_shader_compile_failure_is_reported_without_creating_a_program() {
        let mut gl = MockGl::new();
        gl.fail_compile = true;

        assert_eq!(
            Shader::init(&mut gl, "vertex", "fragment").unwrap_err(),
            ShaderError::ShaderCompileFailed
        );
        assert_eq!(gl.created_shaders, vec![VERTEX_SHADER]);
        assert!(gl.linked.is_empty());
        assert!(gl.deleted_shaders.is_empty());
        assert!(gl.uniform_names.is_empty());
    }

    #[test]
    fn a_program_link_failure_is_reported_after_the_shaders_are_deleted() {
        let mut gl = MockGl::new();
        gl.fail_link = true;

        assert_eq!(
            Shader::init(&mut gl, "vertex", "fragment").unwrap_err(),
            ShaderError::ProgramLinkFailed
        );
        assert_eq!(gl.linked, vec![100]);
        assert_eq!(gl.deleted_shaders, vec![1, 2]);
        assert!(gl.uniform_names.is_empty());
    }

    #[test]
    fn deinit_deletes_the_program() {
        let mut gl = MockGl::new();
        let shader = Shader::init(&mut gl, "vertex", "fragment").unwrap();
        shader.deinit(&mut gl);

        assert_eq!(gl.deleted_programs, vec![100]);
    }
}
