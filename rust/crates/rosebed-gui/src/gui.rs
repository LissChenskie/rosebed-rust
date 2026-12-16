//! Port of `src/render/gui.zig`.
//!
//! Port conventions shared with the rest of `rust/`:
//! - `gpa: std.mem.Allocator` parameters are not carried over; Rust mesh
//!   memory is a `Vec` and `deinit` is `Drop`.
//! - The generated `gl` OpenGL bindings are not ported, so the functions that
//!   call them take a `&mut dyn gl::Gl` (see the shim below).
//! - Fonts are passed by reference (`&Font`) because the original struct is a
//!   256-byte table copied by value in Zig.

use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// Local shims for dependencies that are not ported yet.
// ---------------------------------------------------------------------------

// PORT-STUB: `MeshBuilder` (src/render/MeshBuilder.zig) is ported in
// rosebed-render-core, but this standalone crate only depends on rosebed-core,
// so the subset gui.zig uses is repeated here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    pub color: [u8; 4],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> MeshBuilder {
        MeshBuilder::default()
    }

    pub fn quad_shaded(
        &mut self,
        positions: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        colors: [[u8; 4]; 4],
    ) {
        let base = u32::try_from(self.vertices.len()).expect("vertex count exceeds u32");
        for index in 0..4 {
            self.vertices.push(Vertex {
                x: positions[index][0],
                y: positions[index][1],
                z: positions[index][2],
                u: uvs[index][0],
                v: uvs[index][1],
                color: colors[index],
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
        self.quad_shaded(positions, uvs, [color; 4]);
    }

    /// Mirrors the original's explicit teardown; Rust would drop the buffers.
    pub fn deinit(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }
}

// PORT-STUB: the generated `gl` OpenGL bindings are not ported. Only the entry
// points gui.zig reaches are declared here, behind a trait.
pub mod gl {
    pub const DEPTH_TEST: u32 = 0x0B71;
    pub const BLEND: u32 = 0x0BE2;
    pub const SRC_ALPHA: u32 = 0x0302;
    pub const ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
    pub const TEXTURE0: u32 = 0x84C0;
    pub const TEXTURE_2D: u32 = 0x0DE1;
    pub const FALSE: u8 = 0;

    pub trait Gl {
        fn disable(&mut self, cap: u32);
        fn enable(&mut self, cap: u32);
        fn blend_func(&mut self, sfactor: u32, dfactor: u32);
        fn active_texture(&mut self, texture: u32);
        fn bind_texture(&mut self, target: u32, texture: u32);
        fn use_program(&mut self, program: u32);
        fn uniform_1i(&mut self, location: i32, value: i32);
        fn uniform_1f(&mut self, location: i32, value: f32);
        fn uniform_4f(&mut self, location: i32, v0: f32, v1: f32, v2: f32, v3: f32);
        fn uniform_matrix_4fv(
            &mut self,
            location: i32,
            count: i32,
            transpose: u8,
            value: &[f32; 16],
        );
    }
}

use gl::{BLEND, DEPTH_TEST, FALSE, ONE_MINUS_SRC_ALPHA, SRC_ALPHA, TEXTURE_2D, TEXTURE0};

// PORT-STUB: `Atlas` (src/render/Atlas.zig) is not ported. The tile UV math is
// pure and mirrored here; the GL texture handle is kept as an id.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    pub texture: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Uv {
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
}

impl Atlas {
    pub const TILES_PER_ROW: u8 = 16;
    pub const TILE_PIXELS: u8 = 16;
    pub const TILE_COUNT: usize = 256;

    pub fn tile_uv(index: u8) -> Uv {
        let tile_size: f32 = 1.0 / f32::from(Self::TILES_PER_ROW);
        let col = f32::from(index % Self::TILES_PER_ROW);
        let row = f32::from(index / Self::TILES_PER_ROW);
        Uv {
            u0: col * tile_size,
            v0: row * tile_size,
            u1: (col + 1.0) * tile_size,
            v1: (row + 1.0) * tile_size,
        }
    }

    pub fn bind(&self, gl: &mut dyn gl::Gl) {
        gl.bind_texture(TEXTURE_2D, self.texture);
    }

    pub fn deinit(&self) {}
}

// PORT-STUB: `Font` (src/render/Font.zig) is not ported. The glyph metrics and
// UV math are pure and mirrored here; loading the glyph atlas (SDL/GL) is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Font {
    pub texture: u32,
    pub char_width: [u8; 256],
}

impl Font {
    pub const GLYPH_SIZE: f32 = 8.0;
    pub const GLYPH_DRAW_SIZE: f32 = 7.99;
    pub const TEXTURE_SIZE: f32 = 128.0;
    pub const COLS_PER_ROW: u8 = 16;

    pub fn glyph_uv(c: u8) -> Uv {
        let col = f32::from(c % Self::COLS_PER_ROW);
        let row = f32::from(c / Self::COLS_PER_ROW);
        Uv {
            u0: col * Self::GLYPH_SIZE / Self::TEXTURE_SIZE,
            v0: row * Self::GLYPH_SIZE / Self::TEXTURE_SIZE,
            u1: (col * Self::GLYPH_SIZE + Self::GLYPH_DRAW_SIZE) / Self::TEXTURE_SIZE,
            v1: (row * Self::GLYPH_SIZE + Self::GLYPH_DRAW_SIZE) / Self::TEXTURE_SIZE,
        }
    }

