//! Port of `src/render/anaglyph.zig`.
//!
//! Anaglyph stereo: the red/cyan tint for colors and pixels, the small
//! per-eye projection and view shifts, and the GL color masks each pass
//! writes through.

use rosebed_core::math::Mat4;

use crate::shims::gl::{self, Gl};

/// `?u1` in the original: `None` is the plain pass, `Some(0)`/`Some(1)` one
/// eye. Only 0 and 1 are meaningful, as the original stores a `u1`.
pub type Pass = Option<u8>;

const PROJECTION_SHIFT: f32 = 0.07;
const VIEW_SHIFT: f32 = 0.1;

fn eye_sign(eye: u8) -> f32 {
    if eye == 0 { -1.0 } else { 1.0 }
}

pub fn tint(enabled: bool, rgb: [u8; 3]) -> [u8; 3] {
    if !enabled {
        return rgb;
    }
    let r = u32::from(rgb[0]);
    let g = u32::from(rgb[1]);
    let b = u32::from(rgb[2]);
    [
        ((r * 30 + g * 59 + b * 11) / 100) as u8,
        ((r * 30 + g * 70) / 100) as u8,
        ((r * 30 + b * 70) / 100) as u8,
    ]
}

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

pub fn pixels(enabled: bool, rgba: &mut [u8]) {
    if !enabled {
        return;
    }
    let mut offset: usize = 0;
    while offset + 4 <= rgba.len() {
        let tinted = tint(true, [rgba[offset], rgba[offset + 1], rgba[offset + 2]]);
        rgba[offset..offset + 3].copy_from_slice(&tinted);
        offset += 4;
    }
}

pub fn projection(pass: Pass, proj: Mat4) -> Mat4 {
    let Some(eye) = pass else {
        return proj;
    };
    Mat4::translation(-eye_sign(eye) * PROJECTION_SHIFT, 0.0, 0.0).mul(proj)
}

pub fn view(pass: Pass, model: Mat4) -> Mat4 {
    let Some(eye) = pass else {
        return model;
    };
    Mat4::translation(eye_sign(eye) * VIEW_SHIFT, 0.0, 0.0).mul(model)
}

pub fn begin_pass(gl: &mut dyn Gl, pass: Pass) {
    let Some(eye) = pass else {
        gl.color_mask(gl::TRUE, gl::TRUE, gl::TRUE, gl::TRUE);
        return;
    };
    if eye == 0 {
        gl.color_mask(gl::FALSE, gl::TRUE, gl::TRUE, gl::FALSE);
    } else {
        gl.color_mask(gl::TRUE, gl::FALSE, gl::FALSE, gl::FALSE);
    }
}

pub fn restore_mask(gl: &mut dyn Gl, pass: Pass) {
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

pub fn end_passes(gl: &mut dyn Gl) {
    gl.color_mask(gl::TRUE, gl::TRUE, gl::TRUE, gl::FALSE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_reads_the_red_channel_from_luminance_and_keeps_red_and_blue_pure() {
        assert_eq!([200, 100, 50], tint(false, [200, 100, 50]));
        assert_eq!([124, 130, 95], tint(true, [200, 100, 50]));
        assert_eq!([255, 255, 255], tint(true, [255, 255, 255]));
        assert_eq!([0, 0, 0], tint(true, [0, 0, 0]));
    }

    #[test]
    fn color_matches_tint_in_floating_point() {
        assert_eq!([1.0, 0.5, 0.25], color(false, [1.0, 0.5, 0.25]));
        let c = color(true, [1.0, 0.5, 0.25]);
        assert!((0.6225f32 - c[0]).abs() < 1.0e-6);
        assert!((0.65f32 - c[1]).abs() < 1.0e-6);
        assert!((0.475f32 - c[2]).abs() < 1.0e-6);
    }

    #[test]
    fn pixels_tints_rgb_of_whole_pixels_and_leaves_alpha_and_the_tail_alone() {
        let mut rgba = [200u8, 100, 50, 128, 10, 20, 30, 40, 7, 8, 9];

        pixels(false, &mut rgba);
        assert_eq!([200, 100, 50, 128, 10, 20, 30, 40, 7, 8, 9], rgba);

        pixels(true, &mut rgba);
        assert_eq!([124, 130, 95, 128, 18, 17, 24, 40, 7, 8, 9], rgba);
    }

    #[test]
    fn each_eye_shifts_projection_and_view_in_opposite_directions() {
        assert_eq!(Mat4::IDENTITY, projection(None, Mat4::IDENTITY));
        assert_eq!(Mat4::IDENTITY, view(None, Mat4::IDENTITY));

        let left = projection(Some(0), Mat4::IDENTITY);
        let right = projection(Some(1), Mat4::IDENTITY);
        assert!((0.07f32 - left.m[12]).abs() < 1.0e-6);
        assert!((-0.07f32 - right.m[12]).abs() < 1.0e-6);

        let left = view(Some(0), Mat4::IDENTITY);
        let right = view(Some(1), Mat4::IDENTITY);
        assert!((-0.1f32 - left.m[12]).abs() < 1.0e-6);
        assert!((0.1f32 - right.m[12]).abs() < 1.0e-6);
    }

    #[derive(Default)]
    struct Recorder {
        calls: Vec<[u8; 4]>,
    }

    impl Gl for Recorder {
        fn color_mask(&mut self, red: u8, green: u8, blue: u8, alpha: u8) {
            self.calls.push([red, green, blue, alpha]);
        }
    }

    #[test]
    fn the_eye_passes_mask_out_the_other_eyes_channels() {
        let mut gl = Recorder::default();
        begin_pass(&mut gl, None);
        begin_pass(&mut gl, Some(0));
        begin_pass(&mut gl, Some(1));
        restore_mask(&mut gl, Some(0));
        restore_mask(&mut gl, Some(1));
        end_passes(&mut gl);
        assert_eq!(
            vec![
                [1, 1, 1, 1],
                [0, 1, 1, 0],
                [1, 0, 0, 0],
                [0, 1, 1, 1],
                [1, 0, 0, 1],
                [1, 1, 1, 0],
            ],
            gl.calls
        );
    }
}
