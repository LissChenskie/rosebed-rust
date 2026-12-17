//! Port of `src/render/debug_graph.zig`: the frame-time graph drawn over the
//! debug overlay.
//!
//! The graph mesh is built with the real `rosebed-render-core` builder and
//! drawn through the `rosebed-gui` helpers with the workspace `Shader` and
//! `Gl` types.

use rosebed_gl::constants::DEPTH_TEST;
use rosebed_gl::Gl;
use rosebed_gui::gui;
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::shader::Shader;

/// `sample_count`: the ring holds one frame per graph pixel column.
pub const SAMPLE_COUNT: usize = 512;

/// `target_frame_ns`: 60 FPS.
const TARGET_FRAME_NS: u64 = 16_666_666;
/// `ns_per_pixel`: one graph pixel is 0.2 ms.
const NS_PER_PIXEL: u64 = 200_000;

/// `under_target`.
const UNDER_TARGET: [u8; 4] = [0, 0, 0, 255];
/// `over_target`.
const OVER_TARGET: [u8; 4] = [32, 0, 0, 255];
/// `average`.
const AVERAGE: [u8; 4] = [64, 0, 0, 255];

/// `no_uv`: the graph is untextured.
const NO_UV: [[f32; 2]; 4] = [[0.0, 0.0]; 4];

/// `Samples`: a ring of frame and tick times plus the write head.
#[derive(Clone, Copy, Debug)]
pub struct Samples {
    pub frame: [u64; SAMPLE_COUNT],
    pub tick: [u64; SAMPLE_COUNT],
    pub recorded: u32,
    pub previous_ns: Option<u64>,
}

impl Default for Samples {
    fn default() -> Self {
        Samples {
            frame: [0; SAMPLE_COUNT],
            tick: [0; SAMPLE_COUNT],
            recorded: 0,
            previous_ns: None,
        }
    }
}

impl Samples {
    /// `Samples.record`: stores one sample, measuring the frame time as the
    /// delta from the previous timestamp (the first sample measures zero)
    /// and wrapping on overflow exactly like the Zig `-%`/`+%`.
    pub fn record(&mut self, now_ns: u64, tick_ns: u64) {
        let previous = self.previous_ns.unwrap_or(now_ns);
        let slot = (self.recorded % SAMPLE_COUNT as u32) as usize;
        self.tick[slot] = tick_ns;
        self.frame[slot] = now_ns.wrapping_sub(previous);
        self.recorded = self.recorded.wrapping_add(1);
        self.previous_ns = Some(now_ns);
    }

    /// `Samples.skip`: resets the delta base without recording a sample.
    pub fn skip(&mut self, now_ns: u64) {
        self.previous_ns = Some(now_ns);
    }

    /// `Samples.averageHeight`: the average frame time in graph pixels,
    /// summing with wrapping arithmetic like the Zig `+%`.
    pub fn average_height(&self) -> u64 {
        let mut total: u64 = 0;
        for value in self.frame {
            total = total.wrapping_add(value);
        }
        total / NS_PER_PIXEL / SAMPLE_COUNT as u64
    }
}

/// `height`: nanoseconds to graph pixels, rounding down.
pub fn height(nanoseconds: u64) -> f32 {
    (nanoseconds / NS_PER_PIXEL) as f32
}

/// `shadeOf`: the brightness of a slot, fading quadratically with its age.
pub fn shade_of(slot: u32, recorded: u32) -> u8 {
    let age = slot.wrapping_sub(recorded) % SAMPLE_COUNT as u32 * 255 / SAMPLE_COUNT as u32;
    let squared = age * age / 255;
    (squared * squared / 255) as u8
}

/// `barColor`: red for an over-budget frame, green otherwise.
pub fn bar_color(frame_ns: u64, shade: u8) -> [u8; 4] {
    if frame_ns > TARGET_FRAME_NS {
        [shade, 0, 0, 255]
    } else {
        [0, shade, 0, 255]
    }
}

/// `band`: one colored quad spanning `x..x+width` and `top..bottom`.
fn band(
    mesh: &mut MeshBuilder,
    x: f32,
    width: f32,
    top: f32,
    bottom: f32,
    color: [u8; 4],
    res: gui::Scaled,
) {
    let tl = gui::to_ndc(x, top, res);
    let tr = gui::to_ndc(x + width, top, res);
    let br = gui::to_ndc(x + width, bottom, res);
    let bl = gui::to_ndc(x, bottom, res);
    mesh.quad(
        [
            [tl[0], tl[1], 0.0],
            [tr[0], tr[1], 0.0],
            [br[0], br[1], 0.0],
            [bl[0], bl[1], 0.0],
        ],
        NO_UV,
        color,
    );
}

