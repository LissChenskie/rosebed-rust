//! Port of `src/render/GpuMesh.zig`.
//!
//! A GPU mesh is one vertex array with a vertex buffer, an index buffer and the
//! element count to draw. The GL entry points come from the workspace
//! [`rosebed_gl::Gl`] trait; where the Zig passes raw pointers and byte sizes,
//! the trait takes slices and derives the size, as a Rust GL crate would.

use rosebed_gl::constants::{
    ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER, FALSE, FLOAT, LINES, STATIC_DRAW, TRIANGLES, TRUE,
    UNSIGNED_BYTE, UNSIGNED_INT,
};
use rosebed_gl::{GLenum, GLsizei, GLuint, Gl};
use rosebed_render_core::mesh_builder::{MeshBuilder, Vertex};

/// One uploaded mesh: the vertex array plus its buffers and element count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuMesh {
    pub vao: GLuint,
    pub vbo: GLuint,
    pub ebo: GLuint,
    pub index_count: GLsizei,
    pub mode: GLenum,
}

impl Default for GpuMesh {
    fn default() -> Self {
        GpuMesh {
            vao: 0,
            vbo: 0,
            ebo: 0,
            index_count: 0,
            mode: TRIANGLES,
        }
    }
}

/// The vertices as raw bytes, the way the GL upload wants them.
fn vertex_bytes(vertices: &[Vertex]) -> &[u8] {
    // SAFETY: `Vertex` is `repr(C)` and holds only `f32`s and a `[u8; 4]`, so
    // every byte of the slice is initialized and any bit pattern is valid.
    unsafe {
        std::slice::from_raw_parts(vertices.as_ptr().cast::<u8>(), std::mem::size_of_val(vertices))
    }
}

/// The indices as raw bytes, the way the GL upload wants them.
fn index_bytes(indices: &[u32]) -> &[u8] {
    // SAFETY: `u32` has no padding and every bit pattern is valid.
    unsafe {
        std::slice::from_raw_parts(indices.as_ptr().cast::<u8>(), std::mem::size_of_val(indices))
    }
}

impl GpuMesh {
    /// `GpuMesh.uploadLines`: upload, then switch the primitive mode.
    pub fn upload_lines(gl: &mut dyn Gl, mesh: &MeshBuilder) -> GpuMesh {
        let mut uploaded = GpuMesh::upload(gl, mesh);
        uploaded.mode = LINES;
        uploaded
    }

    /// `GpuMesh.upload`: create the vertex array and both buffers, upload the
    /// mesh data and describe the vertex layout (position, uv, color).
    pub fn upload(gl: &mut dyn Gl, mesh: &MeshBuilder) -> GpuMesh {
        let mut vao: GLuint = 0;
        let mut vbo: GLuint = 0;
        let mut ebo: GLuint = 0;
        gl.gen_vertex_arrays(std::slice::from_mut(&mut vao));
        gl.gen_buffers(std::slice::from_mut(&mut vbo));
        gl.gen_buffers(std::slice::from_mut(&mut ebo));

        gl.bind_vertex_array(vao);

        gl.bind_buffer(ARRAY_BUFFER, vbo);
        gl.buffer_data(ARRAY_BUFFER, vertex_bytes(&mesh.vertices), STATIC_DRAW);

        gl.bind_buffer(ELEMENT_ARRAY_BUFFER, ebo);
        gl.buffer_data(ELEMENT_ARRAY_BUFFER, index_bytes(&mesh.indices), STATIC_DRAW);

        let stride: GLsizei = std::mem::size_of::<Vertex>() as GLsizei;
        gl.vertex_attrib_pointer(
            0,
            3,
            FLOAT,
            FALSE,
            stride,
            std::mem::offset_of!(Vertex, x),
        );
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer(
            1,
            2,
            FLOAT,
            FALSE,
            stride,
            std::mem::offset_of!(Vertex, u),
        );
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer(
            2,
            4,
            UNSIGNED_BYTE,
            TRUE,
            stride,
            std::mem::offset_of!(Vertex, color),
        );
        gl.enable_vertex_attrib_array(2);

        gl.bind_vertex_array(0);

        GpuMesh {
            vao,
            vbo,
            ebo,
            index_count: mesh.indices.len() as GLsizei,
            mode: TRIANGLES,
        }
    }

