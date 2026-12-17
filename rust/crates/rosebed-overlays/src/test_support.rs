//! Shared mocks for the crate's tests: one recording [`Gl`] implementation
//! that appends to a call log, so tests can assert the exact call sequence.
//!
//! The real `Shader` and `Atlas` types from the render crates are driven
//! through it: [`mock_shader`] builds a `Shader` with the mock GL (every
//! uniform resolves to its index in `Uniform::ALL`, mirroring opaque GL
//! locations) and [`mock_atlas`] is the plain atlas struct with one texture.

use std::cell::RefCell;
use std::mem::offset_of;
use std::rc::Rc;

use rosebed_atlas::atlas::{Atlas, TileSet};
use rosebed_gl::constants::{ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER, FALSE, TEXTURE_2D};
use rosebed_gl::{GLboolean, GLenum, GLfloat, GLint, GLsizei, GLuint, Gl, NullGl};
use rosebed_render_core::mesh_builder::Vertex;
use rosebed_render_gl::shader::{Shader, Uniform};

pub type Log = Rc<RefCell<Vec<Call>>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Disable(GLenum),
    Enable(GLenum),
    DepthMask(GLboolean),
    BlendFunc(GLenum, GLenum),
    ActiveTexture(GLenum),
    Upload {
        vertices: Vec<Vertex>,
        indices: Vec<u32>,
    },
    Draw,
    DeinitMesh,
    ShaderUse,
    SetInt(Uniform, GLint),
    SetVec4(Uniform, [f32; 4]),
    SetMat4(Uniform, [f32; 16]),
    AtlasBind,
}

fn push(log: &Log, call: Call) {
    log.borrow_mut().push(call);
}

/// The `Uniform` a location stands for. [`mock_shader`] hands out locations as
/// indices into `Uniform::ALL`.
fn uniform_at(location: GLint) -> Uniform {
    let index = usize::try_from(location).expect("a uniform location");
    *Uniform::ALL.get(index).expect("a valid uniform location")
}

fn read_f32(bytes: &[u8], offset: usize) -> f32 {
    f32::from_ne_bytes(bytes[offset..offset + 4].try_into().expect("an f32"))
}

/// Rebuilds the vertices from the raw bytes `GpuMesh::upload` hands to
/// `glBufferData`, keeping [`Vertex`]'s declared layout.
fn decode_vertices(bytes: &[u8]) -> Vec<Vertex> {
    bytes
        .chunks_exact(std::mem::size_of::<Vertex>())
        .map(|chunk| {
            let color = offset_of!(Vertex, color);
            Vertex {
                x: read_f32(chunk, offset_of!(Vertex, x)),
                y: read_f32(chunk, offset_of!(Vertex, y)),
                z: read_f32(chunk, offset_of!(Vertex, z)),
                u: read_f32(chunk, offset_of!(Vertex, u)),
                v: read_f32(chunk, offset_of!(Vertex, v)),
                color: chunk[color..color + 4]
                    .try_into()
                    .expect("four color bytes"),
            }
        })
        .collect()
}

fn decode_indices(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks_exact(4)
        .map(|chunk| u32::from_ne_bytes(chunk.try_into().expect("a u32")))
        .collect()
}

/// Records the GL calls the overlay modules make.
///
/// Two shader/atlas internals are deliberately not logged so the log stays the
/// overlay's own sequence: `Shader::use_program` also resets the alpha cutoff
/// through `uniform_1f`, and `Atlas::bind` is the only `bind_texture` on this
/// path, so it is logged as [`Call::AtlasBind`].
#[derive(Default)]
pub struct MockGl {
    pub log: Log,
    null: NullGl,
    next_shader: GLuint,
    pending_vertices: Vec<Vertex>,
    pending_indices: Vec<u32>,
}

impl Gl for MockGl {
    // --- calls the overlays make, recorded --------------------------------

    fn enable(&mut self, cap: GLenum) {
        push(&self.log, Call::Enable(cap));
    }

    fn disable(&mut self, cap: GLenum) {
        push(&self.log, Call::Disable(cap));
    }

    fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum) {
        push(&self.log, Call::BlendFunc(sfactor, dfactor));
    }

    fn depth_mask(&mut self, flag: GLboolean) {
        push(&self.log, Call::DepthMask(flag));
    }

    fn active_texture(&mut self, texture: GLenum) {
        push(&self.log, Call::ActiveTexture(texture));
    }

    fn bind_texture(&mut self, target: GLenum, _texture: GLuint) {
        assert_eq!(TEXTURE_2D, target);
        push(&self.log, Call::AtlasBind);
    }

    // --- the GPU mesh upload, collapsed into one `Upload` call -------------

    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
        arrays.fill(1);
    }

    fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
        for (index, buffer) in buffers.iter_mut().enumerate() {
            *buffer = index as GLuint + 1;
        }
    }

    fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
        self.null.bind_buffer(target, buffer);
    }

    fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
        self.null.buffer_data(target, data, usage);
        if target == ARRAY_BUFFER {
            self.pending_vertices = decode_vertices(data);
        } else {
            assert_eq!(ELEMENT_ARRAY_BUFFER, target);
            self.pending_indices = decode_indices(data);
        }
    }

    fn bind_vertex_array(&mut self, array: GLuint) {
        // `GpuMesh::upload` unbinds at the end; that is when the whole mesh is
        // known, so it is logged there in one call like the old shim did.
        if array == 0 && !self.pending_vertices.is_empty() {
            push(
                &self.log,
                Call::Upload {
                    vertices: std::mem::take(&mut self.pending_vertices),
                    indices: std::mem::take(&mut self.pending_indices),
                },
            );
        }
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

    fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
        self.null.draw_elements(mode, count, ty, offset);
        push(&self.log, Call::Draw);
    }

    fn delete_vertex_arrays(&mut self, arrays: &[GLuint]) {
        self.null.delete_vertex_arrays(arrays);
        push(&self.log, Call::DeinitMesh);
    }

    fn delete_buffers(&mut self, buffers: &[GLuint]) {
        self.null.delete_buffers(buffers);
    }

    // --- shader calls, recorded with the `Uniform` they target -------------

    fn create_shader(&mut self, kind: GLenum) -> GLuint {
        self.next_shader += 1;
        // Keep the kind checked against the real constants the shader uses.
        self.null.create_shader(kind);
        self.next_shader
    }

    fn shader_source(&mut self, shader: GLuint, source: &str) {
        self.null.shader_source(shader, source);
    }

    fn compile_shader(&mut self, shader: GLuint) {
        self.null.compile_shader(shader);
    }

    fn get_shader_iv(&mut self, _shader: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }

    fn get_shader_info_log(&mut self, shader: GLuint, log: &mut [u8]) -> GLsizei {
        self.null.get_shader_info_log(shader, log)
    }

    fn delete_shader(&mut self, shader: GLuint) {
        self.null.delete_shader(shader);
    }

    fn create_program(&mut self) -> GLuint {
        100
    }

    fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
        self.null.attach_shader(program, shader);
    }

    fn link_program(&mut self, program: GLuint) {
        self.null.link_program(program);
    }

    fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, params: &mut GLint) {
        *params = 1;
    }

    fn get_program_info_log(&mut self, program: GLuint, log: &mut [u8]) -> GLsizei {
        self.null.get_program_info_log(program, log)
    }

    fn get_uniform_location(&mut self, _program: GLuint, name: &str) -> GLint {
        Uniform::ALL
            .iter()
            .position(|uniform| uniform.name() == name)
            .map_or(-1, |index| index as GLint)
    }

    fn use_program(&mut self, program: GLuint) {
        self.null.use_program(program);
        push(&self.log, Call::ShaderUse);
    }

    fn delete_program(&mut self, program: GLuint) {
        self.null.delete_program(program);
    }

    fn uniform_1f(&mut self, location: GLint, value: GLfloat) {
        // `Shader::use_program` resets the alpha cutoff; that is the shader's
        // own bookkeeping, not part of the overlay sequence under test.
        self.null.uniform_1f(location, value);
    }

    fn uniform_1i(&mut self, location: GLint, value: GLint) {
        push(&self.log, Call::SetInt(uniform_at(location), value));
    }

    fn uniform_4f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat, v3: GLfloat) {
        push(
            &self.log,
            Call::SetVec4(uniform_at(location), [v0, v1, v2, v3]),
        );
    }

    fn uniform_matrix_4fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    ) {
        assert_eq!(1, count);
        assert_eq!(FALSE, transpose);
        push(
            &self.log,
            Call::SetMat4(
                uniform_at(location),
                value.try_into().expect("one 4x4 matrix"),
            ),
        );
    }

    // --- the rest of the trait: swallowed by the no-op implementation ------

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

    fn uniform_3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat) {
        self.null.uniform_3f(location, v0, v1, v2);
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

/// A real `Shader` built through the mock GL.
pub fn mock_shader(log: &Log) -> Shader {
    let mut gl = MockGl {
        log: log.clone(),
        ..MockGl::default()
    };
    Shader::init(&mut gl, "vertex source", "fragment source").expect("mock shader")
}

/// A real `Atlas` with one texture and no free-tile bookkeeping.
pub fn mock_atlas() -> Atlas {
    Atlas {
        texture: 1,
        free_tiles: TileSet::EMPTY,
        mip_levels: 0,
    }
}

/// The vertices and indices of the first uploaded mesh.
pub fn uploaded(log: &[Call]) -> (Vec<Vertex>, Vec<u32>) {
    for call in log {
        if let Call::Upload { vertices, indices } = call {
            return (vertices.clone(), indices.clone());
        }
    }
    panic!("no mesh was uploaded");
}
