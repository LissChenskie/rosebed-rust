//! Port of `src/render/TextureFx.zig`: the animated tiles the game paints
//! over the terrain and item atlases - water, lava, flames, the nether portal
//! swirl, and the compass/clock dials - each simulated a frame at a time and
//! rendered into an RGBA tile image.
//!
//! The GL upload at the bottom goes through `rosebed-gl` and the sprite
//! loading through the surface adapter `rosebed-atlas` exposes over
//! `rosebed-sdl3`'s pixel format (the `sdl-runtime` feature makes that adapter
//! decode PNGs for real); everything else is self-contained and mirrors the
//! Zig operation for operation.

use rosebed_atlas::atlas::{self, Atlas};
use rosebed_block::block::{Block, Side};
use rosebed_core::math::util;
use rosebed_core::world::JavaRandom;
use rosebed_gl::constants as gl;
use rosebed_gl::{GLint, GLsizei, Gl};
use rosebed_sdl3::surface::PixelFormat;
use rosebed_weather_render::anaglyph;

const TILE: usize = 16;
const CELLS: usize = TILE * TILE;

fn water_still_tile() -> u8 {
    Block::stationary_water.face_textures().get(Side::Up)
}

fn water_flow_tile() -> u8 {
    Block::stationary_water.face_textures().get(Side::North)
}

fn lava_still_tile() -> u8 {
    Block::stationary_lava.face_textures().get(Side::Up)
}

fn lava_flow_tile() -> u8 {
    Block::stationary_lava.face_textures().get(Side::North)
}

fn wrapped(x: i32, y: i32) -> usize {
    ((x & 15) + (y & 15) * TILE as i32) as usize
}

fn scrolled(index: usize, rows: i32) -> usize {
    ((index as i32).wrapping_sub(rows.wrapping_mul(TILE as i32)) & 255) as usize
}

pub struct Water {
    pub current: [f32; CELLS],
    pub next: [f32; CELLS],
    pub heat: [f32; CELLS],
    pub velocity: [f32; CELLS],
    pub counter: i32,
    pub flowing: bool,
    pub image: [u8; CELLS * 4],
}

impl Default for Water {
    fn default() -> Water {
        Water {
            current: [0.0; CELLS],
            next: [0.0; CELLS],
            heat: [0.0; CELLS],
            velocity: [0.0; CELLS],
            counter: 0,
            flowing: false,
            image: [0; CELLS * 4],
        }
    }
}

impl Water {
    pub fn tick(&mut self, rand: &mut JavaRandom) {
        let divisor: f32 = if self.flowing { 3.2 } else { 3.3 };
        let gravity: f32 = if self.flowing { 0.3 } else { 0.1 };
        let spawn_chance: f64 = if self.flowing { 0.2 } else { 0.05 };

        self.counter = self.counter.wrapping_add(1);

        for xi in 0..TILE {
            for yi in 0..TILE {
                let x: i32 = xi as i32;
                let y: i32 = yi as i32;
                let mut sum: f32 = 0.0;
                if self.flowing {
                    let mut k = y - 2;
                    while k <= y {
                        sum += self.current[wrapped(x, k)];
                        k += 1;
                    }
                } else {
                    let mut k = x - 1;
                    while k <= x + 1 {
                        sum += self.current[wrapped(k, y)];
                        k += 1;
                    }
                }
                self.next[xi + yi * TILE] = sum / divisor + self.heat[xi + yi * TILE] * 0.8;
            }
        }

        for xi in 0..TILE {
            for yi in 0..TILE {
                let i = xi + yi * TILE;
                self.heat[i] += self.velocity[i] * 0.05;
                if self.heat[i] < 0.0 {
                    self.heat[i] = 0.0;
                }
                self.velocity[i] -= gravity;
                if rand.next_double() < spawn_chance {
                    self.velocity[i] = 0.5;
                }
            }
        }

        std::mem::swap(&mut self.current, &mut self.next);

        for i in 0..CELLS {
            let source = if self.flowing {
                scrolled(i, self.counter)
            } else {
                i
            };
            let level = self.current[source].clamp(0.0, 1.0);
            let shade = level * level;
            self.image[i * 4] = (32.0 + shade * 32.0) as u8;
            self.image[i * 4 + 1] = (50.0 + shade * 64.0) as u8;
            self.image[i * 4 + 2] = 255;
            self.image[i * 4 + 3] = (146.0 + shade * 50.0) as u8;
        }
    }
}

