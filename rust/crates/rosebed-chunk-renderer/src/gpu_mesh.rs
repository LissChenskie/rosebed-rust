//! Port of `src/render/GpuMesh.zig`.
//!
//! A GPU mesh is one vertex array with a vertex buffer, an index buffer and the
//! element count to draw. The original talks to the generated `gl` OpenGL
//! bindings; those bindings are external and have no Rust port yet, so the GL
//! entry points sit behind the [`Gl`] trait and the constants live in [`gl`],
//! each marked `PORT-STUB:`. Where the Zig passes raw pointers and byte sizes,
//! the trait takes slices and derives the size, as a Rust GL crate would.

use rosebed_render_core::mesh_builder::{MeshBuilder, Vertex};

use self::gl::{
    ARRAY_BUFFER, ELEMENT_ARRAY_BUFFER, FALSE, FLOAT, LINES, STATIC_DRAW, TRIANGLES, TRUE,
    UNSIGNED_BYTE, UNSIGNED_INT,
};

// PORT-STUB: the `gl` bindings are generated externally (zigglgen over the
// Khronos registry) and are not ported. This module keeps the GL types and the
// constants `GpuMesh.zig` and `ChunkRenderer.zig` use, with the same names in
// the same spelling the Zig code refers to them by.
pub mod gl {
    /// `gl.uint`: GLuint.
    pub type Uint = u32;
    /// `gl.int`: GLint.
    pub type Int = i32;
    /// `gl.sizei`: GLsizei.
    pub type Sizei = i32;
    /// `gl.@"enum"`: GLenum.
    pub type Enum = u32;
    /// `gl.GLboolean`: GLboolean.
    pub type Boolean = u8;

    pub const FALSE: Boolean = 0;
    pub const TRUE: Boolean = 1;

    pub const TRIANGLES: Enum = 0x0004;
    pub const LINES: Enum = 0x0001;
    pub const ARRAY_BUFFER: Enum = 0x8892;
    pub const ELEMENT_ARRAY_BUFFER: Enum = 0x8893;
    pub const STATIC_DRAW: Enum = 0x88E4;
    pub const FLOAT: Enum = 0x1406;
    pub const UNSIGNED_BYTE: Enum = 0x1401;
    pub const UNSIGNED_INT: Enum = 0x1405;

    pub const ANY_SAMPLES_PASSED: Enum = 0x8C2F;
    pub const QUERY_RESULT_AVAILABLE: Enum = 0x8867;
    pub const QUERY_RESULT: Enum = 0x8866;
}

// PORT-STUB: the OpenGL entry points `GpuMesh.zig` and `ChunkRenderer.zig`
// call, with the same names in snake_case. A real implementation arrives with
// the Rust gl crate; tests provide mocks. `buffer_data` takes the bytes to
// upload instead of a pointer plus size, and pointer arguments become byte
// offsets.
pub trait Gl {
    // GpuMesh.zig
    fn gen_vertex_arrays(&mut self, arrays: &mut [gl::Uint]);
    fn gen_buffers(&mut self, buffers: &mut [gl::Uint]);
    fn bind_vertex_array(&mut self, array: gl::Uint);
    fn bind_buffer(&mut self, target: gl::Enum, buffer: gl::Uint);
    fn buffer_data(&mut self, target: gl::Enum, data: &[u8], usage: gl::Enum);
    fn vertex_attrib_pointer(
        &mut self,
        index: gl::Uint,
        size: gl::Int,
        type_: gl::Enum,
        normalized: gl::Boolean,
        stride: gl::Sizei,
        offset: usize,
    );
    fn enable_vertex_attrib_array(&mut self, index: gl::Uint);
    fn draw_elements(
        &mut self,
        mode: gl::Enum,
        count: gl::Sizei,
        type_: gl::Enum,
        offset: usize,
    );
    fn delete_vertex_arrays(&mut self, arrays: &[gl::Uint]);
    fn delete_buffers(&mut self, buffers: &[gl::Uint]);

    // ChunkRenderer.zig
    fn color_mask(
        &mut self,
        red: gl::Boolean,
        green: gl::Boolean,
        blue: gl::Boolean,
        alpha: gl::Boolean,
    );
    fn depth_mask(&mut self, flag: gl::Boolean);
    fn gen_queries(&mut self, ids: &mut [gl::Uint]);
    fn delete_queries(&mut self, ids: &[gl::Uint]);
    fn begin_query(&mut self, target: gl::Enum, id: gl::Uint);
    fn end_query(&mut self, target: gl::Enum);
    fn get_query_object_uiv(&mut self, id: gl::Uint, pname: gl::Enum, params: &mut gl::Uint);
}