    /// `GpuMesh.draw`.
    pub fn draw(&self, gl: &mut dyn Gl) {
        gl.bind_vertex_array(self.vao);
        gl.draw_elements(self.mode, self.index_count, UNSIGNED_INT, 0);
    }

    /// `GpuMesh.drawRange`: draw `count` indices starting at `first_index`.
    pub fn draw_range(&self, gl: &mut dyn Gl, first_index: usize, count: GLsizei) {
        gl.bind_vertex_array(self.vao);
        gl.draw_elements(
            self.mode,
            count,
            UNSIGNED_INT,
            first_index * std::mem::size_of::<u32>(),
        );
    }

    /// `GpuMesh.deinit`: delete the vertex array and both buffers.
    pub fn deinit(&self, gl: &mut dyn Gl) {
        gl.delete_vertex_arrays(std::slice::from_ref(&self.vao));
        gl.delete_buffers(std::slice::from_ref(&self.vbo));
        gl.delete_buffers(std::slice::from_ref(&self.ebo));
    }
}

#[cfg(test)]
mod tests {
    use rosebed_gl::{GLbitfield, GLboolean, GLfloat, GLint};

    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Attrib {
        index: GLuint,
        size: GLint,
        type_: GLenum,
        normalized: GLboolean,
        stride: GLsizei,
        offset: usize,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Draw {
        mode: GLenum,
        count: GLsizei,
        type_: GLenum,
        offset: usize,
    }

    #[derive(Default)]
    struct MockGl {
        next_vao: GLuint,
        next_buffer: GLuint,
        generated_vaos: Vec<GLuint>,
        generated_buffers: Vec<GLuint>,
        bound_vaos: Vec<GLuint>,
        bound_buffers: Vec<(GLenum, GLuint)>,
        buffer_data: Vec<(GLenum, Vec<u8>, GLenum)>,
        attribs: Vec<Attrib>,
        enabled: Vec<GLuint>,
        draws: Vec<Draw>,
        deleted_vaos: Vec<GLuint>,
        deleted_buffers: Vec<GLuint>,
    }

    impl Gl for MockGl {
        fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]) {
            for array in arrays {
                self.next_vao += 1;
                *array = self.next_vao;
                self.generated_vaos.push(self.next_vao);
            }
        }

        fn gen_buffers(&mut self, buffers: &mut [GLuint]) {
            for buffer in buffers {
                self.next_buffer += 1;
                *buffer = self.next_buffer;
                self.generated_buffers.push(self.next_buffer);
            }
        }

        fn bind_vertex_array(&mut self, array: GLuint) {
            self.bound_vaos.push(array);
        }

        fn bind_buffer(&mut self, target: GLenum, buffer: GLuint) {
            self.bound_buffers.push((target, buffer));
        }

        fn buffer_data(&mut self, target: GLenum, data: &[u8], usage: GLenum) {
            self.buffer_data.push((target, data.to_vec(), usage));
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
            self.attribs.push(Attrib {
                index,
                size,
                type_: ty,
                normalized,
                stride,
                offset,
            });
        }

        fn enable_vertex_attrib_array(&mut self, index: GLuint) {
            self.enabled.push(index);
        }

        fn draw_elements(&mut self, mode: GLenum, count: GLsizei, ty: GLenum, offset: usize) {
            self.draws.push(Draw {
                mode,
                count,
                type_: ty,
                offset,
            });
        }

        fn delete_vertex_arrays(&mut self, arrays: &[GLuint]) {
            self.deleted_vaos.extend_from_slice(arrays);
        }

        fn delete_buffers(&mut self, buffers: &[GLuint]) {
            self.deleted_buffers.extend_from_slice(buffers);
        }

        // --- the rest of the trait: GpuMesh never calls these --------------