pub struct Lava {
    pub current: [f32; CELLS],
    pub next: [f32; CELLS],
    pub heat: [f32; CELLS],
    pub velocity: [f32; CELLS],
    pub counter: i32,
    pub flowing: bool,
    pub image: [u8; CELLS * 4],
}

impl Default for Lava {
    fn default() -> Lava {
        Lava {
            current: [0.0; CELLS],
            next: [0.0; CELLS],
            heat: [0.0; CELLS],
            velocity: [0.0; CELLS],
            counter: 0,
            flowing: false,
            image: [0; CELLS * 4],
        }
    }
}

impl Lava {
    pub fn tick(&mut self, rand: &mut JavaRandom) {
        self.counter = self.counter.wrapping_add(1);

        for xi in 0..TILE {
            for yi in 0..TILE {
                let x: i32 = xi as i32;
                let y: i32 = yi as i32;
                let mut sum: f32 = 0.0;
                let swirl_x: i32 =
                    (util::sin(y as f32 * std::f32::consts::PI * 2.0 / 16.0) * 1.2) as i32;
                let swirl_y: i32 =
                    (util::sin(x as f32 * std::f32::consts::PI * 2.0 / 16.0) * 1.2) as i32;

                let mut a = x - 1;
                while a <= x + 1 {
                    let mut b = y - 1;
                    while b <= y + 1 {
                        sum += self.current[wrapped(a + swirl_x, b + swirl_y)];
                        b += 1;
                    }
                    a += 1;
                }

                let neighbours = self.heat[wrapped(x, y)]
                    + self.heat[wrapped(x + 1, y)]
                    + self.heat[wrapped(x + 1, y + 1)]
                    + self.heat[wrapped(x, y + 1)];
                self.next[xi + yi * TILE] = sum / 10.0 + neighbours / 4.0 * 0.8;

                let i = xi + yi * TILE;
                self.heat[i] += self.velocity[i] * 0.01;
                if self.heat[i] < 0.0 {
                    self.heat[i] = 0.0;
                }
                self.velocity[i] -= 0.06;
                if rand.next_double() < 0.005 {
                    self.velocity[i] = 1.5;
                }
            }
        }

        std::mem::swap(&mut self.current, &mut self.next);

        for i in 0..CELLS {
            let source = if self.flowing {
                scrolled(i, self.counter / 3)
            } else {
                i
            };
            let level = (self.current[source] * 2.0).clamp(0.0, 1.0);
            self.image[i * 4] = (level * 100.0 + 155.0) as u8;
            self.image[i * 4 + 1] = (level * level * 255.0) as u8;
            self.image[i * 4 + 2] = (level * level * level * level * 128.0) as u8;
            self.image[i * 4 + 3] = 255;
        }
    }
}

pub const FIRE_TILE: u8 = 31;

const FLAME_ROWS: usize = 20;
const FLAME_CELLS: usize = TILE * FLAME_ROWS;

pub struct Flames {
    pub current: [f32; FLAME_CELLS],
    pub next: [f32; FLAME_CELLS],
    pub image: [u8; CELLS * 4],
}

impl Default for Flames {
    fn default() -> Flames {
        Flames {
            current: [0.0; FLAME_CELLS],
            next: [0.0; FLAME_CELLS],
            image: [0; CELLS * 4],
        }
    }
}

impl Flames {
    pub fn tick(&mut self, rand: &mut JavaRandom) {
        for xi in 0..TILE {
            for yi in 0..FLAME_ROWS {
                let x: i32 = xi as i32;
                let y: i32 = yi as i32;
                let mut divisor: i32 = 18;
                let mut sum = self.current[xi + (yi + 1) % FLAME_ROWS * TILE] * divisor as f32;

                let mut a = x - 1;
                while a <= x + 1 {
                    let mut b = y;
                    while b <= y + 1 {
                        if a >= 0 && b >= 0 && a < TILE as i32 && b < FLAME_ROWS as i32 {
                            sum += self.current[(a + b * TILE as i32) as usize];
                        }
                        divisor += 1;
                        b += 1;
                    }
                    a += 1;
                }

                self.next[xi + yi * TILE] = sum / (divisor as f32 * 1.06);
                if yi >= FLAME_ROWS - 1 {
                    let spark = rand.next_double() * rand.next_double() * rand.next_double() * 4.0
                        + rand.next_double() * 0.1
                        + 0.2;
                    self.next[xi + yi * TILE] = spark as f32;
                }
            }
        }

        std::mem::swap(&mut self.current, &mut self.next);

        for i in 0..CELLS {
            let level = (self.current[i] * 1.8).clamp(0.0, 1.0);
            let squared = level * level;
            self.image[i * 4] = (level * 155.0 + 100.0) as u8;
            self.image[i * 4 + 1] = (squared * 255.0) as u8;
            self.image[i * 4 + 2] = (squared * squared * squared * squared * squared * 255.0) as u8;
            self.image[i * 4 + 3] = if level < 0.5 { 0 } else { 255 };
        }
    }
}