/// `draw`: the graph uses the full pixel resolution as its coordinate space.
pub fn draw(
    gl: &mut dyn Gl,
    shader: &Shader,
    samples: &Samples,
    pixel_width: f32,
    pixel_height: f32,
) {
    let res = gui::Scaled {
        factor: 1.0,
        ortho_width: pixel_width,
        ortho_height: pixel_height,
        width: pixel_width,
        height: pixel_height,
    };

    let mut mesh = MeshBuilder::default();

    let unit = height(TARGET_FRAME_NS);
    let span: f32 = SAMPLE_COUNT as f32;
    band(
        &mut mesh,
        0.0,
        span,
        pixel_height - unit,
        pixel_height,
        UNDER_TARGET,
        res,
    );
    band(
        &mut mesh,
        0.0,
        span,
        pixel_height - unit * 2.0,
        pixel_height - unit,
        OVER_TARGET,
        res,
    );
    band(
        &mut mesh,
        0.0,
        span,
        pixel_height - height(samples.average_height() * NS_PER_PIXEL),
        pixel_height,
        AVERAGE,
        res,
    );

    for slot in 0..SAMPLE_COUNT {
        let frame_ns = samples.frame[slot];
        let tick_ns = samples.tick[slot];
        let shade = shade_of(slot as u32, samples.recorded);
        let x = slot as f32;
        let top = pixel_height - height(frame_ns);
        band(
            &mut mesh,
            x,
            1.0,
            top,
            pixel_height,
            bar_color(frame_ns, shade),
            res,
        );
        band(
            &mut mesh,
            x,
            1.0,
            top,
            top + height(tick_ns),
            [shade, shade, shade, 255],
            res,
        );
    }

    gl.disable(DEPTH_TEST);
    gui::draw_color_mesh(gl, &mesh, shader);
    gl.enable(DEPTH_TEST);
    mesh.deinit();
}

#[cfg(test)]
mod tests {
    use rosebed_gl::constants::DEPTH_TEST;

    use super::*;
    use crate::test_support::{Call, MockGl, shader};

    fn pixel_space() -> gui::Scaled {
        gui::Scaled {
            factor: 1.0,
            ortho_width: 320.0,
            ortho_height: 240.0,
            width: 320.0,
            height: 240.0,
        }
    }

    #[test]
    fn height_converts_nanoseconds_to_whole_pixels() {
        assert_eq!(0.0, height(0));
        assert_eq!(0.0, height(NS_PER_PIXEL - 1));
        assert_eq!(1.0, height(NS_PER_PIXEL));
        assert_eq!(83.0, height(TARGET_FRAME_NS));
    }

    #[test]
    fn bar_color_is_green_up_to_the_target_frame_and_red_after() {
        assert_eq!([0, 7, 0, 255], bar_color(0, 7));
        assert_eq!([0, 7, 0, 255], bar_color(TARGET_FRAME_NS, 7));
        assert_eq!([7, 0, 0, 255], bar_color(TARGET_FRAME_NS + 1, 7));
    }

    #[test]
    fn shade_darkens_with_age_within_the_ring() {
        assert_eq!(0, shade_of(0, 0));
        assert_eq!(0, shade_of(128, 0));
        assert_eq!(15, shade_of(256, 0));
        assert_eq!(80, shade_of(384, 0));
        assert_eq!(251, shade_of(511, 0));
    }

    #[test]
    fn shade_treats_slots_behind_the_write_head_as_the_oldest() {
        // Slot 0 with one sample recorded is 511 slots old.
        assert_eq!(shade_of(511, 0), shade_of(0, 1));
        assert_eq!(shade_of(511, 0), shade_of(0, 513));
    }

    #[test]
    fn record_stores_the_tick_and_the_frame_delta() {
        let mut samples = Samples::default();
        samples.record(1_000, 400);
        assert_eq!(Some(1_000), samples.previous_ns);
        assert_eq!(1, samples.recorded);
        assert_eq!(0, samples.frame[0]);
        assert_eq!(400, samples.tick[0]);

        samples.record(3_000, 700);
        assert_eq!(2_000, samples.frame[1]);
        assert_eq!(700, samples.tick[1]);
    }

