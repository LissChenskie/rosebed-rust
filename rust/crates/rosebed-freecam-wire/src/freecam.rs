//! Port of `src/game/Freecam.zig`.
//!
//! The detached spectator camera: a position plus yaw/pitch that are snapshotted
//! once per tick so rendering can interpolate between them.

use rosebed_core::math::{Mat4, Vec3};

/// PORT-STUB: stand-in for `src/game/Player.zig`, covering only the two pieces
/// `Freecam.zig` touches. `Player` is a large subsystem that is being ported
/// separately; swap this module for the real port once it lands.
pub mod player {
    /// `Player.turn_scale`.
    pub const TURN_SCALE: f32 = 0.15;

    /// `Player.turnFactor`: the cubic mouse-sensitivity curve.
    pub fn turn_factor(sensitivity: f32) -> f32 {
        let s = sensitivity * 0.6 + 0.2;
        s * s * s * 8.0
    }
}

/// Blocks per tick the camera travels.
pub const SPEED: f64 = 0.5;

/// `std.math.clamp`: `@max(lower, @min(value, upper))`, asserting the bounds in
/// safe builds. Rust's `min`/`max` drop NaN operands exactly like Zig's.
fn clamp(value: f32, lower: f32, upper: f32) -> f32 {
    debug_assert!(lower <= upper);
    lower.max(value.min(upper))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Freecam {
    pub active: bool,
    pub position: Vec3,
    pub prev_position: Vec3,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
}

impl Default for Freecam {
    fn default() -> Freecam {
        Freecam {
            active: false,
            position: Vec3::ZERO,
            prev_position: Vec3::ZERO,
            yaw: 0.0,
            prev_yaw: 0.0,
            pitch: 0.0,
            prev_pitch: 0.0,
        }
    }
}

impl Freecam {
    /// Snap the camera to an eye position and orientation and switch it on.
    pub fn enter(&mut self, eye: Vec3, yaw: f32, pitch: f32) {
        *self = Freecam {
            active: true,
            position: eye,
            prev_position: eye,
            yaw,
            prev_yaw: yaw,
            pitch,
            prev_pitch: pitch,
        };
    }

    pub fn leave(&mut self) {
        self.active = false;
    }

    pub fn turn(&mut self, dx: f32, dy: f32, sensitivity: f32, invert: bool) {
        let factor = player::turn_factor(sensitivity);
        let pitch_delta = if invert { -dy } else { dy };
        self.yaw += dx * factor * player::TURN_SCALE;
        self.pitch = clamp(
            self.pitch + pitch_delta * factor * player::TURN_SCALE,
            -90.0,
            90.0,
        );
    }

    /// Snapshot the state rendering interpolates from.
    pub fn begin_tick(&mut self) {
        self.prev_position = self.position;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
    }

    /// Move along the camera's facing, Minecraft-style: `strafe` is right,
    /// `forward` is into the screen, `up` is world-up.
    pub fn r#move(&mut self, strafe: f32, forward: f32, up: f32) {
        let yaw_rad = self.yaw * std::f32::consts::PI / 180.0;
        let pitch_rad = self.pitch * std::f32::consts::PI / 180.0;
        // The original computes these in f32 and widens the results.
        let sin_yaw: f64 = yaw_rad.sin() as f64;
        let cos_yaw: f64 = yaw_rad.cos() as f64;
        let cos_pitch: f64 = pitch_rad.cos() as f64;

        let ahead: f64 = forward as f64;
        let sideways: f64 = strafe as f64;
        let mut delta = Vec3::new(
            -sin_yaw * cos_pitch * ahead + cos_yaw * sideways,
            -(pitch_rad.sin() as f64) * ahead + up as f64,
            cos_yaw * cos_pitch * ahead + sin_yaw * sideways,
        );

        let length = delta.length();
        if length == 0.0 {
            return;
        }
        if length > 1.0 {
            delta = delta.scale(1.0 / length);
        }
        self.position = self.position.add(delta.scale(SPEED));
    }

    pub fn render_position(&self, partial_ticks: f32) -> Vec3 {
        self.prev_position
            .lerp(self.position, partial_ticks as f64)
    }

    pub fn rotation_matrix(&self, partial_ticks: f32) -> Mat4 {
        let degrees = std::f32::consts::PI / 180.0;
        let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks;
        let pitch = self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks;
        Mat4::rotation_x(pitch * degrees).mul(Mat4::rotation_y((yaw + 180.0) * degrees))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_and_sneak_lift_and_drop_the_camera_without_leaning_it() {
        let mut camera = Freecam::default();
        camera.enter(Vec3::new(0.0, 64.0, 0.0), 0.0, 0.0);
        camera.begin_tick();
        camera.r#move(0.0, 0.0, 1.0);
        assert!((64.0 + SPEED - camera.position.y).abs() < 1.0e-9);

        camera.begin_tick();
        camera.r#move(0.0, 0.0, -1.0);
        assert!((64.0 - camera.position.y).abs() < 1.0e-9);
    }
}