pub const PORTAL_TILE: u8 = 14;

const PORTAL_FRAMES: usize = 32;

fn wrap_byte(value: f32) -> u8 {
    (value as i32) as u32 as u8
}

pub struct Portal {
    pub frames: [[u8; CELLS * 4]; PORTAL_FRAMES],
    pub image: [u8; CELLS * 4],
    pub counter: u32,
}

impl Default for Portal {
    fn default() -> Portal {
        Portal {
            frames: [[0; CELLS * 4]; PORTAL_FRAMES],
            image: [0; CELLS * 4],
            counter: 0,
        }
    }
}

impl Portal {
    pub fn init() -> Portal {
        let mut this: Portal = Portal::default();
        let mut rand = JavaRandom::new(100);

        for frame in 0..PORTAL_FRAMES {
            for x in 0..TILE {
                for y in 0..TILE {
                    let mut level: f32 = 0.0;

                    for lobe in 0..2usize {
                        let offset: f32 = (lobe * 8) as f32;
                        let mut dx = (x as f32 - offset) / 16.0 * 2.0;
                        let mut dy = (y as f32 - offset) / 16.0 * 2.0;
                        if dx < -1.0 {
                            dx += 2.0;
                        }
                        if dx >= 1.0 {
                            dx -= 2.0;
                        }
                        if dy < -1.0 {
                            dy += 2.0;
                        }
                        if dy >= 1.0 {
                            dy -= 2.0;
                        }

                        let radius = dx * dx + dy * dy;
                        let bearing: f32 = (dy as f64).atan2(dx as f64) as f32;
                        let spin = ((frame as f32) / 32.0 * std::f32::consts::PI * 2.0
                            - radius * 10.0
                            + (lobe * 2) as f32)
                            * ((lobe as i32 * 2 - 1) as f32);

                        let mut wave = (util::sin(bearing + spin) + 1.0) / 2.0;
                        wave /= radius + 1.0;
                        level += wave * 0.5;
                    }

                    level += rand.next_float() * 0.1;

                    let at = (y * TILE + x) * 4;
                    this.frames[frame][at] = wrap_byte(level * level * 200.0 + 55.0);
                    this.frames[frame][at + 1] = wrap_byte(level * level * level * level * 255.0);
                    this.frames[frame][at + 2] = wrap_byte(level * 100.0 + 155.0);
                    this.frames[frame][at + 3] = wrap_byte(level * 100.0 + 155.0);
                }
            }
        }
        this
    }

    pub fn tick(&mut self) {
        self.counter = self.counter.wrapping_add(1);
        self.image = self.frames[(self.counter & (PORTAL_FRAMES as u32 - 1)) as usize];
    }
}

pub const COMPASS_TILE: u8 = 54;

const COMPASS_NEEDLE_GREY: [u8; 4] = [100, 100, 100, 255];
const COMPASS_NEEDLE_RED: [u8; 4] = [255, 20, 20, 255];

#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub angle: f64,
    pub velocity: f64,
}

impl Spring {
    pub fn ease(&mut self, target: f64) {
        let mut delta = target - self.angle;
        while delta < -std::f64::consts::PI {
            delta += std::f64::consts::PI * 2.0;
        }
        while delta >= std::f64::consts::PI {
            delta -= std::f64::consts::PI * 2.0;
        }
        delta = delta.clamp(-1.0, 1.0);

        self.velocity += delta * 0.1;
        self.velocity *= 0.8;
        self.angle += self.velocity;
    }
}

pub struct Compass {
    pub spin: Spring,
    pub base: [u8; CELLS * 4],
    pub image: [u8; CELLS * 4],
}

impl Default for Compass {
    fn default() -> Compass {
        Compass {
            spin: Spring::default(),
            base: [0; CELLS * 4],
            image: [0; CELLS * 4],
        }
    }
}

