//! Port of `src/render/sky.zig`.
//!
//! Sky geometry and color math: the dome/void planes, the sun and moon
//! quads, the star field, sunrise glow, flat and fancy clouds, the
//! day/night color curves and the rain/thunder weather tints. All of it is
//! pure computation over the fixed-point `math` helpers and the
//! Java-compatible RNG from `rosebed-core`.

use rosebed_core::math::util;
use rosebed_core::math::Vec3;
use rosebed_core::world::JavaRandom;

pub type Color = [f32; 3];

pub const DOME_HEIGHT: f32 = 16.0;
pub const VOID_HEIGHT: f32 = -16.0;
pub const SUN_RADIUS: f32 = 30.0;
pub const MOON_RADIUS: f32 = 20.0;
pub const BODY_DISTANCE: f32 = 100.0;
pub const STAR_COUNT: u32 = 1500;
pub const STAR_SEED: i64 = 10842;

const PLANE_STEP: i32 = 64;
const PLANE_REACH: i32 = PLANE_STEP * (256 / PLANE_STEP + 2);

const WHITE: [u8; 4] = [255, 255, 255, 255];

// PORT-STUB: `src/render/MeshBuilder.zig` (already ported as
// `rosebed-render-core::mesh_builder`) is not a dependency of this crate, so
// the subset `sky.zig` uses is mirrored here: vertices with positions, UVs and
// colors, plus the two triangles of every appended quad.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub u: f32,
    pub v: f32,
    pub color: [u8; 4],
}

#[derive(Debug, Default)]
pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    /// Frees the vertex and index buffers. Rust would also just drop the
    /// builder; this mirrors the original's explicit teardown.
    pub fn deinit(&mut self) {
        self.vertices = Vec::new();
        self.indices = Vec::new();
    }

    pub fn quad_shaded(
        &mut self,
        positions: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        colors: [[u8; 4]; 4],
    ) {
        self.vertices.reserve(4);
        self.indices.reserve(6);
        let base = u32::try_from(self.vertices.len()).expect("vertex count exceeds u32");
        for ((p, uv), color) in positions.into_iter().zip(uvs).zip(colors) {
            self.vertices.push(Vertex {
                x: p[0],
                y: p[1],
                z: p[2],
                u: uv[0],
                v: uv[1],
                color,
            });
        }
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
        self.quad_shaded(positions, uvs, [color; 4]);
    }
}

fn append_plane(mesh: &mut MeshBuilder, height: f32, facing_up: bool) {
    let mut x: i32 = -PLANE_REACH;
    while x <= PLANE_REACH {
        let mut z: i32 = -PLANE_REACH;
        while z <= PLANE_REACH {
            let x0: f32 = x as f32;
            let z0: f32 = z as f32;
            let x1: f32 = (x + PLANE_STEP) as f32;
            let z1: f32 = (z + PLANE_STEP) as f32;
            let corners: [[f32; 3]; 4] = if facing_up {
                [
                    [x0, height, z0],
                    [x1, height, z0],
                    [x1, height, z1],
                    [x0, height, z1],
                ]
            } else {
                [
                    [x1, height, z0],
                    [x0, height, z0],
                    [x0, height, z1],
                    [x1, height, z1],
                ]
            };
            mesh.quad(corners, [[0.0, 0.0]; 4], WHITE);
            z += PLANE_STEP;
        }
        x += PLANE_STEP;
    }
}

pub fn append_dome(mesh: &mut MeshBuilder) {
    append_plane(mesh, DOME_HEIGHT, true);
}

pub fn append_void_plane(mesh: &mut MeshBuilder) {
    append_plane(mesh, VOID_HEIGHT, false);
}

