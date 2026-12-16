//! Port of `src/render/touch.zig`.
//!
//! The on-screen touch controls: where every button sits, which control a tap
//! lands on, the movement vector a stick drag produces, and the mesh that
//! draws them.
//!
//! Port conventions shared with the rest of `rust/`:
//! - `gpa: std.mem.Allocator` parameters are not carried over; Rust mesh
//!   memory is a `Vec` and `deinit` is `Drop`.
//! - The generated `gl` OpenGL bindings are not ported, so `draw` takes a
//!   `&mut dyn gl::Gl` (see the shim below), the same convention as
//!   `rosebed-gui`.
//! - Dependencies that are ported elsewhere but are not dependencies of this
//!   standalone crate are represented by the smallest local shim, each marked
//!   `PORT-STUB:`.

// ---------------------------------------------------------------------------
// Local shims for dependencies that are not available here.
// ---------------------------------------------------------------------------

// PORT-STUB: `game.Settings` from `src/game/Settings.zig` is ported in
// `rosebed-settings`, which this crate does not depend on. Only the two touch
// enums `touch.zig` aliases are extracted.
pub mod game {
    pub mod settings {
        /// `TouchScheme`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum TouchScheme {
            Joystick,
            Dpad,
            Floating,
        }

        /// `TouchButtons`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum TouchButtons {
            Full,
            Minimal,
        }
    }
}

pub use game::settings::{TouchButtons as Buttons, TouchScheme as Scheme};

// PORT-STUB: the generated `gl` OpenGL bindings are not ported. Only the entry
// points `gui.beginOverlay` and `gui.drawTexturedMesh` reach are declared here.
pub mod gl {
    /// `gl.@"enum"`: GLenum.
    pub type Enum = u32;

    pub const DEPTH_TEST: Enum = 0x0B71;
    pub const BLEND: Enum = 0x0BE2;
    pub const SRC_ALPHA: Enum = 0x0302;
    pub const ONE_MINUS_SRC_ALPHA: Enum = 0x0303;
    pub const TEXTURE0: Enum = 0x84C0;

    pub trait Gl {
        fn disable(&mut self, cap: Enum);
        fn enable(&mut self, cap: Enum);
        fn blend_func(&mut self, sfactor: Enum, dfactor: Enum);
        fn active_texture(&mut self, texture: Enum);
        fn use_program(&mut self, program: u32);
    }
}

// PORT-STUB: `Atlas` from `src/render/Atlas.zig` is ported in `rosebed-atlas`,
// which this crate does not depend on. Only the UV layout and the texture bind
// `gui.drawTexturedMesh` uses are modelled.
pub mod atlas {
    use super::gl;

    /// `Atlas.Uv`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Uv {
        pub u0: f32,
        pub v0: f32,
        pub u1: f32,
        pub v1: f32,
    }

    /// The texture half of `Atlas`: binding it for a draw.
    pub trait Atlas {
        fn bind(&self, gl: &mut dyn gl::Gl);
    }
}

// PORT-STUB: `MeshBuilder` from `src/render/MeshBuilder.zig` is ported in
// `rosebed-render-core`, which this crate does not depend on. Only the vertex
// layout, `quadShaded`/`quad` and `deinit` are needed.
pub mod mesh_builder {
    /// `MeshBuilder.Vertex`, in the original field order.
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

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct MeshBuilder {
        pub vertices: Vec<Vertex>,
        pub indices: Vec<u32>,
    }

    impl MeshBuilder {
        pub fn new() -> MeshBuilder {
            MeshBuilder::default()
        }

        /// `MeshBuilder.quadShaded`.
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

        /// `MeshBuilder.quad`.
        pub fn quad(&mut self, positions: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [u8; 4]) {
            self.quad_shaded(positions, uvs, [color; 4]);
        }

        /// `MeshBuilder.deinit`: the buffers are owned and freed on drop.
        pub fn deinit(&mut self) {
            self.vertices.clear();
            self.indices.clear();
        }
    }
}

// PORT-STUB: `hud.hotbar_height` from `src/render/hud.zig`.
pub mod hud {
    pub const HOTBAR_HEIGHT: f32 = 22.0;
}

// PORT-STUB: `Shader` from `src/render/Shader.zig` is ported in
// `rosebed-render-gl`, which this crate does not depend on. Only the program
// handle `touch.zig` passes through is modelled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shader {
    pub program: u32,
}