    pub fn string_width(&self, text: &[u8]) -> u32 {
        let mut total: u32 = 0;
        for &c in text {
            total += u32::from(self.char_width[c as usize]);
        }
        total
    }

    pub fn bind(&self, gl: &mut dyn gl::Gl) {
        gl.bind_texture(TEXTURE_2D, self.texture);
    }

    pub fn deinit(&self) {}
}

/// Anything `drawTexturedMesh` can bind: an `Atlas` or a `Font`.
pub trait Texture {
    fn bind(&self, gl: &mut dyn gl::Gl);
}

impl Texture for Atlas {
    fn bind(&self, gl: &mut dyn gl::Gl) {
        Atlas::bind(self, gl);
    }
}

impl Texture for Font {
    fn bind(&self, gl: &mut dyn gl::Gl) {
        Font::bind(self, gl);
    }
}

// PORT-STUB: `Shader` (src/render/Shader.zig) is ported in rosebed-render-gl,
// but this standalone crate only depends on rosebed-core. The uniform layout is
// mirrored; the program and its locations are plain data.
pub const DEFAULT_ALPHA_CUTOFF: f32 = 0.1;
pub const UNIFORM_COUNT: usize = 13;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader {
    pub program: u32,
    locations: [i32; UNIFORM_COUNT],
}

impl Shader {
    pub fn new(program: u32, locations: [i32; UNIFORM_COUNT]) -> Shader {
        Shader { program, locations }
    }

    fn location_of(&self, name: Uniform) -> i32 {
        self.locations[name as usize]
    }

    pub fn use_(&self, gl: &mut dyn gl::Gl) {
        gl.use_program(self.program);
        self.set_float(gl, Uniform::UAlphaCutoff, DEFAULT_ALPHA_CUTOFF);
    }

    pub fn set_mat4(&self, gl: &mut dyn gl::Gl, name: Uniform, value: [f32; 16]) {
        let location = self.location_of(name);
        gl.uniform_matrix_4fv(location, 1, FALSE, &value);
    }

    pub fn set_int(&self, gl: &mut dyn gl::Gl, name: Uniform, value: i32) {
        let location = self.location_of(name);
        gl.uniform_1i(location, value);
    }

    pub fn set_float(&self, gl: &mut dyn gl::Gl, name: Uniform, value: f32) {
        let location = self.location_of(name);
        gl.uniform_1f(location, value);
    }

    pub fn set_vec4(&self, gl: &mut dyn gl::Gl, name: Uniform, value: [f32; 4]) {
        let location = self.location_of(name);
        gl.uniform_4f(location, value[0], value[1], value[2], value[3]);
    }

    pub fn deinit(&self) {}
}

// PORT-STUB: `Textures` (src/render/Textures.zig) is not ported. Only the two
// atlases these three modules touch are modelled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Textures {
    pub gui: Atlas,
    pub dirt: Atlas,
}

// PORT-STUB: `GpuMesh` (src/render/GpuMesh.zig) is not ported; uploading needs
// the gl bindings, so the shim only records the draw size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuMesh {
    pub index_count: i32,
}

impl GpuMesh {
    pub fn upload(mesh: &MeshBuilder) -> GpuMesh {
        GpuMesh {
            index_count: i32::try_from(mesh.indices.len()).expect("index count exceeds i32"),
        }
    }

    pub fn draw(&self) {}

    pub fn deinit(&self) {}
}

// PORT-STUB: `world` (rosebed-world) is not ported. Only the block registry
// surface gui.zig touches is modelled, for the block ids it names; every other
// id falls back to `Block::Other` with air-like defaults.
pub mod world {
    pub mod block {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Side {
            Down,
            Up,
            North,
            South,
            West,
            East,
        }

