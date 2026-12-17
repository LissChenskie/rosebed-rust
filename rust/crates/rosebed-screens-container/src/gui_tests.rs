//! Tests carried over from the local `gui` shim, now run against the real
//! `rosebed-gui`, `rosebed-font` and `rosebed-atlas` ports.

use rosebed_atlas::atlas::{tile_uv, Uv};
use rosebed_font::font::Font;
use rosebed_gui::gui;
use rosebed_render_core::mesh_builder::MeshBuilder;

#[test]
fn shadow_color_matches_render_strings_rgb_fcfcfc_shifted_by_two() {
    let cases: [(u32, [u8; 3]); 6] = [
        (16776960, [63, 63, 0]),
        (16777215, [63, 63, 63]),
        (14737632, [56, 56, 56]),
        (16777120, [63, 63, 40]),
        (10526880, [40, 40, 40]),
        (5263440, [20, 20, 20]),
    ];
    for (rgb, want) in cases {
        let packed_shadow = (rgb & 16579836) >> 2;
        // The Zig test builds the channels from `case.rgb >> 16` first, so
        // the array is red, green, blue - not little-endian bytes.
        let color: [u8; 4] = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
        let got = gui::shadow_color(color);
        assert_eq!((packed_shadow >> 16) as u8, got[0]);
        assert_eq!((packed_shadow >> 8) as u8, got[1]);
        assert_eq!(packed_shadow as u8, got[2]);
        assert_eq!(want, [got[0], got[1], got[2]]);
        assert_eq!(255, got[3]);
    }
}

#[test]
fn scaled_resolution_stops_at_the_320x240_floor() {
    let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
    assert_eq!(2.0, res.factor);
    assert_eq!(320.0, res.ortho_width);
    assert_eq!(240.0, res.ortho_height);
    assert_eq!(320.0, res.width);
    assert_eq!(240.0, res.height);

    let tiny = gui::scaled_resolution(300.0, 200.0, 1000.0);
    assert_eq!(1.0, tiny.factor);
}

#[test]
fn to_ndc_maps_the_screen_corners_to_the_clip_square() {
    let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
    assert_eq!([-1.0, 1.0], gui::to_ndc(0.0, 0.0, res));
    assert_eq!(
        [1.0, -1.0],
        gui::to_ndc(res.ortho_width, res.ortho_height, res)
    );
}

#[test]
fn a_rect_becomes_one_quad_with_the_uv_corners() {
    let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
    let uv = Uv {
        u0: 0.1,
        v0: 0.2,
        u1: 0.3,
        v1: 0.4,
    };
    let mut mesh = MeshBuilder::default();
    gui::append_rect(&mut mesh, 10.0, 20.0, 5.0, 6.0, uv, res);
    assert_eq!(4, mesh.vertices.len());
    assert_eq!(6, mesh.indices.len());
    assert_eq!([uv.u0, uv.v0], [mesh.vertices[0].u, mesh.vertices[0].v]);
    assert_eq!([uv.u1, uv.v0], [mesh.vertices[1].u, mesh.vertices[1].v]);
    assert_eq!([uv.u1, uv.v1], [mesh.vertices[2].u, mesh.vertices[2].v]);
    assert_eq!([uv.u0, uv.v1], [mesh.vertices[3].u, mesh.vertices[3].v]);
}

#[test]
fn the_veil_spans_the_scaled_screen_with_a_vertical_gradient() {
    let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
    let mut mesh = MeshBuilder::default();
    gui::append_veil(&mut mesh, res);
    assert_eq!(4, mesh.vertices.len());
    assert_eq!(gui::VEIL_TOP, mesh.vertices[0].color);
    assert_eq!(gui::VEIL_TOP, mesh.vertices[1].color);
    assert_eq!(gui::VEIL_BOTTOM, mesh.vertices[2].color);
    assert_eq!(gui::VEIL_BOTTOM, mesh.vertices[3].color);
}

#[test]
fn pixel_uv_divides_each_edge_by_the_texture_size() {
    let uv = gui::pixel_uv(8.0, 18.0, 176.0, 166.0, 256.0, 256.0);
    assert_eq!(8.0 / 256.0, uv.u0);
    assert_eq!(18.0 / 256.0, uv.v0);
    assert_eq!(184.0 / 256.0, uv.u1);
    assert_eq!(184.0 / 256.0, uv.v1);
}

#[test]
fn glyph_uv_walks_the_sixteen_column_font_sheet() {
    let a = Font::glyph_uv(b'A');
    assert_eq!(1.0 * 8.0 / 128.0, a.u0);
    assert_eq!(4.0 * 8.0 / 128.0, a.v0);
    let q = Font::glyph_uv(b'Q');
    assert_eq!(1.0 * 8.0 / 128.0, q.u0);
    assert_eq!(5.0 * 8.0 / 128.0, q.v0);
}

#[test]
fn tile_uv_maps_a_tile_index_to_its_sixteenth_of_the_atlas() {
    let uv = tile_uv(17);
    assert_eq!(1.0 / 16.0, uv.u0);
    assert_eq!(1.0 / 16.0, uv.v0);
    assert_eq!(2.0 / 16.0, uv.u1);
    assert_eq!(2.0 / 16.0, uv.v1);
}