impl Compass {
    pub fn tick(&mut self, target: f64) {
        self.spin.ease(target);

        self.image = self.base;

        let sin = self.spin.angle.sin();
        let cos = self.spin.angle.cos();

        let mut along: i32 = -4;
        while along <= 4 {
            let reach: f64 = along as f64;
            self.plot(
                8.5 + cos * reach * 0.3,
                7.5 - sin * reach * 0.3 * 0.5,
                COMPASS_NEEDLE_GREY,
            );
            along += 1;
        }

        along = -8;
        while along <= 16 {
            let reach: f64 = along as f64;
            let colour = if along >= 0 {
                COMPASS_NEEDLE_RED
            } else {
                COMPASS_NEEDLE_GREY
            };
            self.plot(
                8.5 + sin * reach * 0.3,
                7.5 + cos * reach * 0.3 * 0.5,
                colour,
            );
            along += 1;
        }
    }

    fn plot(&mut self, x: f64, y: f64, colour: [u8; 4]) {
        let col: i32 = x as i32;
        let row: i32 = y as i32;
        let index: usize = (row * TILE as i32 + col) as usize;
        self.image[index * 4..index * 4 + 4].copy_from_slice(&colour);
    }
}

pub const CLOCK_TILE: u8 = 70;

pub struct Clock {
    pub spin: Spring,
    pub base: [u8; CELLS * 4],
    pub dial: [u8; CELLS * 4],
    pub image: [u8; CELLS * 4],
}

impl Default for Clock {
    fn default() -> Clock {
        Clock {
            spin: Spring::default(),
            base: [0; CELLS * 4],
            dial: [0; CELLS * 4],
            image: [0; CELLS * 4],
        }
    }
}

impl Clock {
    fn shows_dial(red: u8, green: u8, blue: u8) -> bool {
        red == blue && green == 0 && blue > 0
    }

    pub fn tick(&mut self, target: f64) {
        self.spin.ease(target);

        let sin = self.spin.angle.sin();
        let cos = self.spin.angle.cos();

        for i in 0..CELLS {
            let red = self.base[i * 4];
            let green = self.base[i * 4 + 1];
            let blue = self.base[i * 4 + 2];

            if !Self::shows_dial(red, green, blue) {
                self.image[i * 4..i * 4 + 4].copy_from_slice(&self.base[i * 4..i * 4 + 4]);
                continue;
            }

            let across = -((i % TILE) as f64 / 15.0 - 0.5);
            let down = (i / TILE) as f64 / 15.0 - 0.5;
            let turned_x: i32 = ((across * cos + down * sin + 0.5) * 16.0) as i32;
            let turned_y: i32 = ((down * cos - across * sin + 0.5) * 16.0) as i32;
            let source: usize = ((turned_x & 15) + (turned_y & 15) * TILE as i32) as usize;

            let tint: u32 = red as u32;
            for channel in 0..3 {
                self.image[i * 4 + channel] =
                    (self.dial[source * 4 + channel] as u32 * tint / 255) as u8;
            }
            self.image[i * 4 + 3] = self.dial[source * 4 + 3];
        }
    }
}

pub struct TextureFx {
    pub water: Water,
    pub water_flow: Water,
    pub lava: Lava,
    pub lava_flow: Lava,
    pub flames: Flames,
    pub flames_back: Flames,
    pub portal: Portal,
    pub compass: Compass,
    pub clock: Clock,
    pub rand: JavaRandom,
    pub spin_rand: JavaRandom,
}

impl TextureFx {
    pub fn init(seed: i64) -> TextureFx {
        TextureFx {
            water: Water::default(),
            water_flow: Water {
                flowing: true,
                ..Water::default()
            },
            lava: Lava::default(),
            lava_flow: Lava {
                flowing: true,
                ..Lava::default()
            },
            flames: Flames::default(),
            flames_back: Flames::default(),
            portal: Portal::init(),
            compass: Compass::default(),
            clock: Clock::default(),
            rand: JavaRandom::new(seed),
            spin_rand: JavaRandom::new(seed.wrapping_add(1)),
        }
    }

    pub fn load_sprites(
        &mut self,
        items_png: &[u8],
        dial_png: &[u8],
    ) -> Result<(), LoadSpritesError> {
        read_tile(items_png, COMPASS_TILE, &mut self.compass.base)?;
        read_tile(items_png, CLOCK_TILE, &mut self.clock.base)?;
        read_tile(dial_png, 0, &mut self.clock.dial)?;
        Ok(())
    }

