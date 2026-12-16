//! PORT-STUB: stands in for the `gl` binding (OpenGL) that
//! `src/render/Atlas.zig` and `src/render/TextureFx.zig` import.
//!
//! Only the entry points and constants those two files name are declared
//! here, and they are no-ops: the real OpenGL binding is an external
//! dependency that must become a Rust crate later. Every signature follows
//! the OpenGL C shape the Zig binding exposes.

#![allow(non_snake_case, non_upper_case_globals)]

pub type Int = i32;
pub type Uint = u32;
pub type Sizei = i32;
pub type Enum = u32;
pub type Boolean = u8;

pub const TEXTURE_2D: Enum = 0x0DE1;
pub const RGBA: Enum = 0x1908;
pub const UNSIGNED_BYTE: Enum = 0x1401;
pub const RGBA8: Enum = 0x8058;
pub const CLAMP_TO_EDGE: Enum = 0x812F;
pub const REPEAT: Enum = 0x2901;
pub const NEAREST: Enum = 0x2600;
pub const LINEAR: Enum = 0x2601;
pub const TEXTURE_MIN_FILTER: Enum = 0x2801;
pub const TEXTURE_MAG_FILTER: Enum = 0x2800;
pub const TEXTURE_WRAP_S: Enum = 0x2802;
pub const TEXTURE_WRAP_T: Enum = 0x2803;
pub const TEXTURE_MAX_LEVEL: Enum = 0x813D;
pub const NEAREST_MIPMAP_LINEAR: Enum = 0x2702;
pub const NUM_EXTENSIONS: Enum = 0x821D;
pub const EXTENSIONS: Enum = 0x1F03;

/// `gl.TexSubImage2D`.
pub fn TexSubImage2D(
    _target: Enum,
    _level: Int,
    _xoffset: Int,
    _yoffset: Int,
    _width: Sizei,
    _height: Sizei,
    _format: Enum,
    _type: Enum,
    _pixels: &[u8],
) {
}

/// `gl.TexImage2D`.
pub fn TexImage2D(
    _target: Enum,
    _level: Int,
    _internalformat: Int,
    _width: Sizei,
    _height: Sizei,
    _border: Int,
    _format: Enum,
    _type: Enum,
    _pixels: Option<&[u8]>,
) {
}

/// `gl.TexParameteri`.
pub fn TexParameteri(_target: Enum, _pname: Enum, _param: Int) {}

/// `gl.TexParameterf`.
pub fn TexParameterf(_target: Enum, _pname: Enum, _param: f32) {}

/// `gl.BindTexture`.
pub fn BindTexture(_target: Enum, _texture: Uint) {}

/// `gl.GenTextures`.
pub fn GenTextures(_n: Sizei, textures: Option<&mut [Uint]>) {
    if let Some(textures) = textures {
        for texture in textures {
            *texture = 0;
        }
    }
}

/// `gl.DeleteTextures`.
pub fn DeleteTextures(_n: Sizei, _textures: &[Uint]) {}

/// `gl.GetIntegerv`.
pub fn GetIntegerv(_pname: Enum, _data: &mut Int) {}

/// `gl.GetFloatv`.
pub fn GetFloatv(_pname: Enum, _data: &mut f32) {}

/// `gl.GetStringi`.
pub fn GetStringi(_name: Enum, _index: Uint) -> Option<&'static [u8]> {
    None
}
