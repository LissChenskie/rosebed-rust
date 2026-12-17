//! Port of `src/render/entity_render.zig`.
//!
//! Everything here mirrors the Zig original function for function. The
//! modules this file imports from the rest of the engine are stood in for by
//! `shims` (see that module for what is a real port and what is a stub).

#![allow(non_upper_case_globals)]

use rosebed_core::math::util;
use rosebed_core::math::{Mat4, Vec3};
use rosebed_render_core::item_lighting::{self, Lit};
use rosebed_render_core::mesh_builder::MeshBuilder;
#[allow(unused_imports)]
use rosebed_render_core::mesh_testing;

// The render-facing snapshots this module is typed against. Kept crate-private:
// `crate::api` re-exports the curated public surface, so the shim tree itself
// never becomes the crate's API.
#[path = "shims/mod.rs"]
pub(crate) mod shims;

use rosebed_atlas::atlas;
use shims::chunk_mesher;
#[allow(unused_imports)]
use rosebed_render_gl::colorizer::{self, Colorizer};
use shims::game;
use shims::held_item;
use rosebed_mob_model::mob_model;
use shims::world;

const WHITE: [u8; 4] = [255, 255, 255, 255];

fn brightness_of(world_map: &world::World, base: game::Entity) -> f32 {
    let sample = base.light_sample_position();
    world::light::brightness_at(
        world_map,
        world::BlockPos::new(sample[0], sample[1], sample[2]),
        0,
    )
}

pub const stack_copy_seed: i64 = 187;
pub const block_scale: f32 = 0.25;
pub const flat_scale: f32 = 0.5;

pub fn copies_for(count: u8) -> u8 {
    if count > 20 {
        return 4;
    }
    if count > 5 {
        return 3;
    }
    if count > 1 {
        return 2;
    }
    1
}

pub fn bob_height(age: u32, hover: f32, partial_ticks: f32) -> f32 {
    util::sin((age as f32 + partial_ticks) / 10.0 + hover) * 0.1 + 0.1
}

pub fn spin_radians(age: u32, hover: f32, partial_ticks: f32) -> f32 {
    (age as f32 + partial_ticks) / 20.0 + hover
}

fn place_since(mesh: &mut MeshBuilder, first_vertex: usize, yaw: f32, origin: [f32; 3]) {
    let cos = yaw.cos();
    let sin = yaw.sin();
    for vertex in &mut mesh.vertices[first_vertex..] {
        let x = vertex.x * cos + vertex.z * sin;
        let z = -vertex.x * sin + vertex.z * cos;
        vertex.x = x + origin[0];
        vertex.y += origin[1];
        vertex.z = z + origin[2];
    }
}

fn item_origin(mesh: &MeshBuilder, item: game::ItemEntity, partial_ticks: f32) -> [f32; 3] {
    let pos = item.base.render_position(partial_ticks);
    let mut origin = mesh.local(pos.x, pos.y + game::ItemEntity::height / 2.0, pos.z);
    origin[1] += bob_height(item.age, item.hover, partial_ticks);
    origin
}

fn append_copies<F>(
    mesh: &mut MeshBuilder,
    item: game::ItemEntity,
    yaw: f32,
    spread: f32,
    partial_ticks: f32,
    mut build: F,
) where
    F: FnMut(&mut MeshBuilder),
{
    let origin = item_origin(mesh, item, partial_ticks);
    let mut rand = world::JavaRandom::new(stack_copy_seed);

    for copy in 0..copies_for(item.stack.count) {
        let copy_start = mesh.vertices.len();
        build(mesh);
        let mut offset = origin;
        if copy > 0 {
            offset[0] += (rand.next_float() * 2.0 - 1.0) * spread;
            offset[1] += (rand.next_float() * 2.0 - 1.0) * spread;
            offset[2] += (rand.next_float() * 2.0 - 1.0) * spread;
        }
        place_since(mesh, copy_start, yaw, offset);
    }
}

fn spun_orient(yaw: f32) -> [[f32; 3]; 3] {
    let cos = yaw.cos();
    let sin = yaw.sin();
    [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]]
}

pub fn append_item(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    item: game::ItemEntity,
    partial_ticks: f32,
) {
    let id = match item.stack.id {
        game::ItemId::Block(block) => block,
        game::ItemId::Item(_) => return,
    };

    let brightness = brightness_of(world_map, item.base);

    if let Some(tile) = id.flat_item_tile(item.stack.block_meta()) {
        let color = item_lighting::face_color(
            Lit {
                material: item_lighting::material(brightness, [1.0, 1.0, 1.0]),
                ..Default::default()
            },
            FLAT_ITEM_NORMAL,
        );
        append_copies(mesh, item, 0.0, 0.2, partial_ticks, |target| {
            append_cross_sprite(target, tile, flat_scale, color);
        });
        return;
    }

    let spin = spin_radians(item.age, item.hover, partial_ticks);
    let boxes = id.item_render_boxes();
    let mut faces = id.face_textures();
    if id == world::Block::log {
        let side_tile = world::block::log_side_tile(item.stack.block_meta());
        faces.set(world::block::Side::North, side_tile);
        faces.set(world::block::Side::South, side_tile);
        faces.set(world::block::Side::West, side_tile);
        faces.set(world::block::Side::East, side_tile);
    } else if id == world::Block::wool {
        faces = world::block::FaceTextures::init_fill(world::block::wool_tile(item.stack.block_meta()));
    } else if id == world::Block::slab || id == world::Block::slab_double {
        faces = world::block::slab_textures(item.stack.block_meta());
    }
    let inset = id.side_inset() * block_scale;
    let lit = Lit {
        orient: spun_orient(spin),
        material: item_lighting::material(brightness, [1.0, 1.0, 1.0]),
    };
    append_copies(mesh, item, spin, 0.2, partial_ticks, |target| {
        for bounds in boxes {
            chunk_mesher::build_box_cube(
                target,
                [0.0, 0.0, 0.0],
                block_scale,
                *bounds,
                faces,
                inset,
                lit,
            );
        }
    });
}

const FLAT_ITEM_NORMAL: [f32; 3] = [0.0, 1.0, 0.0];

fn append_cross_sprite(mesh: &mut MeshBuilder, tile: u8, scale: f32, color: [u8; 4]) {
    let uv = atlas::tile_uv(tile);
    let uvs = [
        [uv.u0, uv.v1],
        [uv.u1, uv.v1],
        [uv.u1, uv.v0],
        [uv.u0, uv.v0],
    ];
    let half = scale / 2.0;
    mesh.quad(
        [
            [-half, -half, -half],
            [half, -half, half],
            [half, half, half],
            [-half, half, -half],
        ],
        uvs,
        color,
    );
    mesh.quad(
        [
            [half, -half, -half],
            [-half, -half, half],
            [-half, half, half],
            [half, half, -half],
        ],
        uvs,
        color,
    );
}

pub fn append_item_icon(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    item: game::ItemEntity,
    view_yaw: f32,
    partial_ticks: f32,
) {
    let tile = match item.stack.id {
        game::ItemId::Item(i) => match i.icon_tile(item.stack.meta) {
            Some(tile) => tile,
            None => return,
        },
        game::ItemId::Block(_) => return,
    };

    let color = item_lighting::face_color(
        Lit {
            material: item_lighting::material(brightness_of(world_map, item.base), [1.0, 1.0, 1.0]),
            ..Default::default()
        },
        FLAT_ITEM_NORMAL,
    );

    let degrees = std::f32::consts::PI / 180.0;
    append_copies(
        mesh,
        item,
        (180.0 - view_yaw) * degrees,
        0.3,
        partial_ticks,
        |target| {
            let uv = atlas::tile_uv(tile);
            let uvs = [
                [uv.u0, uv.v1],
                [uv.u1, uv.v1],
                [uv.u1, uv.v0],
                [uv.u0, uv.v0],
            ];
            let left = -flat_scale / 2.0;
            let right = flat_scale / 2.0;
            let bottom = -flat_scale / 4.0;
            let top = bottom + flat_scale;
            target.quad(
                [
                    [left, bottom, 0.0],
                    [right, bottom, 0.0],
                    [right, top, 0.0],
                    [left, top, 0.0],
                ],
                uvs,
                color,
            );
        },
    );
}

pub const item_shadow_size: f32 = 0.15;
pub const item_shadow_opacity: f32 = 12.0 / 16.0;
pub const shadow_opacity: f32 = 1.0;

pub fn mob_shadow_size(type_id: game::mob::Id) -> f32 {
    match type_id {
        game::mob::spider => 1.0,
        game::mob::pig | game::mob::sheep | game::mob::cow | game::mob::squid => 0.7,
        game::mob::chicken => 0.3,
        game::mob::slime => 0.25,
        _ => 0.5,
    }
}

pub fn append_entity_shadow(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    base: game::Entity,
    size: f32,
    opacity: f32,
    viewer: Vec3,
    partial_ticks: f32,
) {
    if size <= 0.0 {
        return;
    }

    let fade: f32 =
        ((1.0 - base.position.sub(viewer).length_squared() / 256.0) * opacity as f64) as f32;
    if fade <= 0.0 {
        return;
    }

    let rendered = base.render_position(partial_ticks);
    let center = Vec3::new(rendered.x, rendered.y + base.height / 2.0, rendered.z);
    let max_x = util::floor_double(center.x + size as f64);
    let max_y = util::floor_double(center.y);
    let max_z = util::floor_double(center.z + size as f64);

    let mut x = util::floor_double(center.x - size as f64);
    while x <= max_x {
        let mut y = util::floor_double(center.y - size as f64);
        while y <= max_y {
            let mut z = util::floor_double(center.z - size as f64);
            while z <= max_z {
                let below = world_map.get_block(world::BlockPos::new(x, y - 1, z));
                if below == world::Block::air || !below.render_as_normal_block() {
                    z += 1;
                    continue;
                }
                if world::light::level_at(world_map, world::BlockPos::new(x, y, z)) <= 3 {
                    z += 1;
                    continue;
                }
                append_shadow_on_block(
                    mesh,
                    world_map,
                    center,
                    size,
                    fade,
                    world::BlockPos::new(x, y, z),
                );
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
}

pub fn append_item_shadow(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    item: game::ItemEntity,
    viewer: Vec3,
    partial_ticks: f32,
) {
    append_entity_shadow(
        mesh,
        world_map,
        item.base,
        item_shadow_size,
        item_shadow_opacity,
        viewer,
        partial_ticks,
    );
}

fn append_shadow_on_block(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    center: Vec3,
    size: f32,
    fade: f32,
    pos: world::BlockPos,
) {
    let plane_y: f64 = pos.y as f64;
    let brightness = world::light::brightness_at(world_map, pos, 0);
    let strength = (fade as f64 - (center.y - plane_y) / 2.0) * 0.5 * brightness as f64;
    if strength < 0.0 {
        return;
    }

    let alpha: u8 = (strength.min(1.0) * 255.0) as u8;
    let block_x: f64 = pos.x as f64;
    let block_z: f64 = pos.z as f64;
    let corner = mesh.local(block_x, plane_y + 1.0 / 64.0, block_z);
    let west = corner[0];
    let top = corner[1];
    let north = corner[2];
    let east = west + 1.0;
    let south = north + 1.0;
    let u_west = ((center.x - block_x) as f32) / 2.0 / size + 0.5;
    let u_east = ((center.x - block_x - 1.0) as f32) / 2.0 / size + 0.5;
    let v_north = ((center.z - block_z) as f32) / 2.0 / size + 0.5;
    let v_south = ((center.z - block_z - 1.0) as f32) / 2.0 / size + 0.5;

    mesh.quad(
        [
            [west, top, north],
            [west, top, south],
            [east, top, south],
            [east, top, north],
        ],
        [
            [u_west, v_north],
            [u_west, v_south],
            [u_east, v_south],
            [u_east, v_north],
        ],
        [255, 255, 255, alpha],
    );
}

pub fn append_moving_piston(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    colorizer: Colorizer<'_>,
    pos: world::BlockPos,
    state: world::piston::Moving,
    partial_ticks: f32,
) {
    if state.stored == world::Block::air || state.stored == world::Block::piston_moving {
        return;
    }

    let progress = state.render_progress(partial_ticks);
    if progress >= 1.0 {
        return;
    }

    let along = state.offset(partial_ticks);
    let delta = state.facing.step();
    let shift = [
        along * delta[0] as f32,
        along * delta[1] as f32,
        along * delta[2] as f32,
    ];
    let cell = mesh.local(pos.x as f64, pos.y as f64, pos.z as f64);
    let carried: [f32; 3] = [cell[0] + shift[0], cell[1] + shift[1], cell[2] + shift[2]];
    let options = chunk_mesher::Options {
        all_faces: true,
        ..Default::default()
    };
    let view = world::ChunkView::at(world_map, pos.x, pos.z);

    if state.stored == world::Block::piston_head && progress < 0.5 {
        chunk_mesher::build_piston_head(
            mesh,
            &view,
            state.stored,
            state.stored_metadata,
            pos,
            carried,
            chunk_mesher::piston_shaft_length / 2.0,
            options,
        );
        return;
    }

    if state.source && !state.extending {
        let sticky: u8 = if state.stored == world::Block::piston_sticky {
            world::block::piston_flag
        } else {
            0
        };
        chunk_mesher::build_piston_head(
            mesh,
            &view,
            world::Block::piston_head,
            world::block::piston_facing_value(state.facing) | sticky,
            pos,
            carried,
            if progress < 0.5 {
                chunk_mesher::piston_shaft_length
            } else {
                chunk_mesher::piston_shaft_length / 2.0
            },
            options,
        );

        chunk_mesher::build_block_at(
            mesh,
            &view,
            state.stored,
            state.stored_metadata | world::block::piston_flag,
            pos,
            cell,
            colorizer,
            chunk_mesher::climate_at(&view, pos.x, pos.z),
            options,
        );
        return;
    }

    chunk_mesher::build_block_at(
        mesh,
        &view,
        state.stored,
        state.stored_metadata,
        pos,
        carried,
        colorizer,
        chunk_mesher::climate_at(&view, pos.x, pos.z),
        options,
    );
}

pub fn append_falling_block(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    block: game::FallingBlock,
    partial_ticks: f32,
) {
    let first_vertex = mesh.vertices.len();
    let pos = block.base.render_position(partial_ticks);
    let size: f32 = game::FallingBlock::size as f32;
    let half = size / 2.0;
    let center = mesh.local_at(pos);
    let cx = center[0];
    let cy = center[1];
    let cz = center[2];
    chunk_mesher::build_cube(
        mesh,
        [cx - half, cy, cz - half],
        [cx + half, cy + size, cz + half],
        block.block_id.face_textures(),
        block.block_id.side_inset() * size,
    );

    mesh.scale_colors(first_vertex, brightness_of(world_map, block.base));
}

struct TntBox {
    min: [f32; 3],
    max: [f32; 3],
    half: f32,
}

fn tnt_box(mesh: &MeshBuilder, lit: game::PrimedTnt, partial_ticks: f32) -> TntBox {
    let half = 0.5 * lit.swell_scale(partial_ticks);
    let center = mesh.local_at(lit.center(partial_ticks));
    let cx = center[0];
    let cy = center[1];
    let cz = center[2];
    TntBox {
        min: [cx - half, cy - half, cz - half],
        max: [cx + half, cy + half, cz + half],
        half,
    }
}

pub fn append_primed_tnt(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    lit: game::PrimedTnt,
    partial_ticks: f32,
) {
    let first_vertex = mesh.vertices.len();
    let boxx = tnt_box(mesh, lit, partial_ticks);

    chunk_mesher::build_cube(
        mesh,
        boxx.min,
        boxx.max,
        world::Block::tnt.face_textures(),
        world::Block::tnt.side_inset() * boxx.half * 2.0,
    );

    mesh.scale_colors(first_vertex, brightness_of(world_map, lit.base));
}

pub fn append_primed_tnt_flash(mesh: &mut MeshBuilder, lit: game::PrimedTnt, partial_ticks: f32) {
    let flash = lit.flash_whitening(partial_ticks);
    if flash <= 0.0 {
        return;
    }

    let first_vertex = mesh.vertices.len();
    let boxx = tnt_box(mesh, lit, partial_ticks);

    chunk_mesher::build_cube(
        mesh,
        boxx.min,
        boxx.max,
        world::Block::tnt.face_textures(),
        0.0,
    );

    mesh.paint_colors(first_vertex, [255, 255, 255, (flash * 255.0) as u8]);
}

pub const hurt_tint: f32 = 0.4;

const TO_RADIANS: f32 = std::f32::consts::PI / 180.0;

const UNTINTED: [f32; 3] = [1.0, 1.0, 1.0];

pub const fleece_colors: [[f32; 3]; 16] = [
    [1.0, 1.0, 1.0],
    [0.95, 0.7, 0.2],
    [0.9, 0.5, 0.85],
    [0.6, 0.7, 0.95],
    [0.9, 0.9, 0.2],
    [0.5, 0.8, 0.1],
    [0.95, 0.7, 0.8],
    [0.3, 0.3, 0.3],
    [0.6, 0.6, 0.6],
    [0.3, 0.6, 0.7],
    [0.7, 0.4, 0.9],
    [0.2, 0.4, 0.8],
    [0.5, 0.4, 0.3],
    [0.4, 0.5, 0.2],
    [0.8, 0.3, 0.3],
    [0.1, 0.1, 0.1],
];

pub fn append_pig(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    pig: game::Pig,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        pig.animal,
        partial_ticks,
        mob_model::PIG,
        Trim::default(),
    );
}

pub fn append_pig_saddle(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    pig: game::Pig,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        pig.animal,
        partial_ticks,
        mob_model::PIG_SADDLE,
        Trim::default(),
    );
}

pub fn append_sheep(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    sheep: game::Sheep,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        sheep.animal,
        partial_ticks,
        mob_model::SHEEP,
        Trim::default(),
    );
}

pub fn append_cow(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    cow: game::Cow,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        cow.animal,
        partial_ticks,
        mob_model::COW,
        Trim::default(),
    );
}

pub fn append_chicken(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    chicken: game::Chicken,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        chicken.animal,
        partial_ticks,
        mob_model::CHICKEN,
        Trim {
            wing_flap: chicken.wing_flap(partial_ticks),
            ..Default::default()
        },
    );
}

pub fn append_sheep_fur(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    sheep: game::Sheep,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        sheep.animal,
        partial_ticks,
        mob_model::SHEEP_FUR,
        Trim {
            tint: fleece_colors[sheep.fleece_color as usize],
            ..Default::default()
        },
    );
}

