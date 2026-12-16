//! The OpenGL constants the Zig code uses.
//!
//! Every constant keeps the GL name from the C headers (`gl.TEXTURE_2D` in the
//! Zig sources), typed the way the GL headers type it: capabilities, targets,
//! formats and parameters are [`GLenum`], clear masks are [`GLbitfield`], and
//! `TRUE` / `FALSE` are [`GLboolean`].
//!
//! The set below is exactly what `rosebed-rust/src` names through `gl.`, plus
//! the anisotropic-filtering pair `Atlas.zig` defines locally and `VERSION`,
//! which the loader reads to detect a current context.

use crate::types::{GLbitfield, GLboolean, GLenum};

// --- booleans -------------------------------------------------------------

/// `GL_TRUE`.
pub const TRUE: GLboolean = 1;
/// `GL_FALSE`.
pub const FALSE: GLboolean = 0;

// --- capabilities (glEnable / glDisable) ----------------------------------

/// `GL_BLEND`.
pub const BLEND: GLenum = 0x0BE2;
/// `GL_CULL_FACE`.
pub const CULL_FACE: GLenum = 0x0B44;
/// `GL_DEPTH_TEST`.
pub const DEPTH_TEST: GLenum = 0x0B71;
/// `GL_SCISSOR_TEST`.
pub const SCISSOR_TEST: GLenum = 0x0C11;
/// `GL_POLYGON_OFFSET_FILL`.
pub const POLYGON_OFFSET_FILL: GLenum = 0x8037;

// --- clear masks (glClear) -------------------------------------------------

/// `GL_COLOR_BUFFER_BIT`.
pub const COLOR_BUFFER_BIT: GLbitfield = 0x0000_4000;
/// `GL_DEPTH_BUFFER_BIT`.
pub const DEPTH_BUFFER_BIT: GLbitfield = 0x0000_0100;

// --- blending -------------------------------------------------------------

/// `GL_ONE`.
pub const ONE: GLenum = 1;
/// `GL_SRC_COLOR`.
pub const SRC_COLOR: GLenum = 0x0300;
/// `GL_ONE_MINUS_SRC_COLOR`.
pub const ONE_MINUS_SRC_COLOR: GLenum = 0x0301;
/// `GL_SRC_ALPHA`.
pub const SRC_ALPHA: GLenum = 0x0302;
/// `GL_ONE_MINUS_SRC_ALPHA`.
pub const ONE_MINUS_SRC_ALPHA: GLenum = 0x0303;
/// `GL_DST_ALPHA`.
pub const DST_ALPHA: GLenum = 0x0304;
/// `GL_DST_COLOR`.
pub const DST_COLOR: GLenum = 0x0306;
/// `GL_ONE_MINUS_DST_COLOR`.
pub const ONE_MINUS_DST_COLOR: GLenum = 0x0307;

// --- depth ----------------------------------------------------------------

/// `GL_LEQUAL`.
pub const LEQUAL: GLenum = 0x0203;

// --- primitives -----------------------------------------------------------

/// `GL_LINES`.
pub const LINES: GLenum = 0x0001;
/// `GL_TRIANGLES`.
pub const TRIANGLES: GLenum = 0x0004;

// --- buffers --------------------------------------------------------------

/// `GL_ARRAY_BUFFER`.
pub const ARRAY_BUFFER: GLenum = 0x8892;
/// `GL_ELEMENT_ARRAY_BUFFER`.
pub const ELEMENT_ARRAY_BUFFER: GLenum = 0x8893;
/// `GL_STATIC_DRAW`.
pub const STATIC_DRAW: GLenum = 0x88E4;
/// `GL_PACK_ALIGNMENT`.
pub const PACK_ALIGNMENT: GLenum = 0x0D05;
/// `GL_UNPACK_ALIGNMENT`.
pub const UNPACK_ALIGNMENT: GLenum = 0x0CF5;

// --- texture units, targets and parameters --------------------------------

