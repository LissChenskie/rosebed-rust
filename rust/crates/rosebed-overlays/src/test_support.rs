//! Shared mocks for the crate's tests: one recording log that every shim
//! implementation appends to, so tests can assert the exact call sequence.

use std::cell::RefCell;
use std::rc::Rc;

use crate::shims::{
    atlas::Atlas,
    gl::{self, Boolean, Enum, Gl},
    gpu_mesh::{GpuMesh, GpuMeshBackend},
    mesh_builder::{MeshBuilder, Vertex},
    shader::{Shader, Uniform},
};

pub type Log = Rc<RefCell<Vec<Call>>>;

#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Disable(Enum),
    Enable(Enum),
    DepthMask(Boolean),
    BlendFunc(Enum, Enum),
    ActiveTexture(Enum),
    Upload {
        vertices: Vec<Vertex>,
        indices: Vec<u32>,
    },
    Draw,
    DeinitMesh,
    ShaderUse,
    SetInt(Uniform, i32),
    SetVec4(Uniform, [f32; 4]),
    SetMat4(Uniform, [f32; 16]),
    AtlasBind,
}

fn push(log: &Log, call: Call) {
    log.borrow_mut().push(call);
}

#[derive(Default)]
pub struct MockContext {
    pub log: Log,
}

impl Gl for MockContext {
    fn disable(&mut self, cap: Enum) {
        push(&self.log, Call::Disable(cap));
    }

    fn enable(&mut self, cap: Enum) {
        push(&self.log, Call::Enable(cap));
    }

    fn depth_mask(&mut self, flag: Boolean) {
        push(&self.log, Call::DepthMask(flag));
    }

    fn blend_func(&mut self, sfactor: Enum, dfactor: Enum) {
        push(&self.log, Call::BlendFunc(sfactor, dfactor));
    }

    fn active_texture(&mut self, texture: Enum) {
        push(&self.log, Call::ActiveTexture(texture));
    }
}

pub struct MockMesh {
    log: Log,
}

impl GpuMesh for MockMesh {
    fn draw(&self) {
        push(&self.log, Call::Draw);
    }

    fn deinit(self) {
        push(&self.log, Call::DeinitMesh);
    }
}

impl GpuMeshBackend for MockContext {
    type Mesh = MockMesh;

    fn upload(&mut self, mesh: &MeshBuilder) -> MockMesh {
        push(
            &self.log,
            Call::Upload {
                vertices: mesh.vertices.clone(),
                indices: mesh.indices.clone(),
            },
        );
        MockMesh {
            log: self.log.clone(),
        }
    }
}

pub struct MockShader {
    pub log: Log,
}

impl Shader for MockShader {
    fn use_program(&self) {
        push(&self.log, Call::ShaderUse);
    }

    fn set_int(&self, name: Uniform, value: gl::Int) {
        push(&self.log, Call::SetInt(name, value));
    }

    fn set_vec4(&self, name: Uniform, value: [f32; 4]) {
        push(&self.log, Call::SetVec4(name, value));
    }

    fn set_mat4(&self, name: Uniform, value: [f32; 16]) {
        push(&self.log, Call::SetMat4(name, value));
    }
}

pub struct MockAtlas {
    pub log: Log,
}

impl Atlas for MockAtlas {
    fn bind(&self) {
        push(&self.log, Call::AtlasBind);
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