        impl Side {
            pub fn index(self) -> usize {
                match self {
                    Side::Down => 0,
                    Side::Up => 1,
                    Side::North => 2,
                    Side::South => 3,
                    Side::West => 4,
                    Side::East => 5,
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Bounds {
            pub min: [f32; 3],
            pub max: [f32; 3],
        }

        /// `std.EnumArray(Side, u8)`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct FaceTextures([u8; 6]);

        impl FaceTextures {
            pub fn init_fill(tile: u8) -> FaceTextures {
                FaceTextures([tile; 6])
            }

            pub fn from_tiles(tiles: [u8; 6]) -> FaceTextures {
                FaceTextures(tiles)
            }

            pub fn get(self, side: Side) -> u8 {
                self.0[side.index()]
            }

            pub fn set(&mut self, side: Side, tile: u8) {
                self.0[side.index()] = tile;
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Block {
            Stone,
            Leaves,
            Trapdoor,
            Log,
            Wool,
            Slab,
            SlabDouble,
            /// Any block id the shim does not model.
            Other(u8),
        }

        pub const FULL_CUBE_BOX: [Bounds; 1] = [Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        }];

        pub const TRAPDOOR_THICKNESS: f32 = 3.0 / 16.0;
        const TRAPDOOR_TILE: u8 = 84;

        pub const TRAPDOOR_ITEM_BOXES: [Bounds; 1] = [Bounds {
            min: [0.0, 0.5 - TRAPDOOR_THICKNESS / 2.0, 0.0],
            max: [1.0, 0.5 + TRAPDOOR_THICKNESS / 2.0, 1.0],
        }];

        const SLAB_ITEM_BOXES: [Bounds; 1] = [Bounds {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 0.5, 1.0],
        }];

        fn uniform(tile: u8) -> FaceTextures {
            FaceTextures::init_fill(tile)
        }

        fn top_and_side(top: u8, bottom: u8, side: u8) -> FaceTextures {
            FaceTextures::from_tiles([bottom, top, side, side, side, side])
        }

        impl Block {
            pub fn side_inset(self) -> f32 {
                // The modelled ids all have a 0 inset (cactus's 1/16 is not modelled).
                0.0
            }

            pub fn item_render_boxes(self) -> &'static [Bounds] {
                match self {
                    Block::Trapdoor => &TRAPDOOR_ITEM_BOXES,
                    Block::Slab => &SLAB_ITEM_BOXES,
                    _ => &FULL_CUBE_BOX,
                }
            }

            pub fn face_textures(self) -> FaceTextures {
                match self {
                    Block::Stone => uniform(1),
                    Block::Leaves => uniform(52),
                    Block::Log => top_and_side(21, 21, 20),
                    Block::Wool => uniform(wool_tile(0)),
                    Block::Trapdoor => uniform(TRAPDOOR_TILE),
                    Block::Slab | Block::SlabDouble => slab_textures(0),
                    Block::Other(_) => uniform(0),
                }
            }

            pub fn flat_item_tile(self, _metadata: u8) -> Option<u8> {
                // PORT-STUB: `shape()` is not modelled. Every id this shim
                // represents is a cube, slab or plate, and none renders flat.
                None
            }
        }

        pub fn wool_tile(metadata: u8) -> u8 {
            if metadata == 0 {
                return 64;
            }
            let inverted: u8 = !metadata;
            let extra = u32::from((inverted & 8) >> 3) + u32::from(inverted & 7) * 16;
            (113 + extra) as u8
        }

        pub fn log_side_tile(metadata: u8) -> u8 {
            match metadata {
                1 => 116,
                2 => 117,
                _ => 20,
            }
        }

        pub fn slab_textures(metadata: u8) -> FaceTextures {
            match metadata {
                1 => top_and_side(176, 208, 192),
                2 => uniform(4),
                3 => uniform(16),
                _ => top_and_side(6, 6, 5),
            }
        }
    }

    pub use block::Block;
}

// PORT-STUB: `Colorizer` (src/render/Colorizer.zig) is ported in
// rosebed-render-gl, but this crate only depends on rosebed-core, so the
// constants `renderColor` reads are repeated here.
pub mod colorizer {
    pub const WHITE: [u8; 3] = [255, 255, 255];
    pub const PINE: [u8; 3] = unpack(6396257);
    pub const BIRCH: [u8; 3] = unpack(8431445);
    pub const FOLIAGE_DEFAULT: [u8; 3] = unpack(4764952);

    const fn unpack(color: u32) -> [u8; 3] {
        [
            ((color >> 16) & 255) as u8,
            ((color >> 8) & 255) as u8,
            (color & 255) as u8,
        ]
    }
}

// PORT-STUB: `chunk_mesher` (src/render/chunk_mesher.zig) is not ported; only
// the two helpers gui.zig calls are extracted.
pub mod chunk_mesher {
    use super::colorizer;
    use super::world::block::{Block, Bounds};

    pub fn render_color(id: Block, metadata: u8) -> [u8; 3] {
        match id {
            Block::Leaves => {
                if (metadata & 1) == 1 {
                    colorizer::PINE
                } else if (metadata & 2) == 2 {
                    colorizer::BIRCH
                } else {
                    colorizer::FOLIAGE_DEFAULT
                }
            }
            _ => colorizer::WHITE,
        }
    }

    pub fn cropped_uv(edge: f32, opposite: f32, bounds: Bounds, axis: usize, corner: f32) -> f32 {
        let inset = if corner == 0.0 {
            bounds.min[axis]
        } else {
            1.0 - bounds.max[axis]
        };
        edge + inset * (opposite - edge)
    }
}

// PORT-STUB: `game.Inventory` / `world.Stack` / `world.Item` are not ported.
// Only the stack surface gui.zig touches is modelled.
pub mod game {
    pub mod inventory {
        use super::super::world::block;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct ItemStack {
            pub id: Id,
            pub count: u8,
            pub meta: u16,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Id {
            Block(block::Block),
            Item(Item),
        }

        /// `world.item.Item` is an enum of every item id; the shim is just the
        /// numeric id.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Item(pub u16);

        impl Item {
            pub fn icon_tile(self, _damage: u16) -> Option<u8> {
                // PORT-STUB: the item registry is not modelled.
                None
            }

            pub fn max_damage(self) -> u16 {
                // PORT-STUB: the item registry is not modelled.
                0
            }
        }

        impl ItemStack {
            pub fn block_meta(self) -> u8 {
                (self.meta & 0xF) as u8
            }

            pub fn max_damage(self) -> u16 {
                match self.id {
                    Id::Block(_) => 0,
                    Id::Item(id) => id.max_damage(),
                }
            }

            pub fn is_damaged(self) -> bool {
                self.max_damage() > 0 && self.meta > 0
            }
        }
    }

