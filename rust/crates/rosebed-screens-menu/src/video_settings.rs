//! Port of `src/render/screen/video_settings.zig`: the video settings menu.

use rosebed_gl::Gl;
use rosebed_gui::button;
use rosebed_gui::button::HasButton;
use rosebed_gui::gui::{self, Scaled};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_settings::settings::Settings;

pub use crate::options::Backdrop;

const OPT_WIDTH: f32 = 150.0;
const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];

/// `wasm or android` in the Zig source: fullscreen is hidden there.
const TOUCH: bool =
    cfg!(any(target_arch = "wasm32", target_os = "android", target_os = "ios"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Graphics,
    RenderDistance,
    AmbientOcclusion,
    FramerateLimit,
    Anaglyph,
    ViewBobbing,
    GuiScale,
    AdvancedOpengl,
    TextureFiltering,
    Fullscreen,
    Done,
}

/// The Zig `order` array is built at comptime; a function returns the same
/// sequence with `fullscreen` only on desktop.
pub fn order() -> Vec<Hit> {
    let mut order = vec![
        Hit::Graphics,
        Hit::RenderDistance,
        Hit::AmbientOcclusion,
        Hit::FramerateLimit,
        Hit::Anaglyph,
        Hit::ViewBobbing,
        Hit::GuiScale,
        Hit::AdvancedOpengl,
        Hit::TextureFiltering,
    ];
    if !TOUCH {
        order.push(Hit::Fullscreen);
    }
    order
}

#[derive(Clone, Copy, Debug)]
struct Control {
    x: f32,
    y: f32,
    w: f32,
    hit: Hit,
}

impl button::HasButton for Control {
    fn button(&self) -> button::Button<'_> {
        button::Button {
            x: self.x,
            y: self.y,
            w: self.w,
            label: "",
            enabled: true,
        }
    }
}

fn controls(scaled_width: f32, scaled_height: f32) -> Vec<Control> {
    let cx = (scaled_width / 2.0).floor();
    let sixth = (scaled_height / 6.0).floor();
    let order = order();
    let mut result = Vec::with_capacity(order.len() + 1);
    for (index, hit) in order.into_iter().enumerate() {
        let column = (index % 2) as f32;
        let row = (index / 2) as f32;
        result.push(Control {
            x: cx - 155.0 + column * 160.0,
            y: sixth + row * 24.0,
            w: OPT_WIDTH,
            hit,
        });
    }
    result.push(Control {
        x: cx - 100.0,
        y: sixth + 168.0,
        w: 200.0,
        hit: Hit::Done,
    });
    result
}

pub fn hit_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let list = controls(res.width, res.height);
    let index = button::index_at(&list, gx, gy)?;
    Some(list[index].hit)
}

pub fn cycle(settings: &mut Settings, hit: Hit) {
    match hit {
        Hit::Graphics => settings.fancy_graphics = !settings.fancy_graphics,
        Hit::RenderDistance => settings.render_distance = settings.render_distance.next(),
        Hit::AmbientOcclusion => settings.ambient_occlusion = !settings.ambient_occlusion,
        Hit::FramerateLimit => settings.framerate_limit = settings.framerate_limit.next(),
        Hit::Anaglyph => settings.anaglyph = !settings.anaglyph,
        Hit::ViewBobbing => settings.view_bobbing = !settings.view_bobbing,
        Hit::GuiScale => settings.gui_scale = settings.gui_scale.next(),
        Hit::AdvancedOpengl => settings.advanced_opengl = !settings.advanced_opengl,
        Hit::TextureFiltering => settings.texture_filtering = settings.texture_filtering.next(),
        Hit::Fullscreen => settings.fullscreen = !settings.fullscreen,
        Hit::Done => {}
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

fn control_label(hit: Hit, settings: Settings) -> String {
    match hit {
        Hit::Graphics => {
            if settings.fancy_graphics {
                "Graphics: Fancy"
            } else {
                "Graphics: Fast"
            }
            .to_string()
        }
        Hit::RenderDistance => format!("Render Distance: {}", settings.render_distance.label()),
        Hit::AmbientOcclusion => {
            format!("Smooth Lighting: {}", on_off(settings.ambient_occlusion))
        }
        Hit::FramerateLimit => format!("Performance: {}", settings.framerate_limit.label()),
        Hit::Anaglyph => format!("3D Anaglyph: {}", on_off(settings.anaglyph)),
        Hit::ViewBobbing => format!("View Bobbing: {}", on_off(settings.view_bobbing)),
        Hit::GuiScale => format!("GUI Scale: {}", settings.gui_scale.label()),
        Hit::AdvancedOpengl => {
            format!("Advanced OpenGL: {}", on_off(settings.advanced_opengl))
        }
        Hit::TextureFiltering => format!("Mipmaps: {}", settings.texture_filtering.label()),
        Hit::Fullscreen => format!("Fullscreen: {}", on_off(settings.fullscreen)),
        Hit::Done => "Done".to_string(),
    }
}

pub fn draw(gl: &mut dyn Gl, ui: gui::Ui, settings: Settings, backdrop: Backdrop) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    gui::draw_backdrop(gl, ui, backdrop);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    for control in controls(ui.res.width, ui.res.height) {
        let hovered = button::contains(&control.button(), gx, gy);
        let label = control_label(control.hit, settings);
        button::append(
            &mut backgrounds,
            &mut text,
            &ui.font,
            button::Button {
                x: control.x,
                y: control.y,
                w: control.w,
                label: &label,
                enabled: true,
            },
            hovered,
            ui.res,
        );
    }

    let title = "Video Settings";
    gui::append_centered_text(&mut text, &ui.font, title.as_bytes(), 20.0, TITLE_COLOR, ui.res);

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_settings::settings::GuiScale;

    #[test]
    fn gui_scale_cycles_auto_small_normal_large_and_wraps() {
        let mut settings = Settings::default();
        assert_eq!(GuiScale::Auto, settings.gui_scale);
        assert_eq!(1000.0, settings.gui_scale.limit());
        cycle(&mut settings, Hit::GuiScale);
        assert_eq!(GuiScale::Small, settings.gui_scale);
        assert_eq!(1.0, settings.gui_scale.limit());
        cycle(&mut settings, Hit::GuiScale);
        cycle(&mut settings, Hit::GuiScale);
        assert_eq!(GuiScale::Large, settings.gui_scale);
        cycle(&mut settings, Hit::GuiScale);
        assert_eq!(GuiScale::Auto, settings.gui_scale);
    }
}