    #[test]
    fn record_wraps_backwards_and_overflowing_timestamps() {
        let mut samples = Samples::default();
        samples.record(1_000, 0);
        samples.record(500, 0);
        assert_eq!(500u64.wrapping_sub(1_000), samples.frame[1]);
    }

    #[test]
    fn skip_resets_the_delta_base_without_recording() {
        let mut samples = Samples::default();
        samples.skip(42);
        assert_eq!(0, samples.recorded);
        assert_eq!(Some(42), samples.previous_ns);

        samples.record(100, 9);
        assert_eq!(58, samples.frame[0]);
        assert_eq!(9, samples.tick[0]);
    }

    #[test]
    fn recorded_wraps_and_reuses_the_ring_slot() {
        let mut samples = Samples::default();
        samples.recorded = u32::MAX;
        samples.record(1, 2);
        // u32::MAX % 512 == 511, and the counter wraps to zero.
        assert_eq!(2, samples.tick[511]);
        assert_eq!(0, samples.recorded);

        samples.record(3, 4);
        assert_eq!(4, samples.tick[0]);
        assert_eq!(1, samples.recorded);
    }

    #[test]
    fn average_height_divides_the_total_by_pixels_and_samples() {
        let mut samples = Samples::default();
        samples.frame[0] = 200_000 * 512; // exactly one pixel per sample
        assert_eq!(1, samples.average_height());

        samples.frame[1] = 200_000; // both integer divisions round down
        assert_eq!(1, samples.average_height());
    }

    #[test]
    fn average_height_wraps_the_sum_like_the_zig_plus_percent() {
        let mut samples = Samples::default();
        samples.frame[0] = u64::MAX;
        samples.frame[1] = 1;
        assert_eq!(0, samples.average_height());
    }

    #[test]
    fn band_projects_pixel_space_through_ndc() {
        let mut mesh = MeshBuilder::default();
        band(&mut mesh, 0.0, 320.0, 0.0, 240.0, UNDER_TARGET, pixel_space());

        assert_eq!(4, mesh.vertices.len());
        assert_eq!(
            [-1.0, 1.0, 0.0],
            [
                mesh.vertices[0].x,
                mesh.vertices[0].y,
                mesh.vertices[0].z
            ]
        );
        assert_eq!([1.0, 1.0], [mesh.vertices[1].x, mesh.vertices[1].y]);
        assert_eq!([1.0, -1.0], [mesh.vertices[2].x, mesh.vertices[2].y]);
        assert_eq!([-1.0, -1.0], [mesh.vertices[3].x, mesh.vertices[3].y]);
        assert_eq!(UNDER_TARGET, mesh.vertices[0].color);
        assert_eq!([0.0, 0.0], [mesh.vertices[0].u, mesh.vertices[0].v]);
        assert_eq!(&[0u32, 1, 2, 0, 2, 3], &mesh.indices[..]);
    }

    #[test]
    fn band_keeps_the_top_edge_above_the_bottom_edge_in_ndc() {
        let mut mesh = MeshBuilder::default();
        band(&mut mesh, 0.0, 1.0, 10.0, 20.0, AVERAGE, pixel_space());

        // Pixel space grows downwards, NDC upwards.
        assert!(mesh.vertices[0].y > mesh.vertices[3].y);
    }

    #[test]
    fn draw_brackets_the_graph_with_depth_testing_off_and_back_on() {
        let mut samples = Samples::default();
        samples.record(0, 0);
        samples.record(2_000_000, 400_000);
        let mut gl = MockGl::default();

        draw(&mut gl, &shader(), &samples, 320.0, 240.0);

        assert_eq!(Call::Disable(DEPTH_TEST), gl.calls[0]);
        assert_eq!(Call::Enable(DEPTH_TEST), gl.calls[gl.calls.len() - 1]);
        assert!(
            gl.calls
                .iter()
                .any(|call| matches!(call, Call::DrawElements { .. }))
        );
    }

    #[test]
    fn draw_renders_an_empty_graph() {
        let mut gl = MockGl::default();

        draw(&mut gl, &shader(), &Samples::default(), 320.0, 240.0);

        assert_eq!(Call::Enable(DEPTH_TEST), gl.calls[gl.calls.len() - 1]);
    }
}