pub const player_scale: f32 = 15.0 / 16.0;
const sleep_corpse_rotation: f32 = std::f32::consts::PI / 2.0;

const ALL_BIPED_PARTS_SHOWN: [bool; mob_model::BIPED_PART_COUNT] =
    [true; mob_model::BIPED_PART_COUNT];

pub fn append_player(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    player: game::Player,
    holding_item: bool,
    partial_ticks: f32,
) {
    append_biped(
        mesh,
        world_map,
        player,
        holding_item,
        partial_ticks,
        mob_model::BIPED,
        &ALL_BIPED_PARTS_SHOWN,
    );
}

pub fn append_player_armor(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    player: game::Player,
    holding_item: bool,
    partial_ticks: f32,
    layer: mob_model::ArmorLayer,
) {
    append_biped(
        mesh,
        world_map,
        player,
        holding_item,
        partial_ticks,
        layer.model,
        &layer.visible,
    );
}

fn biped_parts(
    model: mob_model::Model,
    player: game::Player,
    holding_item: bool,
    partial_ticks: f32,
) -> [mob_model::Part; mob_model::BIPED_PART_COUNT] {
    mob_model::biped_posed(
        model,
        mob_model::BipedPose {
            limb_swing: player.limb_swing_phase(partial_ticks),
            limb_swing_amount: player.limb_swing_amount(partial_ticks),
            head_yaw: player.head_yaw(partial_ticks),
            head_pitch: player.head_pitch(partial_ticks),
            swing_progress: player.swing_progress(partial_ticks),
            holding_item,
            sneaking: player.base.sneaking,
            riding: player.riding != game::Entity::no_id,
        },
    )
}

fn biped_pose(
    mesh: &MeshBuilder,
    world_map: &world::World,
    player: game::Player,
    partial_ticks: f32,
) -> mob_model::Pose {
    let at = mesh.local_at(player.base.render_position(partial_ticks));
    let asleep = player.sleeping && !player.is_dead();
    mob_model::Pose {
        position: [
            at[0] + if asleep { player.bed_offset[0] } else { 0.0 },
            at[1],
            at[2] + if asleep { player.bed_offset[1] } else { 0.0 },
        ],
        yaw: if asleep {
            -player.bed_orientation_degrees(world_map) * TO_RADIANS
        } else {
            player.render_yaw(partial_ticks) * TO_RADIANS
        },
        roll: if asleep { sleep_corpse_rotation } else { 0.0 },
        spin: if asleep { sleep_corpse_rotation } else { 0.0 },
        lift: mob_model::LIVING_LIFT * player_scale,
        scale: [player_scale; 3],
        ..Default::default()
    }
}

pub const head_block_size: f32 = 10.0 / 16.0;
pub const head_block_lift: f32 = 0.25;

fn head_block_orient(head: mob_model::Part, pose: mob_model::Pose) -> [[f32; 3]; 3] {
    let mut orient = [[0.0f32; 3]; 3];
    for axis in 0..3 {
        let mut local = [0.0f32; 3];
        local[axis] = -1.0;
        let placed = mob_model::posed_normal(head, pose, local);
        for row in 0..3 {
            orient[row][axis] = placed[row];
        }
    }
    orient
}

fn head_block_corner(corner: [f32; 3]) -> [f32; 3] {
    let pixels = head_block_size * 16.0;
    [
        -corner[0] * pixels,
        -corner[1] * pixels - head_block_lift * 16.0,
        -corner[2] * pixels,
    ]
}

pub fn append_player_head_block(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    player: game::Player,
    holding_item: bool,
    partial_ticks: f32,
    id: world::Block,
) {
    let first_vertex = mesh.vertices.len();
    let parts = biped_parts(mob_model::BIPED, player, holding_item, partial_ticks);
    let head = parts[mob_model::BIPED.head_index];
    let pose = biped_pose(mesh, world_map, player, partial_ticks);

    held_item::append_block(
        mesh,
        id,
        Lit {
            orient: head_block_orient(head, pose),
            material: item_lighting::material(brightness_of(world_map, player.base), UNTINTED),
        },
    );

    for vertex in &mut mesh.vertices[first_vertex..] {
        let placed = mob_model::posed_point(
            head,
            pose,
            head_block_corner([vertex.x, vertex.y, vertex.z]),
        );
        vertex.x = placed[0];
        vertex.y = placed[1];
        vertex.z = placed[2];
    }
}

fn append_biped(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    player: game::Player,
    holding_item: bool,
    partial_ticks: f32,
    model: mob_model::Model,
    shown: &[bool],
) {
    let parts = biped_parts(model, player, holding_item, partial_ticks);
    let pose = biped_pose(mesh, world_map, player, partial_ticks);
    let material =
        item_lighting::material(brightness_of(world_map, player.base), UNTINTED);

    for (part, visible) in parts.iter().zip(shown.iter()) {
        if !visible {
            continue;
        }
        mob_model::append_part(
            mesh,
            *part,
            model.texture_width,
            model.texture_height,
            pose,
            Lit {
                material,
                ..Default::default()
            },
        );
    }
}

pub fn slime_scale(slime: game::Slime, partial_ticks: f32) -> [f32; 3] {
    let size: f32 = slime.size as f32;
    let squish = slime.render_squish(partial_ticks) / (size * 0.5 + 1.0);
    let pinch = 1.0 / (squish + 1.0);
    [pinch * size, size / pinch, pinch * size]
}

pub fn append_slime(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    slime: game::Slime,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        slime.animal,
        partial_ticks,
        mob_model::SLIME_BODY,
        Trim {
            scale: slime_scale(slime, partial_ticks),
            ..Default::default()
        },
    );
}

pub fn append_slime_shell(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    slime: game::Slime,
    partial_ticks: f32,
) {
    append_animal(
        mesh,
        world_map,
        slime.animal,
        partial_ticks,
        mob_model::SLIME_SHELL,
        Trim {
            scale: slime_scale(slime, partial_ticks),
            ..Default::default()
        },
    );
}

pub const squid_rise: f32 = 0.5;
pub const squid_lift: f32 = -1.2;

pub fn append_squid(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    squid: game::Squid,
    partial_ticks: f32,
) {
    let pos = squid.animal.base.render_position(partial_ticks);
    let parts = mob_model::squid_posed(squid.render_tentacle_angle(partial_ticks));

    let pose = mob_model::Pose {
        position: mesh.local(pos.x, pos.y + squid_rise as f64, pos.z),
        yaw: squid.animal.render_yaw(partial_ticks) * TO_RADIANS,
        pitch: squid.render_tilt(partial_ticks) * TO_RADIANS,
        spin: squid.render_spin(partial_ticks) * TO_RADIANS,
        lift: squid_lift + mob_model::LIVING_LIFT,
        ..Default::default()
    };

    let brightness = brightness_of(world_map, squid.animal.base);
    let mut material = item_lighting::material(brightness, UNTINTED);
    if squid.animal.hurt_time > 0 || squid.animal.death_time > 0 {
        material = hurt_tinted(material, brightness);
    }

    for part in parts {
        mob_model::append_part(
            mesh,
            part,
            mob_model::squid().texture_width,
            mob_model::squid().texture_height,
            pose,
            Lit {
                material,
                ..Default::default()
            },
        );
    }
}

pub fn ghast_scale(ghast: game::Ghast, partial_ticks: f32) -> [f32; 3] {
    let charge = (ghast.render_attack_counter(partial_ticks) / 20.0).max(0.0);
    let eased = 1.0 / (charge * charge * charge * charge * charge * 2.0 + 1.0);
    let tall = (8.0 + eased) / 2.0;
    let wide = (8.0 + 1.0 / eased) / 2.0;
    [wide, tall, wide]
}

pub fn append_ghast(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    ghast: game::Ghast,
    partial_ticks: f32,
) {
    let parts = mob_model::ghast_posed(ghast.render_age(partial_ticks));
    append_animal(
        mesh,
        world_map,
        ghast.animal,
        partial_ticks,
        mob_model::ghast(),
        Trim {
            posed: Some(&parts),
            scale: ghast_scale(ghast, partial_ticks),
            ..Default::default()
        },
    );
}

fn spider_pose_of(
    spider: game::Spider,
    partial_ticks: f32,
) -> [mob_model::Part; 11] {
    mob_model::spider_posed(mob_model::SpiderPose {
        limb_swing: spider.animal.limb_swing_phase(partial_ticks),
        limb_swing_amount: spider.animal.limb_swing_amount(partial_ticks),
        head_yaw: spider.animal.head_yaw(partial_ticks),
        head_pitch: spider.animal.head_pitch(partial_ticks),
    })
}

pub fn append_spider(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    spider: game::Spider,
    partial_ticks: f32,
) {
    let parts = spider_pose_of(spider, partial_ticks);
    append_animal(
        mesh,
        world_map,
        spider.animal,
        partial_ticks,
        mob_model::SPIDER,
        Trim {
            posed: Some(&parts),
            ..Default::default()
        },
    );
}

pub fn append_spider_eyes(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    spider: game::Spider,
    partial_ticks: f32,
) {
    let parts = spider_pose_of(spider, partial_ticks);
    append_animal(
        mesh,
        world_map,
        spider.animal,
        partial_ticks,
        mob_model::SPIDER,
        Trim {
            posed: Some(&parts),
            glow_alpha: Some(spider.eye_glow(world_map)),
            ..Default::default()
        },
    );
}

pub fn append_creeper(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    creeper: game::Creeper,
    partial_ticks: f32,
) {
    let first_vertex = mesh.vertices.len();

    append_animal(
        mesh,
        world_map,
        creeper.animal,
        partial_ticks,
        mob_model::CREEPER,
        Trim {
            scale: creeper.swell_scale(partial_ticks),
            ..Default::default()
        },
    );

    whiten(mesh, first_vertex, creeper.flash_whitening(partial_ticks));
}

fn whiten(mesh: &mut MeshBuilder, first_vertex: usize, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    for vertex in &mut mesh.vertices[first_vertex..] {
        for channel in 0..3 {
            let base: f32 = vertex.color[channel] as f32;
            vertex.color[channel] = (base + (255.0 - base) * amount) as u8;
        }
    }
}

fn zombie_shaped_parts(
    animal: game::Animal,
    model: mob_model::Model,
    age: f32,
    partial_ticks: f32,
) -> [mob_model::Part; mob_model::BIPED_PART_COUNT] {
    let mut pose = mob_model::BipedPose::new(
        animal.limb_swing_phase(partial_ticks),
        animal.limb_swing_amount(partial_ticks),
        animal.head_yaw(partial_ticks),
        animal.head_pitch(partial_ticks),
    );
    pose.riding = animal.riding != game::Entity::no_id;
    mob_model::zombie_posed(model, pose, age)
}

fn append_zombie_shaped(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    animal: game::Animal,
    model: mob_model::Model,
    age: f32,
    partial_ticks: f32,
) {
    let parts = zombie_shaped_parts(animal, model, age, partial_ticks);

    append_animal(
        mesh,
        world_map,
        animal,
        partial_ticks,
        model,
        Trim {
            posed: Some(&parts),
            ..Default::default()
        },
    );
}

pub const bow_tile: u8 = 1 * 16 + 5;

fn biped_held_sprite_matrix() -> Mat4 {
    Mat4::translation(-1.0 / 16.0, 7.0 / 16.0, 1.0 / 16.0)
        .mul(Mat4::translation(0.25, 3.0 / 16.0, -3.0 / 16.0))
        .mul(Mat4::scale(6.0 / 16.0, 6.0 / 16.0, 6.0 / 16.0))
        .mul(Mat4::rotation_z(60.0 * TO_RADIANS))
        .mul(Mat4::rotation_x(-90.0 * TO_RADIANS))
        .mul(Mat4::rotation_z(20.0 * TO_RADIANS))
        .mul(held_item::sprite_matrix())
}

fn placed_by(transform: Mat4, point: [f32; 3]) -> [f32; 3] {
    let cells: [f32; 16] = transform.m;
    let homogeneous: [f32; 4] = [point[0], point[1], point[2], 1.0];
    let mut out: [f32; 3] = [0.0, 0.0, 0.0];
    for col in 0..4 {
        for row in 0..3 {
            out[row] += cells[col * 4 + row] * homogeneous[col];
        }
    }
    out
}

fn held_sprite_orient(
    arm: mob_model::Part,
    pose: mob_model::Pose,
    held: Mat4,
) -> [[f32; 3]; 3] {
    let held_orient = item_lighting::orient_of(held);
    let mut orient = [[0.0f32; 3]; 3];
    for axis in 0..3 {
        let mut local = [0.0f32; 3];
        local[axis] = 1.0;
        let turned = item_lighting::normalized(item_lighting::turned(held_orient, local));
        let placed = mob_model::posed_normal(arm, pose, turned);
        for row in 0..3 {
            orient[row][axis] = placed[row];
        }
    }
    orient
}

pub fn append_skeleton_bow(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    skeleton: game::Skeleton,
    partial_ticks: f32,
) {
    let animal = skeleton.animal;
    let parts = zombie_shaped_parts(
        animal,
        mob_model::SKELETON,
        skeleton.render_age(partial_ticks),
        partial_ticks,
    );
    let arm = parts[mob_model::RIGHT_ARM_INDEX];
    let pose = animal_pose(mesh, animal, partial_ticks, [1.0, 1.0, 1.0]);
    let held = biped_held_sprite_matrix();

    let first_vertex = mesh.vertices.len();
    held_item::append_sprite(
        mesh,
        bow_tile,
        Lit {
            orient: held_sprite_orient(arm, pose, held),
            material: item_lighting::material(brightness_of(world_map, animal.base), UNTINTED),
        },
    );

    for vertex in &mut mesh.vertices[first_vertex..] {
        let offset = placed_by(held, [vertex.x, vertex.y, vertex.z]);
        let placed = mob_model::posed_point(
            arm,
            pose,
            [offset[0] * 16.0, offset[1] * 16.0, offset[2] * 16.0],
        );
        vertex.x = placed[0];
        vertex.y = placed[1];
        vertex.z = placed[2];
    }
}

pub fn append_skeleton(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    skeleton: game::Skeleton,
    partial_ticks: f32,
) {
    append_zombie_shaped(
        mesh,
        world_map,
        skeleton.animal,
        mob_model::SKELETON,
        skeleton.render_age(partial_ticks),
        partial_ticks,
    );
}

pub fn append_zombie(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    zombie: game::Zombie,
    partial_ticks: f32,
) {
    append_zombie_shaped(
        mesh,
        world_map,
        zombie.animal,
        mob_model::BIPED,
        zombie.render_age(partial_ticks),
        partial_ticks,
    );
}

pub fn append_giant(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    giant: game::Giant,
    partial_ticks: f32,
) {
    let parts = zombie_shaped_parts(
        giant.animal,
        mob_model::BIPED,
        giant.render_age(partial_ticks),
        partial_ticks,
    );

    append_animal(
        mesh,
        world_map,
        giant.animal,
        partial_ticks,
        mob_model::BIPED,
        Trim {
            posed: Some(&parts),
            scale: [game::Giant::scale as f32; 3],
            ..Default::default()
        },
    );
}

pub fn append_pig_zombie(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    pig_zombie: game::PigZombie,
    partial_ticks: f32,
) {
    append_zombie_shaped(
        mesh,
        world_map,
        pig_zombie.animal,
        mob_model::BIPED,
        pig_zombie.render_age(partial_ticks),
        partial_ticks,
    );
}

pub fn append_wolf(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    wolf: game::Wolf,
    partial_ticks: f32,
) {
    let parts = mob_model::wolf_posed(mob_model::WolfPose {
        limb_swing: wolf.animal.limb_swing_phase(partial_ticks),
        limb_swing_amount: wolf.animal.limb_swing_amount(partial_ticks),
        head_yaw: wolf.animal.head_yaw(partial_ticks),
        head_pitch: wolf.animal.head_pitch(partial_ticks),
        tail_rotation: wolf.tail_rotation(),
        interested_angle: wolf.interested_angle(partial_ticks),
        sitting: wolf.sitting,
        angry: wolf.angry,
        head_shake: wolf.shake_angle(partial_ticks, 0.0),
        mane_shake: wolf.shake_angle(partial_ticks, -0.08),
        body_shake: wolf.shake_angle(partial_ticks, -0.16),
        tail_shake: wolf.shake_angle(partial_ticks, -0.2),
    });

    append_animal(
        mesh,
        world_map,
        wolf.animal,
        partial_ticks,
        mob_model::WOLF,
        Trim {
            posed: Some(&parts),
            shade: if wolf.shaking {
                wolf.shading_while_shaking(partial_ticks)
            } else {
                1.0
            },
            ..Default::default()
        },
    );
}

#[derive(Clone, Copy, Debug)]
struct Trim<'a> {
    tint: [f32; 3],
    glow_alpha: Option<f32>,
    wing_flap: f32,
    scale: [f32; 3],
    shade: f32,
    posed: Option<&'a [mob_model::Part]>,
}

impl Default for Trim<'_> {
    fn default() -> Self {
        Trim {
            tint: UNTINTED,
            glow_alpha: None,
            wing_flap: 0.0,
            scale: [1.0, 1.0, 1.0],
            shade: 1.0,
            posed: None,
        }
    }
}

fn animal_pose(
    mesh: &MeshBuilder,
    animal: game::Animal,
    partial_ticks: f32,
    scale: [f32; 3],
) -> mob_model::Pose {
    mob_model::Pose {
        position: mesh.local_at(animal.base.render_position(partial_ticks)),
        yaw: animal.render_yaw(partial_ticks) * TO_RADIANS,
        roll: animal.death_tilt(partial_ticks) * TO_RADIANS,
        lift: mob_model::LIVING_LIFT * scale[1],
        scale,
        ..Default::default()
    }
}

