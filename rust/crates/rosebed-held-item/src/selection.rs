//! Port of `src/render/selection.zig`.

use rosebed_core::world::block_pos::BlockPos;
use rosebed_render_core::mesh_builder::MeshBuilder;

use crate::shims::block::Block;
use crate::shims::chunk_mesher::{self, Options};
use crate::shims::colorizer::Colorizer;
use crate::shims::world::{ChunkView, World};

pub const EXPAND: f32 = 0.002;
pub const OUTLINE_COLOR: [u8; 4] = [0, 0, 0, 102];

pub fn append_outline(mesh: &mut MeshBuilder, id: Block, meta: u8, pos: BlockPos) {
    let bounds = id.selection_bounds(meta);
    let origin = mesh.local(f64::from(pos.x), f64::from(pos.y), f64::from(pos.z));

    let mut min = [0.0f32; 3];
    let mut max = [0.0f32; 3];
    for axis in 0..3 {
        min[axis] = origin[axis] + bounds.min[axis] - EXPAND;
        max[axis] = origin[axis] + bounds.max[axis] + EXPAND;
    }

    for edge_y in [min[1], max[1]] {
        mesh.line(
            [min[0], edge_y, min[2]],
            [max[0], edge_y, min[2]],
            OUTLINE_COLOR,
        );
        mesh.line(
            [max[0], edge_y, min[2]],
            [max[0], edge_y, max[2]],
            OUTLINE_COLOR,
        );
        mesh.line(
            [max[0], edge_y, max[2]],
            [min[0], edge_y, max[2]],
            OUTLINE_COLOR,
        );
        mesh.line(
            [min[0], edge_y, max[2]],
            [min[0], edge_y, min[2]],
            OUTLINE_COLOR,
        );
    }

    for edge_x in [min[0], max[0]] {
        for edge_z in [min[2], max[2]] {
            mesh.line(
                [edge_x, min[1], edge_z],
                [edge_x, max[1], edge_z],
                OUTLINE_COLOR,
            );
        }
    }
}

pub const FIRST_CRACK_TILE: u8 = 240;
pub const CRACK_STAGES: u8 = 10;

pub fn crack_tile(progress: f32) -> u8 {
    let stage: u8 = (progress.clamp(0.0, 1.0) * f32::from(CRACK_STAGES)) as u8;
    FIRST_CRACK_TILE + stage.min(CRACK_STAGES - 1)
}

pub const CRACK_COLOR: [u8; 4] = [255, 255, 255, 255];