        fn enable(&mut self, _cap: GLenum) {
            unreachable!()
        }
        fn disable(&mut self, _cap: GLenum) {
            unreachable!()
        }
        fn blend_func(&mut self, _sfactor: GLenum, _dfactor: GLenum) {
            unreachable!()
        }
        fn depth_func(&mut self, _func: GLenum) {
            unreachable!()
        }
        fn depth_mask(&mut self, _flag: GLboolean) {
            unreachable!()
        }
        fn color_mask(
            &mut self,
            _red: GLboolean,
            _green: GLboolean,
            _blue: GLboolean,
            _alpha: GLboolean,
        ) {
            unreachable!()
        }
        fn line_width(&mut self, _width: GLfloat) {
            unreachable!()
        }
        fn polygon_offset(&mut self, _factor: GLfloat, _units: GLfloat) {
            unreachable!()
        }
        fn scissor(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {
            unreachable!()
        }
        fn viewport(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {
            unreachable!()
        }
        fn clear_color(
            &mut self,
            _red: GLfloat,
            _green: GLfloat,
            _blue: GLfloat,
            _alpha: GLfloat,
        ) {
            unreachable!()
        }
        fn clear(&mut self, _mask: GLbitfield) {
            unreachable!()
        }
        fn pixel_store_i(&mut self, _pname: GLenum, _param: GLint) {
            unreachable!()
        }

        fn gen_textures(&mut self, _textures: &mut [GLuint]) {
            unreachable!()
        }
        fn delete_textures(&mut self, _textures: &[GLuint]) {
            unreachable!()
        }
        fn bind_texture(&mut self, _target: GLenum, _texture: GLuint) {
            unreachable!()
        }
        fn active_texture(&mut self, _texture: GLenum) {
            unreachable!()
        }
        fn tex_parameter_i(&mut self, _target: GLenum, _pname: GLenum, _param: GLint) {
            unreachable!()
        }
        fn tex_parameter_f(&mut self, _target: GLenum, _pname: GLenum, _param: GLfloat) {
            unreachable!()
        }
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
            unreachable!()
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
            unreachable!()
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
            unreachable!()
        }

        fn gen_queries(&mut self, _ids: &mut [GLuint]) {
            unreachable!()
        }
        fn delete_queries(&mut self, _ids: &[GLuint]) {
            unreachable!()
        }
        fn begin_query(&mut self, _target: GLenum, _id: GLuint) {
            unreachable!()
        }
        fn end_query(&mut self, _target: GLenum) {
            unreachable!()
        }
        fn get_query_object_uiv(&mut self, _id: GLuint, _pname: GLenum, _params: &mut GLuint) {
            unreachable!()
        }

        fn create_shader(&mut self, _kind: GLenum) -> GLuint {
            unreachable!()
        }
        fn shader_source(&mut self, _shader: GLuint, _source: &str) {
            unreachable!()
        }
        fn compile_shader(&mut self, _shader: GLuint) {
            unreachable!()
        }
        fn get_shader_iv(&mut self, _shader: GLuint, _pname: GLenum, _params: &mut GLint) {
            unreachable!()
        }
        fn get_shader_info_log(&mut self, _shader: GLuint, _log: &mut [u8]) -> GLsizei {
            unreachable!()
        }
        fn delete_shader(&mut self, _shader: GLuint) {
            unreachable!()
        }
        fn create_program(&mut self) -> GLuint {
            unreachable!()
        }
        fn attach_shader(&mut self, _program: GLuint, _shader: GLuint) {
            unreachable!()
        }
        fn link_program(&mut self, _program: GLuint) {
            unreachable!()
        }
        fn get_program_iv(&mut self, _program: GLuint, _pname: GLenum, _params: &mut GLint) {
            unreachable!()
        }
        fn get_program_info_log(&mut self, _program: GLuint, _log: &mut [u8]) -> GLsizei {
            unreachable!()
        }
        fn get_uniform_location(&mut self, _program: GLuint, _name: &str) -> GLint {
            unreachable!()
        }
        fn use_program(&mut self, _program: GLuint) {
            unreachable!()
        }
        fn delete_program(&mut self, _program: GLuint) {
            unreachable!()
        }

        fn uniform_1f(&mut self, _location: GLint, _v0: GLfloat) {
            unreachable!()
        }
        fn uniform_1i(&mut self, _location: GLint, _v0: GLint) {
            unreachable!()
        }
        fn uniform_3f(&mut self, _location: GLint, _v0: GLfloat, _v1: GLfloat, _v2: GLfloat) {
            unreachable!()
        }
        fn uniform_4f(
            &mut self,
            _location: GLint,
            _v0: GLfloat,
            _v1: GLfloat,
            _v2: GLfloat,
            _v3: GLfloat,
        ) {
            unreachable!()
        }
        fn uniform_matrix_4fv(
            &mut self,
            _location: GLint,
            _count: GLsizei,
            _transpose: GLboolean,
            _value: &[GLfloat],
        ) {
            unreachable!()
        }

        fn get_integerv(&mut self, _pname: GLenum, _data: &mut [GLint]) {
            unreachable!()
        }
        fn get_floatv(&mut self, _pname: GLenum, _data: &mut [GLfloat]) {
            unreachable!()
        }
        fn get_string_i(&mut self, _name: GLenum, _index: GLuint) -> Option<String> {
            unreachable!()
        }
    }