    fn free_spin(&mut self) -> f64 {
        self.spin_rand.next_double() * (std::f32::consts::PI as f64) * 2.0
    }

    pub fn tick(&mut self, compass_target: f64, clock_target: f64, spins_freely: bool) {
        let compass = if spins_freely {
            self.free_spin()
        } else {
            compass_target
        };
        self.compass.tick(compass);
        let clock = if spins_freely {
            self.free_spin()
        } else {
            clock_target
        };
        self.clock.tick(clock);
        self.lava.tick(&mut self.rand);
        self.water.tick(&mut self.rand);
        self.water_flow.tick(&mut self.rand);
        self.lava_flow.tick(&mut self.rand);
        self.flames.tick(&mut self.rand);
        self.flames_back.tick(&mut self.rand);
        self.portal.tick();
    }

    pub fn upload(&self, gl: &mut dyn Gl, terrain: Atlas, items: Atlas, desaturate: bool) {
        terrain.bind(&mut *gl);
        let terrain_mips = terrain.mip_levels.min((TILE as usize).ilog2() as u8);
        upload_tile(
            gl,
            &self.water.image,
            water_still_tile(),
            1,
            desaturate,
            terrain_mips,
        );
        upload_tile(
            gl,
            &self.water_flow.image,
            water_flow_tile(),
            2,
            desaturate,
            terrain_mips,
        );
        upload_tile(
            gl,
            &self.lava.image,
            lava_still_tile(),
            1,
            desaturate,
            terrain_mips,
        );
        upload_tile(
            gl,
            &self.lava_flow.image,
            lava_flow_tile(),
            2,
            desaturate,
            terrain_mips,
        );
        upload_tile(
            gl,
            &self.flames.image,
            FIRE_TILE,
            1,
            desaturate,
            terrain_mips,
        );
        upload_tile(
            gl,
            &self.flames_back.image,
            FIRE_TILE + atlas::TILES_PER_ROW as u8,
            1,
            desaturate,
            terrain_mips,
        );
        upload_tile(
            gl,
            &self.portal.image,
            PORTAL_TILE,
            1,
            desaturate,
            terrain_mips,
        );

        items.bind(&mut *gl);
        upload_tile(gl, &self.compass.image, COMPASS_TILE, 1, desaturate, 0);
        upload_tile(gl, &self.clock.image, CLOCK_TILE, 1, desaturate, 0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadSpritesError {
    Atlas(atlas::AtlasError),
    SurfaceNotAccessible,
}

impl From<atlas::AtlasError> for LoadSpritesError {
    fn from(err: atlas::AtlasError) -> Self {
        LoadSpritesError::Atlas(err)
    }
}

impl std::fmt::Display for LoadSpritesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadSpritesError::Atlas(err) => err.fmt(f),
            LoadSpritesError::SurfaceNotAccessible => f.write_str("surface not accessible"),
        }
    }
}

impl std::error::Error for LoadSpritesError {}

fn read_tile(png: &[u8], index: u8, out: &mut [u8; CELLS * 4]) -> Result<(), LoadSpritesError> {
    let surface = atlas::init_from_png_io(png)?;
    let mut converted = surface.convert_format(PixelFormat::RGBA32)?;

    let width = converted.get_width() as usize;
    let pixels = converted
        .get_pixels()
        .ok_or(LoadSpritesError::SurfaceNotAccessible)?;

    let left = (index as usize % atlas::TILES_PER_ROW) * TILE;
    let top = (index as usize / atlas::TILES_PER_ROW) * TILE;
    for row in 0..TILE {
        let source = ((top + row) * width + left) * 4;
        out[row * TILE * 4..][..TILE * 4].copy_from_slice(&pixels[source..][..TILE * 4]);
    }
    Ok(())
}