// PORT-STUB: `gui` from `src/render/gui.zig` is ported in `rosebed-gui`, which
// this crate does not depend on. Only the pieces `touch.zig` uses are
// extracted: `Scaled`, `Ui`, `pixelUv`, `appendRectColor`, `beginOverlay` and
// `drawTexturedMesh`.
pub mod gui {
    use super::atlas::{Atlas, Uv};
    use super::gl;
    use super::mesh_builder::MeshBuilder;
    use super::Shader;

    /// `gui.Scaled`.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Scaled {
        pub factor: f32,
        pub ortho_width: f32,
        pub ortho_height: f32,
        pub width: f32,
        pub height: f32,
    }

    /// `gui.Ui`, reduced to the fields `touch.zig` reads (`gpa` is dropped, as
    /// are `textures`, `font` and the mouse position).
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Ui {
        pub shader: Shader,
        pub res: Scaled,
    }

    /// `gui.pixelUv`.
    pub const fn pixel_uv(x: f32, y: f32, w: f32, h: f32, tex_w: f32, tex_h: f32) -> Uv {
        Uv {
            u0: x / tex_w,
            v0: y / tex_h,
            u1: (x + w) / tex_w,
            v1: (y + h) / tex_h,
        }
    }

    /// `gui.toNdc`.
    pub fn to_ndc(x: f32, y: f32, res: Scaled) -> [f32; 2] {
        [
            (x / res.ortho_width) * 2.0 - 1.0,
            1.0 - (y / res.ortho_height) * 2.0,
        ]
    }

    /// `gui.appendRectColor`.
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

    /// `gui.beginOverlay`.
    pub fn begin_overlay(gl: &mut dyn gl::Gl) {
        gl.disable(gl::DEPTH_TEST);
        gl.enable(gl::BLEND);
        gl.blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    }

    /// `gui.drawTexturedMesh`. The uniform setup and the `GpuMesh` upload are
    /// not modelled; the shader program and the atlas bind are.
    pub fn draw_textured_mesh(
        gl: &mut dyn gl::Gl,
        mesh: &MeshBuilder,
        shader: &Shader,
        texture: &dyn Atlas,
    ) {
        if mesh.vertices.is_empty() {
            return;
        }
        gl.use_program(shader.program);
        gl.active_texture(gl::TEXTURE0);
        texture.bind(gl);
    }
}

// ---------------------------------------------------------------------------
// The port proper.
// ---------------------------------------------------------------------------

use atlas::{Atlas, Uv};
use gl::Gl;
use gui::{Scaled, Ui};
use mesh_builder::MeshBuilder;

const TEXTURE_SIZE: f32 = 256.0;

const BUTTON_PX: f32 = 22.0;
const SMALL_PX: f32 = 18.0;
const PAD_PX: f32 = 64.0;
const KNOB_PX: f32 = 32.0;
const DPAD_PX: f32 = BUTTON_PX * 3.0;
const TRAVEL_PX: f32 = (PAD_PX - KNOB_PX) / 2.0;
const PITCH_PX: f32 = 33.0;
const STAGGER_PX: f32 = 17.0;
const GAP_PX: f32 = 4.0;
const MARGIN_PX: f32 = 11.0;

const BUTTON_SCREEN_FRACTION: f32 = 0.126;

const fn button_uv(x: f32, y: f32) -> Uv {
    gui::pixel_uv(x, y, BUTTON_PX, BUTTON_PX, TEXTURE_SIZE, TEXTURE_SIZE)
}

const fn small_uv(x: f32, y: f32) -> Uv {
    gui::pixel_uv(x, y, SMALL_PX, SMALL_PX, TEXTURE_SIZE, TEXTURE_SIZE)
}

const PAD_UV: Uv = gui::pixel_uv(0.0, 0.0, PAD_PX, PAD_PX, TEXTURE_SIZE, TEXTURE_SIZE);
const KNOB_UV: Uv = gui::pixel_uv(PAD_PX, 0.0, KNOB_PX, KNOB_PX, TEXTURE_SIZE, TEXTURE_SIZE);

