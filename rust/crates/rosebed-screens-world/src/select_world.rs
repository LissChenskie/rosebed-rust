//! Port of `src/render/screen/select_world.zig`.
//!
//! The saved-world picker: a scrolling list of world entries with their
//! details (last played date, size), a selection highlight, a scrollbar and
//! the action buttons along the bottom.

use rosebed_gl::Gl;
use rosebed_gui::button::{self, Button};
use rosebed_gui::gui::{self, Scaled};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_save::save;
use rosebed_sdl3::time::{DateTime, Time};

use crate::entry::Entry;
use crate::scroll_list;

const TITLE_COLOR: [u8; 4] = [255, 255, 255, 255];
const ENTRY_NAME_COLOR: [u8; 4] = [255, 255, 255, 255];
const ENTRY_DETAIL_COLOR: [u8; 4] = [128, 128, 128, 255];
const SELECTED_COLOR: [u8; 4] = [128, 128, 128, 255];

const LIST_BOTTOM_MARGIN: f32 = 64.0;
const EDGE_SHADOW_HEIGHT: f32 = 4.0;

pub const ENTRY_HEIGHT: f32 = scroll_list::ENTRY_HEIGHT;
const ENTRY_PADDING: f32 = scroll_list::ENTRY_PADDING;
const ENTRY_HALF_WIDTH: f32 = scroll_list::ENTRY_HALF_WIDTH;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Entry(usize),
    Select,
    Rename,
    Delete,
    Create,
    Cancel,
}

pub const DOUBLE_CLICK_MS: u64 = 250;

pub fn is_double_click(
    selected: Option<usize>,
    index: usize,
    now_ms: u64,
    last_click_ms: u64,
) -> bool {
    selected == Some(index) && now_ms.wrapping_sub(last_click_ms) < DOUBLE_CLICK_MS
}

/// Unused in the Zig original too; kept so the port stays line for line.
#[allow(dead_code)]
const SCROLLBAR_OFFSET: f32 = 124.0;

const LIST: scroll_list::List = scroll_list::List {
    bottom_margin: LIST_BOTTOM_MARGIN,
};

pub fn list_bottom(res: Scaled) -> f32 {
    LIST.list_bottom(res)
}

pub fn max_scroll(res: Scaled, count: usize) -> f32 {
    LIST.max_scroll(res, count)
}

pub fn clamp_scroll(res: Scaled, count: usize, scroll: f32) -> f32 {
    LIST.clamp_scroll(res, count, scroll)
}

pub fn scrollbar_thumb(res: Scaled, count: usize, scroll: f32) -> Option<scroll_list::Thumb> {
    LIST.scrollbar_thumb(res, count, scroll)
}

pub fn scrollbar_at(mouse_x: f32, mouse_y: f32, res: Scaled, count: usize) -> bool {
    LIST.scrollbar_at(mouse_x, mouse_y, res, count)
}

pub fn drag_scroll(res: Scaled, count: usize, scroll: f32, dy: f32) -> f32 {
    LIST.drag_scroll(res, count, scroll, dy)
}

fn entry_y(index: usize, scroll: f32) -> f32 {
    LIST.entry_y(index, scroll)
}

fn append_scrollbar(mesh: &mut MeshBuilder, res: Scaled, count: usize, scroll: f32) {
    LIST.append_scrollbar(mesh, res, count, scroll);
}

