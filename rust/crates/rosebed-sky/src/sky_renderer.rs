//! Port of `src/render/SkyRenderer.zig`.
//!
//! Draws the sky dome, sunrise glow, sun/moon, stars, void plane and the cloud
//! layer. The original talks to the generated `gl` bindings and the
//! `GpuMesh`/`Shader`/`Textures`/`anaglyph` helpers; none of those are
//! dependencies of this crate, so they sit behind the local shims below,
//! marked `PORT-STUB:`.

use rosebed_core::math::{Mat4, Vec3};

use crate::sky;
use crate::sky::MeshBuilder;

/// `std.math.pi / 180.0`.
const DEGREES: f32 = std::f32::consts::PI / 180.0;
const OPAQUE_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

// PORT-STUB: the `gl` module is zigglgen's generated OpenGL binding and is not
// ported. Only the constants SkyRenderer.zig touches are mirrored here, with
// their OpenGL header values.
pub mod gl {
    pub type Enum = u32;
    pub type Boolean = u8;

    pub const FALSE: Boolean = 0;
    pub const TRUE: Boolean = 1;
    pub const BLEND: Enum = 0x0BE2;
    pub const SRC_ALPHA: Enum = 0x0302;
    pub const ONE_MINUS_SRC_ALPHA: Enum = 0x0303;
    pub const ONE: Enum = 0x0001;
    pub const TEXTURE0: Enum = 0x84C0;
    pub const TEXTURE_2D: Enum = 0x0DE1;
}

// PORT-STUB: the entry points of the `gl` bindings SkyRenderer.zig calls,
// behind a trait until a real Rust OpenGL binding exists. Method names are the
// original GL names in snake_case.
pub trait Gl {
    fn depth_mask(&mut self, flag: gl::Boolean);
    fn enable(&mut self, cap: gl::Enum);
    fn disable(&mut self, cap: gl::Enum);
    fn blend_func(&mut self, sfactor: gl::Enum, dfactor: gl::Enum);
    fn active_texture(&mut self, texture: gl::Enum);
    fn color_mask(
        &mut self,
        red: gl::Boolean,
        green: gl::Boolean,
        blue: gl::Boolean,
        alpha: gl::Boolean,
    );
    fn bind_texture(&mut self, target: gl::Enum, texture: u32);
    fn use_program(&mut self, program: u32);
    fn uniform_1i(&mut self, location: i32, value: i32);
    fn uniform_1f(&mut self, location: i32, value: f32);
    fn uniform_3f(&mut self, location: i32, x: f32, y: f32, z: f32);
    fn uniform_4f(&mut self, location: i32, x: f32, y: f32, z: f32, w: f32);
    fn uniform_matrix_4fv(&mut self, location: i32, transpose: gl::Boolean, value: &[f32; 16]);
}

// PORT-STUB: `Textures.zig` and `Atlas.zig` are not ported. SkyRenderer only
// binds four atlases, so each is modelled as a plain texture handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    pub id: u32,
}

impl Atlas {
    pub fn bind(&self, gl: &mut dyn Gl) {
        gl.bind_texture(gl::TEXTURE_2D, self.id);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Textures {
    pub sun: Atlas,
    pub moon: Atlas,
    pub terrain: Atlas,
    pub clouds: Atlas,
}

// PORT-STUB: `anaglyph.zig` is not ported; only the two helpers SkyRenderer
// uses are extracted here.
pub mod anaglyph {
    use super::{Gl, gl};

    /// `anaglyph.Pass`: `?u1`, the eye of a red/cyan pass that is being drawn.
    pub type Pass = Option<u8>;

    pub fn color(enabled: bool, rgb: [f32; 3]) -> [f32; 3] {
        if !enabled {
            return rgb;
        }
        [
            (rgb[0] * 30.0 + rgb[1] * 59.0 + rgb[2] * 11.0) / 100.0,
            (rgb[0] * 30.0 + rgb[1] * 70.0) / 100.0,
            (rgb[0] * 30.0 + rgb[2] * 70.0) / 100.0,
        ]
    }

    pub fn restore_mask(pass: Pass, gl: &mut dyn Gl) {
        let Some(eye) = pass else {
            gl.color_mask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE);
            return;
        };
        if eye == 0 {
            gl.color_mask(gl::FALSE, gl::TRUE, gl::TRUE, gl::TRUE);
        } else {
            gl.color_mask(gl::TRUE, gl::FALSE, gl::FALSE, gl::TRUE);
        }
    }
}

// PORT-STUB: `Shader.zig` is ported in rosebed-render-gl, which this crate does
// not depend on. The uniform setters SkyRenderer.zig calls are mirrored here
// over the local `Gl` trait.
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
}

