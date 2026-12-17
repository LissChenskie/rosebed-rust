//! Port of `src/render/SkyRenderer.zig`.
//!
//! Draws the sky dome, sunrise glow, sun/moon, stars, void plane and the cloud
//! layer on the workspace ports: `MeshBuilder` from `rosebed-render-core`, the
//! GL interface from `rosebed-gl`, `Textures` from `rosebed-textures`, the
//! anaglyph helpers from `rosebed-weather-render`, `Shader` from
//! `rosebed-render-gl` and `GpuMesh` from `rosebed-chunk-renderer`.

use rosebed_chunk_renderer::gpu_mesh::GpuMesh;
use rosebed_core::math::{Mat4, Vec3};
use rosebed_gl::constants::{BLEND, FALSE, ONE, ONE_MINUS_SRC_ALPHA, SRC_ALPHA, TEXTURE0, TRUE};
use rosebed_gl::Gl;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::shader::{Shader, Uniform};
use rosebed_textures::textures::Textures;
use rosebed_weather_render::anaglyph;

use crate::sky;

/// `std.math.pi / 180.0`.
const DEGREES: f32 = std::f32::consts::PI / 180.0;
const OPAQUE_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

#[derive(Debug)]
pub struct SkyRenderer {
    pub dome: GpuMesh,
    pub void_plane: GpuMesh,
    pub stars: GpuMesh,
    pub sun: GpuMesh,
    pub moon: GpuMesh,
}

fn upload_once(gl: &mut dyn Gl, build: fn(&mut MeshBuilder)) -> GpuMesh {
    let mut mesh = MeshBuilder::default();
    build(&mut mesh);
    let uploaded = GpuMesh::upload(gl, &mesh);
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

impl SkyRenderer {
    pub fn init(gl: &mut dyn Gl) -> SkyRenderer {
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

impl SkyRenderer {
    pub fn draw(&self, gl: &mut dyn Gl, frame: &Frame) {
        let view_proj = frame.projection.mul(frame.view_rotation);
        let sky_color = anaglyph::color(frame.pass.is_some(), frame.sky_color);

        gl.depth_mask(FALSE);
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
            gl.enable(BLEND);
            gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);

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

            let gpu = GpuMesh::upload(gl, &glow);
            gpu.draw(gl);
            gpu.deinit(gl);
            glow.deinit();
        }

        gl.enable(BLEND);
        gl.blend_func(SRC_ALPHA, ONE);

        let spun = view_proj.mul(Mat4::rotation_x(frame.celestial_angle * 360.0 * DEGREES));
        frame.shader.set_mat4(gl, Uniform::UViewProj, spun.m);
        frame.shader.set_vec4(gl, Uniform::UTint, OPAQUE_WHITE);
        frame.shader.set_int(gl, Uniform::UTextured, 1);
        gl.active_texture(TEXTURE0);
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

        gl.disable(BLEND);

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
        gl.depth_mask(TRUE);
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

pub fn draw_clouds(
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

    gl.enable(BLEND);
    gl.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);

    frame
        .shader
        .set_mat4(gl, Uniform::UViewProj, frame.view_proj.m);
    frame
        .shader
        .set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    frame.shader.set_int(gl, Uniform::UAlphaTest, 1);
    frame.shader.set_int(gl, Uniform::UTextured, 1);
    frame.shader.set_vec4(gl, Uniform::UTint, OPAQUE_WHITE);
    gl.active_texture(TEXTURE0);
    frame.shader.set_int(gl, Uniform::UAtlas, 0);
    frame.textures.clouds.bind(gl);

    let gpu = GpuMesh::upload(gl, &mesh);

    if fancy {
        gl.color_mask(FALSE, FALSE, FALSE, FALSE);
        gpu.draw(gl);
        anaglyph::restore_mask(gl, pass);
        gpu.draw(gl);
    } else {
        gpu.draw(gl);
    }

    frame.textures.terrain.bind(gl);
    gl.disable(BLEND);

    gpu.deinit(gl);
    mesh.deinit();
}