fn buttons(res: Scaled, has_selection: bool) -> [Entry<'static, Hit>; 5] {
    let cx = (res.width / 2.0).floor();
    let bottom = res.height;
    [
        Entry {
            button: Button {
                x: cx - 154.0,
                y: bottom - 52.0,
                w: 150.0,
                label: "Play Selected World",
                enabled: has_selection,
            },
            hit: Hit::Select,
        },
        Entry {
            button: Button {
                x: cx - 154.0,
                y: bottom - 28.0,
                w: 70.0,
                label: "Rename",
                enabled: has_selection,
            },
            hit: Hit::Rename,
        },
        Entry {
            button: Button {
                x: cx - 74.0,
                y: bottom - 28.0,
                w: 70.0,
                label: "Delete",
                enabled: has_selection,
            },
            hit: Hit::Delete,
        },
        Entry {
            button: Button {
                x: cx + 4.0,
                y: bottom - 52.0,
                w: 150.0,
                label: "Create New World",
                enabled: true,
            },
            hit: Hit::Create,
        },
        Entry {
            button: Button {
                x: cx + 4.0,
                y: bottom - 28.0,
                w: 150.0,
                label: "Cancel",
                enabled: true,
            },
            hit: Hit::Cancel,
        },
    ]
}

pub fn hit_at(
    mouse_x: f32,
    mouse_y: f32,
    res: Scaled,
    count: usize,
    scroll: f32,
    has_selection: bool,
) -> Option<Hit> {
    let gx = mouse_x / res.factor;
    let gy = mouse_y / res.factor;

    let bar = buttons(res, has_selection);
    if let Some(index) = button::index_at(&bar, gx, gy) {
        return Some(bar[index].hit);
    }

    if let Some(index) = LIST.row_at(gx, gy, res, count, scroll) {
        return Some(Hit::Entry(index));
    }
    None
}

const NS_PER_MS: i64 = 1_000_000;

pub fn local_offset_seconds(last_played: i64) -> i32 {
    let stamp = Time {
        value: last_played * NS_PER_MS,
    };
    let local = match DateTime::from_time(stamp, true) {
        Ok(local) => local,
        Err(_) => return 0,
    };
    local.utc_offset
}

/// Days since 1970-01-01 to a proleptic Gregorian date
/// (Howard Hinnant's `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn plain_detail(folder: &[u8], megabytes: f32) -> Vec<u8> {
    let mut detail = folder.to_vec();
    detail.extend_from_slice(format!(" ({megabytes:.2} MB)").as_bytes());
    detail
}

fn dated_detail(
    folder: &[u8],
    last_played: i64,
    utc_offset_seconds: i32,
    megabytes: f32,
) -> Option<Vec<u8>> {
    if last_played <= 0 {
        return None;
    }

    // `@divFloor(last_played, std.time.ms_per_s) + utc_offset_seconds`.
    let local = last_played.div_euclid(1000) + i64::from(utc_offset_seconds);
    if local <= 0 {
        return None;
    }
    let seconds = local as u64;
    let epoch_day = seconds / 86_400;
    let day_seconds = seconds % 86_400;
    let (year, month, day) = civil_from_days(epoch_day as i64);
    let hours = day_seconds / 3600;
    let am_or_pm = if hours >= 12 { "PM" } else { "AM" };
    let hours_12 = if hours % 12 == 0 { 12 } else { hours % 12 };
    let minutes = (day_seconds % 3600) / 60;

    let mut detail = folder.to_vec();
    detail.extend_from_slice(
        format!(
            " ({}/{}/{:02} {}:{:02} {}, {:.2} MB)",
            month,
            day,
            year % 100,
            hours_12,
            minutes,
            am_or_pm,
            megabytes
        )
        .as_bytes(),
    );
    Some(detail)
}

pub fn format_detail<'a>(
    buffer: &'a mut [u8],
    folder: &'a [u8],
    last_played: i64,
    utc_offset_seconds: i32,
    size_bytes: u64,
) -> &'a [u8] {
    let megabytes = (size_bytes / 1024) as f32 / 1024.0;
    let detail = dated_detail(folder, last_played, utc_offset_seconds, megabytes)
        .unwrap_or_else(|| plain_detail(folder, megabytes));
    if detail.len() > buffer.len() {
        return folder;
    }
    buffer[..detail.len()].copy_from_slice(&detail);
    &buffer[..detail.len()]
}