/// `GL_TEXTURE0`.
pub const TEXTURE0: GLenum = 0x84C0;
/// `GL_TEXTURE_2D`.
pub const TEXTURE_2D: GLenum = 0x0DE1;
/// `GL_TEXTURE_MAG_FILTER`.
pub const TEXTURE_MAG_FILTER: GLenum = 0x2800;
/// `GL_TEXTURE_MIN_FILTER`.
pub const TEXTURE_MIN_FILTER: GLenum = 0x2801;
/// `GL_TEXTURE_WRAP_S`.
pub const TEXTURE_WRAP_S: GLenum = 0x2802;
/// `GL_TEXTURE_WRAP_T`.
pub const TEXTURE_WRAP_T: GLenum = 0x2803;
/// `GL_TEXTURE_MAX_LEVEL`.
pub const TEXTURE_MAX_LEVEL: GLenum = 0x813D;
/// `GL_CLAMP_TO_EDGE`.
pub const CLAMP_TO_EDGE: GLenum = 0x812F;
/// `GL_REPEAT`.
pub const REPEAT: GLenum = 0x2901;
/// `GL_NEAREST`.
pub const NEAREST: GLenum = 0x2600;
/// `GL_LINEAR`.
pub const LINEAR: GLenum = 0x2601;
/// `GL_NEAREST_MIPMAP_LINEAR`.
pub const NEAREST_MIPMAP_LINEAR: GLenum = 0x2702;

// --- pixel formats and types ----------------------------------------------

/// `GL_RGB`.
pub const RGB: GLenum = 0x1907;
/// `GL_RGBA`.
pub const RGBA: GLenum = 0x1908;
/// `GL_RGBA8`.
pub const RGBA8: GLenum = 0x8058;
/// `GL_UNSIGNED_BYTE`.
pub const UNSIGNED_BYTE: GLenum = 0x1401;
/// `GL_UNSIGNED_INT`.
pub const UNSIGNED_INT: GLenum = 0x1405;
/// `GL_FLOAT`.
pub const FLOAT: GLenum = 0x1406;

// --- shaders and programs -------------------------------------------------

/// `GL_VERTEX_SHADER`.
pub const VERTEX_SHADER: GLenum = 0x8B31;
/// `GL_FRAGMENT_SHADER`.
pub const FRAGMENT_SHADER: GLenum = 0x8B30;
/// `GL_COMPILE_STATUS`.
pub const COMPILE_STATUS: GLenum = 0x8B81;
/// `GL_LINK_STATUS`.
pub const LINK_STATUS: GLenum = 0x8B82;

// --- queries --------------------------------------------------------------

/// `GL_ANY_SAMPLES_PASSED`.
pub const ANY_SAMPLES_PASSED: GLenum = 0x8C2F;
/// `GL_QUERY_RESULT`.
pub const QUERY_RESULT: GLenum = 0x8866;
/// `GL_QUERY_RESULT_AVAILABLE`.
pub const QUERY_RESULT_AVAILABLE: GLenum = 0x8867;

// --- strings --------------------------------------------------------------

/// `GL_EXTENSIONS`.
pub const EXTENSIONS: GLenum = 0x1F03;
/// `GL_NUM_EXTENSIONS`.
pub const NUM_EXTENSIONS: GLenum = 0x821D;
/// `GL_VERSION`; read by the loader to detect a current context.
pub const VERSION: GLenum = 0x1F02;

// --- anisotropic filtering (defined locally in `Atlas.zig`) ---------------

/// `GL_TEXTURE_MAX_ANISOTROPY_EXT`.
pub const TEXTURE_MAX_ANISOTROPY_EXT: GLenum = 0x84FE;
/// `GL_MAX_TEXTURE_MAX_ANISOTROPY_EXT`.
pub const MAX_TEXTURE_MAX_ANISOTROPY_EXT: GLenum = 0x84FF;

#[cfg(test)]
mod tests {
    use super::*;