    const FACE: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    #[test]
    fn upload_binds_the_buffers_and_describes_the_vertex_layout() {
        let mut gl = MockGl::default();
        let mut mesh = MeshBuilder::default();
        mesh.quad(FACE, UV, [10, 20, 30, 40]);

        let gpu = GpuMesh::upload(&mut gl, &mesh);

        assert_eq!(1, gpu.vao);
        assert_eq!(1, gpu.vbo);
        assert_eq!(2, gpu.ebo);
        assert_eq!(6, gpu.index_count);
        assert_eq!(TRIANGLES, gpu.mode);
        assert_eq!(vec![1], gl.generated_vaos);
        assert_eq!(vec![1, 2], gl.generated_buffers);
        assert_eq!(vec![1, 0], gl.bound_vaos);
        assert_eq!(
            vec![(ARRAY_BUFFER, 1), (ELEMENT_ARRAY_BUFFER, 2)],
            gl.bound_buffers
        );

        assert_eq!(ARRAY_BUFFER, gl.buffer_data[0].0);
        assert_eq!(4 * std::mem::size_of::<Vertex>(), gl.buffer_data[0].1.len());
        assert_eq!(STATIC_DRAW, gl.buffer_data[0].2);
        assert_eq!(ELEMENT_ARRAY_BUFFER, gl.buffer_data[1].0);
        assert_eq!(6 * std::mem::size_of::<u32>(), gl.buffer_data[1].1.len());
        assert_eq!(STATIC_DRAW, gl.buffer_data[1].2);

        let stride = std::mem::size_of::<Vertex>() as GLsizei;
        assert_eq!(
            vec![
                Attrib {
                    index: 0,
                    size: 3,
                    type_: FLOAT,
                    normalized: FALSE,
                    stride,
                    offset: 0,
                },
                Attrib {
                    index: 1,
                    size: 2,
                    type_: FLOAT,
                    normalized: FALSE,
                    stride,
                    offset: 12,
                },
                Attrib {
                    index: 2,
                    size: 4,
                    type_: UNSIGNED_BYTE,
                    normalized: TRUE,
                    stride,
                    offset: 20,
                },
            ],
            gl.attribs
        );
        assert_eq!(vec![0, 1, 2], gl.enabled);
    }

    #[test]
    fn upload_lines_switches_the_primitive_mode_to_lines() {
        let mut gl = MockGl::default();
        let mut mesh = MeshBuilder::default();
        mesh.line([0.0; 3], [1.0; 3], [255; 4]);

        let gpu = GpuMesh::upload_lines(&mut gl, &mesh);

        assert_eq!(LINES, gpu.mode);
        assert_eq!(2, gpu.index_count);
    }

    #[test]
    fn draw_range_offsets_the_element_pointer_by_the_first_index() {
        let mut gl = MockGl::default();
        let mut mesh = MeshBuilder::default();
        mesh.quad(FACE, UV, [255, 255, 255, 255]);
        mesh.quad(FACE, UV, [255, 255, 255, 255]);
        let gpu = GpuMesh::upload(&mut gl, &mesh);

        gpu.draw_range(&mut gl, 6, 6);

        assert_eq!(
            vec![Draw {
                mode: TRIANGLES,
                count: 6,
                type_: UNSIGNED_INT,
                offset: 6 * std::mem::size_of::<u32>(),
            }],
            gl.draws
        );
    }

    #[test]
    fn deinit_deletes_the_vertex_array_and_both_buffers() {
        let mut gl = MockGl::default();
        let mut mesh = MeshBuilder::default();
        mesh.quad(FACE, UV, [255, 255, 255, 255]);
        let gpu = GpuMesh::upload(&mut gl, &mesh);

        gpu.deinit(&mut gl);

        assert_eq!(vec![gpu.vao], gl.deleted_vaos);
        assert_eq!(vec![gpu.vbo, gpu.ebo], gl.deleted_buffers);
    }
}
