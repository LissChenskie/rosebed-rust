//! Port of `src/world/gen/PerlinNoise.zig`.

use crate::math::util;
use crate::world::java_random::JavaRandom;

#[derive(Clone)]
pub struct PerlinNoise {
    pub permutations: [i32; 512],
    pub x_coord: f64,
    pub y_coord: f64,
    pub z_coord: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct BatchSize {
    pub x: usize,
    pub y: usize,
    pub z: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct BatchOffset {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct BatchScale {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

fn lerp(t: f64, a: f64, b: f64) -> f64 {
    a + t * (b - a)
}

fn grad(hash: i32, x: f64, y: f64, z: f64) -> f64 {
    let h: u32 = (hash as u32) & 15;
    let u = if h < 8 { x } else { y };
    let v = if h < 4 {
        y
    } else if h != 12 && h != 14 {
        z
    } else {
        x
    };
    (if h & 1 == 0 { u } else { -u }) + (if h & 2 == 0 { v } else { -v })
}

fn floor_and_frac(v_in: f64) -> (i32, f64) {
    let mut i = util::truncate_double(v_in);
    if v_in < i as f64 {
        i -= 1;
    }
    (i, v_in - i as f64)
}

fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

impl PerlinNoise {
    pub fn new(rand: &mut JavaRandom) -> PerlinNoise {
        let x_coord = rand.next_double() * 256.0;
        let y_coord = rand.next_double() * 256.0;
        let z_coord = rand.next_double() * 256.0;

        let mut permutations = [0i32; 512];
        for i in 0..256 {
            permutations[i] = i as i32;
        }
        for i in 0..256 {
            let j = (rand.next_int_bound((256 - i) as i32) + i as i32) as usize;
            permutations.swap(i, j);
            permutations[i + 256] = permutations[i];
        }

        PerlinNoise {
            permutations,
            x_coord,
            y_coord,
            z_coord,
        }
    }

    pub fn noise(&self, x_in: f64, y_in: f64, z_in: f64) -> f64 {
        let x0 = x_in + self.x_coord;
        let y0 = y_in + self.y_coord;
        let z0 = z_in + self.z_coord;

        let mut ix = util::truncate_double(x0);
        let mut iy = util::truncate_double(y0);
        let mut iz = util::truncate_double(z0);
        if x0 < ix as f64 {
            ix -= 1;
        }
        if y0 < iy as f64 {
            iy -= 1;
        }
        if z0 < iz as f64 {
            iz -= 1;
        }

        let xi = (ix & 255) as usize;
        let yi = (iy & 255) as usize;
        let zi = (iz & 255) as usize;

        let x = x0 - ix as f64;
        let y = y0 - iy as f64;
        let z = z0 - iz as f64;

        let u = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        let v = y * y * y * (y * (y * 6.0 - 15.0) + 10.0);
        let w = z * z * z * (z * (z * 6.0 - 15.0) + 10.0);

        let p = &self.permutations;
        let a = (p[xi] + yi as i32) as usize;
        let aa = (p[a] + zi as i32) as usize;
        let ab = (p[a + 1] + zi as i32) as usize;
        let b = (p[xi + 1] + yi as i32) as usize;
        let ba = (p[b] + zi as i32) as usize;
        let bb = (p[b + 1] + zi as i32) as usize;

        lerp(
            w,
            lerp(
                v,
                lerp(u, grad(p[aa], x, y, z), grad(p[ba], x - 1.0, y, z)),
                lerp(u, grad(p[ab], x, y - 1.0, z), grad(p[bb], x - 1.0, y - 1.0, z)),
            ),
            lerp(
                v,
                lerp(
                    u,
                    grad(p[aa + 1], x, y, z - 1.0),
                    grad(p[ba + 1], x - 1.0, y, z - 1.0),
                ),
                lerp(
                    u,
                    grad(p[ab + 1], x, y - 1.0, z - 1.0),
                    grad(p[bb + 1], x - 1.0, y - 1.0, z - 1.0),
                ),
            ),
        )
    }

    pub fn add_batch(
        &self,
        out: &mut [f64],
        offset: BatchOffset,
        size: BatchSize,
        scale: BatchScale,
        noise_scale: f64,
    ) {
        let p = &self.permutations;
        let inv_scale = 1.0 / noise_scale;

        if size.y == 1 {
            let mut index: usize = 0;
            for ix in 0..size.x {
                let (xi, frac_x) = floor_and_frac((offset.x + ix as f64) * scale.x + self.x_coord);
                let x_idx = (xi & 255) as usize;
                let fade_x = fade(frac_x);

                for iz in 0..size.z {
                    let (zi, frac_z) =
                        floor_and_frac((offset.z + iz as f64) * scale.z + self.z_coord);
                    let z_idx = (zi & 255) as usize;
                    let fade_z = fade(frac_z);

                    let a = p[x_idx] as usize;
                    let aa = (p[a] + z_idx as i32) as usize;
                    let b = p[x_idx + 1] as usize;
                    let bb = (p[b] + z_idx as i32) as usize;

                    let lo = lerp(
                        fade_x,
                        grad(p[aa], frac_x, 0.0, frac_z),
                        grad(p[bb], frac_x - 1.0, 0.0, frac_z),
                    );
                    let hi = lerp(
                        fade_x,
                        grad(p[aa + 1], frac_x, 0.0, frac_z - 1.0),
                        grad(p[bb + 1], frac_x - 1.0, 0.0, frac_z - 1.0),
                    );
                    out[index] += lerp(fade_z, lo, hi) * inv_scale;
                    index += 1;
                }
            }
            return;
        }

        const MAX_Y: usize = 128;
        assert!(size.y <= MAX_Y);
        let mut y_idx = [0i32; MAX_Y];
        let mut y_frac = [0.0f64; MAX_Y];
        let mut y_fade = [0.0f64; MAX_Y];
        for iy in 0..size.y {
            let (yi, frac_y) = floor_and_frac((offset.y + iy as f64) * scale.y + self.y_coord);
            y_idx[iy] = yi & 255;
            y_frac[iy] = frac_y;
            y_fade[iy] = fade(frac_y);
        }

        let mut index: usize = 0;
        let mut cached_y_idx: i32 = -1;
        let mut corner_ll: f64 = 0.0;
        let mut corner_lh: f64 = 0.0;
        let mut corner_hl: f64 = 0.0;
        let mut corner_hh: f64 = 0.0;
        for ix in 0..size.x {
            let (xi, frac_x) = floor_and_frac((offset.x + ix as f64) * scale.x + self.x_coord);
            let x_idx = (xi & 255) as usize;
            let fade_x = fade(frac_x);

            for iz in 0..size.z {
                let (zi, frac_z) = floor_and_frac((offset.z + iz as f64) * scale.z + self.z_coord);
                let z_idx = (zi & 255) as usize;
                let fade_z = fade(frac_z);

                for iy in 0..size.y {
                    let yi = y_idx[iy];
                    let yfrac = y_frac[iy];

                    if iy == 0 || yi != cached_y_idx {
                        cached_y_idx = yi;
                        let a = (p[x_idx] + yi) as usize;
                        let aa = (p[a] + z_idx as i32) as usize;
                        let ab = (p[a + 1] + z_idx as i32) as usize;
                        let b = (p[x_idx + 1] + yi) as usize;
                        let ba = (p[b] + z_idx as i32) as usize;
                        let bb = (p[b + 1] + z_idx as i32) as usize;

                        corner_ll = lerp(
                            fade_x,
                            grad(p[aa], frac_x, yfrac, frac_z),
                            grad(p[ba], frac_x - 1.0, yfrac, frac_z),
                        );
                        corner_lh = lerp(
                            fade_x,
                            grad(p[ab], frac_x, yfrac - 1.0, frac_z),
                            grad(p[bb], frac_x - 1.0, yfrac - 1.0, frac_z),
                        );
                        corner_hl = lerp(
                            fade_x,
                            grad(p[aa + 1], frac_x, yfrac, frac_z - 1.0),
                            grad(p[ba + 1], frac_x - 1.0, yfrac, frac_z - 1.0),
                        );
                        corner_hh = lerp(
                            fade_x,
                            grad(p[ab + 1], frac_x, yfrac - 1.0, frac_z - 1.0),
                            grad(p[bb + 1], frac_x - 1.0, yfrac - 1.0, frac_z - 1.0),
                        );
                    }

                    let fade_y = y_fade[iy];
                    let lo = lerp(fade_y, corner_ll, corner_lh);
                    let hi = lerp(fade_y, corner_hl, corner_hh);
                    out[index] += lerp(fade_z, lo, hi) * inv_scale;
                    index += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(expected: f64, actual: f64, eps: f64) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn permutation_table_and_coords_match_java_util_random_42_reference() {
        let mut rand = JavaRandom::new(42);
        let generator = PerlinNoise::new(&mut rand);
        approx(186.25630208841423, generator.x_coord, 1.0e-9);
        approx(174.90520877052043, generator.y_coord, 1.0e-9);
        approx(79.0321805651609, generator.z_coord, 1.0e-9);
        assert_eq!(70, generator.permutations[0]);
        assert_eq!(234, generator.permutations[1]);
        assert_eq!(27, generator.permutations[255]);
        assert_eq!(70, generator.permutations[256]);
        assert_eq!(6, generator.permutations[300]);
    }

    #[test]
    fn noise_matches_java_util_random_42_seeded_perlin_noise_reference() {
        let mut rand = JavaRandom::new(42);
        let generator = PerlinNoise::new(&mut rand);
        approx(-0.255587766876179, generator.noise(1.5, 2.5, 3.5), 1.0e-12);
        approx(0.07034195718122457, generator.noise(0.0, 0.0, 0.0), 1.0e-12);
        approx(-0.3246944282694318, generator.noise(100.25, 0.0, -40.75), 1.0e-12);
        approx(-0.16956139820596045, generator.noise(-5.1, 10.2, 7.3), 1.0e-12);
    }
}