pub fn append_crack(
    mesh: &mut MeshBuilder,
    world_map: &World,
    colorizer: Colorizer,
    id: Block,
    meta: u8,
    pos: BlockPos,
    progress: f32,
) {
    let first_vertex = mesh.vertices.len();
    let origin = mesh.local(f64::from(pos.x), f64::from(pos.y), f64::from(pos.z));
    let view = ChunkView::at(world_map, pos.x, pos.z);

    chunk_mesher::build_block_at(
        mesh,
        &view,
        id,
        meta,
        pos,
        origin,
        colorizer,
        chunk_mesher::climate_at(&view, pos.x, pos.z),
        Options {
            override_tile: Some(crack_tile(progress)),
            ..Options::default()
        },
    );

    mesh.paint_colors(first_vertex, CRACK_COLOR);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::atlas;
    use crate::shims::block::{Side, piston_facing_value};

    fn crack_mesh(mesh: &mut MeshBuilder, id: Block, meta: u8) {
        let mut world_map = World::init();
        world_map.create_chunk(0, 0);

        append_crack(
            mesh,
            &world_map,
            Colorizer::UNTINTED,
            id,
            meta,
            BlockPos::new(0, 0, 0),
            0.5,
        );
        world_map.deinit();
    }

    #[test]
    fn a_sign_takes_no_crack_overlay_having_no_block_model_to_lay_one_over() {
        let mut mesh = MeshBuilder::default();

        crack_mesh(&mut mesh, Block::SignPost, 8);
        crack_mesh(&mut mesh, Block::WallSign, 2);
        assert_eq!(0, mesh.vertices.len());

        crack_mesh(&mut mesh, Block::Planks, 0);
        assert!(mesh.vertices.len() > 0);
    }

    #[test]
    fn the_crack_is_cropped_to_a_slabs_bounds_rather_than_squashed_onto_them() {
        let mut mesh = MeshBuilder::default();

        crack_mesh(&mut mesh, Block::Slab, 0);

        let uv = atlas::tile_uv(crack_tile(0.5));
        let north = &mesh.vertices[2 * 4..][0..4];
        let mut v_low: f32 = f32::MAX;
        let mut v_high: f32 = -f32::MAX;
        for vertex in north {
            v_low = v_low.min(vertex.v);
            v_high = v_high.max(vertex.v);
        }

        assert!(((uv.v0 + uv.v1) / 2.0 - v_low).abs() < 1.0e-6);
        assert!((uv.v1 - v_high).abs() < 1.0e-6);
    }

    #[test]
    #[ignore = "needs the full chunk_mesher piston-head builder; the local shim only ports the plain-box path"]
    fn cracking_a_piston_head_marks_its_shaft_as_well_as_its_plate() {
        let mut mesh = MeshBuilder::default();

        crack_mesh(&mut mesh, Block::PistonHead, piston_facing_value(Side::Up));

        let mut lowest_y: f32 = f32::MAX;
        for vertex in &mesh.vertices {
            lowest_y = lowest_y.min(vertex.y);
        }
        assert!((12.0 / 16.0 - 1.0 - lowest_y).abs() < 1.0e-6);
    }

    #[test]
    #[ignore = "needs the full chunk_mesher lever builder; the local shim only ports the plain-box path"]
    fn a_lever_cracks_over_its_own_stick_not_over_the_box_it_is_picked_by() {
        let mut mesh = MeshBuilder::default();

        crack_mesh(&mut mesh, Block::Lever, 5);

        let bounds = Block::Lever.selection_bounds(5);
        let mut leans_out = false;
        for vertex in &mesh.vertices {
            if vertex.z > bounds.max[2] + 1.0e-4 {
                leans_out = true;
            }
        }
        assert!(leans_out);

        let uv = atlas::tile_uv(crack_tile(0.5));
        for vertex in &mesh.vertices {
            assert!(vertex.u >= uv.u0 - 1.0e-4 && vertex.u <= uv.u1 + 1.0e-4);
            assert!(vertex.v >= uv.v0 - 1.0e-4 && vertex.v <= uv.v1 + 1.0e-4);
        }
    }

    #[test]
    fn a_sign_still_takes_a_selection_outline_cut_to_its_own_thin_bounds() {
        let mut mesh = MeshBuilder::default();

        append_outline(&mut mesh, Block::WallSign, 2, BlockPos::new(0, 0, 0));
        assert_eq!(12 * 2, mesh.vertices.len());

        let mut lowest_z: f32 = f32::MAX;
        for v in &mesh.vertices {
            lowest_z = lowest_z.min(v.z);
        }
        assert!((1.0 - 2.0 / 16.0 - EXPAND - lowest_z).abs() < 1.0e-6);
    }

    #[test]
    fn an_outline_is_twelve_edges_expanded_past_the_blocks_own_bounds() {
        let mut mesh = MeshBuilder::default();

        append_outline(&mut mesh, Block::Stone, 0, BlockPos::new(3, 4, 5));

        assert_eq!(12 * 2, mesh.vertices.len());
        assert_eq!(12 * 2, mesh.indices.len());

        let mut lowest: f32 = f32::MAX;
        let mut highest: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest = lowest.min(v.y);
            highest = highest.max(v.y);
        }
        assert!((4.0 - EXPAND - lowest).abs() < 1.0e-6);
        assert!((5.0 + EXPAND - highest).abs() < 1.0e-6);
    }

    #[test]
    fn a_snow_layers_outline_is_only_as_tall_as_the_layer() {
        let mut mesh = MeshBuilder::default();

        append_outline(&mut mesh, Block::SnowLayer, 0, BlockPos::new(0, 0, 0));

        let mut highest: f32 = -f32::MAX;
        for v in &mesh.vertices {
            highest = highest.max(v.y);
        }
        assert!((0.125 + EXPAND - highest).abs() < 1.0e-6);
    }

    #[test]
    fn a_cactus_outline_hugs_the_inset_sides_but_stands_a_full_block_tall() {
        let mut mesh = MeshBuilder::default();

        append_outline(&mut mesh, Block::Cactus, 0, BlockPos::new(0, 0, 0));

        let mut lowest_x: f32 = f32::MAX;
        let mut highest_y: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest_x = lowest_x.min(v.x);
            highest_y = highest_y.max(v.y);
        }
        assert!((1.0 / 16.0 - EXPAND - lowest_x).abs() < 1.0e-6);
        assert!((1.0 + EXPAND - highest_y).abs() < 1.0e-6);
    }

    #[test]
    fn a_flowers_outline_is_the_narrow_plant_box_not_a_full_cube() {
        let mut mesh = MeshBuilder::default();

        append_outline(&mut mesh, Block::Rose, 0, BlockPos::new(0, 0, 0));

        let mut lowest_x: f32 = f32::MAX;
        let mut highest_y: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest_x = lowest_x.min(v.x);
            highest_y = highest_y.max(v.y);
        }
        assert!((0.3 - EXPAND - lowest_x).abs() < 1.0e-6);
        assert!((0.6 + EXPAND - highest_y).abs() < 1.0e-6);
    }
}