pub fn draw(gl: &mut dyn Gl, ui: gui::Ui, summaries: &[save::Summary], selected: Option<usize>, scroll: f32) {
    let gx = ui.mouse_x / ui.res.factor;
    let gy = ui.mouse_y / ui.res.factor;

    gui::begin_overlay(gl);

    let bottom = list_bottom(ui.res);
    let cx = (ui.res.width / 2.0).floor();
    let slot_left = cx - 92.0 - 16.0;

    let mut back = MeshBuilder::default();

    LIST.append_background(&mut back, ui.res, scroll);
    gui::draw_textured_mesh(gl, &back, &ui.shader, &ui.textures.dirt);

    let mut highlights = MeshBuilder::default();
    let mut entry_text = MeshBuilder::default();

    for (index, summary) in summaries.iter().enumerate() {
        let y = entry_y(index, scroll);
        let slot_height = ENTRY_HEIGHT - 4.0;
        if y + slot_height < scroll_list::LIST_TOP || y > bottom {
            continue;
        }

        if selected == Some(index) {
            gui::append_rect_color(
                &mut highlights,
                cx - ENTRY_HALF_WIDTH,
                y - 2.0,
                ENTRY_HALF_WIDTH * 2.0,
                slot_height + 4.0,
                gui::OPAQUE_TEXEL,
                SELECTED_COLOR,
                ui.res,
            );
            gui::append_rect_color(
                &mut highlights,
                cx - ENTRY_HALF_WIDTH + 1.0,
                y - 1.0,
                ENTRY_HALF_WIDTH * 2.0 - 2.0,
                slot_height + 2.0,
                gui::OPAQUE_TEXEL,
                [0, 0, 0, 255],
                ui.res,
            );
        }

        let name: &[u8] = if !summary.name.is_empty() {
            &summary.name
        } else {
            summary.folder.as_bytes()
        };
        gui::append_text_color(
            &mut entry_text,
            &ui.font,
            name,
            slot_left + 2.0,
            y + 1.0,
            ENTRY_NAME_COLOR,
            ui.res,
        );

        let mut detail_buffer = [0u8; 96];
        let detail = format_detail(
            &mut detail_buffer,
            summary.folder.as_bytes(),
            summary.last_played,
            local_offset_seconds(summary.last_played),
            summary.size_bytes,
        );
        gui::append_text_color(
            &mut entry_text,
            &ui.font,
            detail,
            slot_left + 2.0,
            y + 12.0,
            ENTRY_DETAIL_COLOR,
            ui.res,
        );
    }

    gui::draw_textured_mesh(gl, &highlights, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &entry_text, &ui.shader, &ui.font);

    let mut backgrounds = MeshBuilder::default();
    let mut text = MeshBuilder::default();

    gui::draw_edge_bands(gl, ui, scroll_list::LIST_TOP, bottom);
    gui::append_edge_shadows(
        &mut backgrounds,
        ui.res,
        scroll_list::LIST_TOP,
        bottom,
        EDGE_SHADOW_HEIGHT,
    );

    append_scrollbar(&mut backgrounds, ui.res, summaries.len(), scroll);

    button::append_all(
        &mut backgrounds,
        &mut text,
        &ui.font,
        &buttons(ui.res, selected.is_some()),
        gx,
        gy,
        ui.res,
    );

    gui::append_centered_text(
        &mut text,
        &ui.font,
        b"Select World",
        20.0,
        TITLE_COLOR,
        ui.res,
    );

    gui::draw_textured_mesh(gl, &backgrounds, &ui.shader, &ui.textures.gui);
    gui::draw_textured_mesh(gl, &text, &ui.shader, &ui.font);

    gui::end_overlay(gl);

    back.deinit();
    highlights.deinit();
    entry_text.deinit();
    backgrounds.deinit();
    text.deinit();
}