fn append_animal(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    animal: game::Animal,
    partial_ticks: f32,
    model: mob_model::Model,
    trim: Trim<'_>,
) {
    let pose = animal_pose(mesh, animal, partial_ticks, trim.scale);

    let stride = (animal.limb_swing_phase(partial_ticks) * 0.6662).cos()
        * 1.4
        * animal.limb_swing_amount(partial_ticks);
    let brightness = brightness_of(world_map, animal.base);

    let mut material = item_lighting::material(brightness * trim.shade, trim.tint);
    if let Some(alpha) = trim.glow_alpha {
        material = [255, 255, 255, (alpha.clamp(0.0, 1.0) * 255.0) as u8];
    } else if animal.hurt_time > 0 || animal.death_time > 0 {
        material = hurt_tinted(material, brightness);
    }

    let parts: &[mob_model::Part] = trim.posed.unwrap_or(model.parts);
    for part in parts {
        let mut p = *part;
        match part.role {
            mob_model::Role::Head => {
                p.rotate_y = animal.head_yaw(partial_ticks) * TO_RADIANS;
                p.rotate_x = animal.head_pitch(partial_ticks) * TO_RADIANS;
            }
            mob_model::Role::LegAhead => p.rotate_x = stride,
            mob_model::Role::LegBehind => p.rotate_x = -stride,
            mob_model::Role::WingRight => p.rotate_z = trim.wing_flap,
            mob_model::Role::WingLeft => p.rotate_z = -trim.wing_flap,
            mob_model::Role::Still => {}
        }
        mob_model::append_part(
            mesh,
            p,
            model.texture_width,
            model.texture_height,
            pose,
            Lit {
                material,
                ..Default::default()
            },
        );
    }
}

