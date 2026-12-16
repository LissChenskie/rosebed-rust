//! Strongly typed views over the raw GL tokens.
//!
//! The [`Gl`](crate::Gl) trait itself takes raw [`GLenum`]s, exactly like the
//! Zig bindings, so it stays faithful and easy to mock. These enums are the
//! optional typed layer for callers that want exhaustive matching instead of
//! magic numbers: each one converts to its GL token with [`as_gl_enum`] and
//! back with [`TryFrom`].
//!
//! [`as_gl_enum`]: Capability::as_gl_enum

use crate::types::GLenum;

/// The error returned when a raw GL token does not name a known variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownEnum {
    /// The token that failed to convert.
    pub value: GLenum,
}

impl std::fmt::Display for UnknownEnum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown GL enum value 0x{:04X}", self.value)
    }
}

impl std::error::Error for UnknownEnum {}

macro_rules! gl_enum {
    (
        $(#[$meta:meta])*
        $name:ident {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident = $constant:ident
            ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u32)]
        pub enum $name {
            $(
                $(#[$variant_meta])*
                $variant = $crate::constants::$constant,
            )*
        }

        impl $name {
            /// The raw GL token for this value.
            pub const fn as_gl_enum(self) -> GLenum {
                self as GLenum
            }
        }

        impl From<$name> for GLenum {
            fn from(value: $name) -> GLenum {
                value.as_gl_enum()
            }
        }

        impl TryFrom<GLenum> for $name {
            type Error = UnknownEnum;

            fn try_from(value: GLenum) -> Result<Self, Self::Error> {
                match value {
                    $(
                        $crate::constants::$constant => Ok($name::$variant),
                    )*
                    other => Err(UnknownEnum { value: other }),
                }
            }
        }
    };
}

gl_enum! {
    /// A state that can be toggled with `glEnable` / `glDisable`.
    Capability {
        /// `GL_DEPTH_TEST`.
        DepthTest = DEPTH_TEST,
        /// `GL_BLEND`.
        Blend = BLEND,
        /// `GL_CULL_FACE`.
        CullFace = CULL_FACE,
        /// `GL_SCISSOR_TEST`.
        ScissorTest = SCISSOR_TEST,
        /// `GL_POLYGON_OFFSET_FILL`.
        PolygonOffsetFill = POLYGON_OFFSET_FILL,
    }
}

gl_enum! {
    /// A source or destination factor for `glBlendFunc`.
    BlendFactor {
        /// `GL_ONE`.
        One = ONE,
        /// `GL_SRC_COLOR`.
        SrcColor = SRC_COLOR,
        /// `GL_ONE_MINUS_SRC_COLOR`.
        OneMinusSrcColor = ONE_MINUS_SRC_COLOR,
        /// `GL_SRC_ALPHA`.
        SrcAlpha = SRC_ALPHA,
        /// `GL_ONE_MINUS_SRC_ALPHA`.
        OneMinusSrcAlpha = ONE_MINUS_SRC_ALPHA,
        /// `GL_DST_ALPHA`.
        DstAlpha = DST_ALPHA,
        /// `GL_DST_COLOR`.
        DstColor = DST_COLOR,
        /// `GL_ONE_MINUS_DST_COLOR`.
        OneMinusDstColor = ONE_MINUS_DST_COLOR,
    }
}

gl_enum! {
    /// A depth comparison function for `glDepthFunc`.
    DepthFunction {
        /// `GL_LEQUAL`.
        Lequal = LEQUAL,
    }
}

gl_enum! {
    /// A primitive mode for `glDrawElements`.
    PrimitiveMode {
        /// `GL_LINES`.
        Lines = LINES,
        /// `GL_TRIANGLES`.
        Triangles = TRIANGLES,
    }
}

gl_enum! {
    /// A buffer object binding target.
    BufferTarget {
        /// `GL_ARRAY_BUFFER`.
        ArrayBuffer = ARRAY_BUFFER,
        /// `GL_ELEMENT_ARRAY_BUFFER`.
        ElementArrayBuffer = ELEMENT_ARRAY_BUFFER,
    }
}

gl_enum! {
    /// A buffer object usage hint.
    BufferUsage {
        /// `GL_STATIC_DRAW`.
        StaticDraw = STATIC_DRAW,
    }
}

gl_enum! {
    /// A texture target.
    TextureTarget {
        /// `GL_TEXTURE_2D`.
        Texture2d = TEXTURE_2D,
    }
}

gl_enum! {
    /// A texture parameter name for `glTexParameteri` / `glTexParameterf`.
    TextureParameter {
        /// `GL_TEXTURE_MAG_FILTER`.
        MagFilter = TEXTURE_MAG_FILTER,
        /// `GL_TEXTURE_MIN_FILTER`.
        MinFilter = TEXTURE_MIN_FILTER,
        /// `GL_TEXTURE_WRAP_S`.
        WrapS = TEXTURE_WRAP_S,
        /// `GL_TEXTURE_WRAP_T`.
        WrapT = TEXTURE_WRAP_T,
        /// `GL_TEXTURE_MAX_LEVEL`.
        MaxLevel = TEXTURE_MAX_LEVEL,
    }
}

gl_enum! {
    /// A value for `GL_TEXTURE_MIN_FILTER`.
    MinFilter {
        /// `GL_NEAREST`.
        Nearest = NEAREST,
        /// `GL_NEAREST_MIPMAP_LINEAR`.
        NearestMipmapLinear = NEAREST_MIPMAP_LINEAR,
    }
}

gl_enum! {
    /// A value for `GL_TEXTURE_MAG_FILTER`.
    MagFilter {
        /// `GL_NEAREST`.
        Nearest = NEAREST,
        /// `GL_LINEAR`.
        Linear = LINEAR,
    }
}

gl_enum! {
    /// A texture wrap mode.
    WrapMode {
        /// `GL_CLAMP_TO_EDGE`.
        ClampToEdge = CLAMP_TO_EDGE,
        /// `GL_REPEAT`.
        Repeat = REPEAT,
    }
}

gl_enum! {
    /// A client pixel format, for `glTexImage2D` / `glReadPixels`.
    PixelFormat {
        /// `GL_RGB`.
        Rgb = RGB,
        /// `GL_RGBA`.
        Rgba = RGBA,
    }
}

gl_enum! {
    /// A client pixel type.
    PixelType {
        /// `GL_UNSIGNED_BYTE`.
        UnsignedByte = UNSIGNED_BYTE,
        /// `GL_UNSIGNED_INT`.
        UnsignedInt = UNSIGNED_INT,
        /// `GL_FLOAT`.
        Float = FLOAT,
    }
}

gl_enum! {
    /// An internal texture format.
    InternalFormat {
        /// `GL_RGBA8`.
        Rgba8 = RGBA8,
    }
}

gl_enum! {
    /// A shader stage.
    ShaderType {
        /// `GL_VERTEX_SHADER`.
        Vertex = VERTEX_SHADER,
        /// `GL_FRAGMENT_SHADER`.
        Fragment = FRAGMENT_SHADER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trips<T>(value: T)
    where
        T: Copy + std::fmt::Debug + PartialEq + Into<GLenum> + TryFrom<GLenum>,
        T::Error: std::fmt::Debug + PartialEq,
    {
        let raw: GLenum = value.into();
        assert_eq!(Ok(value), T::try_from(raw));
    }

    #[test]
    fn every_variant_round_trips_through_its_gl_token() {
        for value in [
            Capability::DepthTest,
            Capability::Blend,
            Capability::CullFace,
            Capability::ScissorTest,
            Capability::PolygonOffsetFill,
        ] {
            round_trips(value);
        }
        for value in [
            BlendFactor::One,
            BlendFactor::SrcColor,
            BlendFactor::OneMinusSrcColor,
            BlendFactor::SrcAlpha,
            BlendFactor::OneMinusSrcAlpha,
            BlendFactor::DstAlpha,
            BlendFactor::DstColor,
            BlendFactor::OneMinusDstColor,
        ] {
            round_trips(value);
        }
        round_trips(DepthFunction::Lequal);
        round_trips(PrimitiveMode::Lines);
        round_trips(PrimitiveMode::Triangles);
        round_trips(BufferTarget::ArrayBuffer);
        round_trips(BufferTarget::ElementArrayBuffer);
        round_trips(BufferUsage::StaticDraw);
        round_trips(TextureTarget::Texture2d);
        for value in [
            TextureParameter::MagFilter,
            TextureParameter::MinFilter,
            TextureParameter::WrapS,
            TextureParameter::WrapT,
            TextureParameter::MaxLevel,
        ] {
            round_trips(value);
        }
        round_trips(MinFilter::Nearest);
        round_trips(MinFilter::NearestMipmapLinear);
        round_trips(MagFilter::Nearest);
        round_trips(MagFilter::Linear);
        round_trips(WrapMode::ClampToEdge);
        round_trips(WrapMode::Repeat);
        round_trips(PixelFormat::Rgb);
        round_trips(PixelFormat::Rgba);
        round_trips(PixelType::UnsignedByte);
        round_trips(PixelType::UnsignedInt);
        round_trips(PixelType::Float);
        round_trips(InternalFormat::Rgba8);
        round_trips(ShaderType::Vertex);
        round_trips(ShaderType::Fragment);
    }

    #[test]
    fn the_typed_values_are_the_same_tokens_as_the_constants() {
        assert_eq!(Capability::DepthTest.as_gl_enum(), crate::constants::DEPTH_TEST);
        assert_eq!(
            BlendFactor::OneMinusSrcAlpha.as_gl_enum(),
            crate::constants::ONE_MINUS_SRC_ALPHA
        );
        assert_eq!(
            ShaderType::Vertex.as_gl_enum(),
            crate::constants::VERTEX_SHADER
        );
        assert_eq!(
            TextureParameter::MaxLevel.as_gl_enum(),
            crate::constants::TEXTURE_MAX_LEVEL
        );
    }

    #[test]
    fn an_unknown_token_is_rejected_with_its_value() {
        assert_eq!(
            Capability::try_from(0xDEAD_BEEF),
            Err(UnknownEnum { value: 0xDEAD_BEEF })
        );
        assert!(BlendFactor::try_from(crate::constants::TEXTURE_2D).is_err());
    }
}
