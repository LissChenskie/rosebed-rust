//! PORT-STUB: stands in for `src/render/anaglyph.zig`, of which only
//! `anaglyph.pixels` (and the `tint` it calls) are used by
//! `src/render/Atlas.zig` and `src/render/TextureFx.zig`.
//!
//! The two functions are carried over exactly from the Zig source; the rest of
//! the anaglyph module (the projection/view shifts and the colour-mask passes)
//! is not needed here and will come from the real port.

/// `anaglyph.tint`.
pub fn tint(enabled: bool, rgb: [u8; 3]) -> [u8; 3] {
    if !enabled {
        return rgb;
    }
    let r: u32 = rgb[0] as u32;
    let g: u32 = rgb[1] as u32;
    let b: u32 = rgb[2] as u32;
    [
        ((r * 30 + g * 59 + b * 11) / 100) as u8,
        ((r * 30 + g * 70) / 100) as u8,
        ((r * 30 + b * 70) / 100) as u8,
    ]
}

/// `anaglyph.pixels`: tints every complete RGBA pixel in place.
pub fn pixels(enabled: bool, rgba: &mut [u8]) {
    if !enabled {
        return;
    }
    let mut offset: usize = 0;
    while offset + 4 <= rgba.len() {
        let pixel = tint(true, [rgba[offset], rgba[offset + 1], rgba[offset + 2]]);
        rgba[offset..offset + 3].copy_from_slice(&pixel);
        offset += 4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_keeps_colour_when_disabled_and_anaglyphs_it_when_enabled() {
        assert_eq!([10, 20, 30], tint(false, [10, 20, 30]));
        assert_eq!([18, 17, 24], tint(true, [10, 20, 30]));
    }

    #[test]
    fn pixels_only_touches_complete_rgba_pixels() {
        let mut bytes = [10, 20, 30, 40, 1, 2, 3];
        pixels(true, &mut bytes);
        assert_eq!([18, 17, 24, 40, 1, 2, 3], bytes);
    }
}
