//! Port of `src/render/screen/title.zig`.

use rosebed_core::math::util::sin;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::atlas::Atlas;
use crate::shims::button::{self, Button, Hitbox, HitboxBox};
use crate::shims::gui::{self, Scaled, Transform};

/// `builtin.target.cpu.arch.isWasm()`.
const WASM: bool = cfg!(target_arch = "wasm32");

const LOGO_TEXTURE_SIZE: f32 = 256.0;
const LOGO_PIECE_WIDTH: f32 = 155.0;
const LOGO_HEIGHT: f32 = 44.0;
const LOGO_LAYOUT_WIDTH: f32 = 274.0;
const LOGO_TOP: f32 = 30.0;
const VERSION_COLOR: [u8; 4] = [80, 80, 80, 255];
const COPYRIGHT_COLOR: [u8; 4] = [255, 255, 255, 255];
const SPLASH_COLOR: [u8; 4] = [255, 255, 0, 255];
const SPLASH_OFFSET_X: f32 = 90.0;
const SPLASH_Y: f32 = 70.0;
const SPLASH_ROTATION: f32 = -20.0 * std::f32::consts::PI / 180.0;
const GITHUB_GAP: f32 = 4.0;
const GITHUB_ICON_SIZE: f32 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Singleplayer,
    Multiplayer,
    TexturePacks,
    Options,
    Quit,
    Github,
}

#[derive(Clone, Debug)]
struct Entry {
    button: Button,
    action: Option<Action>,
}

impl Hitbox for Entry {
    fn hitbox(&self) -> HitboxBox {
        self.button.hitbox()
    }

    fn label(&self) -> &str {
        &self.button.label
    }
}

const HIDE_QUIT: bool = WASM;
const MENU_LEN: usize = if HIDE_QUIT { 4 } else { 5 };

fn entries(scaled_width: f32, scaled_height: f32) -> Vec<Entry> {
    let cx = (scaled_width / 2.0).floor();
    let top = (scaled_height / 4.0).floor() + 48.0;
    let bottom_row = if HIDE_QUIT { top + 72.0 } else { top + 84.0 };

    let mut list = Vec::with_capacity(MENU_LEN);
    list.push(Entry {
        button: Button::new(cx - 100.0, top, 200.0, "Singleplayer", true),
        action: Some(Action::Singleplayer),
    });
    list.push(Entry {
        button: Button::new(cx - 100.0, top + 24.0, 200.0, "Multiplayer", true),
        action: Some(Action::Multiplayer),
    });
    list.push(Entry {
        button: Button::new(cx - 100.0, top + 48.0, 200.0, "Mods and Texture Packs", true),
        action: Some(Action::TexturePacks),
    });
    list.push(Entry {
        button: Button::new(cx - 100.0, bottom_row, if HIDE_QUIT { 200.0 } else { 98.0 }, "Options...", true),
        action: Some(Action::Options),
    });
    if !HIDE_QUIT {
        list.push(Entry {
            button: Button::new(cx + 2.0, bottom_row, 98.0, "Quit Game", true),
            action: Some(Action::Quit),
        });
    }
    list
}

fn github_button(scaled_width: f32, scaled_height: f32) -> Button {
    let options = entries(scaled_width, scaled_height)[3].button.clone();
    Button {
        x: options.x - button::HEIGHT - GITHUB_GAP,
        y: options.y,
        w: button::HEIGHT,
        label: String::new(),
        enabled: true,
    }
}

pub fn action_at(mouse_x: f32, mouse_y: f32, res: Scaled) -> Option<Action> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;
    let list = entries(res.width, res.height);
    if let Some(index) = button::index_at(&list, gx, gy) {
        return list[index].action;
    }
    if WASM && button::contains(&github_button(res.width, res.height), gx, gy) {
        return Some(Action::Github);
    }
    None
}