    pub use inventory::ItemStack;
}

use world::block::{Block, FaceTextures, Side};

// ---------------------------------------------------------------------------
// The port proper.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ui {
    // `gpa: std.mem.Allocator` is not carried over.
    pub shader: Shader,
    pub textures: Textures,
    pub font: Font,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub res: Scaled,
}

pub const IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    0.0, 0.0, 1.0, 0.0, //
    0.0, 0.0, 0.0, 1.0,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scaled {
    pub factor: f32,
    pub ortho_width: f32,
    pub ortho_height: f32,
    pub width: f32,
    pub height: f32,
}

pub fn scaled_resolution(pixel_width: f32, pixel_height: f32, scale_limit: f32) -> Scaled {
    let mut factor: f32 = 1.0;
    while factor < scale_limit
        && (pixel_width / (factor + 1.0)).floor() >= 320.0
        && (pixel_height / (factor + 1.0)).floor() >= 240.0
    {
        factor += 1.0;
    }

    let ortho_width = pixel_width / factor;
    let ortho_height = pixel_height / factor;
    Scaled {
        factor,
        ortho_width,
        ortho_height,
        width: ortho_width.ceil(),
        height: ortho_height.ceil(),
    }
}

pub const ICON_SIZE: f32 = 16.0;
pub const GUI_TEXTURE_SIZE: f32 = 256.0;

pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
    [
        (x / res.ortho_width) * 2.0 - 1.0,
        1.0 - (y / res.ortho_height) * 2.0,
    ]
}

pub fn append_rect_color(
    mesh: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: Uv,
    color: [u8; 4],
    res: Scaled,
) {
    let tl = to_ndc(x, y, res);
    let tr = to_ndc(x + w, y, res);
    let br = to_ndc(x + w, y + h, res);
    let bl = to_ndc(x, y + h, res);
    mesh.quad(
        [
            [tl[0], tl[1], 0.0],
            [tr[0], tr[1], 0.0],
            [br[0], br[1], 0.0],
            [bl[0], bl[1], 0.0],
        ],
        [
            [uv.u0, uv.v0],
            [uv.u1, uv.v0],
            [uv.u1, uv.v1],
            [uv.u0, uv.v1],
        ],
        color,
    );
}

pub fn append_rect(mesh: &mut MeshBuilder, x: f32, y: f32, w: f32, h: f32, uv: Uv, res: Scaled) {
    append_rect_color(mesh, x, y, w, h, uv, [255, 255, 255, 255], res);
}

#[allow(clippy::too_many_arguments)]
pub fn append_gradient_rect(
    mesh: &mut MeshBuilder,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    uv: Uv,
    top: [u8; 4],
    bottom: [u8; 4],
    res: Scaled,
) {
    let tl = to_ndc(x, y, res);
    let tr = to_ndc(x + w, y, res);
    let br = to_ndc(x + w, y + h, res);
    let bl = to_ndc(x, y + h, res);
    mesh.quad_shaded(
        [
            [tl[0], tl[1], 0.0],
            [tr[0], tr[1], 0.0],
            [br[0], br[1], 0.0],
            [bl[0], bl[1], 0.0],
        ],
        [
            [uv.u0, uv.v0],
            [uv.u1, uv.v0],
            [uv.u1, uv.v1],
            [uv.u0, uv.v1],
        ],
        [top, top, bottom, bottom],
    );
}

pub const VEIL_TOP: [u8; 4] = [16, 16, 16, 192];
pub const VEIL_BOTTOM: [u8; 4] = [16, 16, 16, 208];
pub const OPAQUE_TEXEL: Uv = Uv {
    u0: 201.5 / GUI_TEXTURE_SIZE,
    v0: 65.5 / GUI_TEXTURE_SIZE,
    u1: 201.5 / GUI_TEXTURE_SIZE,
    v1: 65.5 / GUI_TEXTURE_SIZE,
};

pub fn append_veil(mesh: &mut MeshBuilder, res: Scaled) {
    append_gradient_rect(
        mesh,
        0.0,
        0.0,
        res.width,
        res.height,
        OPAQUE_TEXEL,
        VEIL_TOP,
        VEIL_BOTTOM,
        res,
    );
}

const DIRT_TILE_SCALE: f32 = 32.0;
const DIRT_TINT: [u8; 4] = [64, 64, 64, 255];

pub fn append_dirt(mesh: &mut MeshBuilder, res: Scaled) {
    let uv = Uv {
        u0: 0.0,
        v0: 0.0,
        u1: res.width / DIRT_TILE_SCALE,
        v1: res.height / DIRT_TILE_SCALE,
    };
    append_rect_color(mesh, 0.0, 0.0, res.width, res.height, uv, DIRT_TINT, res);
}

pub fn begin_overlay(gl: &mut dyn gl::Gl) {
    gl.disable(DEPTH_TEST);
    gl.enable(BLEND);
    gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
}

pub fn end_overlay(gl: &mut dyn gl::Gl) {
    gl.disable(BLEND);
    gl.enable(DEPTH_TEST);
}

pub fn append_centered_text(
    mesh: &mut MeshBuilder,
    font: &Font,
    line: &[u8],
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let width: f32 = font.string_width(line) as f32;
    append_text_color(
        mesh,
        font,
        line,
        (res.width / 2.0).floor() - (width / 2.0).floor(),
        y,
        color,
        res,
    );
}

pub fn draw_dirt_background(gl: &mut dyn gl::Gl, ui: Ui) {
    let mut mesh = MeshBuilder::default();
    append_dirt(&mut mesh, ui.res);
    draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.dirt);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    Dirt,
    Veil,
}