pub const UNIFORM_COUNT: usize = Uniform::ALL.len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shader {
    pub program: u32,
    locations: [i32; UNIFORM_COUNT],
}

impl Shader {
    pub fn new(program: u32, locations: [i32; UNIFORM_COUNT]) -> Shader {
        Shader {
            program,
            locations,
        }
    }

    fn location_of(&self, name: Uniform) -> i32 {
        self.locations[name as usize]
    }

    /// `Shader.use`: binds the program and resets the alpha cutoff.
    pub fn use_program(&self, gl: &mut dyn Gl) {
        gl.use_program(self.program);
        self.set_float(gl, Uniform::UAlphaCutoff, DEFAULT_ALPHA_CUTOFF);
    }

    pub fn set_mat4(&self, gl: &mut dyn Gl, name: Uniform, value: [f32; 16]) {
        let location = self.location_of(name);
        gl.uniform_matrix_4fv(location, gl::FALSE, &value);
    }

    pub fn set_int(&self, gl: &mut dyn Gl, name: Uniform, value: i32) {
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
}

// PORT-STUB: `GpuMesh.zig` is not ported; the upload/draw/deinit interface
// SkyRenderer.zig uses is extracted here.
pub trait GpuMesh: Sized {
    fn upload(gl: &mut dyn Gl, mesh: &MeshBuilder) -> Self;
    fn draw(&self, gl: &mut dyn Gl);
    fn deinit(self, gl: &mut dyn Gl);
}

#[derive(Debug)]
pub struct SkyRenderer<M: GpuMesh> {
    pub dome: M,
    pub void_plane: M,
    pub stars: M,
    pub sun: M,
    pub moon: M,
}

fn upload_once<M: GpuMesh>(gl: &mut dyn Gl, build: fn(&mut MeshBuilder)) -> M {
    let mut mesh = MeshBuilder::default();
    build(&mut mesh);
    let uploaded = M::upload(gl, &mesh);
    mesh.deinit();
    uploaded
}

fn build_sun(mesh: &mut MeshBuilder) {
    sky::append_body(mesh, sky::SUN_RADIUS, true);
}

fn build_moon(mesh: &mut MeshBuilder) {
    sky::append_body(mesh, sky::MOON_RADIUS, false);
}

fn build_dome(mesh: &mut MeshBuilder) {
    sky::append_dome(mesh);
}

fn build_void(mesh: &mut MeshBuilder) {
    sky::append_void_plane(mesh);
}

fn build_stars(mesh: &mut MeshBuilder) {
    sky::append_stars(mesh);
}

impl<M: GpuMesh> SkyRenderer<M> {
    pub fn init(gl: &mut dyn Gl) -> SkyRenderer<M> {
        SkyRenderer {
            dome: upload_once(gl, build_dome),
            void_plane: upload_once(gl, build_void),
            stars: upload_once(gl, build_stars),
            sun: upload_once(gl, build_sun),
            moon: upload_once(gl, build_moon),
        }
    }

