//! Tests carried over from the local shims as their modules were replaced by
//! the real workspace crates.
//!
//! Each assertion is the original one; only the imports and the few
//! expressions that name a type the real crate spells differently are adapted.

mod mesh_builder {
    use rosebed_render_core::mesh_builder::MeshBuilder;

    const FACE: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    const UV: [[f32; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

    #[test]
    fn quad_appends_4_vertices_and_2_triangles() {
        let mut mesh = MeshBuilder::default();

        mesh.quad(FACE, UV, [255, 255, 255, 255]);

        assert_eq!(4, mesh.vertices.len());
        assert_eq!(6, mesh.indices.len());
        assert_eq!(&[0u32, 1, 2, 0, 2, 3], &mesh.indices[..]);
        assert_eq!(1.0f32, mesh.vertices[2].x);
    }

    #[test]
    fn a_second_quads_indices_offset_from_the_first_quads_vertex_count() {
        let mut mesh = MeshBuilder::default();

        mesh.quad(FACE, UV, [255, 255, 255, 255]);
        mesh.quad(FACE, UV, [255, 255, 255, 255]);

        assert_eq!(8, mesh.vertices.len());
        assert_eq!(&[0u32, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7], &mesh.indices[..]);
    }
}

mod sdl3_time {
    use rosebed_sdl3::time::{DateTime, Time};

    const NANOSECONDS_PER_SECOND: i64 = 1_000_000_000;
    const SECONDS_PER_DAY: i64 = 86_400;

    /// Proleptic Gregorian date to days since 1970-01-01
    /// (Howard Hinnant's `days_from_civil`).
    fn days_from_civil(y: i64, m: i32, d: i32) -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = (if y >= 0 { y } else { y - 399 }) / 400;
        let yoe = y - era * 400;
        let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
        let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    #[test]
    fn the_epoch_breaks_down_to_thursday_january_first_1970() {
        let at = DateTime::from_time(Time { value: 0 }, false).unwrap();
        assert_eq!(
            (1970, 1, 1, 0, 0, 0),
            (
                at.year,
                at.month.number(),
                at.day,
                at.hour,
                at.minute,
                at.second
            )
        );
        assert_eq!(4, at.day_of_week.number());
    }

    #[test]
    fn a_known_instant_breaks_down_like_sdl() {
        let at = DateTime::from_time(
            Time {
                value: 1_700_000_000 * NANOSECONDS_PER_SECOND,
            },
            false,
        )
        .unwrap();
        assert_eq!(
            (2023, 11, 14, 22, 13, 20),
            (
                at.year,
                at.month.number(),
                at.day,
                at.hour,
                at.minute,
                at.second
            )
        );
        assert_eq!(0, at.utc_offset);
    }

    #[test]
    fn the_local_offset_is_the_difference_between_wall_clock_and_utc() {
        // Only checkable when the process has a real timezone; the offset
        // itself is whatever the machine's zone says.
        let utc = DateTime::from_time(
            Time {
                value: 1_700_000_000 * NANOSECONDS_PER_SECOND,
            },
            false,
        )
        .unwrap();
        let local = DateTime::from_time(
            Time {
                value: 1_700_000_000 * NANOSECONDS_PER_SECOND,
            },
            true,
        )
        .unwrap();
        let wall = days_from_civil(
            i64::from(local.year),
            i32::from(local.month.number()),
            i32::from(local.day),
        ) * SECONDS_PER_DAY
            + i64::from(local.hour) * 3600
            + i64::from(local.minute) * 60
            + i64::from(local.second);
        let utc_wall = days_from_civil(
            i64::from(utc.year),
            i32::from(utc.month.number()),
            i32::from(utc.day),
        ) * SECONDS_PER_DAY
            + i64::from(utc.hour) * 3600
            + i64::from(utc.minute) * 60
            + i64::from(utc.second);
        assert_eq!(i64::from(local.utc_offset), wall - utc_wall);
    }
}

mod gui {
    use rosebed_gui::gui::shadow_color;

    #[test]
    fn shadow_color_matches_render_strings_rgb_and_0xfcfcfc_shifted_right_by_2() {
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
            assert_eq!(255u8, got[3]);
        }
    }
}

mod text_field {
    use rosebed_font::text_field::{CURSOR_BLINK_TICKS, TextField};

    /// The real widget keeps `cursor_visible` private, so the carried-over
    /// test observes the same predicate through the public state it reads.
    trait CursorVisible {
        fn cursor_visible(&self) -> bool;
    }

    impl CursorVisible for TextField {
        fn cursor_visible(&self) -> bool {
            self.focused && (self.blink / CURSOR_BLINK_TICKS) % 2 == 0
        }
    }

    #[test]
    fn the_cursor_blinks_only_while_the_field_is_focused() {
        let mut field = TextField::default();
        assert!(!field.cursor_visible());

        field.focused = true;
        assert!(field.cursor_visible());
        for _ in 0..CURSOR_BLINK_TICKS {
            field.tick();
        }
        assert!(!field.cursor_visible());
        for _ in 0..CURSOR_BLINK_TICKS {
            field.tick();
        }
        assert!(field.cursor_visible());
    }
}