pub fn draw_backdrop(gl: &mut dyn gl::Gl, ui: Ui, backdrop: Backdrop) {
    match backdrop {
        Backdrop::Dirt => draw_dirt_background(gl, ui),
        Backdrop::Veil => {
            let mut mesh = MeshBuilder::default();
            append_veil(&mut mesh, ui.res);
            draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.gui);
        }
    }
}

pub fn draw_edge_bands(gl: &mut dyn gl::Gl, ui: Ui, list_top: f32, list_bottom: f32) {
    let mut mesh = MeshBuilder::default();
    let top_uv = Uv {
        u0: 0.0,
        v0: 0.0,
        u1: ui.res.width / DIRT_TILE_SCALE,
        v1: list_top / DIRT_TILE_SCALE,
    };
    append_rect_color(
        &mut mesh,
        0.0,
        0.0,
        ui.res.width,
        list_top,
        top_uv,
        DIRT_TINT,
        ui.res,
    );
    let bottom_uv = Uv {
        u0: 0.0,
        v0: list_bottom / DIRT_TILE_SCALE,
        u1: ui.res.width / DIRT_TILE_SCALE,
        v1: ui.res.height / DIRT_TILE_SCALE,
    };
    append_rect_color(
        &mut mesh,
        0.0,
        list_bottom,
        ui.res.width,
        ui.res.height - list_bottom,
        bottom_uv,
        DIRT_TINT,
        ui.res,
    );
    draw_textured_mesh(gl, &mesh, &ui.shader, &ui.textures.dirt);
}

const EDGE_SHADOW_DARK: [u8; 4] = [0, 0, 0, 255];
const EDGE_SHADOW_CLEAR: [u8; 4] = [0, 0, 0, 0];

pub fn append_edge_shadows(
    mesh: &mut MeshBuilder,
    res: Scaled,
    list_top: f32,
    list_bottom: f32,
    height: f32,
) {
    append_gradient_rect(
        mesh,
        0.0,
        list_top,
        res.width,
        height,
        OPAQUE_TEXEL,
        EDGE_SHADOW_DARK,
        EDGE_SHADOW_CLEAR,
        res,
    );
    append_gradient_rect(
        mesh,
        0.0,
        list_bottom - height,
        res.width,
        height,
        OPAQUE_TEXEL,
        EDGE_SHADOW_CLEAR,
        EDGE_SHADOW_DARK,
        res,
    );
}

pub fn pixel_uv(x: f32, y: f32, w: f32, h: f32, tex_w: f32, tex_h: f32) -> Uv {
    Uv {
        u0: x / tex_w,
        v0: y / tex_h,
        u1: (x + w) / tex_w,
        v1: (y + h) / tex_h,
    }
}

pub fn shadow_color(color: [u8; 4]) -> [u8; 4] {
    [
        (color[0] & 0xFC) >> 2,
        (color[1] & 0xFC) >> 2,
        (color[2] & 0xFC) >> 2,
        color[3],
    ]
}

#[test]
fn shadow_color_matches_render_strings_rgb_and_0xfcfcfc_shifted_by_2() {
    let cases: [(u32, [u8; 3]); 6] = [
        (16776960, [63, 63, 0]),
        (16777215, [63, 63, 63]),
        (14737632, [56, 56, 56]),
        (16777120, [63, 63, 40]),
        (10526880, [40, 40, 40]),
        (5263440, [20, 20, 20]),
    ];
    for (rgb, want) in cases {
        let packed_shadow = (rgb & 16579836) >> 2;
        let color: [u8; 4] = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
        let got = shadow_color(color);
        assert_eq!((packed_shadow >> 16) as u8, got[0]);
        assert_eq!((packed_shadow >> 8) as u8, got[1]);
        assert_eq!(packed_shadow as u8, got[2]);
        assert_eq!(want, [got[0], got[1], got[2]]);
        assert_eq!(255, got[3]);
    }
}

pub fn append_text_no_shadow(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x, y, color, res);
}