const DPAD_UV: [[Option<Uv>; 3]; 3] = [
    [
        Some(button_uv(0.0, 64.0)),
        Some(button_uv(22.0, 64.0)),
        Some(button_uv(44.0, 64.0)),
    ],
    [Some(button_uv(0.0, 86.0)), None, Some(button_uv(44.0, 86.0))],
    [
        Some(button_uv(0.0, 108.0)),
        Some(button_uv(22.0, 108.0)),
        Some(button_uv(44.0, 108.0)),
    ],
];

const TINT_NORMAL: [u8; 4] = [255, 255, 255, 255];
const TINT_HELD: [u8; 4] = [170, 170, 170, 255];

pub const DEAD_ZONE: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Move,
    Jump,
    Sneak,
    Attack,
    Interact,
    Drop,
    Inventory,
    Menu,
    Chat,
    Perspective,
    Debug,
}

impl Control {
    /// `std.enums.values(Control)`: declaration order.
    pub const ALL: [Control; 11] = [
        Control::Move,
        Control::Jump,
        Control::Sneak,
        Control::Attack,
        Control::Interact,
        Control::Drop,
        Control::Inventory,
        Control::Menu,
        Control::Chat,
        Control::Perspective,
        Control::Debug,
    ];

    fn index(self) -> u16 {
        match self {
            Control::Move => 0,
            Control::Jump => 1,
            Control::Sneak => 2,
            Control::Attack => 3,
            Control::Interact => 4,
            Control::Drop => 5,
            Control::Inventory => 6,
            Control::Menu => 7,
            Control::Chat => 8,
            Control::Perspective => 9,
            Control::Debug => 10,
        }
    }

    fn uv(self) -> Uv {
        match self {
            Control::Move => PAD_UV,
            Control::Jump => button_uv(0.0, 130.0),
            Control::Sneak => button_uv(22.0, 86.0),
            Control::Attack => button_uv(22.0, 130.0),
            Control::Interact => button_uv(44.0, 130.0),
            Control::Drop => button_uv(66.0, 130.0),
            Control::Chat => small_uv(0.0, 152.0),
            Control::Menu => small_uv(18.0, 152.0),
            Control::Perspective => small_uv(36.0, 152.0),
            Control::Inventory => small_uv(54.0, 152.0),
            Control::Debug => small_uv(72.0, 152.0),
        }
    }

    pub fn shown(self, buttons: Buttons) -> bool {
        buttons == Buttons::Full || (self != Control::Attack && self != Control::Interact)
    }

    const fn strip(self) -> Option<f32> {
        match self {
            Control::Debug => Some(0.0),
            Control::Perspective => Some(1.0),
            Control::Inventory => Some(2.0),
            Control::Chat => Some(3.0),
            Control::Menu => Some(4.0),
            _ => None,
        }
    }

    const fn size_px(self, scheme: Scheme) -> f32 {
        if matches!(self, Control::Move) {
            return match scheme {
                Scheme::Joystick | Scheme::Floating => PAD_PX,
                Scheme::Dpad => DPAD_PX,
            };
        }
        if self.strip().is_some() {
            SMALL_PX
        } else {
            BUTTON_PX
        }
    }
}

const STRIP_SPAN: f32 = {
    let mut slots: f32 = 0.0;
    let mut i = 0;
    while i < Control::ALL.len() {
        if Control::ALL[i].strip().is_some() {
            slots += 1.0;
        }
        i += 1;
    }
    slots * SMALL_PX + (slots - 1.0) * GAP_PX
};

/// `std.EnumSet(Control)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held(u16);

impl Held {
    pub const EMPTY: Held = Held(0);

    pub fn contains(self, control: Control) -> bool {
        self.0 & (1 << control.index()) != 0
    }

    pub fn insert(&mut self, control: Control) {
        self.0 |= 1 << control.index();
    }