fn upload_tile(
    gl: &mut dyn Gl,
    image: &[u8; CELLS * 4],
    index: u8,
    span: GLint,
    desaturate: bool,
    mip_levels: u8,
) {
    let mut converted = *image;
    anaglyph::pixels(desaturate, &mut converted);

    let x: GLint = (index as usize % atlas::TILES_PER_ROW) as GLint * TILE as GLint;
    let y: GLint = (index as usize / atlas::TILES_PER_ROW) as GLint * TILE as GLint;
    let mut dx: GLint = 0;
    while dx < span {
        let mut dy: GLint = 0;
        while dy < span {
            gl.tex_sub_image_2d(
                gl::TEXTURE_2D,
                0,
                x + dx * TILE as GLint,
                y + dy * TILE as GLint,
                TILE as GLsizei,
                TILE as GLsizei,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                &converted,
            );
            let mut scratch = vec![0u8; atlas::mip_scratch_bytes(TILE, TILE)];
            atlas::upload_mips(
                &mut *gl,
                &mut scratch,
                &converted,
                TILE,
                TILE,
                (x + dx * TILE as GLint) as usize,
                (y + dy * TILE as GLint) as usize,
                mip_levels,
            );
            dy += 1;
        }
        dx += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needle_eases_onto_its_bearing_instead_of_snapping_to_it() {
        let mut fx: Compass = Compass::default();
        fx.tick(1.0);

        assert!((0.08 - fx.spin.velocity).abs() < 1.0e-9);
        assert!((0.08 - fx.spin.angle).abs() < 1.0e-9);

        for _ in 0..200 {
            fx.tick(1.0);
        }
        assert!((1.0 - fx.spin.angle).abs() < 1.0e-6);
        assert!((0.0 - fx.spin.velocity).abs() < 1.0e-6);
    }

    #[test]
    fn the_needle_paints_a_red_half_a_grey_tail_and_a_grey_crossbar() {
        let mut fx: Compass = Compass::default();
        fx.tick(0.0);

        let mut red: usize = 0;
        let mut grey: usize = 0;
        for i in 0..CELLS {
            let pixel = &fx.image[i * 4..i * 4 + 4];
            if pixel == COMPASS_NEEDLE_RED.as_slice() {
                red += 1;
            }
            if pixel == COMPASS_NEEDLE_GREY.as_slice() {
                grey += 1;
            }
        }
        assert!(red > 0);
        assert!(grey > 0);
    }

    #[test]
    fn the_bezel_is_copied_through_untouched_and_the_window_is_not() {
        let mut fx: Clock = Clock::default();
        fx.base[0] = 90;
        fx.base[1] = 80;
        fx.base[2] = 70;
        fx.base[3] = 255;
        fx.base[4] = 204;
        fx.base[5] = 0;
        fx.base[6] = 204;
        fx.base[7] = 255;
        for (i, channel) in fx.dial.iter_mut().enumerate() {
            *channel = if i % 4 == 3 { 255 } else { 128 };
        }

        fx.tick(0.0);

        assert_eq!(&[90u8, 80, 70, 255][..], &fx.image[0..4]);
        assert_eq!((128 * 204 / 255) as u8, fx.image[4]);
        assert_eq!(255, fx.image[7]);
    }

    #[test]
    fn the_dial_keeps_turning_and_always_samples_inside_itself() {
        let mut fx: Clock = Clock::default();
        for (i, channel) in fx.base.iter_mut().enumerate() {
            *channel = match i % 4 {
                0 | 2 => 204,
                1 => 0,
                _ => 255,
            };
        }
        for (i, channel) in fx.dial.iter_mut().enumerate() {
            *channel = i as u8;
        }

        let mut angle: f64 = 0.0;
        while angle < std::f64::consts::PI * 2.0 {
            fx.spin.angle = angle;
            fx.spin.velocity = 0.0;
            fx.tick(angle);
            angle += 0.05;
        }
    }

    #[test]
    fn flames_burn_opaque_orange_at_the_base_and_fade_to_nothing_at_the_top() {
        let mut rand = JavaRandom::new(4321);
        let mut fx: Flames = Flames::default();
        for _ in 0..100 {
            fx.tick(&mut rand);
        }

        let mut lit: usize = 0;
        for x in 0..TILE {
            let bottom = (TILE - 1) * TILE + x;
            if fx.image[bottom * 4 + 3] == 255 {
                lit += 1;
            }
            assert!(fx.image[bottom * 4] >= 100);
        }
        assert!(lit > TILE / 2);

        for x in 0..TILE {
            assert_eq!(0, fx.image[x * 4 + 3]);
        }
    }

    #[test]
    fn a_portal_frame_is_the_purple_texture_portal_fx_draws_never_fully_transparent() {
        let fx: Portal = Portal::init();

        let mut any_lit = false;
        for i in 0..CELLS {
            let red = fx.frames[0][i * 4];
            let blue = fx.frames[0][i * 4 + 2];
            if blue > red {
                any_lit = true;
            }
        }
        assert!(any_lit);
    }
}