    /// Cross-check our values against the constants `glow` ships (which come
    /// straight from the Khronos registry). Every constant must agree.
    macro_rules! check_against_glow {
        ($($ours:ident == $theirs:ident),* $(,)?) => {
            $(
                assert_eq!(
                    $ours as u32,
                    glow::$theirs as u32,
                    concat!("constant mismatch: ", stringify!($ours)),
                );
            )*
        };
    }

    #[test]
    fn every_constant_matches_the_khronos_value() {
        check_against_glow! {
            TRUE == TRUE,
            FALSE == FALSE,
            BLEND == BLEND,
            CULL_FACE == CULL_FACE,
            DEPTH_TEST == DEPTH_TEST,
            SCISSOR_TEST == SCISSOR_TEST,
            POLYGON_OFFSET_FILL == POLYGON_OFFSET_FILL,
            COLOR_BUFFER_BIT == COLOR_BUFFER_BIT,
            DEPTH_BUFFER_BIT == DEPTH_BUFFER_BIT,
            ONE == ONE,
            SRC_COLOR == SRC_COLOR,
            ONE_MINUS_SRC_COLOR == ONE_MINUS_SRC_COLOR,
            SRC_ALPHA == SRC_ALPHA,
            ONE_MINUS_SRC_ALPHA == ONE_MINUS_SRC_ALPHA,
            DST_ALPHA == DST_ALPHA,
            DST_COLOR == DST_COLOR,
            ONE_MINUS_DST_COLOR == ONE_MINUS_DST_COLOR,
            LEQUAL == LEQUAL,
            LINES == LINES,
            TRIANGLES == TRIANGLES,
            ARRAY_BUFFER == ARRAY_BUFFER,
            ELEMENT_ARRAY_BUFFER == ELEMENT_ARRAY_BUFFER,
            STATIC_DRAW == STATIC_DRAW,
            PACK_ALIGNMENT == PACK_ALIGNMENT,
            UNPACK_ALIGNMENT == UNPACK_ALIGNMENT,
            TEXTURE0 == TEXTURE0,
            TEXTURE_2D == TEXTURE_2D,
            TEXTURE_MAG_FILTER == TEXTURE_MAG_FILTER,
            TEXTURE_MIN_FILTER == TEXTURE_MIN_FILTER,
            TEXTURE_WRAP_S == TEXTURE_WRAP_S,
            TEXTURE_WRAP_T == TEXTURE_WRAP_T,
            TEXTURE_MAX_LEVEL == TEXTURE_MAX_LEVEL,
            CLAMP_TO_EDGE == CLAMP_TO_EDGE,
            REPEAT == REPEAT,
            NEAREST == NEAREST,
            LINEAR == LINEAR,
            NEAREST_MIPMAP_LINEAR == NEAREST_MIPMAP_LINEAR,
            RGB == RGB,
            RGBA == RGBA,
            RGBA8 == RGBA8,
            UNSIGNED_BYTE == UNSIGNED_BYTE,
            UNSIGNED_INT == UNSIGNED_INT,
            FLOAT == FLOAT,
            VERTEX_SHADER == VERTEX_SHADER,
            FRAGMENT_SHADER == FRAGMENT_SHADER,
            COMPILE_STATUS == COMPILE_STATUS,
            LINK_STATUS == LINK_STATUS,
            ANY_SAMPLES_PASSED == ANY_SAMPLES_PASSED,
            QUERY_RESULT == QUERY_RESULT,
            QUERY_RESULT_AVAILABLE == QUERY_RESULT_AVAILABLE,
            EXTENSIONS == EXTENSIONS,
            NUM_EXTENSIONS == NUM_EXTENSIONS,
            VERSION == VERSION,
            TEXTURE_MAX_ANISOTROPY_EXT == TEXTURE_MAX_ANISOTROPY_EXT,
            MAX_TEXTURE_MAX_ANISOTROPY_EXT == MAX_TEXTURE_MAX_ANISOTROPY_EXT,
        }
    }

    #[test]
    fn booleans_and_masks_keep_their_gl_types() {
        assert_eq!(TRUE, 1u8);
        assert_eq!(FALSE, 0u8);
        assert_eq!(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT, 0x0000_4100u32);
    }
}