fn hurt_tinted(color: [u8; 4], brightness: f32) -> [u8; 4] {
    let kept = 1.0 - hurt_tint;
    let red = brightness * 255.0 * hurt_tint;
    [
        (255.0f32.min(color[0] as f32 * kept + red)) as u8,
        (color[1] as f32 * kept) as u8,
        (color[2] as f32 * kept) as u8,
        color[3],
    ]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraBasis {
    pub right_x: f32,
    pub up_y: f32,
    pub right_z: f32,
    pub tilt_x: f32,
    pub tilt_z: f32,
}

impl CameraBasis {
    pub fn from_look(yaw_degrees: f32, pitch_degrees: f32) -> CameraBasis {
        let degrees = std::f32::consts::PI / 180.0;
        let cos_yaw = util::cos(yaw_degrees * degrees);
        let sin_yaw = util::sin(yaw_degrees * degrees);
        let sin_pitch = util::sin(pitch_degrees * degrees);
        CameraBasis {
            right_x: cos_yaw,
            up_y: util::cos(pitch_degrees * degrees),
            right_z: sin_yaw,
            tilt_x: -sin_yaw * sin_pitch,
            tilt_z: cos_yaw * sin_pitch,
        }
    }
}

pub fn append_particle(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    particle: game::Particle,
    basis: CameraBasis,
    partial_ticks: f32,
) {
    let at = mesh.local_at(particle.base.render_position(partial_ticks));
    let cx = at[0];
    let cy = at[1];
    let cz = at[2];
    let half = particle.half_size(partial_ticks);

    let tile_size: f32 = 1.0 / 16.0;
    let quarter: f32 = 0.999 / 64.0;
    let mut left = (particle.tile % 16) as f32 * tile_size;
    let mut top = (particle.tile / 16) as f32 * tile_size;
    let mut right = left + 0.999 / 16.0;
    let mut bottom = top + 0.999 / 16.0;
    if particle.kind == game::ParticleKind::Digging || particle.kind == game::ParticleKind::Slime {
        left += particle.jitter_u / 4.0 * tile_size;
        top += particle.jitter_v / 4.0 * tile_size;
        right = left + quarter;
        bottom = top + quarter;
    }

    let positions = [
        [
            cx - basis.right_x * half - basis.tilt_x * half,
            cy - basis.up_y * half,
            cz - basis.right_z * half - basis.tilt_z * half,
        ],
        [
            cx - basis.right_x * half + basis.tilt_x * half,
            cy + basis.up_y * half,
            cz - basis.right_z * half + basis.tilt_z * half,
        ],
        [
            cx + basis.right_x * half + basis.tilt_x * half,
            cy + basis.up_y * half,
            cz + basis.right_z * half + basis.tilt_z * half,
        ],
        [
            cx + basis.right_x * half - basis.tilt_x * half,
            cy - basis.up_y * half,
            cz + basis.right_z * half - basis.tilt_z * half,
        ],
    ];
    let uvs = [
        [left, bottom],
        [left, top],
        [right, top],
        [right, bottom],
    ];

    let brightness = particle.brightness(brightness_of(world_map, particle.base), partial_ticks);
    let shade: [u8; 4] = [
        (particle.color[0] * particle.tint[0] as f32 / 255.0 * brightness * 255.0) as u8,
        (particle.color[1] * particle.tint[1] as f32 / 255.0 * brightness * 255.0) as u8,
        (particle.color[2] * particle.tint[2] as f32 / 255.0 * brightness * 255.0) as u8,
        255,
    ];
    mesh.quad(positions, uvs, shade);
}

const arrow_scale: f32 = 0.05625;
const arrow_shaft_u: f32 = 0.5;
const arrow_shaft_v: f32 = 5.0 / 32.0;
const arrow_head_u: f32 = 0.15625;
const arrow_head_v: f32 = 10.0 / 32.0;
const arrow_shake_speed: f32 = 3.0;

struct ArrowPose {
    origin: [f32; 3],
    yaw: f32,
    roll: f32,
}

impl ArrowPose {
    fn place(&self, x: f32, y: f32, z: f32, spin: f32) -> [f32; 3] {
        let sx = (x - 4.0) * arrow_scale;
        let sy = y * arrow_scale;
        let sz = z * arrow_scale;

        let spin_cos = spin.cos();
        let spin_sin = spin.sin();
        let rx = sx;
        let ry = sy * spin_cos - sz * spin_sin;
        let rz = sy * spin_sin + sz * spin_cos;

        let roll_cos = self.roll.cos();
        let roll_sin = self.roll.sin();
        let zx = rx * roll_cos - ry * roll_sin;
        let zy = rx * roll_sin + ry * roll_cos;

        let yaw_cos = self.yaw.cos();
        let yaw_sin = self.yaw.sin();
        [
            self.origin[0] + zx * yaw_cos + rz * yaw_sin,
            self.origin[1] + zy,
            self.origin[2] - zx * yaw_sin + rz * yaw_cos,
        ]
    }
}

pub fn append_arrow(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    arrow: game::Arrow,
    partial_ticks: f32,
) {
    let first_vertex = mesh.vertices.len();
    let position = arrow.base.render_position(partial_ticks);

    let shake = arrow.shake as f32 - partial_ticks;
    let wobble: f32 = if shake > 0.0 {
        -util::sin(shake * arrow_shake_speed) * shake
    } else {
        0.0
    };

    let pose = ArrowPose {
        origin: mesh.local_at(position),
        yaw: (arrow.render_yaw(partial_ticks) - 90.0) * TO_RADIANS,
        roll: (arrow.render_pitch(partial_ticks) + wobble) * TO_RADIANS,
    };

    let quarter_turn = std::f32::consts::PI / 2.0;
    let tilt: f32 = quarter_turn / 2.0;

    mesh.quad(
        [
            pose.place(-7.0, -2.0, -2.0, tilt),
            pose.place(-7.0, -2.0, 2.0, tilt),
            pose.place(-7.0, 2.0, 2.0, tilt),
            pose.place(-7.0, 2.0, -2.0, tilt),
        ],
        [
            [0.0, arrow_shaft_v],
            [arrow_head_u, arrow_shaft_v],
            [arrow_head_u, arrow_head_v],
            [0.0, arrow_head_v],
        ],
        WHITE,
    );

    mesh.quad(
        [
            pose.place(-7.0, 2.0, -2.0, tilt),
            pose.place(-7.0, 2.0, 2.0, tilt),
            pose.place(-7.0, -2.0, 2.0, tilt),
            pose.place(-7.0, -2.0, -2.0, tilt),
        ],
        [
            [0.0, arrow_shaft_v],
            [arrow_head_u, arrow_shaft_v],
            [arrow_head_u, arrow_head_v],
            [0.0, arrow_head_v],
        ],
        WHITE,
    );

    for blade in 0..4 {
        let spin = tilt + quarter_turn * (blade as f32 + 1.0);
        mesh.quad(
            [
                pose.place(-8.0, -2.0, 0.0, spin),
                pose.place(8.0, -2.0, 0.0, spin),
                pose.place(8.0, 2.0, 0.0, spin),
                pose.place(-8.0, 2.0, 0.0, spin),
            ],
            [
                [0.0, 0.0],
                [arrow_shaft_u, 0.0],
                [arrow_shaft_u, arrow_shaft_v],
                [0.0, arrow_shaft_v],
            ],
            WHITE,
        );
    }

    mesh.scale_colors(first_vertex, brightness_of(world_map, arrow.base));
}

pub fn append_painting(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    painting: game::Painting,
) {
    let size = painting.art.info();
    let wide: f32 = size.size_x as f32;
    let tall: f32 = size.size_y as f32;
    let left = -wide / 2.0;
    let bottom = -tall / 2.0;
    let back: f32 = -0.5;
    let front: f32 = 0.5;

    let yaw = painting.yaw() * TO_RADIANS;
    let sin = yaw.sin();
    let cos = yaw.cos();
    let anchor = mesh.local_at(painting.position);
    let origin_x = anchor[0];
    let origin_y = anchor[1];
    let origin_z = anchor[2];

    let put = |x: f32, y: f32, z: f32| -> [f32; 3] {
        let sx = x / 16.0;
        let sy = y / 16.0;
        let sz = z / 16.0;
        [
            origin_x + sx * cos + sz * sin,
            origin_y + sy,
            origin_z - sx * sin + sz * cos,
        ]
    };

    for column in 0..size.size_x / 16 {
        for row in 0..size.size_y / 16 {
            let step: f32 = column as f32;
            let lift: f32 = row as f32;
            let right = left + (step + 1.0) * 16.0;
            let near = left + step * 16.0;
            let top = bottom + (lift + 1.0) * 16.0;
            let low = bottom + lift * 16.0;

            let shade = painting_tile_brightness(
                world_map,
                painting,
                (right + near) / 2.0,
                (top + low) / 2.0,
            );
            let tile_first = mesh.vertices.len();
            let colour: [u8; 4] = [255, 255, 255, 255];

            let atlas_span = |value: u16| value as f32 / PAINTING_ATLAS;
            let u_near = atlas_span(size.offset_x + size.size_x as u16)
                - step * 16.0 / PAINTING_ATLAS;
            let u_far = atlas_span(size.offset_x + size.size_x as u16)
                - (step + 1.0) * 16.0 / PAINTING_ATLAS;
            let v_near =
                atlas_span(size.offset_y + size.size_y as u16) - lift * 16.0 / PAINTING_ATLAS;
            let v_far = atlas_span(size.offset_y + size.size_y as u16)
                - (lift + 1.0) * 16.0 / PAINTING_ATLAS;

            mesh.quad(
                [
                    put(right, low, back),
                    put(near, low, back),
                    put(near, top, back),
                    put(right, top, back),
                ],
                [
                    [u_far, v_near],
                    [u_near, v_near],
                    [u_near, v_far],
                    [u_far, v_far],
                ],
                colour,
            );

            mesh.quad(
                [
                    put(right, top, front),
                    put(near, top, front),
                    put(near, low, front),
                    put(right, low, front),
                ],
                [
                    [PAINTING_BACK_U0, PAINTING_BACK_V0],
                    [PAINTING_BACK_U1, PAINTING_BACK_V0],
                    [PAINTING_BACK_U1, PAINTING_BACK_V1],
                    [PAINTING_BACK_U0, PAINTING_BACK_V1],
                ],
                colour,
            );

            mesh.quad(
                [
                    put(right, top, back),
                    put(near, top, back),
                    put(near, top, front),
                    put(right, top, front),
                ],
                [
                    [PAINTING_BACK_U0, PAINTING_EDGE_V],
                    [PAINTING_BACK_U1, PAINTING_EDGE_V],
                    [PAINTING_BACK_U1, PAINTING_EDGE_V],
                    [PAINTING_BACK_U0, PAINTING_EDGE_V],
                ],
                colour,
            );

            mesh.quad(
                [
                    put(right, low, front),
                    put(near, low, front),
                    put(near, low, back),
                    put(right, low, back),
                ],
                [
                    [PAINTING_BACK_U0, PAINTING_EDGE_V],
                    [PAINTING_BACK_U1, PAINTING_EDGE_V],
                    [PAINTING_BACK_U1, PAINTING_EDGE_V],
                    [PAINTING_BACK_U0, PAINTING_EDGE_V],
                ],
                colour,
            );

            mesh.quad(
                [
                    put(right, top, front),
                    put(right, low, front),
                    put(right, low, back),
                    put(right, top, back),
                ],
                [
                    [PAINTING_EDGE_U, 0.0],
                    [PAINTING_EDGE_U, PAINTING_BACK_V1],
                    [PAINTING_EDGE_U, PAINTING_BACK_V1],
                    [PAINTING_EDGE_U, 0.0],
                ],
                colour,
            );

            mesh.quad(
                [
                    put(near, top, back),
                    put(near, low, back),
                    put(near, low, front),
                    put(near, top, front),
                ],
                [
                    [PAINTING_EDGE_U, 0.0],
                    [PAINTING_EDGE_U, PAINTING_BACK_V1],
                    [PAINTING_EDGE_U, PAINTING_BACK_V1],
                    [PAINTING_EDGE_U, 0.0],
                ],
                colour,
            );

            mesh.scale_colors(tile_first, shade);
        }
    }
}

const PAINTING_ATLAS: f32 = 256.0;
const PAINTING_BACK_U0: f32 = 12.0 / 16.0;
const PAINTING_BACK_U1: f32 = 13.0 / 16.0;
const PAINTING_BACK_V0: f32 = 0.0;
const PAINTING_BACK_V1: f32 = 1.0 / 16.0;
const PAINTING_EDGE_U: f32 = 385.0 / 512.0;
const PAINTING_EDGE_V: f32 = 0.001953125;

fn painting_tile_brightness(
    world_map: &world::World,
    painting: game::Painting,
    across: f32,
    up: f32,
) -> f32 {
    let mut x = util::floor_double(painting.position.x);
    let y = util::floor_double(painting.position.y + up as f64 / 16.0);
    let mut z = util::floor_double(painting.position.z);
    match painting.direction {
        0 => x = util::floor_double(painting.position.x + across as f64 / 16.0),
        1 => z = util::floor_double(painting.position.z - across as f64 / 16.0),
        2 => x = util::floor_double(painting.position.x - across as f64 / 16.0),
        3 => z = util::floor_double(painting.position.z + across as f64 / 16.0),
        _ => {}
    }
    world::light::brightness_at(world_map, world::BlockPos::new(x, y, z), 0)
}

fn append_model(
    mesh: &mut MeshBuilder,
    model: mob_model::Model,
    pose: mob_model::Pose,
    material: [u8; 4],
) {
    for part in model.parts {
        mob_model::append_part(
            mesh,
            *part,
            model.texture_width,
            model.texture_height,
            pose,
            Lit {
                material,
                ..Default::default()
            },
        );
    }
}

pub fn append_boat(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    boat: game::Boat,
    partial_ticks: f32,
) {
    let pos = boat.base.render_position(partial_ticks);
    let yaw = boat.prev_yaw + (boat.yaw - boat.prev_yaw) * partial_ticks;

    let pose = mob_model::Pose {
        position: mesh.local(pos.x, pos.y + game::Boat::y_offset, pos.z),
        yaw: yaw * TO_RADIANS,
        pitch: boat_rock(boat, partial_ticks) * TO_RADIANS,
        ..Default::default()
    };

    let material = item_lighting::material(brightness_of(world_map, boat.base), UNTINTED);
    append_model(mesh, mob_model::BOAT, pose, material);
}

pub fn boat_rock(boat: game::Boat, partial_ticks: f32) -> f32 {
    let since_hit = boat.time_since_hit as f32 - partial_ticks;
    if since_hit <= 0.0 {
        return 0.0;
    }
    let damage = (boat.damage as f32 - partial_ticks).max(0.0);
    since_hit.sin() * since_hit * damage / 10.0 * boat.rock_direction as f32
}

const rail_lookahead: f64 = 0.3;
const rail_pitch_scale: f64 = 73.0;

fn minecart_pose(
    mesh: &MeshBuilder,
    world_map: &world::World,
    cart: game::Minecart,
    partial_ticks: f32,
) -> mob_model::Pose {
    let pos = cart.base.render_position(partial_ticks);
    let centre = Vec3::new(pos.x, pos.y + game::Minecart::y_offset, pos.z);

    let mut seat = centre;
    let mut yaw = cart.prev_yaw + (cart.yaw - cart.prev_yaw) * partial_ticks;
    let mut tilt = cart.prev_pitch + (cart.pitch - cart.prev_pitch) * partial_ticks;

    if let Some(under) = game::Minecart::rail_at(world_map, centre.x, centre.y, centre.z) {
        let ahead = game::Minecart::rail_ahead(world_map, centre.x, centre.y, centre.z, rail_lookahead)
            .unwrap_or(under);
        let behind =
            game::Minecart::rail_ahead(world_map, centre.x, centre.y, centre.z, -rail_lookahead)
                .unwrap_or(under);
        seat = Vec3::new(under.x, (ahead.y + behind.y) / 2.0, under.z);

        let run = behind.sub(ahead);
        if run.length() != 0.0 {
            let along = run.normalize();
            yaw = (along.z.atan2(along.x) * 180.0 / std::f64::consts::PI) as f32;
            tilt = (along.y.atan() * rail_pitch_scale) as f32;
        }
    }

    mob_model::Pose {
        position: mesh.local_at(seat),
        yaw: yaw * TO_RADIANS,
        roll: tilt * TO_RADIANS,
        pitch: minecart_rock(cart, partial_ticks) * TO_RADIANS,
        ..Default::default()
    }
}

pub fn append_minecart(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    cart: game::Minecart,
    partial_ticks: f32,
) {
    let pose = minecart_pose(mesh, world_map, cart, partial_ticks);
    let material = item_lighting::material(brightness_of(world_map, cart.base), UNTINTED);
    append_model(mesh, mob_model::MINECART, pose, material);
}

const cargo_scale: f32 = 12.0 / 16.0;
const cargo_lift: f32 = 5.0 / 16.0;

fn cargo_block(kind: game::MinecartKind) -> Option<world::Block> {
    match kind {
        game::MinecartKind::Empty => None,
        game::MinecartKind::Chest => Some(world::Block::chest),
        game::MinecartKind::Furnace => Some(world::Block::furnace),
    }
}

pub fn append_minecart_cargo(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    cart: game::Minecart,
    partial_ticks: f32,
) {
    let carried = match cargo_block(cart.kind) {
        Some(block) => block,
        None => return,
    };
    let textures = carried.face_textures();

    let first_vertex = mesh.vertices.len();
    let pose = minecart_pose(mesh, world_map, cart, partial_ticks);

    for face in chunk_mesher::faces {
        let uv = atlas::tile_uv(textures.get(face.side));
        let mut positions = [[0.0f32; 3]; 4];
        for i in 0..4 {
            let corner = face.corners[i];
            let spun: [f32; 3] = [corner[2] - 0.5, corner[1] - 0.5, 0.5 - corner[0]];
            positions[i] = mob_model::posed_offset(
                pose,
                [
                    -cargo_scale * spun[0],
                    cargo_scale * (spun[1] + cargo_lift),
                    cargo_scale * spun[2],
                ],
            );
        }
        let v_far = if face.flip_v { uv.v0 } else { uv.v1 };
        let v_near = if face.flip_v { uv.v1 } else { uv.v0 };
        mesh.quad(
            positions,
            [
                [uv.u1, v_far],
                [uv.u1, v_near],
                [uv.u0, v_near],
                [uv.u0, v_far],
            ],
            WHITE,
        );
    }

    mesh.scale_colors(first_vertex, brightness_of(world_map, cart.base));
}

pub fn minecart_rock(cart: game::Minecart, partial_ticks: f32) -> f32 {
    let since_hit = cart.time_since_hit as f32 - partial_ticks;
    if since_hit <= 0.0 {
        return 0.0;
    }
    let damage = (cart.damage as f32 - partial_ticks).max(0.0);
    since_hit.sin() * since_hit * damage / 10.0 * cart.rock_direction as f32
}

pub const hook_tile: u8 = 2 * 16 + 1;
const hook_half: f32 = 0.5;

pub fn append_fish_hook(
    mesh: &mut MeshBuilder,
    world_map: &world::World,
    hook: game::FishHook,
    basis: CameraBasis,
    partial_ticks: f32,
) {
    let at = mesh.local_at(hook.base.render_position(partial_ticks));
    let cx = at[0];
    let cy = at[1];
    let cz = at[2];

    let tile_size: f32 = 1.0 / 16.0;
    let left = (hook_tile % 16) as f32 * tile_size;
    let top = (hook_tile / 16) as f32 * tile_size;
    let right = left + 0.999 / 16.0;
    let bottom = top + 0.999 / 16.0;

    let positions = [
        [
            cx - basis.right_x * hook_half - basis.tilt_x * hook_half,
            cy - basis.up_y * hook_half,
            cz - basis.right_z * hook_half - basis.tilt_z * hook_half,
        ],
        [
            cx - basis.right_x * hook_half + basis.tilt_x * hook_half,
            cy + basis.up_y * hook_half,
            cz - basis.right_z * hook_half + basis.tilt_z * hook_half,
        ],
        [
            cx + basis.right_x * hook_half + basis.tilt_x * hook_half,
            cy + basis.up_y * hook_half,
            cz + basis.right_z * hook_half + basis.tilt_z * hook_half,
        ],
        [
            cx + basis.right_x * hook_half - basis.tilt_x * hook_half,
            cy - basis.up_y * hook_half,
            cz + basis.right_z * hook_half - basis.tilt_z * hook_half,
        ],
    ];
    let uvs = [
        [left, bottom],
        [left, top],
        [right, top],
        [right, bottom],
    ];

    let brightness = brightness_of(world_map, hook.base);
    let level: u8 = (brightness * 255.0) as u8;
    mesh.quad(positions, uvs, [level, level, level, 255]);
}

const fireball_scale: f32 = 2.0;
const thrown_scale: f32 = 0.5;

fn append_item_billboard(
    mesh: &mut MeshBuilder,
    base: game::Entity,
    item: world::item::Item,
    scale: f32,
    basis: CameraBasis,
    partial_ticks: f32,
) {
    let at = mesh.local_at(base.render_position(partial_ticks));
    let cx = at[0];
    let cy = at[1];
    let cz = at[2];

    let tile = match item.icon_tile(0) {
        Some(tile) => tile,
        None => return,
    };
    let uv = atlas::tile_uv(tile);
    let half_width = 0.5 * scale;
    let bottom = -0.25 * scale;
    let top = 0.75 * scale;

    let positions = [
        [
            cx - basis.right_x * half_width + basis.tilt_x * bottom,
            cy + basis.up_y * bottom,
            cz - basis.right_z * half_width + basis.tilt_z * bottom,
        ],
        [
            cx - basis.right_x * half_width + basis.tilt_x * top,
            cy + basis.up_y * top,
            cz - basis.right_z * half_width + basis.tilt_z * top,
        ],
        [
            cx + basis.right_x * half_width + basis.tilt_x * top,
            cy + basis.up_y * top,
            cz + basis.right_z * half_width + basis.tilt_z * top,
        ],
        [
            cx + basis.right_x * half_width + basis.tilt_x * bottom,
            cy + basis.up_y * bottom,
            cz + basis.right_z * half_width + basis.tilt_z * bottom,
        ],
    ];
    let uvs = [
        [uv.u0, uv.v1],
        [uv.u0, uv.v0],
        [uv.u1, uv.v0],
        [uv.u1, uv.v1],
    ];

    mesh.quad(positions, uvs, WHITE);
}

pub fn append_fireball(
    mesh: &mut MeshBuilder,
    fireball: game::Fireball,
    basis: CameraBasis,
    partial_ticks: f32,
) {
    append_item_billboard(
        mesh,
        fireball.base,
        world::item::Item::snowball,
        fireball_scale,
        basis,
        partial_ticks,
    );
}

pub fn append_thrown(
    mesh: &mut MeshBuilder,
    projectile: game::Thrown,
    basis: CameraBasis,
    partial_ticks: f32,
) {
    append_item_billboard(
        mesh,
        projectile.base,
        projectile.kind.item(),
        thrown_scale,
        basis,
        partial_ticks,
    );
}

const fire_overlay_spread: f32 = 1.4;
const fire_overlay_height: f32 = 1.4;
const fire_overlay_half: f32 = 0.5;
const fire_overlay_taper: f32 = 0.9;
const fire_overlay_rise: f32 = 0.45;
const fire_overlay_lean: f32 = -0.3;
const fire_overlay_lean_per_layer: f32 = 0.02;
const fire_overlay_layer_gap: f32 = 0.03;

pub fn append_entity_fire(
    mesh: &mut MeshBuilder,
    base: game::Entity,
    basis: CameraBasis,
    partial_ticks: f32,
) {
    let at = mesh.local_at(base.render_position(partial_ticks));
    let cx = at[0];
    let cy = at[1];
    let cz = at[2];

    let scale: f32 = base.width as f32 * fire_overlay_spread;
    let mut left: f32 = base.height as f32 / scale;

    let tile = world::Block::fire.face_textures().get(world::Side::Down);
    let away_x = -basis.right_z;
    let away_z = basis.right_x;

    let mut half = fire_overlay_half;
    let mut lift: f32 = 0.0;
    let mut lean = fire_overlay_lean
        + (left as i32) as f32 * fire_overlay_lean_per_layer;
    let mut layer: u32 = 0;

    while left > 0.0 {
        let tile_index = if layer % 2 == 0 {
            tile
        } else {
            tile.wrapping_add(atlas::TILES_PER_ROW as u8)
        };
        let uv = atlas::tile_uv(tile_index);
        let mirrored = layer / 2 % 2 == 0;
        let u_near = if mirrored { uv.u0 } else { uv.u1 };
        let u_far = if mirrored { uv.u1 } else { uv.u0 };

        let across = half * scale;
        let depth = lean * scale;
        let bottom = cy + lift * scale;
        let top = cy + (lift + fire_overlay_height) * scale;
        let ox = basis.right_x * across + away_x * depth;
        let oz = basis.right_z * across + away_z * depth;
        let mx = -basis.right_x * across + away_x * depth;
        let mz = -basis.right_z * across + away_z * depth;

        mesh.quad(
            [
                [cx + ox, bottom, cz + oz],
                [cx + mx, bottom, cz + mz],
                [cx + mx, top, cz + mz],
                [cx + ox, top, cz + oz],
            ],
            [
                [u_near, uv.v1],
                [u_far, uv.v1],
                [u_far, uv.v0],
                [u_near, uv.v0],
            ],
            WHITE,
        );

        left -= fire_overlay_rise;
        lift += fire_overlay_rise;
        half *= fire_overlay_taper;
        lean += fire_overlay_layer_gap;
        layer += 1;
    }
}

pub const line_color: [u8; 4] = [0, 0, 0, 255];

pub fn append_fish_line(
    mesh: &mut MeshBuilder,
    hook: game::FishHook,
    angler: game::Angler,
    partial_ticks: f32,
) {
    let tip = game::FishHook::rod_tip(angler);

    let mut previous = hook.line_point(tip, 0, partial_ticks);
    for step in 1..game::FishHook::line_segments + 1 {
        let next = hook.line_point(tip, step, partial_ticks);
        let from = mesh.local_at(previous);
        let to = mesh.local_at(next);
        mesh.line(from, to, line_color);
        previous = next;
    }
}

#[allow(dead_code)]
fn sleeping_head_offset(
    world_map: &world::World,
    player: game::Player,
) -> [f32; 3] {
    let mut mesh = MeshBuilder {
        origin: player.base.render_position(0.0),
        ..Default::default()
    };
    append_player(&mut mesh, world_map, player, false, 0.0);

    let mut far: [f32; 3] = [0.0, 0.0, 0.0];
    let mut reach: f32 = -1.0;
    for vertex in &mesh.vertices {
        let dx = vertex.x - player.bed_offset[0];
        let dy = vertex.y;
        let dz = vertex.z - player.bed_offset[1];
        let span = dx * dx + dy * dy + dz * dz;
        if span > reach {
            reach = span;
            far = [dx, dy, dz];
        }
    }
    far
}

#[allow(dead_code)]
fn quad_tile(mesh: &MeshBuilder, quad: usize) -> u8 {
    let mut u: f32 = 0.0;
    let mut v: f32 = 0.0;
    for vertex in &mesh.vertices[quad * 4..quad * 4 + 4] {
        u += vertex.u / 4.0;
        v += vertex.v / 4.0;
    }
    let column: u8 = (u * atlas::TILES_PER_ROW as f32) as u8;
    let row: u8 = (v * atlas::TILES_PER_ROW as f32) as u8;
    (row as usize * atlas::TILES_PER_ROW + column as usize) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_render_core::mesh_builder::Vertex;
    use shims::world::block::Block;

    fn approx(expected: f32, actual: f32, eps: f32) {
        assert!(
            (expected - actual).abs() < eps,
            "expected {expected}, got {actual}"
        );
    }

    fn mesh_bounds(mesh: &MeshBuilder) -> [[f32; 3]; 2] {
        let mut min: [f32; 3] = [1.0e9, 1.0e9, 1.0e9];
        let mut max: [f32; 3] = [-1.0e9, -1.0e9, -1.0e9];
        for v in &mesh.vertices {
            min = [min[0].min(v.x), min[1].min(v.y), min[2].min(v.z)];
            max = [max[0].max(v.x), max[1].max(v.y), max[2].max(v.z)];
        }
        [min, max]
    }

    fn part_vertices(mesh: &MeshBuilder, part_index: usize) -> &[Vertex] {
        let per_part = 6 * 4;
        &mesh.vertices[part_index * per_part..part_index * per_part + per_part]
    }

    fn part_bounds(mesh: &MeshBuilder, part_index: usize) -> [[f32; 3]; 2] {
        let mut min: [f32; 3] = [1.0e9, 1.0e9, 1.0e9];
        let mut max: [f32; 3] = [-1.0e9, -1.0e9, -1.0e9];
        for v in part_vertices(mesh, part_index) {
            min = [min[0].min(v.x), min[1].min(v.y), min[2].min(v.z)];
            max = [max[0].max(v.x), max[1].max(v.y), max[2].max(v.z)];
        }
        [min, max]
    }

    fn test_sheep(position: Vec3, color: u8) -> game::Sheep {
        let mut rand = world::JavaRandom::new(0);
        let mut sheep = game::Sheep::spawn(position, &mut rand);
        sheep.fleece_color = color;
        sheep
    }

    fn test_slime(position: Vec3, size: u8) -> game::Slime {
        let mut rand = world::JavaRandom::new(0);
        let mut slime = game::Slime::spawn(position, &mut rand);
        slime.set_size(size);
        slime
    }

    #[test]
    fn a_particle_renders_as_one_camera_facing_quad() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let particle = game::Particle::spawn(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, 1, &mut rand);
        append_particle(&mut mesh, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);

        assert_eq!(4, mesh.vertices.len());
    }

    #[test]
    fn a_particle_quad_turns_to_follow_the_camera() {
        let mut facing = MeshBuilder::default();
        let mut turned = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let particle = game::Particle::spawn(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, 1, &mut rand);
        append_particle(&mut facing, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);
        append_particle(&mut turned, &world_map, particle, CameraBasis::from_look(90.0, 0.0), 0.0);

        assert!(facing.vertices[0].x != turned.vertices[0].x);
        assert!(facing.vertices[0].z != turned.vertices[0].z);
    }

    #[test]
    fn a_particle_samples_only_a_quarter_of_its_blocks_tile() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let particle = game::Particle::spawn(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, 1, &mut rand);
        append_particle(&mut mesh, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);

        let mut lowest_u: f32 = f32::MAX;
        let mut highest_u: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest_u = lowest_u.min(v.u);
            highest_u = highest_u.max(v.u);
        }
        approx(0.999 / 64.0, highest_u - lowest_u, 1.0e-6);
    }

    #[test]
    fn a_lava_ember_samples_a_whole_tile_of_the_particle_sheet() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let particle = game::Particle::spawn_lava(Vec3::new(8.0, 40.0, 8.0), &mut rand);
        append_particle(&mut mesh, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);

        let mut lowest_u: f32 = f32::MAX;
        let mut highest_u: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest_u = lowest_u.min(v.u);
            highest_u = highest_u.max(v.u);
        }
        approx(0.999 / 16.0, highest_u - lowest_u, 1.0e-6);
        approx(1.0 / 16.0, lowest_u, 1.0e-6);
    }

    #[test]
    fn a_cargo_cart_carries_its_block_above_the_cart_floor_and_an_empty_one_carries_nothing() {
        let world_map = world::World::init();

        let mut bare = MeshBuilder::default();
        append_minecart_cargo(
            &mut bare,
            &world_map,
            game::Minecart::spawn(Vec3::ZERO, game::MinecartKind::Empty),
            0.0,
        );
        assert_eq!(0, bare.vertices.len());

        let mut cargo = MeshBuilder::default();
        append_minecart_cargo(
            &mut cargo,
            &world_map,
            game::Minecart::spawn(Vec3::ZERO, game::MinecartKind::Chest),
            0.0,
        );
        assert_eq!(6 * 4, cargo.vertices.len());

        let mut floor = MeshBuilder::default();
        mob_model::append_part(
            &mut floor,
            mob_model::MINECART.parts[0],
            64.0,
            32.0,
            mob_model::Pose {
                position: [0.0, game::Minecart::y_offset as f32, 0.0],
                yaw: 0.0,
                ..Default::default()
            },
            Default::default(),
        );

        let mut min: [f32; 3] = [1000.0, 1000.0, 1000.0];
        let mut max: [f32; 3] = [-1000.0, -1000.0, -1000.0];
        for v in &cargo.vertices {
            min = [min[0].min(v.x), min[1].min(v.y), min[2].min(v.z)];
            max = [max[0].max(v.x), max[1].max(v.y), max[2].max(v.z)];
        }

        let seat: f32 = game::Minecart::y_offset as f32;
        let tol: f32 = 1.0e-5;
        approx(-cargo_scale / 2.0, min[0], tol);
        approx(cargo_scale / 2.0, max[0], tol);
        approx(-cargo_scale / 2.0, min[2], tol);
        approx(cargo_scale / 2.0, max[2], tol);
        approx(seat + cargo_scale * (cargo_lift - 0.5), min[1], tol);
        approx(seat + cargo_scale * (cargo_lift + 0.5), max[1], tol);

        let mut floor_top: f32 = -1000.0;
        for v in &floor.vertices {
            floor_top = floor_top.max(v.y);
        }
        assert!(min[1] > floor_top);
    }

    #[test]
    fn the_chest_cart_turns_the_chest_front_onto_one_end_of_the_cart_and_a_furnace_cart_shows_the_furnace() {
        let world_map = world::World::init();

        let mut chest = MeshBuilder::default();
        append_minecart_cargo(
            &mut chest,
            &world_map,
            game::Minecart::spawn(Vec3::ZERO, game::MinecartKind::Chest),
            0.0,
        );

        let front = atlas::tile_uv(world::Block::chest.face_textures().get(world::Side::South));
        let mut facing: [f32; 3] = [0.0, 0.0, 0.0];
        for face in 0..6 {
            let quad = &chest.vertices[face * 4..face * 4 + 4];
            let mut carries_front = true;
            for v in quad {
                if v.u < front.u0 - 1.0e-6 || v.u > front.u1 + 1.0e-6 {
                    carries_front = false;
                }
                if v.v < front.v0 - 1.0e-6 || v.v > front.v1 + 1.0e-6 {
                    carries_front = false;
                }
            }
            if !carries_front {
                continue;
            }
            for v in quad {
                facing = [facing[0] + v.x / 4.0, facing[1] + v.y / 4.0, facing[2] + v.z / 4.0];
            }
        }
        approx(-cargo_scale / 2.0, facing[0], 1.0e-5);
        approx(0.0, facing[2], 1.0e-5);

        let mut furnace = MeshBuilder::default();
        append_minecart_cargo(
            &mut furnace,
            &world_map,
            game::Minecart::spawn(Vec3::ZERO, game::MinecartKind::Furnace),
            0.0,
        );
        assert_eq!(chest.vertices.len(), furnace.vertices.len());
        assert!(
            chest.vertices[0].u != furnace.vertices[0].u
                || chest.vertices[0].v != furnace.vertices[0].v
        );
    }

    #[test]
    fn a_dropped_block_renders_as_a_small_cube_not_a_flat_cross() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let item = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut mesh, &world_map, item, 0.0);

        assert_eq!(6 * 4, mesh.vertices.len());
    }

    #[test]
    fn a_dropped_pine_log_shows_pine_bark_instead_of_oaks() {
        let mut oak = MeshBuilder::default();
        let mut pine = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let oak_item = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::log),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut oak, &world_map, oak_item, 0.0);
        let pine_item = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::log),
                count: 1,
                meta: 1,
            },
            &mut rand,
        );
        append_item(&mut pine, &world_map, pine_item, 0.0);

        let mut highest_oak_v: f32 = 0.0;
        for v in &oak.vertices {
            highest_oak_v = highest_oak_v.max(v.v);
        }
        let mut highest_pine_v: f32 = 0.0;
        for v in &pine.vertices {
            highest_pine_v = highest_pine_v.max(v.v);
        }

        assert!(highest_oak_v < 7.0 / 16.0);
        assert!(highest_pine_v > 7.0 / 16.0);
    }

    #[test]
    fn a_dropped_plant_keeps_the_crossing_sprite_shape_the_original_gives_it() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let rose = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::rose),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut mesh, &world_map, rose, 0.0);

        assert_eq!(2 * 4, mesh.vertices.len());
    }

    #[test]
    fn a_stack_of_twenty_one_draws_four_cubes() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let pile = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 21,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut mesh, &world_map, pile, 0.0);

        assert_eq!(4 * 6 * 4, mesh.vertices.len());
    }

    #[test]
    fn a_dropped_item_bobs_and_a_dropped_block_also_spins() {
        assert!(bob_height(0, 0.0, 0.0) != bob_height(10, 0.0, 0.0));
        assert!(spin_radians(0, 0.0, 0.0) != spin_radians(10, 0.0, 0.0));

        let mut early = MeshBuilder::default();
        let mut later = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let mut item = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut early, &world_map, item, 0.0);
        item.age = 10;
        append_item(&mut later, &world_map, item, 0.0);

        assert!(early.vertices[0].y != later.vertices[0].y);
        assert!(early.vertices[0].x != later.vertices[0].x);
    }

    #[test]
    fn a_dropped_block_is_lit_by_the_item_lamps_and_its_shading_turns_as_it_spins() {
        let mut world_map = world::testing::flat_world(64);
        world_map.set_block_light(world::BlockPos::new(8, 64, 8), 15);

        let mut mesh = MeshBuilder::default();

        let mut rand = world::JavaRandom::new(0);
        let mut item = game::ItemEntity::spawn(
            Vec3::new(8.5, 64.0, 8.5),
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut mesh, &world_map, item, 0.0);

        let shading = mesh_testing::horizontal_face_shading(&mesh);

        assert_eq!(255, shading.top.unwrap());
        assert_eq!((255.0 * item_lighting::AMBIENT) as u8, shading.bottom.unwrap());

        let mut side: Option<usize> = None;
        let mut face: usize = 0;
        while face * 4 < mesh.vertices.len() {
            let corners = &mesh.vertices[face * 4..face * 4 + 4];
            if corners[1].y != corners[0].y {
                side = Some(face * 4);
            }
            face += 1;
        }

        let mut spun = MeshBuilder::default();
        item.age = 10;
        append_item(&mut spun, &world_map, item, 0.0);
        let side = side.unwrap();
        assert!(spun.vertices[side].color[0] != mesh.vertices[side].color[0]);
    }

    #[test]
    fn a_true_item_stack_has_no_world_geometry_yet() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let item = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Item(world::item::Item::coal),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut mesh, &world_map, item, 0.0);

        assert_eq!(0, mesh.vertices.len());
    }

    #[test]
    fn an_item_resting_on_a_lit_block_lays_its_shadow_on_the_surface_below_it() {
        let mut world_map = world::testing::flat_world(64);
        world_map.set_block_light(world::BlockPos::new(8, 64, 8), 15);

        let mut mesh = MeshBuilder::default();
        let mut rand = world::JavaRandom::new(0);
        let item = game::ItemEntity::spawn(
            Vec3::new(8.5, 64.0, 8.5),
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item_shadow(&mut mesh, &world_map, item, Vec3::new(8.5, 66.0, 8.5), 0.0);

        assert_eq!(4, mesh.vertices.len());
        for vertex in &mesh.vertices {
            approx(64.0 + 1.0 / 64.0, vertex.y, 1.0e-6);
            assert!(vertex.color[3] > 0);
        }

        append_item_shadow(&mut mesh, &world_map, item, Vec3::new(8.5, 82.0, 8.5), 0.0);
        assert_eq!(4, mesh.vertices.len());
    }

    #[test]
    fn a_chicken_on_a_lit_block_lays_a_shadow_and_a_smaller_one_than_a_cow() {
        let mut world_map = world::testing::flat_world(64);
        world_map.set_block_light(world::BlockPos::new(8, 64, 8), 15);

        let viewer = Vec3::new(8.5, 66.0, 8.5);
        let standing = Vec3::new(8.5, 64.0, 8.5);

        let mut chicken = MeshBuilder::default();
        append_entity_shadow(
            &mut chicken,
            &world_map,
            game::Entity::init(standing, game::Chicken::width, game::Chicken::height),
            mob_shadow_size(game::mob::chicken),
            shadow_opacity,
            viewer,
            0.0,
        );

        assert_eq!(4, chicken.vertices.len());
        for vertex in &chicken.vertices {
            approx(64.0 + 1.0 / 64.0, vertex.y, 1.0e-6);
            assert!(vertex.color[3] > 0);
        }

        let mut cow = MeshBuilder::default();
        append_entity_shadow(
            &mut cow,
            &world_map,
            game::Entity::init(standing, game::Cow::width, game::Cow::height),
            mob_shadow_size(game::mob::cow),
            shadow_opacity,
            viewer,
            0.0,
        );

        let chicken_span = (chicken.vertices[0].u - chicken.vertices[2].u).abs();
        let cow_span = (cow.vertices[0].u - cow.vertices[2].u).abs();
        assert!(cow_span < chicken_span);
    }

    #[test]
    fn an_item_casts_no_shadow_in_the_dark_or_with_nothing_solid_under_it() {
        let mut world_map = world::testing::flat_world(64);
        world_map.set_block_light(world::BlockPos::new(8, 70, 8), 15);

        let mut mesh = MeshBuilder::default();
        let mut rand = world::JavaRandom::new(0);
        let grounded = game::ItemEntity::spawn(
            Vec3::new(8.5, 64.0, 8.5),
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item_shadow(&mut mesh, &world_map, grounded, Vec3::new(8.5, 66.0, 8.5), 0.0);
        assert_eq!(0, mesh.vertices.len());

        let airborne = game::ItemEntity::spawn(
            Vec3::new(8.5, 70.0, 8.5),
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item_shadow(&mut mesh, &world_map, airborne, Vec3::new(8.5, 72.0, 8.5), 0.0);
        assert_eq!(0, mesh.vertices.len());
    }

    #[test]
    fn a_block_part_way_through_a_push_is_drawn_short_of_where_it_will_land() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);

        let pos = world::BlockPos::new(8, 5, 8);
        let state = world::piston::Moving {
            stored: Block::cobblestone,
            facing: world::Side::Up,
            extending: true,
            prev_progress: 0.0,
            progress: 0.5,
            ..Default::default()
        };

        let mut starting = MeshBuilder::default();
        append_moving_piston(
            &mut starting,
            &world_map,
            colorizer::UNTINTED,
            pos,
            state,
            0.0,
        );

        let mut halfway = MeshBuilder::default();
        append_moving_piston(
            &mut halfway,
            &world_map,
            colorizer::UNTINTED,
            pos,
            state,
            1.0,
        );

        let mut landed = MeshBuilder::default();
        append_moving_piston(
            &mut landed,
            &world_map,
            colorizer::UNTINTED,
            pos,
            world::piston::Moving {
                stored: Block::cobblestone,
                facing: world::Side::Up,
                extending: true,
                prev_progress: 0.75,
                progress: 0.75,
                ..Default::default()
            },
            0.0,
        );

        assert_eq!(6 * 4, starting.vertices.len());

        approx(4.0, mesh_bounds(&starting)[0][1], 1.0e-5);
        approx(4.5, mesh_bounds(&halfway)[0][1], 1.0e-5);
        approx(4.75, mesh_bounds(&landed)[0][1], 1.0e-5);
    }

    #[test]
    fn a_moving_block_holding_nothing_draws_nothing() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);

        let mut mesh = MeshBuilder::default();
        append_moving_piston(
            &mut mesh,
            &world_map,
            colorizer::UNTINTED,
            world::BlockPos::new(0, 0, 0),
            world::piston::Moving {
                stored: Block::air,
                ..Default::default()
            },
            0.0,
        );

        assert_eq!(0, mesh.vertices.len());
    }

    #[test]
    fn a_retracting_piston_holds_its_body_still_and_pulls_only_the_head_home() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);

        let pos = world::BlockPos::new(0, 4, 0);
        let state = world::piston::Moving {
            stored: Block::piston,
            stored_metadata: world::block::piston_facing_value(world::Side::Up),
            facing: world::Side::Up,
            extending: false,
            source: true,
            ..Default::default()
        };

        let mut out = MeshBuilder::default();
        append_moving_piston(
            &mut out,
            &world_map,
            colorizer::UNTINTED,
            pos,
            state,
            0.0,
        );

        approx(4.0, mesh_bounds(&out)[0][1], 1.0e-5);
        approx(6.0, mesh_bounds(&out)[1][1], 1.0e-5);

        let mut home = MeshBuilder::default();
        append_moving_piston(
            &mut home,
            &world_map,
            colorizer::UNTINTED,
            pos,
            world::piston::Moving {
                stored: Block::piston,
                stored_metadata: world::block::piston_facing_value(world::Side::Up),
                facing: world::Side::Up,
                extending: false,
                source: true,
                prev_progress: 0.75,
                progress: 0.75,
            },
            0.0,
        );

        approx(4.0, mesh_bounds(&home)[0][1], 1.0e-5);
        approx(5.25, mesh_bounds(&home)[1][1], 1.0e-5);
    }

    #[test]
    fn a_sticky_piston_pulls_a_sticky_head_back_not_a_plain_one() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);

        let mut mesh = MeshBuilder::default();
        append_moving_piston(
            &mut mesh,
            &world_map,
            colorizer::UNTINTED,
            world::BlockPos::new(0, 4, 0),
            world::piston::Moving {
                stored: Block::piston_sticky,
                stored_metadata: world::block::piston_facing_value(world::Side::Up),
                facing: world::Side::Up,
                extending: false,
                source: true,
                ..Default::default()
            },
            0.0,
        );

        let sticky = atlas::tile_uv(world::block::piston_top_sticky_tile);
        let mut wears_sticky_face = false;
        for vertex in &mesh.vertices {
            if vertex.u >= sticky.u0 - 1.0e-4
                && vertex.u <= sticky.u1 + 1.0e-4
                && vertex.v >= sticky.v0 - 1.0e-4
                && vertex.v <= sticky.v1 + 1.0e-4
            {
                wears_sticky_face = true;
            }
        }
        assert!(wears_sticky_face);
    }

    #[test]
    fn a_moving_block_that_has_arrived_is_left_to_the_static_mesh() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);

        let mut mesh = MeshBuilder::default();
        append_moving_piston(
            &mut mesh,
            &world_map,
            colorizer::UNTINTED,
            world::BlockPos::new(0, 4, 0),
            world::piston::Moving {
                stored: Block::cobblestone,
                facing: world::Side::Up,
                extending: true,
                prev_progress: 1.0,
                progress: 1.0,
                ..Default::default()
            },
            0.0,
        );

        assert_eq!(0, mesh.vertices.len());
    }

    #[test]
    fn primed_tnt_renders_as_a_full_cube_that_flashes_white_as_the_fuse_burns() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);
        let mut rand = world::JavaRandom::new(0);

        let mut dark = MeshBuilder::default();
        let mut lit = game::PrimedTnt::spawn_in_block(world::BlockPos::new(0, 4, 0), 17, &mut rand);
        append_primed_tnt(&mut dark, &world_map, lit, 0.0);
        assert_eq!(6 * 4, dark.vertices.len());
        assert_eq!(0.0, lit.flash_whitening(0.0));

        let mut flare = MeshBuilder::default();
        append_primed_tnt_flash(&mut flare, lit, 0.0);
        assert_eq!(0, flare.vertices.len());

        lit.fuse = 20;
        assert!(lit.flash_whitening(0.0) > 0.5);
        append_primed_tnt_flash(&mut flare, lit, 0.0);
        assert_eq!(6 * 4, flare.vertices.len());
        for vertex in &flare.vertices {
            assert_eq!([255u8, 255, 255], [vertex.color[0], vertex.color[1], vertex.color[2]]);
            assert!(vertex.color[3] > 128);
        }
    }

    #[test]
    fn a_falling_block_renders_as_a_full_cube() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let block = game::FallingBlock::spawn(Vec3::ZERO, world::Block::sand);
        append_falling_block(&mut mesh, &world_map, block, 0.0);

        assert_eq!(6 * 4, mesh.vertices.len());
    }

    #[test]
    fn a_pig_renders_all_six_body_parts() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let pig = game::Pig::spawn(Vec3::ZERO);
        append_pig(&mut mesh, &world_map, pig, 0.0);

        assert_eq!(6 * 6 * 4, mesh.vertices.len());
    }

    #[test]
    fn the_pig_model_stands_on_its_own_feet_instead_of_hanging_below_them() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let pig = game::Pig::spawn(Vec3::new(0.0, 64.0, 0.0));
        append_pig(&mut mesh, &world_map, pig, 0.0);

        let bounds = mesh_bounds(&mesh);
        approx(64.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
        assert!(bounds[1][1] > 64.0);
        assert!(bounds[1][1] < 64.0 + 1.2);
    }

    #[test]
    fn the_pigs_head_is_drawn_on_the_side_it_walks_toward() {
        let world_map = world::World::init();

        let mut mesh = MeshBuilder::default();
        append_pig(&mut mesh, &world_map, game::Pig::spawn(Vec3::ZERO), 0.0);

        let per_part = 6 * 4;
        let mut head_z: f32 = 0.0;
        for v in &mesh.vertices[0..per_part] {
            head_z += v.z;
        }
        head_z /= per_part as f32;

        let mut body_z: f32 = 0.0;
        for v in &mesh.vertices[per_part..2 * per_part] {
            body_z += v.z;
        }
        body_z /= per_part as f32;

        assert!(head_z > body_z);
        assert!(head_z > 0.0);
    }

    fn leg_reach(mesh: &MeshBuilder, part_index: usize) -> f32 {
        let per_part = 6 * 4;
        let pivot_z = -mob_model::PIG.parts[part_index].pivot[2] / 16.0;

        let mut reach: f32 = -1.0e9;
        for v in &mesh.vertices[part_index * per_part..part_index * per_part + per_part] {
            reach = reach.max(v.z);
        }
        reach - pivot_z
    }

    #[test]
    fn a_walking_pig_swings_diagonal_legs_together_and_opposite_legs_apart() {
        let world_map = world::World::init();

        let mut pig = game::Pig::spawn(Vec3::ZERO);
        pig.animal.limb_swing = 1.0;
        pig.animal.limb_swing_amount = 1.0;
        pig.animal.prev_limb_swing_amount = 1.0;

        let mut walking = MeshBuilder::default();
        append_pig(&mut walking, &world_map, pig, 1.0);

        let rear_left = leg_reach(&walking, 2);
        let rear_right = leg_reach(&walking, 3);
        let front_left = leg_reach(&walking, 4);
        let front_right = leg_reach(&walking, 5);

        assert!(rear_left != rear_right);
        approx(rear_left, front_right, 1.0e-5);
        approx(rear_right, front_left, 1.0e-5);
    }

    #[test]
    fn a_standing_pig_holds_all_four_legs_still() {
        let world_map = world::World::init();

        let mut still = MeshBuilder::default();
        let pig = game::Pig::spawn(Vec3::ZERO);
        append_pig(&mut still, &world_map, pig, 0.0);

        let per_part = 6 * 4;
        for leg in 0..4 {
            let vertices = &still.vertices[(2 + leg) * per_part..(2 + leg) * per_part + per_part];
            for v in vertices {
                assert!(v.y <= 0.5);
            }
        }
    }

    #[test]
    fn turning_the_head_moves_the_head_without_moving_the_body() {
        let world_map = world::World::init();

        let mut straight = MeshBuilder::default();
        let mut turned = MeshBuilder::default();

        let pig = game::Pig::spawn(Vec3::ZERO);
        append_pig(&mut straight, &world_map, pig, 0.0);

        let mut looking = pig;
        looking.animal.yaw = 60.0;
        looking.animal.prev_yaw = 60.0;
        append_pig(&mut turned, &world_map, looking, 0.0);

        let per_part = 6 * 4;
        let mut head_moved = false;
        for (a, b) in straight.vertices[0..per_part]
            .iter()
            .zip(turned.vertices[0..per_part].iter())
        {
            if (a.x - b.x).abs() > 1.0e-4 {
                head_moved = true;
            }
        }
        assert!(head_moved);

        for (a, b) in straight.vertices[per_part..2 * per_part]
            .iter()
            .zip(turned.vertices[per_part..2 * per_part].iter())
        {
            approx(a.x, b.x, 1.0e-5);
            approx(a.z, b.z, 1.0e-5);
        }
    }

    #[test]
    fn a_hurt_pig_flashes_red_and_a_healthy_one_does_not() {
        let mut world_map = world::World::init();

        let chunk = world_map.create_chunk(0, 0);
        for x in 0..world::CHUNK_WIDTH {
            for z in 0..world::CHUNK_WIDTH {
                chunk.set_sky_light(x as u32, 1, z as u32, 15);
            }
        }

        let mut healthy = MeshBuilder::default();
        let mut hurt = MeshBuilder::default();

        let pig = game::Pig::spawn(Vec3::new(8.0, 1.0, 8.0));
        append_pig(&mut healthy, &world_map, pig, 0.0);

        let mut wounded = pig;
        wounded.animal.hurt_time = 10;
        append_pig(&mut hurt, &world_map, wounded, 0.0);

        let healthy_red: u32 = healthy.vertices[0].color[0] as u32;
        let hurt_red: u32 = hurt.vertices[0].color[0] as u32;
        assert!(hurt.vertices[0].color[1] < healthy.vertices[0].color[1]);
        assert!(hurt_red * 4 >= healthy_red * 3);
    }

    #[test]
    fn the_saddle_is_drawn_as_a_slightly_larger_skin_over_the_same_pose() {
        let world_map = world::World::init();

        let mut bare = MeshBuilder::default();
        let mut saddled = MeshBuilder::default();

        let mut pig = game::Pig::spawn(Vec3::ZERO);
        pig.saddled = true;
        append_pig(&mut bare, &world_map, pig, 0.0);
        append_pig_saddle(&mut saddled, &world_map, pig, 0.0);

        assert_eq!(bare.vertices.len(), saddled.vertices.len());

        let bare_bounds = mesh_bounds(&bare);
        let saddle_bounds = mesh_bounds(&saddled);
        assert!(saddle_bounds[1][1] > bare_bounds[1][1]);
        approx(0.5 / 16.0, saddle_bounds[1][1] - bare_bounds[1][1], 1.0e-5);

        for (a, b) in bare.vertices.iter().zip(saddled.vertices.iter()) {
            approx(a.u, b.u, 1.0e-6);
            approx(a.v, b.v, 1.0e-6);
        }
    }

    #[test]
    fn a_dying_pig_rolls_onto_its_side() {
        let world_map = world::World::init();

        let mut upright = MeshBuilder::default();
        let mut toppled = MeshBuilder::default();

        let pig = game::Pig::spawn(Vec3::ZERO);
        append_pig(&mut upright, &world_map, pig, 0.0);

        let mut dying = pig;
        dying.animal.death_time = game::Animal::death_ticks;
        append_pig(&mut toppled, &world_map, dying, 1.0);

        let upright_bounds = mesh_bounds(&upright);
        let toppled_bounds = mesh_bounds(&toppled);
        assert!(toppled_bounds[1][1] < upright_bounds[1][1]);
        assert!(
            toppled_bounds[1][0] - toppled_bounds[0][0] > upright_bounds[1][0] - upright_bounds[0][0]
        );
    }

    #[test]
    fn a_sheep_is_drawn_taller_than_a_pig_and_stands_on_its_own_feet() {
        let world_map = world::World::init();

        let mut body = MeshBuilder::default();
        let mut pig = MeshBuilder::default();

        append_sheep(&mut body, &world_map, test_sheep(Vec3::new(0.0, 64.0, 0.0), 0), 0.0);
        append_pig(&mut pig, &world_map, game::Pig::spawn(Vec3::new(0.0, 64.0, 0.0)), 0.0);

        assert_eq!(6 * 6 * 4, body.vertices.len());

        let sheep_bounds = mesh_bounds(&body);
        let pig_bounds = mesh_bounds(&pig);
        approx(64.0 + mob_model::LIVING_LIFT, sheep_bounds[0][1], 1.0e-5);
        assert!(sheep_bounds[1][1] > pig_bounds[1][1]);
        assert!(sheep_bounds[1][1] < 64.0 + game::Sheep::height as f32 + 0.2);
    }

    #[test]
    fn a_slime_is_a_body_with_two_eyes_and_a_mouth_inside_a_shell_of_its_own() {
        let world_map = world::World::init();

        let slime = test_slime(Vec3::new(0.0, 64.0, 0.0), 1);

        let mut body = MeshBuilder::default();
        let mut shell = MeshBuilder::default();
        append_slime(&mut body, &world_map, slime, 0.0);
        append_slime_shell(&mut shell, &world_map, slime, 0.0);

        assert_eq!(4 * 6 * 4, body.vertices.len());
        assert_eq!(1 * 6 * 4, shell.vertices.len());

        let body_bounds = mesh_bounds(&body);
        let shell_bounds = mesh_bounds(&shell);
        let slime_lift = mob_model::LIVING_LIFT * slime_scale(slime, 0.0)[1];

        approx(64.0 + slime_lift, shell_bounds[0][1], 1.0e-5);
        approx(64.5 + slime_lift, shell_bounds[1][1], 1.0e-5);
        approx(-0.25, shell_bounds[0][0], 1.0e-5);
        approx(0.25, shell_bounds[1][0], 1.0e-5);

        assert!(body_bounds[0][1] > shell_bounds[0][1]);
        assert!(body_bounds[1][1] < shell_bounds[1][1]);

        approx(3.5 / 16.0, body_bounds[1][2], 1.0e-5);
        assert!(body_bounds[1][2] < shell_bounds[1][2]);
    }

    fn expect_part_samples(mesh: &MeshBuilder, part_index: usize, u: [f32; 2], v: [f32; 2]) {
        for vertex in part_vertices(mesh, part_index) {
            assert!(vertex.u >= u[0] - 1.0e-5 && vertex.u <= u[1] + 1.0e-5);
            assert!(vertex.v >= v[0] - 1.0e-5 && vertex.v <= v[1] + 1.0e-5);
        }
    }

    #[test]
    fn the_slimes_face_is_cut_from_the_corners_of_the_sheet_model_slime_names() {
        let world_map = world::World::init();

        let mut body = MeshBuilder::default();
        append_slime(&mut body, &world_map, test_slime(Vec3::ZERO, 1), 0.0);

        expect_part_samples(&body, 0, [0.0, 24.0 / 64.0], [16.0 / 32.0, 28.0 / 32.0]);
        expect_part_samples(&body, 1, [32.0 / 64.0, 40.0 / 64.0], [0.0, 4.0 / 32.0]);
        expect_part_samples(&body, 2, [32.0 / 64.0, 40.0 / 64.0], [4.0 / 32.0, 8.0 / 32.0]);
        expect_part_samples(&body, 3, [32.0 / 64.0, 36.0 / 64.0], [8.0 / 32.0, 10.0 / 32.0]);

        let mut shell = MeshBuilder::default();
        append_slime_shell(&mut shell, &world_map, test_slime(Vec3::ZERO, 1), 0.0);
        expect_part_samples(&shell, 0, [0.0, 32.0 / 64.0], [0.0, 16.0 / 32.0]);
    }

    #[test]
    fn a_slime_is_drawn_as_many_times_bigger_as_its_size_says() {
        let world_map = world::World::init();

        let mut small = MeshBuilder::default();
        let mut big = MeshBuilder::default();

        append_slime_shell(&mut small, &world_map, test_slime(Vec3::ZERO, 1), 0.0);
        append_slime_shell(&mut big, &world_map, test_slime(Vec3::ZERO, 4), 0.0);

        let small_bounds = mesh_bounds(&small);
        let big_bounds = mesh_bounds(&big);

        approx(small_bounds[1][1] * 4.0, big_bounds[1][1], 1.0e-5);
        approx(small_bounds[1][0] * 4.0, big_bounds[1][0], 1.0e-5);
    }

    #[test]
    fn a_squashed_slime_spreads_out_as_it_flattens_and_keeps_its_volume_as_it_stretches() {
        let mut landed = test_slime(Vec3::ZERO, 1);
        landed.squish = -0.3;
        landed.prev_squish = -0.3;

        let mut jumping = test_slime(Vec3::ZERO, 1);
        jumping.squish = 0.6;
        jumping.prev_squish = 0.6;

        let resting = slime_scale(test_slime(Vec3::ZERO, 1), 0.0);
        let flattened = slime_scale(landed, 0.0);
        let stretched = slime_scale(jumping, 0.0);

        approx(1.0, resting[0], 1.0e-5);
        approx(1.0, resting[1], 1.0e-5);

        assert!(flattened[0] > resting[0]);
        assert!(flattened[1] < resting[1]);

        assert!(stretched[0] < resting[0]);
        assert!(stretched[1] > resting[1]);
    }

    #[test]
    fn the_fleece_is_worn_outside_the_body_it_covers() {
        let world_map = world::World::init();

        let sheep = test_sheep(Vec3::ZERO, 0);

        let mut body = MeshBuilder::default();
        let mut fur = MeshBuilder::default();
        append_sheep(&mut body, &world_map, sheep, 0.0);
        append_sheep_fur(&mut fur, &world_map, sheep, 0.0);

        let body_bounds = mesh_bounds(&body);
        let fur_bounds = mesh_bounds(&fur);

        assert!(fur_bounds[1][0] > body_bounds[1][0]);
        assert!(fur_bounds[0][0] < body_bounds[0][0]);
        assert!(fur_bounds[1][2] < body_bounds[1][2]);
        assert!(fur_bounds[0][1] > body_bounds[0][1]);
    }

    #[test]
    fn the_fleece_takes_the_sheeps_colour_and_the_body_underneath_stays_white() {
        let mut world_map = world::World::init();

        let chunk = world_map.create_chunk(0, 0);
        for x in 0..world::CHUNK_WIDTH {
            for z in 0..world::CHUNK_WIDTH {
                chunk.set_sky_light(x as u32, 1, z as u32, 15);
            }
        }

        let mut white_fur = MeshBuilder::default();
        let mut black_fur = MeshBuilder::default();
        let mut black_body = MeshBuilder::default();

        let position = Vec3::new(8.0, 1.0, 8.0);
        append_sheep_fur(&mut white_fur, &world_map, test_sheep(position, 0), 0.0);
        append_sheep_fur(&mut black_fur, &world_map, test_sheep(position, 15), 0.0);
        append_sheep(&mut black_body, &world_map, test_sheep(position, 15), 0.0);

        let untinted_channel = black_body.vertices[0].color[0];
        assert_eq!(untinted_channel, white_fur.vertices[0].color[0]);
        assert!(black_fur.vertices[0].color[0] < untinted_channel / 4);
    }

    #[test]
    fn a_hurt_sheep_flashes_red_through_its_fleece() {
        let mut world_map = world::World::init();

        let chunk = world_map.create_chunk(0, 0);
        for x in 0..world::CHUNK_WIDTH {
            for z in 0..world::CHUNK_WIDTH {
                chunk.set_sky_light(x as u32, 1, z as u32, 15);
            }
        }

        let mut calm = MeshBuilder::default();
        let mut hurt = MeshBuilder::default();

        let sheep = test_sheep(Vec3::new(8.0, 1.0, 8.0), 15);
        append_sheep_fur(&mut calm, &world_map, sheep, 0.0);

        let mut wounded = sheep;
        wounded.animal.hurt_time = 10;
        append_sheep_fur(&mut hurt, &world_map, wounded, 0.0);

        assert!(hurt.vertices[0].color[0] > calm.vertices[0].color[0]);
    }

    const COW_HEAD: usize = 0;
    const COW_HORN_LEFT: usize = 1;
    const COW_HORN_RIGHT: usize = 2;
    const COW_BODY: usize = 3;
    const COW_UDDER: usize = 4;

    #[test]
    fn a_cow_renders_its_head_both_horns_its_body_its_udder_and_four_legs() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_cow(&mut mesh, &world_map, game::Cow::spawn(Vec3::new(0.0, 64.0, 0.0)), 0.0);

        assert_eq!(9 * 6 * 4, mesh.vertices.len());

        let bounds = mesh_bounds(&mesh);
        approx(64.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
        approx(64.0 + 25.0 / 16.0 + mob_model::LIVING_LIFT, bounds[1][1], 1.0e-5);
        assert!(bounds[1][1] > 64.0 + game::Cow::height as f32);
    }

    #[test]
    fn a_cows_horns_sit_above_its_head_one_to_each_side() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_cow(&mut mesh, &world_map, game::Cow::spawn(Vec3::ZERO), 0.0);

        let head = part_bounds(&mesh, COW_HEAD);
        let left = part_bounds(&mesh, COW_HORN_LEFT);
        let right = part_bounds(&mesh, COW_HORN_RIGHT);

        assert!(left[1][1] > head[1][1]);
        assert!(right[1][1] > head[1][1]);
        assert!(left[0][0] < head[0][0]);
        assert!(right[1][0] > head[1][0]);
        approx(left[1][1], right[1][1], 1.0e-6);
    }

    #[test]
    fn a_cows_horns_turn_with_the_head_they_grow_from() {
        let world_map = world::World::init();

        let mut straight = MeshBuilder::default();
        let mut turned = MeshBuilder::default();

        let cow = game::Cow::spawn(Vec3::ZERO);
        append_cow(&mut straight, &world_map, cow, 0.0);

        let mut looking = cow;
        looking.animal.yaw = 60.0;
        looking.animal.prev_yaw = 60.0;
        append_cow(&mut turned, &world_map, looking, 0.0);

        for horn in [COW_HORN_LEFT, COW_HORN_RIGHT] {
            let mut moved = false;
            for (a, b) in part_vertices(&straight, horn)
                .iter()
                .zip(part_vertices(&turned, horn).iter())
            {
                if (a.x - b.x).abs() > 1.0e-4 {
                    moved = true;
                }
            }
            assert!(moved);
        }

        for (a, b) in part_vertices(&straight, COW_BODY)
            .iter()
            .zip(part_vertices(&turned, COW_BODY).iter())
        {
            approx(a.x, b.x, 1.0e-5);
        }
    }

    #[test]
    fn a_cows_udder_hangs_under_its_belly_and_stays_there_as_it_walks() {
        let world_map = world::World::init();

        let mut standing = MeshBuilder::default();
        let mut walking = MeshBuilder::default();

        let mut cow = game::Cow::spawn(Vec3::ZERO);
        append_cow(&mut standing, &world_map, cow, 0.0);

        cow.animal.limb_swing = 1.0;
        cow.animal.limb_swing_amount = 1.0;
        cow.animal.prev_limb_swing_amount = 1.0;
        append_cow(&mut walking, &world_map, cow, 1.0);

        let body = part_bounds(&standing, COW_BODY);
        let udder = part_bounds(&standing, COW_UDDER);
        assert!(udder[1][1] <= body[0][1] + 1.0e-5);
        assert!(udder[0][0] > body[0][0] && udder[1][0] < body[1][0]);

        for (a, b) in part_vertices(&standing, COW_UDDER)
            .iter()
            .zip(part_vertices(&walking, COW_UDDER).iter())
        {
            approx(a.y, b.y, 1.0e-6);
            approx(a.z, b.z, 1.0e-6);
        }
    }

    #[test]
    fn a_walking_cow_swings_diagonal_legs_together_on_legs_pushed_out_to_the_corners() {
        let world_map = world::World::init();

        let mut cow = game::Cow::spawn(Vec3::ZERO);
        cow.animal.limb_swing = 1.0;
        cow.animal.limb_swing_amount = 1.0;
        cow.animal.prev_limb_swing_amount = 1.0;

        let mut walking = MeshBuilder::default();
        append_cow(&mut walking, &world_map, cow, 1.0);

        let first_leg = 5;
        let mut reach: [f32; 4] = [0.0; 4];
        for leg in 0..4 {
            let part = first_leg + leg;
            reach[leg] = part_bounds(&walking, part)[1][2] + mob_model::COW.parts[part].pivot[2] / 16.0;
        }

        assert!(reach[0] != reach[1]);
        approx(reach[0], reach[3], 1.0e-5);
        approx(reach[1], reach[2], 1.0e-5);

        let body = part_bounds(&walking, COW_BODY);
        for leg in [5usize, 6, 7, 8] {
            let bounds = part_bounds(&walking, leg);
            assert!(bounds[0][0] >= body[0][0] && bounds[1][0] <= body[1][0]);
        }
    }

    #[test]
    fn a_chicken_renders_its_head_bill_chin_body_two_legs_and_two_wings() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        append_chicken(
            &mut mesh,
            &world_map,
            game::Chicken::spawn(Vec3::new(0.0, 64.0, 0.0), &mut rand),
            0.0,
        );

        assert_eq!(8 * 6 * 4, mesh.vertices.len());

        let bounds = mesh_bounds(&mesh);
        approx(64.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
        assert!(bounds[1][1] > 64.0 + game::Chicken::height as f32);
    }

    #[test]
    fn a_chickens_wings_throw_out_to_opposite_sides_as_they_beat() {
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let mut chicken = game::Chicken::spawn(Vec3::ZERO, &mut rand);

        let mut folded = MeshBuilder::default();
        append_chicken(&mut folded, &world_map, chicken, 0.0);

        chicken.wing_rotation = std::f32::consts::PI / 2.0;
        chicken.prev_wing_rotation = chicken.wing_rotation;
        chicken.wing_reach = 1.0;
        chicken.prev_wing_reach = 1.0;
        assert!(chicken.wing_flap(1.0) > 1.0);

        let mut beating = MeshBuilder::default();
        append_chicken(&mut beating, &world_map, chicken, 1.0);

        let right_wing = 6;
        let left_wing = 7;
        let folded_right = part_bounds(&folded, right_wing);
        let beating_right = part_bounds(&beating, right_wing);
        let folded_left = part_bounds(&folded, left_wing);
        let beating_left = part_bounds(&beating, left_wing);

        assert!(beating_right[0][1] != folded_right[0][1]);
        assert!(beating_left[0][1] != folded_left[0][1]);

        approx(beating_right[0][1], beating_left[0][1], 1.0e-5);
        approx(-beating_right[1][0], beating_left[0][0], 1.0e-5);
    }

    #[test]
    fn an_entity_in_the_open_is_lit_brighter_than_one_sealed_in_the_dark() {
        let mut world_map = world::World::init();

        let chunk = world_map.create_chunk(0, 0);
        for x in 0..world::CHUNK_WIDTH {
            for z in 0..world::CHUNK_WIDTH {
                chunk.set_block(x as u32, 0, z as u32, Block::stone);
                if x >= 8 {
                    chunk.set_block(x as u32, 4, z as u32, Block::stone);
                }
            }
        }
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mut lit = MeshBuilder::default();
        let mut dark = MeshBuilder::default();

        append_pig(&mut lit, &world_map, game::Pig::spawn(Vec3::new(2.0, 1.0, 8.0)), 0.0);
        append_pig(&mut dark, &world_map, game::Pig::spawn(Vec3::new(14.0, 1.0, 8.0)), 0.0);

        assert!(lit.vertices[0].color[0] > dark.vertices[0].color[0]);
        assert!(dark.vertices[0].color[0] < 255);
    }

    #[test]
    fn a_mobs_shading_turns_with_the_mob() {
        let mut world_map = world::World::init();

        let chunk = world_map.create_chunk(0, 0);
        for x in 0..world::CHUNK_WIDTH {
            for z in 0..world::CHUNK_WIDTH {
                chunk.set_sky_light(x as u32, 1, z as u32, 15);
            }
        }

        let mut facing_east = MeshBuilder::default();
        let mut facing_south = MeshBuilder::default();

        let mut pig = game::Pig::spawn(Vec3::new(8.0, 1.0, 8.0));
        append_pig(&mut facing_east, &world_map, pig, 0.0);
        pig.animal.yaw = 90.0;
        pig.animal.prev_yaw = 90.0;
        pig.animal.render_yaw = 90.0;
        pig.animal.prev_render_yaw = 90.0;
        append_pig(&mut facing_south, &world_map, pig, 0.0);

        assert!(facing_south.vertices[0].color[0] > facing_east.vertices[0].color[0]);
    }

    #[test]
    fn a_true_item_stack_renders_from_the_items_atlas() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let coal = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Item(world::item::Item::coal),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item_icon(&mut mesh, &world_map, coal, 0.0, 0.0);

        assert_eq!(4, mesh.vertices.len());

        let expected = atlas::tile_uv(world::item::Item::coal.icon_tile(0).unwrap());
        approx(expected.u0, mesh.vertices[0].u, 1.0e-6);
    }

    #[test]
    fn the_two_item_paths_never_both_claim_the_same_stack() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let stone = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Block(world::Block::stone),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item_icon(&mut mesh, &world_map, stone, 0.0, 0.0);
        assert_eq!(0, mesh.vertices.len());

        let coal = game::ItemEntity::spawn(
            Vec3::ZERO,
            game::ItemStack {
                id: game::ItemId::Item(world::item::Item::coal),
                count: 1,
                meta: 0,
            },
            &mut rand,
        );
        append_item(&mut mesh, &world_map, coal, 0.0);
        assert_eq!(0, mesh.vertices.len());
    }

    #[test]
    fn a_fresh_flame_is_drawn_at_full_white_and_dims_to_the_light_around_it() {
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let mut particle =
            game::Particle::spawn_flame(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);

        let mut fresh = MeshBuilder::default();
        append_particle(&mut fresh, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);
        assert_eq!([255u8, 255, 255, 255], fresh.vertices[0].color);

        particle.age = particle.max_age;
        let mut spent = MeshBuilder::default();
        append_particle(&mut spent, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);
        assert!(spent.vertices[0].color[0] < 255);
    }

    #[test]
    fn a_flame_samples_a_whole_tile_of_the_particle_sheet_not_a_quarter() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        let mut rand = world::JavaRandom::new(0);
        let particle =
            game::Particle::spawn_flame(Vec3::new(8.0, 40.0, 8.0), Vec3::ZERO, &mut rand);
        append_particle(&mut mesh, &world_map, particle, CameraBasis::from_look(0.0, 0.0), 0.0);

        let mut lowest_u: f32 = f32::MAX;
        let mut highest_u: f32 = -f32::MAX;
        for v in &mesh.vertices {
            lowest_u = lowest_u.min(v.u);
            highest_u = highest_u.max(v.u);
        }
        approx(0.999 / 16.0, highest_u - lowest_u, 1.0e-6);
        approx(0.0, lowest_u, 1.0e-6);
    }

    #[test]
    fn a_shaft_on_a_head_part_way_out_reaches_back_far_enough_to_meet_its_base() {
        let mut world_map = world::World::init();
        world_map.create_chunk(0, 0);

        let pos = world::BlockPos::new(0, 4, 0);
        let base_top = pos.y as f32 - world::block::piston_head_depth;

        for progress in [0.0f32, 0.25, 0.5, 0.75] {
            let mut mesh = MeshBuilder::default();
            append_moving_piston(
                &mut mesh,
                &world_map,
                colorizer::UNTINTED,
                pos,
                world::piston::Moving {
                    stored: Block::piston_head,
                    stored_metadata: world::block::piston_facing_value(world::Side::Up),
                    facing: world::Side::Up,
                    extending: true,
                    prev_progress: progress,
                    progress,
                    ..Default::default()
                },
                0.0,
            );

            let mut lowest: f32 = f32::MAX;
            for vertex in &mesh.vertices {
                lowest = lowest.min(vertex.y);
            }
            assert!(lowest <= base_top + 1.0e-5);
        }
    }

    const BIPED_BODY: usize = 0;
    const BIPED_RIGHT_LEG: usize = 1;
    const BIPED_LEFT_LEG: usize = 2;
    const BIPED_RIGHT_ARM: usize = 3;
    const BIPED_LEFT_ARM: usize = 4;

    #[test]
    fn a_pig_zombie_renders_a_whole_biped_standing_on_the_ground_it_was_placed_on() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_pig_zombie(
            &mut mesh,
            &world_map,
            game::PigZombie::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        assert_eq!(6 * 6 * 4, mesh.vertices.len());

        let bounds = mesh_bounds(&mesh);
        approx(64.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
        approx(64.0 + 2.0 + mob_model::LIVING_LIFT, bounds[1][1], 1.0e-5);
    }

    const CREEPER_HEAD: usize = 0;
    const CREEPER_BODY: usize = 1;
    const CREEPER_LEG_FRONT_RIGHT: usize = 2;

    #[test]
    fn a_creeper_renders_a_head_a_body_and_four_legs_standing_on_the_ground() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_creeper(
            &mut mesh,
            &world_map,
            game::Creeper::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        assert_eq!(6 * 6 * 4, mesh.vertices.len());

        let bounds = mesh_bounds(&mesh);
        approx(64.0 + 2.0 / 16.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
        approx(64.0 + 28.0 / 16.0 + mob_model::LIVING_LIFT, bounds[1][1], 1.0e-5);

        let head = part_bounds(&mesh, CREEPER_HEAD);
        let body = part_bounds(&mesh, CREEPER_BODY);
        assert!(head[0][1] >= body[1][1] - 1.0e-5);
    }

    #[test]
    fn a_creeper_about_to_blow_swells_wider_and_flashes_white() {
        let world_map = world::World::init();

        let mut creeper = game::Creeper::spawn(Vec3::ZERO);

        let mut calm = MeshBuilder::default();
        append_creeper(&mut calm, &world_map, creeper, 1.0);

        creeper.fuse = game::Creeper::fuse_ticks;
        creeper.prev_fuse = game::Creeper::fuse_ticks;

        let mut swollen = MeshBuilder::default();
        append_creeper(&mut swollen, &world_map, creeper, 1.0);

        let calm_body = part_bounds(&calm, CREEPER_BODY);
        let swollen_body = part_bounds(&swollen, CREEPER_BODY);
        assert!(
            swollen_body[1][0] - swollen_body[0][0] > calm_body[1][0] - calm_body[0][0]
        );
    }

    #[test]
    fn a_creeper_drawn_on_a_lit_frame_of_its_flash_comes_out_paler() {
        let world_map = world::World::init();

        let mut creeper = game::Creeper::spawn(Vec3::ZERO);

        let mut dark = MeshBuilder::default();
        append_creeper(&mut dark, &world_map, creeper, 1.0);
        approx(0.0, creeper.flash_whitening(1.0), 1.0e-6);

        creeper.fuse = 27;
        creeper.prev_fuse = 27;
        assert!(creeper.flash_whitening(1.0) > 0.0);

        let mut pale = MeshBuilder::default();
        append_creeper(&mut pale, &world_map, creeper, 1.0);

        assert!(pale.vertices[0].color[0] > dark.vertices[0].color[0]);
    }

    #[test]
    fn a_walking_creeper_swings_its_legs_but_keeps_its_body_still() {
        let world_map = world::World::init();

        let mut creeper = game::Creeper::spawn(Vec3::ZERO);

        let mut still = MeshBuilder::default();
        append_creeper(&mut still, &world_map, creeper, 1.0);

        creeper.animal.limb_swing = 1.0;
        creeper.animal.limb_swing_amount = 1.0;
        creeper.animal.prev_limb_swing_amount = 1.0;

        let mut walking = MeshBuilder::default();
        append_creeper(&mut walking, &world_map, creeper, 1.0);

        let still_leg = part_bounds(&still, CREEPER_LEG_FRONT_RIGHT);
        let walking_leg = part_bounds(&walking, CREEPER_LEG_FRONT_RIGHT);
        assert!(walking_leg[1][2] - walking_leg[0][2] > still_leg[1][2] - still_leg[0][2]);

        let still_body = part_bounds(&still, CREEPER_BODY);
        let walking_body = part_bounds(&walking, CREEPER_BODY);
        approx(still_body[1][2], walking_body[1][2], 1.0e-5);
    }

    const SPIDER_HEAD: usize = 0;
    const SPIDER_NECK: usize = 1;
    const SPIDER_BODY: usize = 2;
    const SPIDER_FIRST_LEG: usize = 3;

    #[test]
    fn a_spider_renders_a_head_a_neck_a_body_and_eight_legs() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_spider(
            &mut mesh,
            &world_map,
            game::Spider::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        assert_eq!(11 * 6 * 4, mesh.vertices.len());

        let head = part_bounds(&mesh, SPIDER_HEAD);
        let body = part_bounds(&mesh, SPIDER_BODY);
        assert!(head[1][2] > body[1][2]);

        let body_span = body[1][0] - body[0][0];
        let whole = mesh_bounds(&mesh);
        assert!(whole[1][0] - whole[0][0] > body_span * 2.0);
    }

    #[test]
    fn a_walking_spider_paddles_its_legs_and_a_still_one_holds_them_splayed() {
        let world_map = world::World::init();

        let mut spider = game::Spider::spawn(Vec3::ZERO);

        let mut still = MeshBuilder::default();
        append_spider(&mut still, &world_map, spider, 1.0);

        spider.animal.limb_swing = 1.0;
        spider.animal.limb_swing_amount = 1.0;
        spider.animal.prev_limb_swing_amount = 1.0;

        let mut walking = MeshBuilder::default();
        append_spider(&mut walking, &world_map, spider, 1.0);

        let mut moved: usize = 0;
        for leg in 0..8 {
            let at_rest = part_bounds(&still, SPIDER_FIRST_LEG + leg);
            let striding = part_bounds(&walking, SPIDER_FIRST_LEG + leg);
            if (at_rest[1][1] - striding[1][1]).abs() > 1.0e-4 {
                moved += 1;
            }
        }
        assert_eq!(8, moved);

        let neck_still = part_bounds(&still, SPIDER_NECK);
        let neck_walking = part_bounds(&walking, SPIDER_NECK);
        approx(neck_still[1][1], neck_walking[1][1], 1.0e-5);
    }

    #[test]
    fn the_spiders_legs_mirror_each_other_across_its_body() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_spider(&mut mesh, &world_map, game::Spider::spawn(Vec3::ZERO), 0.0);

        let mut pair: usize = 0;
        while pair < 8 {
            let left = part_bounds(&mesh, SPIDER_FIRST_LEG + pair);
            let right = part_bounds(&mesh, SPIDER_FIRST_LEG + pair + 1);
            approx(-left[0][0], right[1][0], 1.0e-5);
            approx(left[0][1], right[0][1], 1.0e-5);
            pair += 2;
        }
    }

    #[test]
    fn the_spiders_eye_layer_takes_its_own_glow_instead_of_the_worlds_light() {
        let world_map = world::World::init();

        let spider = game::Spider::spawn(Vec3::ZERO);

        let mut body = MeshBuilder::default();
        append_spider(&mut body, &world_map, spider, 0.0);

        let mut eyes = MeshBuilder::default();
        append_spider_eyes(&mut eyes, &world_map, spider, 0.0);

        assert_eq!(body.vertices.len(), eyes.vertices.len());

        let glow: u8 = (spider.eye_glow(&world_map) * 255.0) as u8;
        for (glowing, shaded) in eyes.vertices.iter().zip(body.vertices.iter()) {
            assert_eq!(glow, glowing.color[3]);
            assert_eq!(glowing.color[0], glowing.color[1]);
            assert_eq!(glowing.color[0], glowing.color[2]);
            assert!(glowing.color[0] > shaded.color[0]);
        }

        for (lit, glowing) in body.vertices.iter().zip(eyes.vertices.iter()) {
            approx(lit.x, glowing.x, 1.0e-6);
            approx(lit.y, glowing.y, 1.0e-6);
            approx(lit.z, glowing.z, 1.0e-6);
        }
    }

    #[test]
    fn a_skeleton_is_drawn_thinner_in_the_limbs_than_a_zombie_and_the_same_in_head_and_body() {
        let world_map = world::World::init();

        let mut skeleton = MeshBuilder::default();
        append_skeleton(
            &mut skeleton,
            &world_map,
            game::Skeleton::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        let mut zombie = MeshBuilder::default();
        append_zombie(
            &mut zombie,
            &world_map,
            game::Zombie::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        assert_eq!(6 * 6 * 4, skeleton.vertices.len());

        for limb in [BIPED_RIGHT_ARM, BIPED_LEFT_ARM, BIPED_RIGHT_LEG, BIPED_LEFT_LEG] {
            let thin = part_bounds(&skeleton, limb);
            let thick = part_bounds(&zombie, limb);
            assert!(thin[1][0] - thin[0][0] < thick[1][0] - thick[0][0]);
        }

        for shared in [BIPED_BODY, mob_model::BIPED.head_index] {
            let bony = part_bounds(&skeleton, shared);
            let rotten = part_bounds(&zombie, shared);
            approx(bony[1][0] - bony[0][0], rotten[1][0] - rotten[0][0], 1.0e-5);
        }

        let bounds = mesh_bounds(&skeleton);
        approx(64.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
    }

    #[test]
    fn a_skeleton_holds_its_arms_out_ahead_like_the_zombie_it_is_posed_as() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_skeleton(&mut mesh, &world_map, game::Skeleton::spawn(Vec3::ZERO), 0.0);

        let body = part_bounds(&mesh, BIPED_BODY);
        let right_arm = part_bounds(&mesh, BIPED_RIGHT_ARM);
        let left_arm = part_bounds(&mesh, BIPED_LEFT_ARM);

        assert!(right_arm[1][2] > body[1][2]);
        assert!(left_arm[1][2] > body[1][2]);
    }

    #[test]
    fn a_mirrored_box_keeps_its_corners_and_flips_only_its_texture_across_u() {
        let plain = mob_model::Part {
            box_: mob_model::Box {
                origin: [-1.0, 0.0, -1.0],
                size: [2.0, 12.0, 2.0],
                tex_u: 40.0,
                tex_v: 16.0,
                ..Default::default()
            },
            pivot: [0.0, 0.0, 0.0],
            ..Default::default()
        };
        let mut mirrored = plain;
        mirrored.box_.mirror = true;

        let mut straight = MeshBuilder::default();
        mob_model::append_part(
            &mut straight,
            plain,
            64.0,
            32.0,
            mob_model::Pose {
                position: [0.0, 0.0, 0.0],
                yaw: 0.0,
                ..Default::default()
            },
            Default::default(),
        );

        let mut flipped = MeshBuilder::default();
        mob_model::append_part(
            &mut flipped,
            mirrored,
            64.0,
            32.0,
            mob_model::Pose {
                position: [0.0, 0.0, 0.0],
                yaw: 0.0,
                ..Default::default()
            },
            Default::default(),
        );

        assert_eq!(straight.vertices.len(), flipped.vertices.len());

        let straight_bounds = mesh_bounds(&straight);
        let flipped_bounds = mesh_bounds(&flipped);
        for axis in 0..3 {
            approx(straight_bounds[0][axis], flipped_bounds[0][axis], 1.0e-6);
            approx(straight_bounds[1][axis], flipped_bounds[1][axis], 1.0e-6);
        }

        let mut differs = false;
        for (a, b) in straight.vertices.iter().zip(flipped.vertices.iter()) {
            if a.u != b.u || a.v != b.v {
                differs = true;
            }
        }
        assert!(differs);
    }

    #[test]
    fn a_zombie_is_drawn_the_same_shambling_shape_as_a_pig_zombie() {
        let world_map = world::World::init();

        let mut zombie = MeshBuilder::default();
        append_zombie(
            &mut zombie,
            &world_map,
            game::Zombie::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        let mut pig_zombie = MeshBuilder::default();
        append_pig_zombie(
            &mut pig_zombie,
            &world_map,
            game::PigZombie::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        assert_eq!(6 * 6 * 4, zombie.vertices.len());
        for (shambler, hog) in zombie.vertices.iter().zip(pig_zombie.vertices.iter()) {
            approx(shambler.x, hog.x, 1.0e-6);
            approx(shambler.y, hog.y, 1.0e-6);
            approx(shambler.z, hog.z, 1.0e-6);
        }
    }

    #[test]
    fn a_giant_is_the_zombie_model_blown_up_six_times_about_the_ground_it_stands_on() {
        let world_map = world::World::init();

        let at = Vec3::new(0.0, 64.0, 0.0);

        let mut zombie = MeshBuilder::default();
        append_zombie(&mut zombie, &world_map, game::Zombie::spawn(at), 0.0);

        let mut giant = MeshBuilder::default();
        append_giant(&mut giant, &world_map, game::Giant::spawn(at), 0.0);

        assert_eq!(zombie.vertices.len(), giant.vertices.len());

        let scale: f32 = game::Giant::scale as f32;
        for (small, tall) in zombie.vertices.iter().zip(giant.vertices.iter()) {
            approx(small.x * scale, tall.x, 1.0e-4);
            approx((small.y - at.y as f32) * scale + at.y as f32, tall.y, 1.0e-4);
            approx(small.z * scale, tall.z, 1.0e-4);
            assert_eq!(small.u, tall.u);
            assert_eq!(small.v, tall.v);
        }
    }

    fn vertical_span(mesh: &MeshBuilder) -> (f32, f32) {
        let mut low: f32 = f32::MAX;
        let mut high: f32 = -f32::MAX;
        for vertex in &mesh.vertices {
            low = low.min(vertex.y);
            high = high.max(vertex.y);
        }
        (low, high)
    }

    #[test]
    fn a_giant_towers_over_a_zombie_standing_on_the_same_block() {
        let world_map = world::World::init();

        let at = Vec3::new(0.0, 64.0, 0.0);

        let mut zombie = MeshBuilder::default();
        append_zombie(&mut zombie, &world_map, game::Zombie::spawn(at), 0.0);

        let mut giant = MeshBuilder::default();
        append_giant(&mut giant, &world_map, game::Giant::spawn(at), 0.0);

        let (small_low, small_high) = vertical_span(&zombie);
        let (tall_low, tall_high) = vertical_span(&giant);

        let scale: f32 = game::Giant::scale as f32;
        assert!(tall_low > at.y as f32);
        approx((small_high - small_low) * scale, tall_high - tall_low, 1.0e-4);
        assert!(tall_high - tall_low > game::Giant::height as f32);
    }

    #[test]
    fn a_pig_zombie_holds_both_arms_out_ahead_of_its_body() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_pig_zombie(
            &mut mesh,
            &world_map,
            game::PigZombie::spawn(Vec3::ZERO),
            0.0,
        );

        let body = part_bounds(&mesh, BIPED_BODY);
        let right_arm = part_bounds(&mesh, BIPED_RIGHT_ARM);
        let left_arm = part_bounds(&mesh, BIPED_LEFT_ARM);

        assert!(right_arm[1][2] > body[1][2]);
        assert!(left_arm[1][2] > body[1][2]);
        assert!(right_arm[1][0] < left_arm[0][0]);
    }

    #[test]
    fn a_pig_zombies_outstretched_arms_sway_apart_as_it_ages() {
        let world_map = world::World::init();

        let mut pig_zombie = game::PigZombie::spawn(Vec3::ZERO);

        let mut young = MeshBuilder::default();
        append_pig_zombie(&mut young, &world_map, pig_zombie, 0.0);

        pig_zombie.ticks_existed = 20;

        let mut older = MeshBuilder::default();
        append_pig_zombie(&mut older, &world_map, pig_zombie, 0.0);

        assert!(part_bounds(&young, BIPED_RIGHT_ARM)[0][0] != part_bounds(&older, BIPED_RIGHT_ARM)[0][0]);
        assert!(part_bounds(&young, BIPED_LEFT_ARM)[0][0] != part_bounds(&older, BIPED_LEFT_ARM)[0][0]);
    }

    #[test]
    fn a_walking_pig_zombie_swings_its_legs_but_keeps_its_arms_reaching_forward() {
        let world_map = world::World::init();

        let mut pig_zombie = game::PigZombie::spawn(Vec3::ZERO);

        let mut still = MeshBuilder::default();
        append_pig_zombie(&mut still, &world_map, pig_zombie, 1.0);

        pig_zombie.animal.limb_swing = 1.0;
        pig_zombie.animal.limb_swing_amount = 1.0;
        pig_zombie.animal.prev_limb_swing_amount = 1.0;

        let mut walking = MeshBuilder::default();
        append_pig_zombie(&mut walking, &world_map, pig_zombie, 1.0);

        let still_right = part_bounds(&still, BIPED_RIGHT_LEG);
        let still_left = part_bounds(&still, BIPED_LEFT_LEG);
        let walking_right = part_bounds(&walking, BIPED_RIGHT_LEG);
        let walking_left = part_bounds(&walking, BIPED_LEFT_LEG);

        let ahead = (walking_right[1][2] - still_right[1][2])
            .max(walking_left[1][2] - still_left[1][2]);
        let behind = (walking_right[0][2] - still_right[0][2])
            .min(walking_left[0][2] - still_left[0][2]);
        assert!(ahead > 0.1);
        assert!(behind < -0.1);

        let still_arm = part_bounds(&still, BIPED_RIGHT_ARM);
        let walking_arm = part_bounds(&walking, BIPED_RIGHT_ARM);
        approx(still_arm[1][2], walking_arm[1][2], 1.0e-5);
    }

    const WOLF_HEAD: usize = 0;
    const WOLF_BODY: usize = 1;
    const WOLF_LEG_BACK_RIGHT: usize = 2;
    const WOLF_LEG_BACK_LEFT: usize = 3;
    const WOLF_LEG_FRONT_RIGHT: usize = 4;
    const WOLF_LEG_FRONT_LEFT: usize = 5;
    const WOLF_EAR_RIGHT: usize = 6;
    const WOLF_EAR_LEFT: usize = 7;
    const WOLF_SNOUT: usize = 8;
    const WOLF_TAIL: usize = 9;
    const WOLF_MANE: usize = 10;

    #[test]
    fn a_wolf_renders_head_body_four_legs_two_ears_snout_tail_and_mane_standing_on_its_feet() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_wolf(
            &mut mesh,
            &world_map,
            game::Wolf::spawn(Vec3::new(0.0, 64.0, 0.0)),
            0.0,
        );

        assert_eq!(11 * 6 * 4, mesh.vertices.len());

        let bounds = mesh_bounds(&mesh);
        approx(64.0 + mob_model::LIVING_LIFT, bounds[0][1], 1.0e-5);
        assert!(bounds[1][1] > 64.0 + game::Wolf::height as f32);
    }

    #[test]
    fn the_wolfs_snout_and_ears_sit_on_the_head_ahead_of_and_above_it() {
        let mut mesh = MeshBuilder::default();
        let world_map = world::World::init();

        append_wolf(&mut mesh, &world_map, game::Wolf::spawn(Vec3::ZERO), 0.0);

        let head = part_bounds(&mesh, WOLF_HEAD);
        let snout = part_bounds(&mesh, WOLF_SNOUT);
        let right_ear = part_bounds(&mesh, WOLF_EAR_RIGHT);
        let left_ear = part_bounds(&mesh, WOLF_EAR_LEFT);

        assert!(snout[1][2] > head[1][2]);
        assert!(right_ear[0][1] >= head[1][1] - 1.0e-5);
        assert!(left_ear[0][1] >= head[1][1] - 1.0e-5);
        assert!(right_ear[1][0] < left_ear[0][0]);
    }

    #[test]
    fn a_walking_wolf_swings_diagonal_legs_together_and_wags_its_tail() {
        let world_map = world::World::init();

        let mut wolf = game::Wolf::spawn(Vec3::ZERO);

        let mut still = MeshBuilder::default();
        append_wolf(&mut still, &world_map, wolf, 1.0);

        wolf.animal.limb_swing = 1.0;
        wolf.animal.limb_swing_amount = 1.0;
        wolf.animal.prev_limb_swing_amount = 1.0;

        let mut walking = MeshBuilder::default();
        append_wolf(&mut walking, &world_map, wolf, 1.0);

        let mut reach: [f32; 4] = [0.0; 4];
        for (leg, part) in [
            WOLF_LEG_BACK_RIGHT,
            WOLF_LEG_BACK_LEFT,
            WOLF_LEG_FRONT_RIGHT,
            WOLF_LEG_FRONT_LEFT,
        ]
        .into_iter()
        .enumerate()
        {
            reach[leg] = part_bounds(&walking, part)[1][2] + mob_model::WOLF.parts[part].pivot[2] / 16.0;
        }

        assert!(reach[0] != reach[1]);
        approx(reach[0], reach[3], 1.0e-5);
        approx(reach[1], reach[2], 1.0e-5);

        assert!(part_bounds(&walking, WOLF_TAIL)[1][0] != part_bounds(&still, WOLF_TAIL)[1][0]);
    }

    #[test]
    fn an_angry_wolf_holds_its_tail_up_and_still() {
        let world_map = world::World::init();

        let mut wolf = game::Wolf::spawn(Vec3::ZERO);
        wolf.animal.limb_swing = 1.0;
        wolf.animal.limb_swing_amount = 1.0;
        wolf.animal.prev_limb_swing_amount = 1.0;

        let mut calm = MeshBuilder::default();
        append_wolf(&mut calm, &world_map, wolf, 1.0);

        wolf.angry = true;
        let mut raised = MeshBuilder::default();
        append_wolf(&mut raised, &world_map, wolf, 1.0);

        assert!(part_bounds(&raised, WOLF_TAIL)[1][1] > part_bounds(&calm, WOLF_TAIL)[1][1]);
    }

    #[test]
    fn a_sitting_wolf_drops_its_hindquarters_and_folds_its_front_legs_under_it() {
        let world_map = world::World::init();

        let mut wolf = game::Wolf::spawn(Vec3::ZERO);

        let mut standing = MeshBuilder::default();
        append_wolf(&mut standing, &world_map, wolf, 0.0);

        wolf.sitting = true;
        let mut seated = MeshBuilder::default();
        append_wolf(&mut seated, &world_map, wolf, 0.0);

        assert!(part_bounds(&seated, WOLF_BODY)[0][1] < part_bounds(&standing, WOLF_BODY)[0][1]);
        assert!(part_bounds(&seated, WOLF_TAIL)[0][1] < part_bounds(&standing, WOLF_TAIL)[0][1]);
        assert!(part_bounds(&seated, WOLF_MANE)[1][1] < part_bounds(&standing, WOLF_MANE)[1][1]);
        assert!(
            part_bounds(&seated, WOLF_LEG_BACK_RIGHT)[0][2]
                > part_bounds(&standing, WOLF_LEG_BACK_RIGHT)[0][2]
        );
    }

    #[test]
    fn an_interested_wolf_tips_its_whole_head_ears_and_snout_the_same_way() {
        let world_map = world::World::init();

        let mut wolf = game::Wolf::spawn(Vec3::ZERO);

        let mut level = MeshBuilder::default();
        append_wolf(&mut level, &world_map, wolf, 1.0);

        wolf.interest = 1.0;
        wolf.prev_interest = 1.0;
        assert!(wolf.interested_angle(1.0) > 0.0);

        let mut tilted = MeshBuilder::default();
        append_wolf(&mut tilted, &world_map, wolf, 1.0);

        for part in [WOLF_HEAD, WOLF_EAR_RIGHT, WOLF_EAR_LEFT, WOLF_SNOUT] {
            assert!(part_bounds(&tilted, part)[0][0] != part_bounds(&level, part)[0][0]);
        }
        approx(
            part_bounds(&tilted, WOLF_BODY)[0][0],
            part_bounds(&level, WOLF_BODY)[0][0],
            1.0e-6,
        );
    }

    #[test]
    fn a_shaking_wolf_is_drawn_dimmer_than_a_dry_one() {
        let mut world_map = world::testing::flat_world(1);
        world::light::relight_chunk(&mut world_map, 0, 0);

        let mut wolf = game::Wolf::spawn(Vec3::new(8.5, 1.0, 8.5));

        let mut dry = MeshBuilder::default();
        append_wolf(&mut dry, &world_map, wolf, 0.0);

        wolf.shaking = true;
        let mut wet = MeshBuilder::default();
        append_wolf(&mut wet, &world_map, wolf, 0.0);

        assert!(wet.vertices[0].color[0] < dry.vertices[0].color[0]);
    }

    #[test]
    fn a_burning_entity_is_wrapped_in_a_stack_of_tapering_flame_billboards() {
        let mut mesh = MeshBuilder::default();

        let base = game::Entity::init(Vec3::new(0.0, 64.0, 0.0), game::Skeleton::width, game::Skeleton::height);
        append_entity_fire(&mut mesh, base, CameraBasis::from_look(0.0, 0.0), 0.0);

        let scale: f32 = game::Skeleton::width as f32 * fire_overlay_spread;
        let mut layers: usize = 0;
        let mut left: f32 = game::Skeleton::height as f32 / scale;
        while left > 0.0 {
            left -= fire_overlay_rise;
            layers += 1;
        }
        assert_eq!(layers * 4, mesh.vertices.len());

        let mut lowest: f32 = f32::MAX;
        let mut previous: f32 = f32::MAX;
        for layer in 0..layers {
            let corners = &mesh.vertices[layer * 4..layer * 4 + 4];
            let mut width: f32 = 0.0;
            for corner in corners {
                width = width.max(corner.x.abs());
                lowest = lowest.min(corner.y);
            }
            assert!(width < previous);
            previous = width;
        }
        approx(64.0, lowest, 1.0e-5);
    }

    #[test]
    fn a_skeletons_bow_is_drawn_in_its_right_hand() {
        let world_map = world::testing::flat_world(64);

        let skeleton = game::Skeleton::spawn(Vec3::new(8.5, 64.0, 8.5));

        let mut mesh = MeshBuilder::default();
        append_skeleton_bow(&mut mesh, &world_map, skeleton, 0.0);

        let quads = 2 + 4 * held_item::sprite_slices;
        assert_eq!(quads as usize * 4, mesh.vertices.len());

        let mut centre: [f32; 3] = [0.0, 0.0, 0.0];
        for vertex in &mesh.vertices {
            centre[0] += vertex.x;
            centre[1] += vertex.y;
            centre[2] += vertex.z;
        }
        let count: f32 = mesh.vertices.len() as f32;
        for axis in &mut centre {
            *axis /= count;
        }

        let parts = zombie_shaped_parts(skeleton.animal, mob_model::SKELETON, 0.0, 0.0);
        let hand = mob_model::posed_point(
            parts[mob_model::RIGHT_ARM_INDEX],
            animal_pose(&mesh, skeleton.animal, 0.0, [1.0, 1.0, 1.0]),
            [-1.0, 10.0, 0.0],
        );

        for axis in 0..3 {
            assert!((centre[axis] - hand[axis]).abs() < 0.4);
        }
    }

    #[test]
    fn a_sleeping_player_lies_along_the_bed_the_way_rotate_corpse_turns_them() {
        let lying = [
            [0.0f32, 0.0, 1.0],
            [-1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0],
            [1.0, 0.0, 0.0],
        ];

        for (facing, along) in [0u8, 1, 2, 3].into_iter().zip(lying) {
            let mut world_map = world::testing::flat_world(64);

            let step = world::block::bed_step(facing);
            world_map.set_block(world::BlockPos::new(8, 64, 8), Block::bed);
            world_map.set_block_metadata(
                world::BlockPos::new(8, 64, 8),
                facing | world::block::bed_pillow_bit,
            );
            world_map.set_block(world::BlockPos::new(8 - step[0], 64, 8 - step[1]), Block::bed);
            world_map.set_block_metadata(world::BlockPos::new(8 - step[0], 64, 8 - step[1]), facing);

            let mut player = game::Player::spawn(Vec3::new(8.5, 64.0, 8.5));
            player.lay_in_bed(&world_map, world::BlockPos::new(8, 64, 8));
            player.base.prev_position = player.base.position;

            let reach = sleeping_head_offset(&world_map, player);
            let length =
                (reach[0] * reach[0] + reach[1] * reach[1] + reach[2] * reach[2]).sqrt();
            assert!(length > 0.5);

            assert!(reach[1].abs() < 0.5);
            assert!(reach[0] / length * along[0] + reach[2] / length * along[2] > 0.8);
        }
    }

    #[test]
    fn a_pumpkin_worn_on_the_head_is_a_cube_over_the_face_carved_side_forward() {
        let world_map = world::testing::flat_world(64);

        let mut player = game::Player::spawn(Vec3::new(8.5, 64.0, 8.5));
        player.base.prev_position = player.base.position;

        let mut mesh = MeshBuilder::default();
        append_player_head_block(&mut mesh, &world_map, player, false, 0.0, Block::pumpkin);

        assert_eq!(6 * 4, mesh.vertices.len());

        let bounds = part_bounds(&mesh, 0);
        let side = head_block_size * player_scale;
        approx(side, bounds[1][0] - bounds[0][0], 1.0e-5);
        approx(side, bounds[1][1] - bounds[0][1], 1.0e-5);
        approx(side, bounds[1][2] - bounds[0][2], 1.0e-5);

        assert!(bounds[0][1] > 64.0 + 1.25);
        assert!(bounds[1][1] < 64.0 + 2.0);

        let mut carved: usize = 0;
        for quad in 0..6 {
            if quad_tile(&mesh, quad) != 119 {
                continue;
            }
            carved += 1;
            for vertex in &mesh.vertices[quad * 4..quad * 4 + 4] {
                approx(bounds[1][2], vertex.z, 1.0e-5);
            }
        }
        assert_eq!(1, carved);
    }

    #[test]
    fn a_ghast_is_a_body_cube_with_nine_tentacles_hanging_under_it() {
        let world_map = world::World::init();

        let mut mesh = MeshBuilder::default();

        let ghast = game::Ghast::spawn(Vec3::new(0.0, 64.0, 0.0));
        append_ghast(&mut mesh, &world_map, ghast, 0.0);

        assert_eq!(10 * 6 * 4, mesh.vertices.len());

        let body = part_bounds(&mesh, 0);
        let ghast_lift = mob_model::LIVING_LIFT * ghast_scale(ghast, 0.0)[1];
        approx(4.5, body[1][0] - body[0][0], 1.0e-5);
        approx(4.5, body[1][1] - body[0][1], 1.0e-5);
        approx(66.25 + ghast_lift, body[0][1], 1.0e-5);

        for tentacle in 1..10 {
            let bounds = part_bounds(&mesh, tentacle);
            assert!(bounds[0][1] < body[0][1]);
            assert!(bounds[1][1] < body[0][1] + 0.5);
            assert!(bounds[0][0] > body[0][0] && bounds[1][0] < body[1][0]);
        }

        for row in 0..3 {
            let first = part_bounds(&mesh, 1 + row * 3);
            let middle = part_bounds(&mesh, 2 + row * 3);
            let last = part_bounds(&mesh, 3 + row * 3);
            assert!(first[0][0] < middle[0][0] && middle[0][0] < last[0][0]);
            if row > 0 {
                let previous = part_bounds(&mesh, row * 3 - 2);
                assert!(previous[0][2] > first[0][2]);
            }
        }
    }

    #[test]
    fn a_ghast_puffs_wider_and_shorter_while_it_charges_and_rounds_out_again_once_it_has_fired() {
        let mut ghast = game::Ghast::spawn(Vec3::new(0.0, 64.0, 0.0));

        let resting = ghast_scale(ghast, 0.0);
        approx(4.5, resting[0], 1.0e-5);
        approx(4.5, resting[1], 1.0e-5);
        approx(4.5, resting[2], 1.0e-5);

        ghast.prev_attack_counter = game::Ghast::fire_at;
        ghast.attack_counter = game::Ghast::fire_at;
        let charged = ghast_scale(ghast, 0.0);
        approx(5.5, charged[0], 1.0e-5);
        approx(25.0 / 6.0, charged[1], 1.0e-5);
        assert_eq!(charged[0], charged[2]);

        ghast.prev_attack_counter = game::Ghast::reload_at;
        ghast.attack_counter = game::Ghast::reload_at;
        assert_eq!(resting, ghast_scale(ghast, 0.0));
    }

    #[test]
    fn a_ghasts_tentacles_sway_with_its_age_while_its_body_holds_still() {
        let world_map = world::World::init();

        let mut young = MeshBuilder::default();
        let mut older = MeshBuilder::default();

        let mut ghast = game::Ghast::spawn(Vec3::new(0.0, 64.0, 0.0));
        append_ghast(&mut young, &world_map, ghast, 0.0);
        ghast.ticks_existed = 7;
        append_ghast(&mut older, &world_map, ghast, 0.0);

        for (still, swaying) in part_vertices(&young, 0)
            .iter()
            .zip(part_vertices(&older, 0).iter())
        {
            approx(still.z, swaying.z, 1.0e-6);
        }

        let mut moved = false;
        for (before, after) in part_vertices(&young, 1)
            .iter()
            .zip(part_vertices(&older, 1).iter())
        {
            if (before.z - after.z).abs() > 1.0e-3 {
                moved = true;
            }
        }
        assert!(moved);
    }
}