    pub fn deinit(self, gl: &mut dyn Gl) {
        self.dome.deinit(gl);
        self.void_plane.deinit(gl);
        self.stars.deinit(gl);
        self.sun.deinit(gl);
        self.moon.deinit(gl);
    }
}

/// The original takes a `u5`; only the boolean it produces is meaningful.
pub fn visible_at(render_distance: u8) -> bool {
    render_distance < 2
}

#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub shader: Shader,
    pub textures: &'a Textures,
    pub projection: Mat4,
    pub view_rotation: Mat4,
    pub celestial_angle: f32,
    pub sky_color: sky::Color,
    pub fog_color: sky::Color,
    pub far_plane_distance: f32,
    pub fog_density: Option<f32>,
    pub pass: anaglyph::Pass,
}

impl<'a> Frame<'a> {
    /// The fields the original leaves defaulted (`fog_density: ?f32 = null`,
    /// `pass: anaglyph.Pass = null`) start unset.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        shader: Shader,
        textures: &'a Textures,
        projection: Mat4,
        view_rotation: Mat4,
        celestial_angle: f32,
        sky_color: sky::Color,
        fog_color: sky::Color,
        far_plane_distance: f32,
    ) -> Frame<'a> {
        Frame {
            shader,
            textures,
            projection,
            view_rotation,
            celestial_angle,
            sky_color,
            fog_color,
            far_plane_distance,
            fog_density: None,
            pass: None,
        }
    }
}

pub fn void_plane_color(sky_color: sky::Color) -> [f32; 4] {
    [
        sky_color[0] * 0.2 + 0.04,
        sky_color[1] * 0.2 + 0.04,
        sky_color[2] * 0.6 + 0.1,
        1.0,
    ]
}

impl<M: GpuMesh> SkyRenderer<M> {
    pub fn draw(&self, gl: &mut dyn Gl, frame: &Frame) {
        let view_proj = frame.projection.mul(frame.view_rotation);
        let sky_color = anaglyph::color(frame.pass.is_some(), frame.sky_color);

        gl.depth_mask(gl::FALSE);
        frame.shader.use_program(gl);
        frame
            .shader
            .set_mat4(gl, Uniform::UViewProj, view_proj.m);
        frame
            .shader
            .set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
        frame.shader.set_int(gl, Uniform::UTextured, 0);
        frame.shader.set_int(gl, Uniform::UAlphaTest, 0);

        frame.shader.set_int(gl, Uniform::UFogEnabled, 1);
        frame
            .shader
            .set_vec3(gl, Uniform::UFogColor, frame.fog_color);
        if let Some(density) = frame.fog_density {
            frame.shader.set_int(gl, Uniform::UFogExponential, 1);
            frame.shader.set_float(gl, Uniform::UFogDensity, density);
        } else {
            frame.shader.set_int(gl, Uniform::UFogExponential, 0);
            frame.shader.set_float(gl, Uniform::UFogStart, 0.0);
            frame
                .shader
                .set_float(gl, Uniform::UFogEnd, frame.far_plane_distance * 0.8);
        }
        frame.shader.set_vec4(
            gl,
            Uniform::UTint,
            [sky_color[0], sky_color[1], sky_color[2], 1.0],
        );
        self.dome.draw(gl);
        frame.shader.set_int(gl, Uniform::UFogEnabled, 0);

        if let Some(sunrise) = sky::sunrise_colors(frame.celestial_angle) {
            gl.enable(gl::BLEND);
            gl.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);

            let glow_color = anaglyph::color(
                frame.pass.is_some(),
                [sunrise.color[0], sunrise.color[1], sunrise.color[2]],
            );
            let mut glow = MeshBuilder::default();
            sky::append_sunrise_glow(
                &mut glow,
                sky::Sunrise {
                    color: [glow_color[0], glow_color[1], glow_color[2], sunrise.color[3]],
                    angle: sunrise.angle,
                },
            );

            let flip: f32 = if frame.celestial_angle > 0.5 { 180.0 } else { 0.0 };
            let oriented = view_proj
                .mul(Mat4::rotation_x(90.0 * DEGREES))
                .mul(Mat4::rotation_z(flip * DEGREES));
            frame.shader.set_mat4(gl, Uniform::UViewProj, oriented.m);
            frame.shader.set_vec4(gl, Uniform::UTint, OPAQUE_WHITE);

            let gpu = M::upload(gl, &glow);
            gpu.draw(gl);
            gpu.deinit(gl);
            glow.deinit();
        }