pub fn append_body(mesh: &mut MeshBuilder, radius: f32, above: bool) {
    let y: f32 = if above { BODY_DISTANCE } else { -BODY_DISTANCE };
    let corners: [[f32; 3]; 4] = if above {
        [
            [-radius, y, -radius],
            [radius, y, -radius],
            [radius, y, radius],
            [-radius, y, radius],
        ]
    } else {
        [
            [-radius, y, radius],
            [radius, y, radius],
            [radius, y, -radius],
            [-radius, y, -radius],
        ]
    };
    let uvs: [[f32; 2]; 4] = if above {
        [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
    } else {
        [[1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [1.0, 0.0]]
    };
    mesh.quad(corners, uvs, WHITE);
}

pub fn append_stars(mesh: &mut MeshBuilder) {
    let mut rand = JavaRandom::new(STAR_SEED);

    for _ in 0..STAR_COUNT {
        let mut x: f64 = (rand.next_float() as f64) * 2.0 - 1.0;
        let mut y: f64 = (rand.next_float() as f64) * 2.0 - 1.0;
        let mut z: f64 = (rand.next_float() as f64) * 2.0 - 1.0;
        let size: f64 = 0.25 + (rand.next_float() as f64) * 0.25;
        let length_squared = x * x + y * y + z * z;
        if length_squared >= 1.0 || length_squared <= 0.01 {
            continue;
        }

        let scale = 1.0 / length_squared.sqrt();
        x *= scale;
        y *= scale;
        z *= scale;
        let center_x = x * 100.0;
        let center_y = y * 100.0;
        let center_z = z * 100.0;

        let yaw = x.atan2(z);
        let sin_yaw = yaw.sin();
        let cos_yaw = yaw.cos();
        let pitch = (x * x + z * z).sqrt().atan2(y);
        let sin_pitch = pitch.sin();
        let cos_pitch = pitch.cos();
        let spin = rand.next_double() * std::f64::consts::PI * 2.0;
        let sin_spin = spin.sin();
        let cos_spin = spin.cos();

        let mut corners: [[f32; 3]; 4] = [[0.0; 3]; 4];
        for (corner, out) in corners.iter_mut().enumerate() {
            let corner = corner as i32;
            let offset_a = ((corner & 2) - 1) as f64 * size;
            let offset_b = (((corner + 1) & 2) - 1) as f64 * size;
            let spun_a = offset_a * cos_spin - offset_b * sin_spin;
            let spun_b = offset_b * cos_spin + offset_a * sin_spin;
            let tilted = spun_a * sin_pitch;
            let depth = -spun_a * cos_pitch;
            *out = [
                (center_x + depth * sin_yaw - spun_b * cos_yaw) as f32,
                (center_y + tilted) as f32,
                (center_z + spun_b * sin_yaw + depth * cos_yaw) as f32,
            ];
        }
        mesh.quad(corners, [[0.0, 0.0]; 4], WHITE);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sunrise {
    pub color: [f32; 4],
    pub angle: f32,
}

pub fn sunrise_colors(celestial_angle: f32) -> Option<Sunrise> {
    const REACH: f32 = 0.4;
    let height = util::cos(celestial_angle * std::f32::consts::PI * 2.0);
    if height < -REACH || height > REACH {
        return None;
    }

    let position = height / REACH * 0.5 + 0.5;
    let mut alpha = 1.0 - (1.0 - util::sin(position * std::f32::consts::PI)) * 0.99;
    alpha *= alpha;
    Some(Sunrise {
        color: [
            position * 0.3 + 0.7,
            position * position * 0.7 + 0.2,
            position * position * 0.0 + 0.2,
            alpha,
        ],
        angle: celestial_angle,
    })
}

pub fn append_sunrise_glow(mesh: &mut MeshBuilder, sunrise: Sunrise) {
    const SEGMENTS: usize = 16;
    let center: [u8; 4] = [
        color_byte(sunrise.color[0]),
        color_byte(sunrise.color[1]),
        color_byte(sunrise.color[2]),
        color_byte(sunrise.color[3]),
    ];
    let rim: [u8; 4] = [center[0], center[1], center[2], 0];

    for segment in 0..SEGMENTS {
        let first = segment as f32 * std::f32::consts::PI * 2.0 / SEGMENTS as f32;
        let second = (segment + 1) as f32 * std::f32::consts::PI * 2.0 / SEGMENTS as f32;
        let points = [first, second];
        let mut edge: [[f32; 3]; 2] = [[0.0; 3]; 2];
        for (i, theta) in points.into_iter().enumerate() {
            let sin = util::sin(theta);
            let cos = util::cos(theta);
            edge[i] = [sin * 120.0, cos * 120.0, -cos * 40.0 * sunrise.color[3]];
        }
        mesh.quad_shaded(
            [[0.0, 100.0, 0.0], edge[0], edge[1], edge[1]],
            [[0.0, 0.0]; 4],
            [center, rim, rim, rim],
        );
    }
}

pub const CLOUD_HEIGHT: f32 = 108.0;
pub const CLOUD_ALPHA: u8 = 204;
pub const CLOUD_SCROLL_PER_TICK: f64 = 0.03;

const CLOUD_CELL: i32 = 32;
const CLOUD_REACH: i32 = CLOUD_CELL * (256 / CLOUD_CELL);
const CLOUD_UV_SCALE: f64 = 0.5 / 1024.0;
const CLOUD_WRAP: f64 = 2048.0;

pub fn cloud_color(celestial_angle: f32) -> Color {
    let factor = day_factor(celestial_angle);
    [
        factor * 0.9 + 0.1,
        factor * 0.9 + 0.1,
        factor * 0.85 + 0.15,
    ]
}

fn wrap_cloud(value: f64) -> f64 {
    value - (util::floor_double(value / CLOUD_WRAP) as f64) * CLOUD_WRAP
}

pub fn append_clouds(mesh: &mut MeshBuilder, eye: Vec3, scroll: f64, color: Color) {
    let anchor_x = wrap_cloud(eye.x + scroll);
    let anchor_z = wrap_cloud(eye.z);
    let height: f32 = (CLOUD_HEIGHT as f64 - eye.y + 0.33) as f32;
    let offset_u: f64 = anchor_x * CLOUD_UV_SCALE;
    let offset_v: f64 = anchor_z * CLOUD_UV_SCALE;

    let tint: [u8; 4] = [
        color_byte(color[0]),
        color_byte(color[1]),
        color_byte(color[2]),
        CLOUD_ALPHA,
    ];

    let mut x: i32 = -CLOUD_REACH;
    while x < CLOUD_REACH {
        let mut z: i32 = -CLOUD_REACH;
        while z < CLOUD_REACH {
            let x0: f32 = x as f32;
            let x1: f32 = (x + CLOUD_CELL) as f32;
            let z0: f32 = z as f32;
            let z1: f32 = (z + CLOUD_CELL) as f32;
            let left: f32 = ((x0 as f64) * CLOUD_UV_SCALE + offset_u) as f32;
            let right: f32 = ((x1 as f64) * CLOUD_UV_SCALE + offset_u) as f32;
            let near: f32 = ((z0 as f64) * CLOUD_UV_SCALE + offset_v) as f32;
            let far: f32 = ((z1 as f64) * CLOUD_UV_SCALE + offset_v) as f32;

            mesh.quad(
                [
                    [x0, height, z1],
                    [x1, height, z1],
                    [x1, height, z0],
                    [x0, height, z0],
                ],
                [
                    [left, far],
                    [right, far],
                    [right, near],
                    [left, near],
                ],
                tint,
            );
            z += CLOUD_CELL;
        }
        x += CLOUD_CELL;
    }
}

pub const FANCY_CELL: f32 = 12.0;
pub const FANCY_THICKNESS: f32 = 4.0;
pub const FANCY_PATCH: i32 = 8;
pub const FANCY_RADIUS: i32 = 3;
const FANCY_UV_SCALE: f64 = 1.0 / 256.0;
const FANCY_INSET: f32 = 1.0 / 1024.0;

fn cloud_shade(color: Color, factor: f32) -> [u8; 4] {
    [
        color_byte(color[0] * factor),
        color_byte(color[1] * factor),
        color_byte(color[2] * factor),
        CLOUD_ALPHA,
    ]
}

/// The local `u.at` helper from the original: scale a tile coordinate and
/// shift it by the wrapped origin.
fn u_at(a: f32, origin: f64) -> f32 {
    ((a as f64) * FANCY_UV_SCALE + origin) as f32
}

pub fn append_fancy_clouds(mesh: &mut MeshBuilder, eye: Vec3, scroll: f64, color: Color) {
    let anchor_x = wrap_cloud((eye.x + scroll) / FANCY_CELL as f64);
    let anchor_z = wrap_cloud(eye.z / FANCY_CELL as f64 + 0.33);
    let height: f32 = (CLOUD_HEIGHT as f64 - eye.y + 0.33) as f32;

    let base_u = anchor_x.floor() * FANCY_UV_SCALE;
    let base_v = anchor_z.floor() * FANCY_UV_SCALE;
    let frac_x: f32 = (anchor_x - anchor_x.floor()) as f32;
    let frac_z: f32 = (anchor_z - anchor_z.floor()) as f32;

    let patch: f32 = FANCY_PATCH as f32;
    let top = cloud_shade(color, 1.0);
    let bottom = cloud_shade(color, 0.7);
    let along_x = cloud_shade(color, 0.9);
    let along_z = cloud_shade(color, 0.8);

    let mut px: i32 = -FANCY_RADIUS + 1;
    while px <= FANCY_RADIUS {
        let mut pz: i32 = -FANCY_RADIUS + 1;
        while pz <= FANCY_RADIUS {
            let tile_x: f32 = (px * FANCY_PATCH) as f32;
            let tile_z: f32 = (pz * FANCY_PATCH) as f32;
            let ox = tile_x - frac_x;
            let oz = tile_z - frac_z;

            if height > -FANCY_THICKNESS - 1.0 {
                mesh.quad(
                    [
                        [ox * FANCY_CELL, height, (oz + patch) * FANCY_CELL],
                        [(ox + patch) * FANCY_CELL, height, (oz + patch) * FANCY_CELL],
                        [(ox + patch) * FANCY_CELL, height, oz * FANCY_CELL],
                        [ox * FANCY_CELL, height, oz * FANCY_CELL],
                    ],
                    [
                        [u_at(tile_x, base_u), u_at(tile_z + patch, base_v)],
                        [u_at(tile_x + patch, base_u), u_at(tile_z + patch, base_v)],
                        [u_at(tile_x + patch, base_u), u_at(tile_z, base_v)],
                        [u_at(tile_x, base_u), u_at(tile_z, base_v)],
                    ],
                    bottom,
                );
            }

            if height <= FANCY_THICKNESS + 1.0 {
                let y = height + FANCY_THICKNESS - FANCY_INSET;
                mesh.quad(
                    [
                        [ox * FANCY_CELL, y, (oz + patch) * FANCY_CELL],
                        [(ox + patch) * FANCY_CELL, y, (oz + patch) * FANCY_CELL],
                        [(ox + patch) * FANCY_CELL, y, oz * FANCY_CELL],
                        [ox * FANCY_CELL, y, oz * FANCY_CELL],
                    ],
                    [
                        [u_at(tile_x, base_u), u_at(tile_z + patch, base_v)],
                        [u_at(tile_x + patch, base_u), u_at(tile_z + patch, base_v)],
                        [u_at(tile_x + patch, base_u), u_at(tile_z, base_v)],
                        [u_at(tile_x, base_u), u_at(tile_z, base_v)],
                    ],
                    top,
                );
            }

            let mut slice: i32 = 0;
            while slice < FANCY_PATCH {
                let step: f32 = slice as f32;
                let seam = u_at(tile_x + step + 0.5, base_u);
                let near_v = u_at(tile_z, base_v);
                let far_v = u_at(tile_z + patch, base_v);

                if px > -1 {
                    let x = (ox + step) * FANCY_CELL;
                    mesh.quad(
                        [
                            [x, height, (oz + patch) * FANCY_CELL],
                            [x, height + FANCY_THICKNESS, (oz + patch) * FANCY_CELL],
                            [x, height + FANCY_THICKNESS, oz * FANCY_CELL],
                            [x, height, oz * FANCY_CELL],
                        ],
                        [
                            [seam, far_v],
                            [seam, far_v],
                            [seam, near_v],
                            [seam, near_v],
                        ],
                        along_x,
                    );
                }
                if px <= 1 {
                    let x = (ox + step + 1.0 - FANCY_INSET) * FANCY_CELL;
                    mesh.quad(
                        [
                            [x, height, (oz + patch) * FANCY_CELL],
                            [x, height + FANCY_THICKNESS, (oz + patch) * FANCY_CELL],
                            [x, height + FANCY_THICKNESS, oz * FANCY_CELL],
                            [x, height, oz * FANCY_CELL],
                        ],
                        [
                            [seam, far_v],
                            [seam, far_v],
                            [seam, near_v],
                            [seam, near_v],
                        ],
                        along_x,
                    );
                }

                let rung = u_at(tile_z + step + 0.5, base_v);
                let left_u = u_at(tile_x, base_u);
                let right_u = u_at(tile_x + patch, base_u);

                if pz > -1 {
                    let z = (oz + step) * FANCY_CELL;
                    mesh.quad(
                        [
                            [ox * FANCY_CELL, height + FANCY_THICKNESS, z],
                            [(ox + patch) * FANCY_CELL, height + FANCY_THICKNESS, z],
                            [(ox + patch) * FANCY_CELL, height, z],
                            [ox * FANCY_CELL, height, z],
                        ],
                        [
                            [left_u, rung],
                            [right_u, rung],
                            [right_u, rung],
                            [left_u, rung],
                        ],
                        along_z,
                    );
                }
                if pz <= 1 {
                    let z = (oz + step + 1.0 - FANCY_INSET) * FANCY_CELL;
                    mesh.quad(
                        [
                            [ox * FANCY_CELL, height + FANCY_THICKNESS, z],
                            [(ox + patch) * FANCY_CELL, height + FANCY_THICKNESS, z],
                            [(ox + patch) * FANCY_CELL, height, z],
                            [ox * FANCY_CELL, height, z],
                        ],
                        [
                            [left_u, rung],
                            [right_u, rung],
                            [right_u, rung],
                            [left_u, rung],
                        ],
                        along_z,
                    );
                }

                slice += 1;
            }
            pz += 1;
        }
        px += 1;
    }
}

pub fn star_brightness(celestial_angle: f32) -> f32 {
    let visibility = (1.0
        - (util::cos(celestial_angle * std::f32::consts::PI * 2.0) * 2.0 + 12.0 / 16.0))
        .clamp(0.0, 1.0);
    visibility * visibility * 0.5
}

fn day_factor(celestial_angle: f32) -> f32 {
    (util::cos(celestial_angle * std::f32::consts::PI * 2.0) * 2.0 + 0.5).clamp(0.0, 1.0)
}

fn level(value: f32) -> u8 {
    (value * 255.0 + 0.5) as u8
}

fn color_byte(value: f32) -> u8 {
    (value * 255.0) as u8
}

fn hsb_to_rgb(hue: f32, saturation: f32, brightness: f32) -> [u8; 3] {
    if saturation == 0.0 {
        let gray = level(brightness);
        return [gray, gray, gray];
    }

    let wrapped = (hue - hue.floor()) * 6.0;
    let fraction = wrapped - wrapped.floor();
    let p = brightness * (1.0 - saturation);
    let q = brightness * (1.0 - saturation * fraction);
    let t = brightness * (1.0 - saturation * (1.0 - fraction));

    // `@as(u3, @intFromFloat(wrapped))` in the original; `wrapped` is in
    // `[0, 6)` so the truncation is identical without the 3-bit wrap.
    match wrapped as u32 {
        0 => [level(brightness), level(t), level(p)],
        1 => [level(q), level(brightness), level(p)],
        2 => [level(p), level(brightness), level(t)],
        3 => [level(p), level(q), level(brightness)],
        4 => [level(t), level(p), level(brightness)],
        _ => [level(brightness), level(p), level(q)],
    }
}

pub fn sky_color_by_temp(temperature: f32) -> [u8; 3] {
    let scaled = (temperature / 3.0).clamp(-1.0, 1.0);
    hsb_to_rgb(224.0 / 360.0 - scaled * 0.05, 0.5 + scaled * 0.1, 1.0)
}

pub fn sky_color(temperature: f32, celestial_angle: f32) -> Color {
    let rgb = sky_color_by_temp(temperature);
    let factor = day_factor(celestial_angle);
    [
        rgb[0] as f32 / 255.0 * factor,
        rgb[1] as f32 / 255.0 * factor,
        rgb[2] as f32 / 255.0 * factor,
    ]
}

pub const RAIN_SKY_MIX: f32 = 12.0 / 16.0;
pub const RAIN_SKY_GREY: f32 = 0.6;
pub const STORM_SKY_GREY: f32 = 0.2;
pub const FLASH_LIFT: f32 = 0.45;
pub const RAIN_FOG_DIM: f32 = 0.5;
pub const RAIN_FOG_BLUE: f32 = 0.4;
pub const STORM_FOG_DIM: f32 = 0.5;

fn greyed(color: Color, weight: f32, grey_scale: f32) -> Color {
    let grey = (color[0] * 0.3 + color[1] * 0.59 + color[2] * 0.11) * grey_scale;
    let keep = 1.0 - weight * RAIN_SKY_MIX;
    [
        color[0] * keep + grey * (1.0 - keep),
        color[1] * keep + grey * (1.0 - keep),
        color[2] * keep + grey * (1.0 - keep),
    ]
}

pub fn weathered_sky_color(color: Color, rain: f32, thunder: f32, flash: f32) -> Color {
    let mut out = color;
    if rain > 0.0 {
        out = greyed(out, rain, RAIN_SKY_GREY);
    }
    if thunder > 0.0 {
        out = greyed(out, thunder, STORM_SKY_GREY);
    }
    if flash <= 0.0 {
        return out;
    }

    let lit = flash.min(1.0) * FLASH_LIFT;
    [
        out[0] * (1.0 - lit) + 0.8 * lit,
        out[1] * (1.0 - lit) + 0.8 * lit,
        out[2] * (1.0 - lit) + 1.0 * lit,
    ]
}

pub fn weathered_fog_color(color: Color, rain: f32, thunder: f32) -> Color {
    let mut out = color;
    if rain > 0.0 {
        let dim = 1.0 - rain * RAIN_FOG_DIM;
        let blue = 1.0 - rain * RAIN_FOG_BLUE;
        out = [out[0] * dim, out[1] * dim, out[2] * blue];
    }
    if thunder > 0.0 {
        let dim = 1.0 - thunder * STORM_FOG_DIM;
        out = [out[0] * dim, out[1] * dim, out[2] * dim];
    }
    out
}

pub fn fog_color(celestial_angle: f32) -> Color {
    let factor = day_factor(celestial_angle);
    [
        192.0 / 255.0 * (factor * 0.94 + 0.06),
        216.0 / 255.0 * (factor * 0.94 + 0.06),
        factor * 0.91 + 0.09,
    ]
}

/// The original takes a `u2`; the domain is kept in the debug assertion.
pub fn far_plane_distance(render_distance: u8) -> f32 {
    debug_assert!(render_distance < 4, "render distance is a u2 in the original");
    (256u32 >> render_distance) as f32
}

pub fn blended_fog_color(sky: Color, fog: Color, render_distance: u8) -> Color {
    debug_assert!(render_distance < 4, "render distance is a u2 in the original");
    let near_fraction = 1.0 / (4 - render_distance as u32) as f32;
    let weight = 1.0 - near_fraction.powf(0.25);
    [
        fog[0] + (sky[0] - fog[0]) * weight,
        fog[1] + (sky[1] - fog[1]) * weight,
        fog[2] + (sky[2] - fog[2]) * weight,
    ]
}

pub const FOG_BRIGHTNESS_STEP: f32 = 0.1;

pub fn fog_brightness_target(light: f32, render_distance: u8) -> f32 {
    debug_assert!(render_distance < 4, "render distance is a u2 in the original");
    let floor = (3 - render_distance as u32) as f32 / 3.0;
    light * (1.0 - floor) + floor
}

pub fn dimmed(color: Color, brightness: f32) -> Color {
    [
        color[0] * brightness,
        color[1] * brightness,
        color[2] * brightness,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_planes_cover_the_originals_grid_extent() {
        let mut mesh = MeshBuilder::default();

        append_dome(&mut mesh);
        let span = 2 * PLANE_REACH / PLANE_STEP + 1;
        assert_eq!((span * span * 4) as usize, mesh.vertices.len());

        let mut lowest: f32 = f32::MAX;
        let mut highest: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest = lowest.min(v.x);
            highest = highest.max(v.x);
            assert_eq!(DOME_HEIGHT, v.y);
        }
        assert_eq!(-(PLANE_REACH as f32), lowest);
        assert_eq!(PLANE_REACH as f32 + PLANE_STEP as f32, highest);

        mesh.deinit();
    }

    #[test]
    fn stars_land_on_a_sphere_of_radius_100_and_are_fewer_than_the_attempts() {
        let mut mesh = MeshBuilder::default();

        append_stars(&mut mesh);

        let drawn = mesh.vertices.len() / 4;
        assert!(drawn > 0);
        assert!(drawn < STAR_COUNT as usize);

        for v in &mesh.vertices {
            let distance = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
            assert!(distance > 95.0 && distance < 105.0);
        }

        mesh.deinit();
    }

    #[test]
    fn the_cloud_layer_tiles_the_originals_grid_and_sits_above_the_camera() {
        let mut mesh = MeshBuilder::default();

        append_clouds(&mut mesh, Vec3::new(0.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);

        let cells = 2 * CLOUD_REACH / CLOUD_CELL;
        assert_eq!((cells * cells * 4) as usize, mesh.vertices.len());
        for v in &mesh.vertices {
            assert!((CLOUD_HEIGHT - 64.0 + 0.33 - v.y).abs() < 1.0e-4);
            assert_eq!(CLOUD_ALPHA, v.color[3]);
        }

        mesh.deinit();
    }

    #[test]
    fn clouds_stay_anchored_to_the_world_as_the_camera_moves() {
        let mut still = MeshBuilder::default();
        let mut moved = MeshBuilder::default();

        append_clouds(&mut still, Vec3::new(0.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);
        append_clouds(&mut moved, Vec3::new(512.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);

        assert_eq!(still.vertices[0].x, moved.vertices[0].x);
        assert!(still.vertices[0].u != moved.vertices[0].u);

        still.deinit();
        moved.deinit();
    }

    fn cloud_face_colors(mesh: &MeshBuilder) -> [bool; 4] {
        let mut seen: [bool; 4] = [false, false, false, false];
        for v in &mesh.vertices {
            if v.color[0] == color_byte(1.0) {
                seen[0] = true;
            }
            if v.color[0] == color_byte(0.7) {
                seen[1] = true;
            }
            if v.color[0] == color_byte(0.9) {
                seen[2] = true;
            }
            if v.color[0] == color_byte(0.8) {
                seen[3] = true;
            }
        }
        seen
    }

    #[test]
    fn from_below_a_fancy_cloud_shows_its_underside_and_sides_but_no_top() {
        let mut mesh = MeshBuilder::default();

        append_fancy_clouds(&mut mesh, Vec3::new(0.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);

        let seen = cloud_face_colors(&mesh);
        assert!(!seen[0]);
        assert!(seen[1]);
        assert!(seen[2]);
        assert!(seen[3]);

        mesh.deinit();
    }

    #[test]
    fn from_above_a_fancy_cloud_shows_its_top_but_no_underside() {
        let mut mesh = MeshBuilder::default();

        append_fancy_clouds(&mut mesh, Vec3::new(0.0, 400.0, 0.0), 0.0, [1.0, 1.0, 1.0]);

        let seen = cloud_face_colors(&mesh);
        assert!(seen[0]);
        assert!(!seen[1]);

        mesh.deinit();
    }

    #[test]
    fn a_fancy_cloud_is_a_box_four_units_thick() {
        let mut mesh = MeshBuilder::default();

        append_fancy_clouds(&mut mesh, Vec3::new(0.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);

        let mut lowest: f32 = f32::MAX;
        let mut highest: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest = lowest.min(v.y);
            highest = highest.max(v.y);
        }
        assert!((FANCY_THICKNESS - (highest - lowest)).abs() < 1.0e-3);

        mesh.deinit();
    }

    #[test]
    fn fancy_clouds_are_far_thicker_geometry_than_the_flat_layer() {
        let mut flat = MeshBuilder::default();
        let mut fancy = MeshBuilder::default();

        append_clouds(&mut flat, Vec3::new(0.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);
        append_fancy_clouds(&mut fancy, Vec3::new(0.0, 64.0, 0.0), 0.0, [1.0, 1.0, 1.0]);

        assert!(fancy.vertices.len() > flat.vertices.len());
        for v in &fancy.vertices {
            assert_eq!(CLOUD_ALPHA, v.color[3]);
        }

        flat.deinit();
        fancy.deinit();
    }

    #[test]
    fn a_dry_sky_is_left_exactly_as_it_was() {
        let clear: Color = [0.4, 0.6, 1.0];
        let same = weathered_sky_color(clear, 0.0, 0.0, 0.0);

        assert_eq!(clear[0], same[0]);
        assert_eq!(clear[1], same[1]);
        assert_eq!(clear[2], same[2]);

        let fog = weathered_fog_color(clear, 0.0, 0.0);
        assert_eq!(clear[2], fog[2]);
    }
}
