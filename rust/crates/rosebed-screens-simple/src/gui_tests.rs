//! The GUI helper tests, kept from the former local `gui` shim now that the
//! helpers come from `rosebed-gui`.

use rosebed_gui::gui::{Scaled, shadow_color, to_ndc};

const RES: Scaled = Scaled {
    factor: 1.0,
    ortho_width: 320.0,
    ortho_height: 240.0,
    width: 320.0,
    height: 240.0,
};

#[test]
fn to_ndc_maps_gui_pixels_to_clip_space_with_y_flipped() {
    assert_eq!([-1.0, 1.0], to_ndc(0.0, 0.0, RES));
    assert_eq!([1.0, -1.0], to_ndc(320.0, 240.0, RES));
    assert_eq!([0.0, 0.0], to_ndc(160.0, 120.0, RES));
}

#[test]
fn shadow_color_matches_render_strings_rgb_shift() {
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
        let color: [u8; 4] = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255];
        let got = shadow_color(color);
        assert_eq!((packed_shadow >> 16) as u8, got[0]);
        assert_eq!((packed_shadow >> 8) as u8, got[1]);
        assert_eq!(packed_shadow as u8, got[2]);
        assert_eq!(want, [got[0], got[1], got[2]]);
        assert_eq!(255, got[3]);
    }
}