        gl.enable(gl::BLEND);
        gl.blend_func(gl::SRC_ALPHA, gl::ONE);

        let spun = view_proj.mul(Mat4::rotation_x(frame.celestial_angle * 360.0 * DEGREES));
        frame.shader.set_mat4(gl, Uniform::UViewProj, spun.m);
        frame.shader.set_vec4(gl, Uniform::UTint, OPAQUE_WHITE);
        frame.shader.set_int(gl, Uniform::UTextured, 1);
        gl.active_texture(gl::TEXTURE0);
        frame.shader.set_int(gl, Uniform::UAtlas, 0);
        frame.textures.sun.bind(gl);
        self.sun.draw(gl);
        frame.textures.moon.bind(gl);
        self.moon.draw(gl);
        frame.shader.set_int(gl, Uniform::UTextured, 0);

        let brightness = sky::star_brightness(frame.celestial_angle);
        if brightness > 0.0 {
            frame.shader.set_vec4(
                gl,
                Uniform::UTint,
                [brightness, brightness, brightness, brightness],
            );
            self.stars.draw(gl);
        }

        gl.disable(gl::BLEND);

        frame
            .shader
            .set_mat4(gl, Uniform::UViewProj, view_proj.m);
        frame.shader.set_int(gl, Uniform::UFogEnabled, 1);
        frame
            .shader
            .set_vec4(gl, Uniform::UTint, void_plane_color(sky_color));
        self.void_plane.draw(gl);

        frame.shader.set_int(gl, Uniform::UFogEnabled, 0);
        frame.shader.set_int(gl, Uniform::UAlphaTest, 1);
        frame.shader.set_int(gl, Uniform::UTextured, 1);
        frame.shader.set_vec4(gl, Uniform::UTint, OPAQUE_WHITE);
        frame.textures.terrain.bind(gl);
        gl.depth_mask(gl::TRUE);
    }
}

pub struct Clouds<'a> {
    pub shader: Shader,
    pub textures: &'a Textures,
    pub view_proj: Mat4,
    pub eye: Vec3,
    pub scroll: f64,
    pub color: sky::Color,
}

pub fn draw_clouds<M: GpuMesh>(
    gl: &mut dyn Gl,
    frame: &Clouds,
    fancy: bool,
    pass: anaglyph::Pass,
) {
    let color = anaglyph::color(pass.is_some(), frame.color);
    let mut mesh = MeshBuilder::default();
    if fancy {
        sky::append_fancy_clouds(&mut mesh, frame.eye, frame.scroll, color);
    } else {
        sky::append_clouds(&mut mesh, frame.eye, frame.scroll, color);
    }

    gl.enable(gl::BLEND);
    gl.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);

    frame
        .shader
        .set_mat4(gl, Uniform::UViewProj, frame.view_proj.m);
    frame
        .shader
        .set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    frame.shader.set_int(gl, Uniform::UAlphaTest, 1);
    frame.shader.set_int(gl, Uniform::UTextured, 1);
    frame.shader.set_vec4(gl, Uniform::UTint, OPAQUE_WHITE);
    gl.active_texture(gl::TEXTURE0);
    frame.shader.set_int(gl, Uniform::UAtlas, 0);
    frame.textures.clouds.bind(gl);

    let gpu = M::upload(gl, &mesh);

    if fancy {
        gl.color_mask(gl::FALSE, gl::FALSE, gl::FALSE, gl::FALSE);
        gpu.draw(gl);
        anaglyph::restore_mask(pass, gl);
        gpu.draw(gl);
    } else {
        gpu.draw(gl);
    }

    frame.textures.terrain.bind(gl);
    gl.disable(gl::BLEND);

    gpu.deinit(gl);
    mesh.deinit();
}