/// Unused in the Zig original too; kept so the port stays line for line.
#[allow(dead_code)]
fn row_click_y(res: Scaled, index: usize) -> f32 {
    (scroll_list::LIST_TOP + ENTRY_PADDING + index as f32 * ENTRY_HEIGHT + 2.0) * res.factor
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[test]
    fn the_scrollbar_thumb_only_appears_once_the_list_overflows() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        assert_eq!(None, scrollbar_thumb(res, 1, 0.0));

        let thumb = scrollbar_thumb(res, 40, 0.0).unwrap();
        assert!(thumb.height >= 32.0);
        assert_eq!(scroll_list::LIST_TOP, thumb.y);

        let scrolled = scrollbar_thumb(res, 40, max_scroll(res, 40)).unwrap();
        assert!(scrolled.y > thumb.y);
    }

    #[test]
    fn dragging_the_thumb_the_length_of_its_travel_scrolls_the_whole_list() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let thumb = scrollbar_thumb(res, 40, 0.0).unwrap();
        let travel = list_bottom(res) - scroll_list::LIST_TOP - thumb.height;

        assert_eq!(max_scroll(res, 40), drag_scroll(res, 40, 0.0, travel));
        assert_eq!(0.0f32, drag_scroll(res, 40, 0.0, -10.0));
        assert_eq!(0.0f32, drag_scroll(res, 1, 0.0, 10.0));

        let half = drag_scroll(res, 40, 0.0, travel / 2.0);
        assert!((max_scroll(res, 40) / 2.0 - half).abs() <= 0.5);
        assert!((thumb.y + travel / 2.0 - scrollbar_thumb(res, 40, half).unwrap().y).abs() <= 0.5);
    }

    #[test]
    fn a_list_too_short_to_fill_the_view_is_pushed_down_to_sit_centred_in_it() {
        let res = gui::scaled_resolution(640.0, 480.0, 1000.0);
        let visible = list_bottom(res) - scroll_list::LIST_TOP - ENTRY_PADDING;

        for count in [0usize, 1, 2] {
            let leftover = visible - count as f32 * ENTRY_HEIGHT;
            let settled = clamp_scroll(res, count, 0.0);
            assert_eq!((-leftover / 2.0).trunc(), settled);

            let first = entry_y(0, settled);
            let last = entry_y(count, settled);
            assert!(
                (first - scroll_list::LIST_TOP - ENTRY_PADDING - (list_bottom(res) - last)).abs()
                    <= 1.0
            );
        }
    }

    #[test]
    fn the_clock_reads_as_a_twelve_hour_time_not_the_minute_twice_over() {
        let mut buffer = [0u8; 96];

        let morning = format_detail(&mut buffer, b"W", 1700000000 * 1000, 0, 0);
        assert!(contains(morning, b"10:13 PM"));

        let mut midnight_buffer = [0u8; 96];
        let midnight = format_detail(&mut midnight_buffer, b"W", 1699920000 * 1000, 0, 0);
        assert!(contains(midnight, b"12:00 AM"));

        let mut noon_buffer = [0u8; 96];
        let noon = format_detail(&mut noon_buffer, b"W", 1699963200 * 1000, 0, 0);
        assert!(contains(noon, b"12:00 PM"));
    }

    #[test]
    fn an_offset_east_of_utc_moves_the_clock_forward() {
        let mut utc_buffer = [0u8; 96];
        let utc = format_detail(&mut utc_buffer, b"W", 1700000000 * 1000, 0, 0);
        assert!(contains(utc, b"11/14/23 10:13 PM"));

        let mut plus_two = [0u8; 96];
        let east = format_detail(&mut plus_two, b"W", 1700000000 * 1000, 2 * 60 * 60, 0);
        assert!(contains(east, b"11/15/23 12:13 AM"));

        let mut minus_eight = [0u8; 96];
        let west = format_detail(&mut minus_eight, b"W", 1700000000 * 1000, -8 * 60 * 60, 0);
        assert!(contains(west, b"11/14/23 2:13 PM"));
    }
}