/// One uploaded mesh: the vertex array plus its buffers and element count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuMesh {
    pub vao: gl::Uint,
    pub vbo: gl::Uint,
    pub ebo: gl::Uint,
    pub index_count: gl::Sizei,
    pub mode: gl::Enum,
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
        let mut vao: gl::Uint = 0;
        let mut vbo: gl::Uint = 0;
        let mut ebo: gl::Uint = 0;
        gl.gen_vertex_arrays(std::slice::from_mut(&mut vao));
        gl.gen_buffers(std::slice::from_mut(&mut vbo));
        gl.gen_buffers(std::slice::from_mut(&mut ebo));

        gl.bind_vertex_array(vao);

        gl.bind_buffer(ARRAY_BUFFER, vbo);
        gl.buffer_data(ARRAY_BUFFER, vertex_bytes(&mesh.vertices), STATIC_DRAW);

        gl.bind_buffer(ELEMENT_ARRAY_BUFFER, ebo);
        gl.buffer_data(ELEMENT_ARRAY_BUFFER, index_bytes(&mesh.indices), STATIC_DRAW);

        let stride: gl::Sizei = std::mem::size_of::<Vertex>() as gl::Sizei;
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
            index_count: mesh.indices.len() as gl::Sizei,
            mode: TRIANGLES,
        }
    }

    /// `GpuMesh.draw`.
    pub fn draw(&self, gl: &mut dyn Gl) {
        gl.bind_vertex_array(self.vao);
        gl.draw_elements(self.mode, self.index_count, UNSIGNED_INT, 0);
    }

    /// `GpuMesh.drawRange`: draw `count` indices starting at `first_index`.
    pub fn draw_range(&self, gl: &mut dyn Gl, first_index: usize, count: gl::Sizei) {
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
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Attrib {
        index: gl::Uint,
        size: gl::Int,
        type_: gl::Enum,
        normalized: gl::Boolean,
        stride: gl::Sizei,
        offset: usize,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Draw {
        mode: gl::Enum,
        count: gl::Sizei,
        type_: gl::Enum,
        offset: usize,
    }

    #[derive(Default)]
    struct MockGl {
        next_vao: gl::Uint,
        next_buffer: gl::Uint,
        generated_vaos: Vec<gl::Uint>,
        generated_buffers: Vec<gl::Uint>,
        bound_vaos: Vec<gl::Uint>,
        bound_buffers: Vec<(gl::Enum, gl::Uint)>,
        buffer_data: Vec<(gl::Enum, Vec<u8>, gl::Enum)>,
        attribs: Vec<Attrib>,
        enabled: Vec<gl::Uint>,
        draws: Vec<Draw>,
        deleted_vaos: Vec<gl::Uint>,
        deleted_buffers: Vec<gl::Uint>,
    }

    impl Gl for MockGl {
        fn gen_vertex_arrays(&mut self, arrays: &mut [gl::Uint]) {
            for array in arrays {
                self.next_vao += 1;
                *array = self.next_vao;
                self.generated_vaos.push(self.next_vao);
            }
        }

        fn gen_buffers(&mut self, buffers: &mut [gl::Uint]) {
            for buffer in buffers {
                self.next_buffer += 1;
                *buffer = self.next_buffer;
                self.generated_buffers.push(self.next_buffer);
            }
        }

        fn bind_vertex_array(&mut self, array: gl::Uint) {
            self.bound_vaos.push(array);
        }

        fn bind_buffer(&mut self, target: gl::Enum, buffer: gl::Uint) {
            self.bound_buffers.push((target, buffer));
        }

        fn buffer_data(&mut self, target: gl::Enum, data: &[u8], usage: gl::Enum) {
            self.buffer_data.push((target, data.to_vec(), usage));
        }

        fn vertex_attrib_pointer(
            &mut self,
            index: gl::Uint,
            size: gl::Int,
            type_: gl::Enum,
            normalized: gl::Boolean,
            stride: gl::Sizei,
            offset: usize,
        ) {
            self.attribs.push(Attrib {
                index,
                size,
                type_,
                normalized,
                stride,
                offset,
            });
        }

        fn enable_vertex_attrib_array(&mut self, index: gl::Uint) {
            self.enabled.push(index);
        }

        fn draw_elements(
            &mut self,
            mode: gl::Enum,
            count: gl::Sizei,
            type_: gl::Enum,
            offset: usize,
        ) {
            self.draws.push(Draw {
                mode,
                count,
                type_,
                offset,
            });
        }

        fn delete_vertex_arrays(&mut self, arrays: &[gl::Uint]) {
            self.deleted_vaos.extend_from_slice(arrays);
        }

        fn delete_buffers(&mut self, buffers: &[gl::Uint]) {
            self.deleted_buffers.extend_from_slice(buffers);
        }

        fn color_mask(
            &mut self,
            _red: gl::Boolean,
            _green: gl::Boolean,
            _blue: gl::Boolean,
            _alpha: gl::Boolean,
        ) {
            unimplemented!("GpuMesh never touches the color mask")
        }

        fn depth_mask(&mut self, _flag: gl::Boolean) {
            unimplemented!("GpuMesh never touches the depth mask")
        }

        fn gen_queries(&mut self, _ids: &mut [gl::Uint]) {
            unimplemented!("GpuMesh never issues queries")
        }

        fn delete_queries(&mut self, _ids: &[gl::Uint]) {
            unimplemented!("GpuMesh never issues queries")
        }

        fn begin_query(&mut self, _target: gl::Enum, _id: gl::Uint) {
            unimplemented!("GpuMesh never issues queries")
        }

        fn end_query(&mut self, _target: gl::Enum) {
            unimplemented!("GpuMesh never issues queries")
        }

        fn get_query_object_uiv(
            &mut self,
            _id: gl::Uint,
            _pname: gl::Enum,
            _params: &mut gl::Uint,
        ) {
            unimplemented!("GpuMesh never issues queries")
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

        let stride = std::mem::size_of::<Vertex>() as gl::Sizei;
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
