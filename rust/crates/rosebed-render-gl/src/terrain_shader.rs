//! Port of `src/render/terrain_shader.zig`.
//!
//! The two GLSL sources are embedded verbatim (copies of
//! `src/render/shaders/terrain.vert` / `.frag`) and their first line - the
//! `#version` directive - is replaced with the header for the target: desktop
//! OpenGL 3.3 core, or OpenGL ES 3.0 with precision qualifiers on GLES
//! platforms (Emscripten, Android, iOS). Zig does this at comptime; Rust builds
//! the strings at runtime because concatenating static strings is not a const
//! operation without an extra crate.

use rosebed_gl::Gl;

use crate::shader::{Shader, ShaderError};

/// `@embedFile("shaders/terrain.vert")`.
pub const TERRAIN_VERT: &str = include_str!("../shaders/terrain.vert");
/// `@embedFile("shaders/terrain.frag")`.
pub const TERRAIN_FRAG: &str = include_str!("../shaders/terrain.frag");

pub const VERTEX_HEADER: &str = "#version 330 core\n";
pub const VERTEX_HEADER_GLES: &str = "#version 300 es\n";
pub const FRAGMENT_HEADER: &str = "#version 330 core\n";
pub const FRAGMENT_HEADER_GLES: &str =
    "#version 300 es\nprecision highp float;\nprecision highp sampler2D;\n";

/// `gles` in the original. The Zig check is on the target OS (Emscripten, iOS)
/// and ABI (Android, both `android` and `androideabi`); in Rust every Android
/// target spells that `target_os = "android"`.
pub const GLES: bool = cfg!(any(
    target_os = "emscripten",
    target_os = "android",
    target_os = "ios",
));

/// `retarget`: drop the first line of `source` and prepend `header`.
pub fn retarget(source: &str, header: &str) -> String {
    let newline = source
        .find('\n')
        .expect("shader source has a version line");
    let mut out = String::with_capacity(header.len() + source.len() - newline - 1);
    out.push_str(header);
    out.push_str(&source[newline + 1..]);
    out
}

pub fn vertex_source() -> String {
    retarget(
        TERRAIN_VERT,
        if GLES {
            VERTEX_HEADER_GLES
        } else {
            VERTEX_HEADER
        },
    )
}

pub fn fragment_source() -> String {
    retarget(
        TERRAIN_FRAG,
        if GLES {
            FRAGMENT_HEADER_GLES
        } else {
            FRAGMENT_HEADER
        },
    )
}

pub fn init(gl: &mut dyn Gl) -> Result<Shader, ShaderError> {
    Shader::init(gl, &vertex_source(), &fragment_source())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retarget_swaps_the_version_line_and_keeps_the_body() {
        let source = "#version 330 core\nlayout(location = 0) in vec3 in_pos;\n";
        assert_eq!(
            retarget(source, "#version 300 es\n"),
            "#version 300 es\nlayout(location = 0) in vec3 in_pos;\n"
        );
    }

    #[test]
    fn retarget_is_identity_for_the_desktop_headers_the_files_already_use() {
        assert_eq!(retarget(TERRAIN_VERT, VERTEX_HEADER), TERRAIN_VERT);
        assert_eq!(retarget(TERRAIN_FRAG, FRAGMENT_HEADER), TERRAIN_FRAG);
    }

    #[test]
    fn gles_fragment_header_adds_the_precision_qualifiers() {
        let source = retarget(TERRAIN_FRAG, FRAGMENT_HEADER_GLES);
        assert!(source.starts_with(
            "#version 300 es\nprecision highp float;\nprecision highp sampler2D;\n"
        ));
        assert!(source.contains("uniform sampler2D u_atlas;"));
        assert!(source.contains("uniform float u_alpha_cutoff;"));
    }

    #[test]
    fn the_sources_use_the_header_of_the_current_platform() {
        let vertex = vertex_source();
        let fragment = fragment_source();
        if GLES {
            assert!(vertex.starts_with("#version 300 es\n"));
            assert!(fragment.starts_with(
                "#version 300 es\nprecision highp float;\nprecision highp sampler2D;\n"
            ));
        } else {
            assert_eq!(vertex, TERRAIN_VERT);
            assert_eq!(fragment, TERRAIN_FRAG);
        }
    }

    #[test]
    fn the_embedded_sources_declare_the_uniforms_the_shader_wrapper_expects() {
        use crate::shader::Uniform;

        for uniform in Uniform::ALL {
            let name = uniform.name();
            assert!(
                TERRAIN_VERT.contains(name) || TERRAIN_FRAG.contains(name),
                "uniform {name} is not declared in either terrain shader"
            );
        }
    }
}