    pub fn remove(&mut self, control: Control) {
        self.0 &= !(1 << control.index());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(self, gx: f32, gy: f32) -> bool {
        gx >= self.x && gx < self.x + self.w && gy >= self.y && gy < self.y + self.h
    }
}

fn unit(res: Scaled) -> f32 {
    let steps = (BUTTON_SCREEN_FRACTION * res.ortho_height * res.factor / BUTTON_PX).round();
    steps.max(1.0) / res.factor
}

pub fn rect(control: Control, scheme: Scheme, res: Scaled) -> Rect {
    let u = unit(res);
    let size = control.size_px(scheme) * u;
    let button = BUTTON_PX * u;
    let margin = MARGIN_PX * u;
    let pitch = PITCH_PX * u;
    let floor = res.height - hud::HOTBAR_HEIGHT - margin;
    let outer = res.width - margin - button;
    let inner = outer - GAP_PX * u - button;
    let cluster = floor - 2.0 * pitch - button;

    if let Some(slot) = control.strip() {
        let left = ((res.width - STRIP_SPAN * u) / 2.0).floor();
        return Rect {
            x: left + slot * (SMALL_PX + GAP_PX) * u,
            y: margin,
            w: size,
            h: size,
        };
    }

    match control {
        Control::Move => Rect {
            x: margin,
            y: floor - size,
            w: size,
            h: size,
        },
        Control::Jump => Rect {
            x: outer,
            y: cluster,
            w: size,
            h: size,
        },
        Control::Sneak => match scheme {
            Scheme::Joystick | Scheme::Floating => Rect {
                x: outer,
                y: cluster + pitch,
                w: size,
                h: size,
            },
            Scheme::Dpad => Rect {
                x: margin + button,
                y: floor - 2.0 * button,
                w: size,
                h: size,
            },
        },
        Control::Interact => Rect {
            x: outer,
            y: cluster + 2.0 * pitch,
            w: size,
            h: size,
        },
        Control::Attack => Rect {
            x: inner,
            y: cluster + STAGGER_PX * u,
            w: size,
            h: size,
        },
        Control::Drop => Rect {
            x: inner,
            y: cluster + STAGGER_PX * u + pitch,
            w: size,
            h: size,
        },
        _ => unreachable!(),
    }
}

pub fn floating_zone(res: Scaled) -> Rect {
    let u = unit(res);
    let top = (MARGIN_PX + SMALL_PX + GAP_PX) * u;
    let hotbar_left = (res.width / 2.0).floor() - 91.0;
    let right = (res.width * 0.45).floor().min(hotbar_left);
    Rect {
        x: 0.0,
        y: top,
        w: right,
        h: res.height - top,
    }
}

pub fn control_at(gx: f32, gy: f32, scheme: Scheme, buttons: Buttons, res: Scaled) -> Option<Control> {
    for control in Control::ALL {
        if control == Control::Move || !control.shown(buttons) {
            continue;
        }
        if rect(control, scheme, res).contains(gx, gy) {
            return Some(control);
        }
    }
    let zone = if scheme == Scheme::Floating {
        floating_zone(res)
    } else {
        rect(Control::Move, scheme, res)
    };
    if zone.contains(gx, gy) {
        return Some(Control::Move);
    }
    None
}

fn stick_zone(scheme: Scheme, origin: Option<[f32; 2]>, res: Scaled) -> Rect {
    let zone = rect(Control::Move, scheme, res);
    if scheme != Scheme::Floating {
        return zone;
    }
    let Some(at) = origin else {
        return zone;
    };
    Rect {
        x: at[0] - zone.w / 2.0,
        y: at[1] - zone.h / 2.0,
        w: zone.w,
        h: zone.h,
    }
}

fn stick_at(gx: f32, gy: f32, zone: Rect) -> [f32; 2] {
    let radius = zone.w / 2.0;
    let offset: [f32; 2] = [
        (gx - (zone.x + radius)) / radius,
        (gy - (zone.y + radius)) / radius,
    ];
    let length = (offset[0] * offset[0] + offset[1] * offset[1]).sqrt();
    if length <= 1.0 {
        return offset;
    }
    [offset[0] / length, offset[1] / length]
}

fn dpad_cell(gx: f32, gy: f32, zone: Rect) -> [usize; 2] {
    let cell = zone.w / 3.0;
    // `std.math.clamp` is `@max(lower, @min(value, upper))`.
    let col = ((gx - zone.x) / cell).floor().min(2.0).max(0.0);
    let row = ((gy - zone.y) / cell).floor().min(2.0).max(0.0);
    [col as usize, row as usize]
}

pub fn move_at(
    gx: f32,
    gy: f32,
    scheme: Scheme,
    origin: Option<[f32; 2]>,
    res: Scaled,
) -> [f32; 2] {
    let zone = stick_zone(scheme, origin, res);
    match scheme {
        Scheme::Joystick | Scheme::Floating => stick_at(gx, gy, zone),
        Scheme::Dpad => {
            let cell = dpad_cell(gx, gy, zone);
            [cell[0] as f32 - 1.0, cell[1] as f32 - 1.0]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub scheme: Scheme,
    pub buttons: Buttons,
    pub origin: Option<[f32; 2]>,
    /// `move` in the original; `move` is a Rust keyword.
    pub move_: Option<[f32; 2]>,
    pub held: Held,
}

impl Default for State {
    fn default() -> State {
        State {
            scheme: Scheme::Joystick,
            buttons: Buttons::Full,
            origin: None,
            move_: None,
            held: Held::EMPTY,
        }
    }
}

fn append_stick(sprites: &mut MeshBuilder, ui: Ui, state: State) {
    let zone = stick_zone(
        state.scheme,
        if state.move_.is_some() {
            state.origin
        } else {
            None
        },
        ui.res,
    );
    gui::append_rect_color(
        sprites,
        zone.x,
        zone.y,
        zone.w,
        zone.h,
        PAD_UV,
        TINT_NORMAL,
        ui.res,
    );

    let u = unit(ui.res);
    let travel = TRAVEL_PX * u;
    let stick = state.move_.unwrap_or([0.0, 0.0]);
    gui::append_rect_color(
        sprites,
        zone.x + travel + stick[0] * travel,
        zone.y + travel + stick[1] * travel,
        KNOB_PX * u,
        KNOB_PX * u,
        KNOB_UV,
        if state.move_.is_some() {
            TINT_HELD
        } else {
            TINT_NORMAL
        },
        ui.res,
    );
}

fn append_dpad(sprites: &mut MeshBuilder, ui: Ui, state: State) {
    let zone = rect(Control::Move, Scheme::Dpad, ui.res);
    let cell = zone.w / 3.0;
    let active: Option<[usize; 2]> = state
        .move_
        .map(|move_| [(move_[0] + 1.0) as usize, (move_[1] + 1.0) as usize]);
    for (row, row_uv) in DPAD_UV.iter().enumerate() {
        for (col, maybe_uv) in row_uv.iter().enumerate() {
            let Some(uv) = maybe_uv else { continue };
            let lit = match active {
                Some(at) => at[0] == col && at[1] == row,
                None => false,
            };
            gui::append_rect_color(
                sprites,
                zone.x + col as f32 * cell,
                zone.y + row as f32 * cell,
                cell,
                cell,
                *uv,
                if lit { TINT_HELD } else { TINT_NORMAL },
                ui.res,
            );
        }
    }
}

pub fn draw(gl: &mut dyn Gl, ui: Ui, state: State, atlas: &dyn Atlas) {
    gui::begin_overlay(gl);

    let mut sprites = MeshBuilder::new();
    // `defer sprites.deinit(ui.gpa)`: the mesh is dropped at the end of scope.

    for control in Control::ALL {
        if control == Control::Move || !control.shown(state.buttons) {
            continue;
        }
        let box_ = rect(control, state.scheme, ui.res);
        let tint = if state.held.contains(control) {
            TINT_HELD
        } else {
            TINT_NORMAL
        };
        gui::append_rect_color(
            &mut sprites,
            box_.x,
            box_.y,
            box_.w,
            box_.h,
            control.uv(),
            tint,
            ui.res,
        );
    }

    match state.scheme {
        Scheme::Joystick | Scheme::Floating => append_stick(&mut sprites, ui, state),
        Scheme::Dpad => append_dpad(&mut sprites, ui, state),
    }

    gui::draw_textured_mesh(gl, &sprites, &ui.shader, atlas);
}

#[cfg(test)]
const SMALLEST: Scaled = Scaled {
    factor: 4.0,
    ortho_width: 320.0,
    ortho_height: 240.0,
    width: 320.0,
    height: 240.0,
};
#[cfg(test)]
const WIDEST: Scaled = Scaled {
    factor: 2.0,
    ortho_width: 600.0,
    ortho_height: 340.0,
    width: 600.0,
    height: 340.0,
};
#[cfg(test)]
const PHONE: Scaled = Scaled {
    factor: 4.0,
    ortho_width: 585.0,
    ortho_height: 270.0,
    width: 585.0,
    height: 270.0,
};
#[cfg(test)]
const UNSCALED: Scaled = Scaled {
    factor: 1.0,
    ortho_width: 320.0,
    ortho_height: 240.0,
    width: 320.0,
    height: 240.0,
};

#[cfg(test)]
const RESOLUTIONS: [Scaled; 4] = [SMALLEST, WIDEST, PHONE, UNSCALED];
#[cfg(test)]
const SCHEMES: [Scheme; 3] = [Scheme::Joystick, Scheme::Dpad, Scheme::Floating];

#[test]
fn controls_sit_on_screen_clear_of_the_hotbar_and_never_overlap() {
    let controls = Control::ALL;
    for res in RESOLUTIONS {
        for scheme in SCHEMES {
            let hotbar_x = (res.width / 2.0).floor() - 91.0;
            for (i, control) in controls.iter().enumerate() {
                let box_ = rect(*control, scheme, res);
                assert!(box_.x >= 0.0 && box_.y >= 0.0);
                assert!(box_.x + box_.w <= res.width);
                assert!(box_.y + box_.h <= res.height);

                let over_hotbar = box_.x + box_.w > hotbar_x && box_.x < hotbar_x + 182.0;
                if over_hotbar {
                    assert!(box_.y + box_.h <= res.height - hud::HOTBAR_HEIGHT);
                }

                for other in &controls[i + 1..] {
                    if scheme == Scheme::Dpad && *control == Control::Move && *other == Control::Sneak
                    {
                        continue;
                    }
                    let rhs = rect(*other, scheme, res);
                    let apart = box_.x + box_.w <= rhs.x
                        || rhs.x + rhs.w <= box_.x
                        || box_.y + box_.h <= rhs.y
                        || rhs.y + rhs.h <= box_.y;
                    assert!(
                        apart,
                        "{control:?} overlaps {other:?} in {scheme:?} at {res:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn every_control_lands_on_whole_device_pixels_at_a_whole_multiple_of_its_sprite() {
    for res in RESOLUTIONS {
        let steps = unit(res) * res.factor;
        assert_eq!(steps, steps.round());
        for scheme in SCHEMES {
            for control in Control::ALL {
                let box_ = rect(control, scheme, res);
                for value in [box_.x, box_.y, box_.w, box_.h] {
                    let device = value * res.factor;
                    assert_eq!(device, device.round());
                }
                assert_eq!(control.size_px(scheme) * steps, box_.w * res.factor);
            }
        }
    }
}

#[test]
fn taps_land_on_the_buttons_the_layout_advertises() {
    for scheme in SCHEMES {
        for control in Control::ALL {
            let box_ = rect(control, scheme, WIDEST);
            let fraction: f32 = if control == Control::Move { 6.0 } else { 2.0 };
            let gx = box_.x + box_.w / fraction;
            let gy = box_.y + box_.h / fraction;
            assert_eq!(
                Some(control),
                control_at(gx, gy, scheme, Buttons::Full, WIDEST)
            );
        }
    }
    assert_eq!(
        None,
        control_at(
            WIDEST.width / 2.0,
            WIDEST.height / 2.0,
            Scheme::Joystick,
            Buttons::Full,
            WIDEST
        )
    );
}

#[test]
fn a_floating_stick_starts_wherever_the_thumb_lands_on_the_left_and_is_centred_on_it() {
    let gx = WIDEST.width * 0.3;
    let gy = WIDEST.height * 0.4;
    assert_eq!(
        Some(Control::Move),
        control_at(gx, gy, Scheme::Floating, Buttons::Full, WIDEST)
    );
    assert_eq!(
        None,
        control_at(gx, gy, Scheme::Joystick, Buttons::Full, WIDEST)
    );

    let still = move_at(gx, gy, Scheme::Floating, Some([gx, gy]), WIDEST);
    assert_eq!([0.0, 0.0], still);
    let pushed = move_at(gx + 100.0, gy, Scheme::Floating, Some([gx, gy]), WIDEST);
    assert_eq!([1.0, 0.0], pushed);
}

#[test]
fn the_minimal_layout_hands_attack_and_use_over_to_the_open_screen() {
    for control in [Control::Attack, Control::Interact] {
        let box_ = rect(control, Scheme::Joystick, WIDEST);
        let gx = box_.x + box_.w / 2.0;
        let gy = box_.y + box_.h / 2.0;
        assert_eq!(
            Some(control),
            control_at(gx, gy, Scheme::Joystick, Buttons::Full, WIDEST)
        );
        assert_eq!(
            None,
            control_at(gx, gy, Scheme::Joystick, Buttons::Minimal, WIDEST)
        );
    }
}