fn append_glyphs(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    let mut cursor = x;
    for &c in text {
        append_rect_color(
            mesh,
            cursor,
            y,
            Font::GLYPH_DRAW_SIZE,
            Font::GLYPH_DRAW_SIZE,
            Font::glyph_uv(c),
            color,
            res,
        );
        cursor += f32::from(font.char_width[c as usize]);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn append_text_color(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    res: Scaled,
) {
    append_glyphs(mesh, font, text, x + 1.0, y + 1.0, shadow_color(color), res);
    append_glyphs(mesh, font, text, x, y, color, res);
}

pub fn append_text(mesh: &mut MeshBuilder, font: &Font, text: &[u8], x: f32, y: f32, res: Scaled) {
    append_text_color(mesh, font, text, x, y, [255, 255, 255, 255], res);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rotation: f32,
}

impl Transform {
    fn map(self, px: f32, py: f32) -> [f32; 2] {
        let cos = self.rotation.cos();
        let sin = self.rotation.sin();
        let sx = px * self.scale;
        let sy = py * self.scale;
        [self.x + sx * cos - sy * sin, self.y + sx * sin + sy * cos]
    }
}

#[allow(clippy::too_many_arguments)]
fn append_glyphs_transformed(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    transform: Transform,
    res: Scaled,
) {
    let g = Font::GLYPH_DRAW_SIZE;
    let mut cursor = x;
    for &c in text {
        let uv = Font::glyph_uv(c);
        let tl = transform.map(cursor, y);
        let tr = transform.map(cursor + g, y);
        let br = transform.map(cursor + g, y + g);
        let bl = transform.map(cursor, y + g);
        let p0 = to_ndc(tl[0], tl[1], res);
        let p1 = to_ndc(tr[0], tr[1], res);
        let p2 = to_ndc(br[0], br[1], res);
        let p3 = to_ndc(bl[0], bl[1], res);
        mesh.quad(
            [
                [p0[0], p0[1], 0.0],
                [p1[0], p1[1], 0.0],
                [p2[0], p2[1], 0.0],
                [p3[0], p3[1], 0.0],
            ],
            [
                [uv.u0, uv.v0],
                [uv.u1, uv.v0],
                [uv.u1, uv.v1],
                [uv.u0, uv.v1],
            ],
            color,
        );
        cursor += f32::from(font.char_width[c as usize]);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn append_text_transformed(
    mesh: &mut MeshBuilder,
    font: &Font,
    text: &[u8],
    x: f32,
    y: f32,
    color: [u8; 4],
    transform: Transform,
    res: Scaled,
) {
    append_glyphs_transformed(
        mesh,
        font,
        text,
        x + 1.0,
        y + 1.0,
        shadow_color(color),
        transform,
        res,
    );
    append_glyphs_transformed(mesh, font, text, x, y, color, transform, res);
}

pub fn draw_textured_mesh(
    gl: &mut dyn gl::Gl,
    mesh: &MeshBuilder,
    shader: &Shader,
    texture: &dyn Texture,
) {
    if mesh.vertices.is_empty() {
        return;
    }
    let gpu = GpuMesh::upload(mesh);
    shader.use_(gl);
    gl.active_texture(TEXTURE0);
    texture.bind(gl);
    shader.set_int(gl, Uniform::UAtlas, 0);
    shader.set_int(gl, Uniform::UFogEnabled, 0);
    shader.set_int(gl, Uniform::UAlphaTest, 1);
    shader.set_int(gl, Uniform::UTextured, 1);
    shader.set_vec4(gl, Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(gl, Uniform::UViewProj, IDENTITY);
    gpu.draw();
    gpu.deinit();
}

pub fn draw_color_mesh(gl: &mut dyn gl::Gl, mesh: &MeshBuilder, shader: &Shader) {
    if mesh.vertices.is_empty() {
        return;
    }
    let gpu = GpuMesh::upload(mesh);
    shader.use_(gl);
    shader.set_int(gl, Uniform::UFogEnabled, 0);
    shader.set_int(gl, Uniform::UAlphaTest, 0);
    shader.set_int(gl, Uniform::UTextured, 0);
    shader.set_vec4(gl, Uniform::UTint, [1.0, 1.0, 1.0, 1.0]);
    shader.set_mat4(gl, Uniform::UViewProj, IDENTITY);
    gpu.draw();
    gpu.deinit();
}

const ISO_LIGHT_AMBIENT: f32 = 0.4;
const ISO_LIGHT_DIFFUSE: f32 = 0.6;

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

const LIGHT_SETUP_PITCH: f32 = 120.0;
const ICON_PITCH: f32 = 210.0;
const ICON_YAW: f32 = -45.0;

fn rotate_x(v: [f32; 3], degrees: f32) -> [f32; 3] {
    let a = degrees * PI / 180.0;
    let c = a.cos();
    let s = a.sin();
    [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]
}

fn rotate_y(v: [f32; 3], degrees: f32) -> [f32; 3] {
    let a = degrees * PI / 180.0;
    let c = a.cos();
    let s = a.sin();
    [c * v[0] + s * v[2], v[1], c * v[2] - s * v[0]]
}

fn eye_normal(normal: [f32; 3]) -> [f32; 3] {
    let turned = rotate_x(rotate_y(normal, ICON_YAW), ICON_PITCH);
    normalize3([turned[0], turned[1], -turned[2]])
}

fn eye_light(direction: [f32; 3]) -> [f32; 3] {
    rotate_x(normalize3(direction), LIGHT_SETUP_PITCH)
}

fn iso_face_brightness(normal: [f32; 3]) -> f32 {
    let n = eye_normal(normal);
    let light0 = eye_light([0.2, 1.0, -0.7]);
    let light1 = eye_light([-0.2, 1.0, 0.7]);
    let d0 = (n[0] * light0[0] + n[1] * light0[1] + n[2] * light0[2]).max(0.0);
    let d1 = (n[0] * light1[0] + n[1] * light1[1] + n[2] * light1[2]).max(0.0);
    (ISO_LIGHT_AMBIENT + ISO_LIGHT_DIFFUSE * d0 + ISO_LIGHT_DIFFUSE * d1).min(1.0)
}

fn iso_brightness_up() -> f32 {
    iso_face_brightness([0.0, 1.0, 0.0])
}

fn iso_brightness_south() -> f32 {
    iso_face_brightness([0.0, 0.0, 1.0])
}

fn iso_brightness_east() -> f32 {
    iso_face_brightness([1.0, 0.0, 0.0])
}

const ISO_S2: f32 = std::f32::consts::FRAC_1_SQRT_2;
// sqrt(3)/2, spelled out: `f32::sqrt` is not const.
const ISO_S3: f32 = 0.866_025_4;
const ISO_SCALE: f32 = 10.0;

fn iso_offset(vx: f32, vy: f32, vz: f32) -> [f32; 2] {
    [
        ISO_SCALE * ISO_S2 * (vx - vz),
        ISO_SCALE * (0.5 * ISO_S2 * (vx + vz) - ISO_S3 * vy),
    ]
}

const ISO_UP_CORNERS: [[f32; 3]; 4] = [
    [0.0, 1.0, 1.0],
    [0.0, 1.0, 0.0],
    [1.0, 1.0, 0.0],
    [1.0, 1.0, 1.0],
];
const ISO_SOUTH_CORNERS: [[f32; 3]; 4] = [
    [0.0, 0.0, 1.0],
    [0.0, 1.0, 1.0],
    [1.0, 1.0, 1.0],
    [1.0, 0.0, 1.0],
];
const ISO_EAST_CORNERS: [[f32; 3]; 4] = [
    [1.0, 0.0, 1.0],
    [1.0, 1.0, 1.0],
    [1.0, 1.0, 0.0],
    [1.0, 0.0, 0.0],
];

fn shade_channel(channel: u8, brightness: f32) -> u8 {
    (f32::from(channel) * brightness).round() as u8
}

#[allow(clippy::too_many_arguments)]
fn append_iso_face(
    mesh: &mut MeshBuilder,
    corners: [[f32; 3]; 4],
    axis: usize,
    axis_u: usize,
    axis_v: usize,
    bounds: world::block::Bounds,
    inset: f32,
    tile: u8,
    brightness: f32,
    tint: [u8; 3],
    x: f32,
    y: f32,
    res: Scaled,
) {
    let uv = Atlas::tile_uv(tile);
    let mut uvs = [[0.0f32; 2]; 4];
    let mut positions = [[0.0f32; 3]; 4];
    for (i, corner) in corners.iter().enumerate() {
        let mut c = *corner;
        for a in 0..3 {
            c[a] = if corner[a] == 0.0 {
                bounds.min[a]
            } else {
                bounds.max[a]
            };
        }
        c[axis] -= inset;
        let offset = iso_offset(c[0] - 0.5, c[1] - 0.5, c[2] - 0.5);
        let ndc = to_ndc(x + 8.0 + offset[0], y + 8.0 + offset[1], res);
        positions[i] = [ndc[0], ndc[1], 0.0];

        let u_edge = if i < 2 { uv.u0 } else { uv.u1 };
        let v_edge = if i == 0 || i == 3 { uv.v1 } else { uv.v0 };
        uvs[i] = [
            chunk_mesher::cropped_uv(
                u_edge,
                if i < 2 { uv.u1 } else { uv.u0 },
                bounds,
                axis_u,
                corner[axis_u],
            ),
            chunk_mesher::cropped_uv(
                v_edge,
                if i == 0 || i == 3 { uv.v0 } else { uv.v1 },
                bounds,
                axis_v,
                corner[axis_v],
            ),
        ];
    }
    mesh.quad(
        positions,
        uvs,
        [
            shade_channel(tint[0], brightness),
            shade_channel(tint[1], brightness),
            shade_channel(tint[2], brightness),
            255,
        ],
    );
}

pub fn append_block_icon_3d(
    mesh: &mut MeshBuilder,
    id: Block,
    meta: u8,
    x: f32,
    y: f32,
    res: Scaled,
) {
    let mut textures = id.face_textures();
    if id == Block::Log {
        let side_tile = world::block::log_side_tile(meta);
        textures.set(Side::South, side_tile);
        textures.set(Side::East, side_tile);
    } else if id == Block::Wool {
        textures = FaceTextures::init_fill(world::block::wool_tile(meta));
    } else if id == Block::Slab || id == Block::SlabDouble {
        textures = world::block::slab_textures(meta);
    }
    let inset = id.side_inset();
    let tint = chunk_mesher::render_color(id, meta);
    for bounds in id.item_render_boxes() {
        append_iso_face(
            mesh,
            ISO_UP_CORNERS,
            1,
            0,
            2,
            *bounds,
            0.0,
            textures.get(Side::Up),
            iso_brightness_up(),
            tint,
            x,
            y,
            res,
        );
        append_iso_face(
            mesh,
            ISO_SOUTH_CORNERS,
            2,
            0,
            1,
            *bounds,
            inset,
            textures.get(Side::South),
            iso_brightness_south(),
            tint,
            x,
            y,
            res,
        );
        append_iso_face(
            mesh,
            ISO_EAST_CORNERS,
            0,
            2,
            1,
            *bounds,
            inset,
            textures.get(Side::East),
            iso_brightness_east(),
            tint,
            x,
            y,
            res,
        );
    }
}

fn append_durability_bar(
    mesh: &mut MeshBuilder,
    stack: game::ItemStack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    let wear = f32::from(stack.meta) / f32::from(stack.max_damage());
    let filled = (13.0 - wear * 13.0).round();
    let green: u8 = (255.0 - wear * 255.0).round() as u8;

    let bar_x = x + 2.0;
    let bar_y = y + 13.0;
    append_rect_color(
        mesh,
        bar_x,
        bar_y,
        13.0,
        2.0,
        OPAQUE_TEXEL,
        [0, 0, 0, 255],
        res,
    );
    append_rect_color(
        mesh,
        bar_x,
        bar_y,
        12.0,
        1.0,
        OPAQUE_TEXEL,
        [(255 - green) / 4, 63, 0, 255],
        res,
    );
    append_rect_color(
        mesh,
        bar_x,
        bar_y,
        filled,
        1.0,
        OPAQUE_TEXEL,
        [255 - green, green, 0, 255],
        res,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn append_stack_icon(
    block_mesh: &mut MeshBuilder,
    item_mesh: &mut MeshBuilder,
    bar_mesh: &mut MeshBuilder,
    text_mesh: &mut MeshBuilder,
    font: &Font,
    stack: game::ItemStack,
    x: f32,
    y: f32,
    res: Scaled,
) {
    match stack.id {
        game::inventory::Id::Block(id) => {
            if let Some(tile) = id.flat_item_tile(stack.block_meta()) {
                append_rect(
                    block_mesh,
                    x,
                    y,
                    ICON_SIZE,
                    ICON_SIZE,
                    Atlas::tile_uv(tile),
                    res,
                );
            } else {
                append_block_icon_3d(block_mesh, id, stack.block_meta(), x, y, res);
            }
        }
        game::inventory::Id::Item(id) => {
            if let Some(tile) = id.icon_tile(stack.meta) {
                append_rect(
                    item_mesh,
                    x,
                    y,
                    ICON_SIZE,
                    ICON_SIZE,
                    Atlas::tile_uv(tile),
                    res,
                );
            }
        }
    }

    if stack.count > 1 {
        let label = stack.count.to_string();
        let label_width: f32 = font.string_width(label.as_bytes()) as f32;
        append_text(
            text_mesh,
            font,
            label.as_bytes(),
            x + 17.0 - label_width,
            y + 9.0,
            res,
        );
    }

    if stack.is_damaged() {
        append_durability_bar(bar_mesh, stack, x, y, res);
    }
}

#[test]
fn an_icon_face_carries_the_blocks_render_color_not_bare_white() {
    let res = scaled_resolution(854.0, 480.0, 2.0);

    let mut stone = MeshBuilder::default();
    append_block_icon_3d(&mut stone, Block::Stone, 0, 0.0, 0.0, res);
    assert_eq!([255, 255, 255, 255], stone.vertices[0].color);
    assert_eq!([189, 189, 189, 255], stone.vertices[4].color);
    assert_eq!([216, 216, 216, 255], stone.vertices[8].color);

    let mut oak = MeshBuilder::default();
    append_block_icon_3d(&mut oak, Block::Leaves, 0, 0.0, 0.0, res);
    assert_eq!([72, 181, 24, 255], oak.vertices[0].color);

    let mut pine = MeshBuilder::default();
    append_block_icon_3d(&mut pine, Block::Leaves, 1, 0.0, 0.0, res);
    assert_eq!([97, 153, 97, 255], pine.vertices[0].color);

    let mut birch = MeshBuilder::default();
    append_block_icon_3d(&mut birch, Block::Leaves, 2, 0.0, 0.0, res);
    assert_eq!([128, 167, 85, 255], birch.vertices[0].color);
}

#[test]
fn the_icon_cube_projects_to_the_hexagon_render_block_on_inventory_draws() {
    let top = iso_offset(-0.5, 0.5, -0.5);
    let upper_right = iso_offset(0.5, 0.5, -0.5);
    let bottom = iso_offset(0.5, -0.5, 0.5);

    assert!((top[0] - 0.0).abs() < 1.0e-4);
    assert!((top[1] - -7.8657).abs() < 1.0e-3);
    assert!((upper_right[0] - 7.0711).abs() < 1.0e-3);
    assert!((upper_right[1] - -4.3301).abs() < 1.0e-3);
    assert!((bottom[1] - 7.8657).abs() < 1.0e-3);
}

#[test]
fn the_trapdoors_inventory_icon_is_a_plate_not_a_cube() {
    let res = scaled_resolution(640.0, 480.0, 1.0);

    let mut stone = MeshBuilder::default();
    append_block_icon_3d(&mut stone, Block::Stone, 0, 0.0, 0.0, res);

    let mut trapdoor = MeshBuilder::default();
    append_block_icon_3d(&mut trapdoor, Block::Trapdoor, 0, 0.0, 0.0, res);

    assert_eq!(stone.vertices.len(), trapdoor.vertices.len());
    assert!(icon_height(&trapdoor) < icon_height(&stone));
    assert!((icon_width(&stone) - icon_width(&trapdoor)).abs() < 1.0e-6);
}

#[allow(dead_code)] // only the icon tests measure meshes
fn icon_height(mesh: &MeshBuilder) -> f32 {
    let mut lowest: f32 = f32::MAX;
    let mut highest: f32 = -f32::MAX;
    for vertex in &mesh.vertices {
        lowest = lowest.min(vertex.y);
        highest = highest.max(vertex.y);
    }
    highest - lowest
}

#[allow(dead_code)] // only the icon tests measure meshes
fn icon_width(mesh: &MeshBuilder) -> f32 {
    let mut lowest: f32 = f32::MAX;
    let mut highest: f32 = -f32::MAX;
    for vertex in &mesh.vertices {
        lowest = lowest.min(vertex.x);
        highest = highest.max(vertex.x);
    }
    highest - lowest
}