pub fn draw(ui: &gui::Ui, splash: &[u8], time_ms: u64, github_icon: Option<Atlas>) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay();

    gui::draw_dirt_background(ui);

    let mut logo = MeshBuilder::default();
    let logo_left = (ui.res.width / 2.0).floor() - (LOGO_LAYOUT_WIDTH / 2.0).floor();
    gui::append_rect(
        &mut logo,
        logo_left,
        LOGO_TOP,
        LOGO_PIECE_WIDTH,
        LOGO_HEIGHT,
        gui::pixel_uv(0.0, 0.0, LOGO_PIECE_WIDTH, LOGO_HEIGHT, LOGO_TEXTURE_SIZE, LOGO_TEXTURE_SIZE),
        ui.res,
    );
    gui::append_rect(
        &mut logo,
        logo_left + LOGO_PIECE_WIDTH,
        LOGO_TOP,
        LOGO_PIECE_WIDTH,
        LOGO_HEIGHT,
        gui::pixel_uv(0.0, 45.0, LOGO_PIECE_WIDTH, LOGO_HEIGHT, LOGO_TEXTURE_SIZE, LOGO_TEXTURE_SIZE),
        ui.res,
    );
    gui::draw_textured_mesh(&logo, ui.shader, &ui.textures.logo);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    for entry in entries(ui.res.width, ui.res.height) {
        let hovered = button::contains(&entry.button, gx, gy);
        button::append(&mut backgrounds, &mut text, &ui.font, &entry.button, hovered, ui.res);
    }

    let github: Option<Button> = if WASM {
        Some(github_button(ui.res.width, ui.res.height))
    } else {
        None
    };
    if let Some(entry) = &github {
        let state: f32 = if button::contains(entry, gx, gy) { 2.0 } else { 1.0 };
        button::append_background(&mut backgrounds, entry.x, entry.y, entry.w, state, ui.res);
    }

    let splash_width = ui.font.string_width(splash) as f32;
    let pulse = (time_ms % 1000) as f32;
    let throb = 1.8 - (sin(pulse / 1000.0 * std::f32::consts::PI * 2.0) * 0.1).abs();
    let splash_transform = Transform {
        x: (ui.res.width / 2.0).floor() + SPLASH_OFFSET_X,
        y: SPLASH_Y,
        scale: throb * 100.0 / (splash_width + 32.0),
        rotation: SPLASH_ROTATION,
    };
    let splash_x = -(splash_width / 2.0).floor();
    gui::append_text_transformed(&mut text, &ui.font, splash, splash_x, -8.0, SPLASH_COLOR, splash_transform, ui.res);

    gui::append_text_color(&mut text, &ui.font, b"Minecraft Beta 1.7.3", 2.0, 2.0, VERSION_COLOR, ui.res);
    let copyright = "Copyright Mojang AB. Do not distribute.";
    let copyright_width = ui.font.string_width(copyright.as_bytes()) as f32;
    gui::append_text_color(
        &mut text,
        &ui.font,
        copyright.as_bytes(),
        ui.res.width - copyright_width - 2.0,
        ui.res.height - 10.0,
        COPYRIGHT_COLOR,
        ui.res,
    );

    gui::draw_textured_mesh(&backgrounds, ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(&text, ui.shader, &ui.font);

    if let Some(entry) = &github {
        if let Some(atlas) = &github_icon {
            let mut mark = MeshBuilder::default();
            let inset = ((entry.w - GITHUB_ICON_SIZE) / 2.0).floor();
            let uv = gui::pixel_uv(0.0, 0.0, GITHUB_ICON_SIZE, GITHUB_ICON_SIZE, GITHUB_ICON_SIZE, GITHUB_ICON_SIZE);
            gui::append_rect(
                &mut mark,
                entry.x + inset,
                entry.y + inset,
                GITHUB_ICON_SIZE,
                GITHUB_ICON_SIZE,
                uv,
                ui.res,
            );
            gui::draw_textured_mesh(&mark, ui.shader, atlas);
        }
    }

    gui::end_overlay();
}
