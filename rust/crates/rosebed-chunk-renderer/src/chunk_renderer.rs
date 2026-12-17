//! Port of `src/render/ChunkRenderer.zig`.
//!
//! Owns the GPU meshes of loaded chunks, tracks which chunks need remeshing and
//! draws them in two passes: opaque geometry with optional occlusion queries,
//! then translucent geometry sorted back to front.
//!
//! The port follows the rest of the Rust port where Rust differs:
//! - the GL entry points come from the workspace [`rosebed_gl::Gl`] trait,
//!   threaded through as `&mut dyn Gl`;
//! - allocation failures abort; the real mesher is infallible, so
//!   [`ChunkRenderer::flush`]'s [`chunk_mesher::BuildError`] is never produced
//!   (the `Result` is kept for its callers);
//! - `std.AutoHashMapUnmanaged` becomes [`HashMap`]/[`HashSet`];
//! - Zig's explicit `deinit` calls become drops where the original only frees
//!   memory.
//!
//! Only the rebuild-deadline clock is still adapted, marked `PORT-STUB:` with
//! the exact reason.

use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use rosebed_chunk::chunk::{HEIGHT, WIDTH};
use rosebed_core::math::Frustum;
use rosebed_gl::constants::{ANY_SAMPLES_PASSED, FALSE, QUERY_RESULT, QUERY_RESULT_AVAILABLE, TRUE};
use rosebed_gl::{GLenum, GLsizei, GLuint, Gl};
use rosebed_render_core::mesh_builder::MeshBuilder;
use rosebed_render_gl::colorizer::Colorizer;
use rosebed_render_gl::shader::{Shader, Uniform};
use rosebed_world::world::{ChunkCoord, World};

use crate::gpu_mesh::GpuMesh;

// PORT-STUB: `sdl3.timer.getNanosecondsSinceInit` is only compiled in
// `rosebed-sdl3` with its `runtime` feature, which requires linking SDL3; the
// workspace default is `no-link`, so this crate cannot call it. The pure-Rust
// epoch clock (`rosebed_sdl3::time::Time::get_current`) keeps the deadline
// comparisons in [`ChunkRenderer::flush`] working when the caller derives its
// deadline from the same clock (as the tests do), but it is not SDL's tick
// epoch: a runtime caller passing an SDL-based deadline (rosebed-client-app
// does) always sees it as past, so distant rebuilds stay capped at the batch
// size instead of spending the frame budget.
fn now_ns() -> u64 {
    rosebed_sdl3::time::Time::get_current()
        .map(|time| time.value as u64)
        .unwrap_or(0)
}

// The mesher is the real workspace port: it already takes `rosebed-world`'s
// `World`, `rosebed-chunk`'s `Chunk` and `rosebed-render-gl`'s `Colorizer`, so
// the renderer calls it directly.
pub mod chunk_mesher {
    pub use rosebed_chunk_mesher::chunk_mesher::{Mesh, Options, build_into};

    /// The error type of [`ChunkRenderer::flush`], kept for its callers.
    /// `build_into` is infallible in the Rust port: allocation failures abort,
    /// and Zig's `NoSuchCorner` only occurs in the mesher's own test helper,
    /// so no value of this type is ever produced.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum BuildError {
        NoSuchCorner,
    }
}

const QUERY_TARGET: GLenum = ANY_SAMPLES_PASSED;

const DISTANT_REBUILDS_PER_BATCH: usize = 2;
const MAX_REBUILDS_PER_FLUSH: usize = 64;
const IMMEDIATE_REBUILD_DISTANCE: f32 = 16.0;

const FIRST_QUERY_BATCH: usize = 16;
const QUERY_BOX_MARGIN: f32 = 6.0;
const QUERY_STAGGER_DISTANCE: f32 = 128.0;
const INDICES_PER_QUERY_BOX: usize = 36;
const QUERY_BOX_FACES: [[[u8; 3]; 4]; 6] = [
    [[1, 0, 0], [1, 0, 1], [0, 0, 1], [0, 0, 0]],
    [[1, 1, 1], [1, 1, 0], [0, 1, 0], [0, 1, 1]],
    [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
    [[1, 0, 1], [1, 1, 1], [0, 1, 1], [0, 0, 1]],
    [[0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0]],
    [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]],
];

type CoordSet = HashSet<ChunkCoord>;
type MeshMap = HashMap<ChunkCoord, ChunkMeshes>;

/// The GPU meshes and occlusion state of one chunk.
#[derive(Debug)]
pub struct ChunkMeshes {
    pub solid: GpuMesh,
    pub translucent: GpuMesh,
    pub query: GLuint,
    pub visible: bool,
    pub waiting: bool,
}

impl Default for ChunkMeshes {
    fn default() -> Self {
        ChunkMeshes {
            solid: GpuMesh::default(),
            translucent: GpuMesh::default(),
            query: 0,
            visible: true,
            waiting: false,
        }
    }
}

impl ChunkMeshes {
    fn draws_nothing(&self) -> bool {
        self.solid.index_count == 0 && self.translucent.index_count == 0
    }

    fn deinit(&self, gl: &mut dyn Gl) {
        self.solid.deinit(gl);
        self.translucent.deinit(gl);
        if self.query != 0 {
            gl.delete_queries(std::slice::from_ref(&self.query));
        }
    }
}

/// The camera position the renderer measures chunks from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    min: [f32; 3],
    max: [f32; 3],
}

#[derive(Default)]
pub struct ChunkRenderer {
    pub meshes: MeshMap,
    pub dirty: CoordSet,
    pub scratch: chunk_mesher::Mesh,
}

impl std::fmt::Debug for ChunkRenderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // `chunk_mesher::Mesh` has no Debug impl; the scratch buffers are not
        // interesting, so they are left out.
        f.debug_struct("ChunkRenderer")
            .field("meshes", &self.meshes)
            .field("dirty", &self.dirty)
            .finish_non_exhaustive()
    }
}

impl ChunkRenderer {
    /// `ChunkRenderer.deinit`: releases every GPU mesh, then the maps and the
    /// scratch buffers.
    pub fn deinit(&mut self, gl: &mut dyn Gl) {
        for mesh in self.meshes.values() {
            mesh.deinit(gl);
        }
        self.meshes.clear();
        self.dirty.clear();
        self.scratch.deinit();
    }

    /// `ChunkRenderer.loadedCount`.
    pub fn loaded_count(&self) -> usize {
        self.meshes.len()
    }

    /// `ChunkRenderer.hasMesh`.
    pub fn has_mesh(&self, chunk_x: i32, chunk_z: i32) -> bool {
        self.meshes.contains_key(&ChunkCoord {
            x: chunk_x,
            z: chunk_z,
        })
    }

    /// `ChunkRenderer.markAllDirty`.
    pub fn mark_all_dirty(&mut self) {
        for coord in self.meshes.keys() {
            self.dirty.insert(*coord);
        }
    }

    /// `ChunkRenderer.markDirty`.
    pub fn mark_dirty(&mut self, chunk_x: i32, chunk_z: i32) {
        self.dirty.insert(ChunkCoord {
            x: chunk_x,
            z: chunk_z,
        });
    }

    /// `ChunkRenderer.markBlockDirty`: also dirties the neighbouring chunks a
    /// block on a chunk border (or corner) is meshed into.
    pub fn mark_block_dirty(&mut self, x: i32, z: i32) {
        let width = WIDTH as i32;
        let chunk_x = x.div_euclid(width);
        let chunk_z = z.div_euclid(width);
        let offset_x = seam_offset(x.rem_euclid(width));
        let offset_z = seam_offset(z.rem_euclid(width));

        self.mark_dirty(chunk_x, chunk_z);
        if offset_x != 0 {
            self.mark_dirty(chunk_x + offset_x, chunk_z);
        }
        if offset_z != 0 {
            self.mark_dirty(chunk_x, chunk_z + offset_z);
        }
        if offset_x != 0 && offset_z != 0 {
            self.mark_dirty(chunk_x + offset_x, chunk_z + offset_z);
        }
    }

    /// `ChunkRenderer.flush`: remesh the dirty chunks nearest to the eye first,
    /// at most [`MAX_REBUILDS_PER_FLUSH`] attempts and, past the immediate
    /// radius, at most [`DISTANT_REBUILDS_PER_BATCH`] rebuilds per call unless
    /// the deadline has not been reached.
    pub fn flush(
        &mut self,
        gl: &mut dyn Gl,
        world_map: &World,
        colorizer: &Colorizer<'_>,
        options: chunk_mesher::Options,
        eye_x: f64,
        eye_z: f64,
        deadline_ns: u64,
    ) -> Result<u32, chunk_mesher::BuildError> {
        if self.dirty.is_empty() {
            return Ok(0);
        }

        let width = WIDTH as f64;
        let mut pending: Vec<Pending> = Vec::with_capacity(self.dirty.len());
        for coord in &self.dirty {
            let center_x = (f64::from(coord.x) + 0.5) * width;
            let center_z = (f64::from(coord.z) + 0.5) * width;
            let dx = center_x - eye_x;
            let dz = center_z - eye_z;
            pending.push(Pending {
                coord: *coord,
                distance: dx * dx + dz * dz,
            });
        }
        pending.sort_by(|a, b| {
            a.distance
                .partial_cmp(&b.distance)
                .unwrap_or(Ordering::Equal)
        });

        let mut rebuilt: u32 = 0;
        let mut attempts: usize = 0;
        let mut distant: usize = 0;

        for entry in &pending {
            if entry.distance > f64::from(IMMEDIATE_REBUILD_DISTANCE * IMMEDIATE_REBUILD_DISTANCE)
            {
                if attempts == MAX_REBUILDS_PER_FLUSH {
                    break;
                }
                if distant >= DISTANT_REBUILDS_PER_BATCH
                    && (deadline_ns == 0 || now_ns() >= deadline_ns)
                {
                    break;
                }
                distant += 1;
            }
            attempts += 1;
            self.dirty.remove(&entry.coord);

            let Some(chunk) = world_map.get_chunk(entry.coord.x, entry.coord.z) else {
                continue;
            };

            chunk_mesher::build_into(&mut self.scratch, world_map, chunk, colorizer, options);

            match self.meshes.entry(entry.coord) {
                Entry::Occupied(mut slot) => {
                    let existing = slot.get_mut();
                    existing.solid.deinit(gl);
                    existing.translucent.deinit(gl);
                    existing.solid = GpuMesh::upload(gl, &self.scratch.solid);
                    existing.translucent = GpuMesh::upload(gl, &self.scratch.translucent);
                }
                Entry::Vacant(slot) => {
                    let solid = GpuMesh::upload(gl, &self.scratch.solid);
                    let translucent = GpuMesh::upload(gl, &self.scratch.translucent);
                    slot.insert(ChunkMeshes {
                        solid,
                        translucent,
                        ..ChunkMeshes::default()
                    });
                }
            }
            rebuilt += 1;
        }

        Ok(rebuilt)
    }

    /// `ChunkRenderer.drawSolid`: draw the opaque meshes. With `occlusion`,
    /// chunks are sorted near to far, tested with sample queries and only
    /// drawn when the previous frame's query saw samples.
    pub fn draw_solid(
        &mut self,
        gl: &mut dyn Gl,
        shader: &Shader,
        frustum: &Frustum,
        eye: Eye,
        occlusion: bool,
        frame: u64,
    ) -> u32 {
        if !occlusion {
            let mut drawn: u32 = 0;
            for (coord, meshes) in self.meshes.iter_mut() {
                meshes.visible = true;
                if meshes.solid.index_count == 0 {
                    continue;
                }
                let bounds = chunk_bounds(*coord, eye);
                if !frustum.contains_box(bounds.min, bounds.max) {
                    continue;
                }
                shader.set_vec3(gl, Uniform::UModelOffset, chunk_offset(*coord, eye));
                meshes.solid.draw(gl);
                drawn += 1;
            }
            shader.set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
            return drawn;
        }

        let mut sorted: Vec<Sorted<'_>> = Vec::with_capacity(self.meshes.len());
        for (coord, meshes) in self.meshes.iter_mut() {
            if meshes.draws_nothing() {
                continue;
            }
            let bounds = chunk_bounds(*coord, eye);
            let dx = (bounds.min[0] + bounds.max[0]) / 2.0;
            let dy = (bounds.min[1] + bounds.max[1]) / 2.0;
            let dz = (bounds.min[2] + bounds.max[2]) / 2.0;
            sorted.push(Sorted {
                meshes,
                coord: *coord,
                offset: bounds.min,
                distance: dx * dx + dy * dy + dz * dz,
                in_frustum: frustum.contains_box(bounds.min, bounds.max),
            });
        }
        sorted.sort_by(|a, b| {
            a.distance
                .partial_cmp(&b.distance)
                .unwrap_or(Ordering::Equal)
        });

        for entry in &mut sorted {
            if !entry.in_frustum {
                entry.meshes.visible = true;
            }
        }

        let mut end: usize = FIRST_QUERY_BATCH.min(sorted.len());
        read_query_results(gl, &mut sorted[0..end]);
        for entry in &mut sorted[0..end] {
            entry.meshes.visible = true;
        }
        let mut drawn = draw_visible(gl, shader, &sorted[0..end]);

        while end < sorted.len() {
            let start = end;
            end = (end * 2).min(sorted.len());
            read_query_results(gl, &mut sorted[start..end]);
            issue_queries(gl, shader, &mut sorted[start..end], start, frame, eye);
            drawn += draw_visible(gl, shader, &sorted[start..end]);
        }
        shader.set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
        drawn
    }

    /// `ChunkRenderer.drawTranslucent`: draw the visible translucent meshes
    /// farthest first so blending stays order-independent of the map order.
    pub fn draw_translucent(
        &self,
        gl: &mut dyn Gl,
        shader: &Shader,
        frustum: &Frustum,
        eye: Eye,
    ) {
        struct Ordered {
            distance: f64,
            offset: [f32; 3],
            mesh: GpuMesh,
        }

        let mut ordered: Vec<Ordered> = Vec::new();

        let width = WIDTH as f64;
        for (coord, meshes) in &self.meshes {
            if meshes.translucent.index_count == 0 {
                continue;
            }
            if !meshes.visible {
                continue;
            }
            let bounds = chunk_bounds(*coord, eye);
            if !frustum.contains_box(bounds.min, bounds.max) {
                continue;
            }
            let center_x = (f64::from(coord.x) + 0.5) * width;
            let center_z = (f64::from(coord.z) + 0.5) * width;
            let dx = center_x - eye.x;
            let dz = center_z - eye.z;
            ordered.push(Ordered {
                distance: dx * dx + dz * dz,
                offset: chunk_offset(*coord, eye),
                mesh: meshes.translucent,
            });
        }

        ordered.sort_by(|a, b| {
            b.distance
                .partial_cmp(&a.distance)
                .unwrap_or(Ordering::Equal)
        });
        for entry in &ordered {
            shader.set_vec3(gl, Uniform::UModelOffset, entry.offset);
            entry.mesh.draw(gl);
        }
        shader.set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    }
}

/// `ChunkRenderer.radiusFor`: how many chunks around the player the render
/// distance loads. Zig's `u5` render distance becomes a `u8`; only `0..=3`
/// are meaningful because `3 - render_distance` must not underflow.
pub fn radius_for(render_distance: u8) -> i32 {
    let shift = 3u32.wrapping_sub(u32::from(render_distance));
    let diameter = (64i32.wrapping_shl(shift)).min(400);
    diameter / (2 * WIDTH as i32)
}

fn seam_offset(local: i32) -> i32 {
    if local == 0 {
        return -1;
    }
    if local == WIDTH as i32 - 1 {
        return 1;
    }
    0
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    coord: ChunkCoord,
    distance: f64,
}

struct Sorted<'a> {
    meshes: &'a mut ChunkMeshes,
    coord: ChunkCoord,
    offset: [f32; 3],
    distance: f32,
    in_frustum: bool,
}

fn chunk_offset(coord: ChunkCoord, eye: Eye) -> [f32; 3] {
    let width = WIDTH as f64;
    [
        (f64::from(coord.x) * width - eye.x) as f32,
        (-eye.y) as f32,
        (f64::from(coord.z) * width - eye.z) as f32,
    ]
}

fn chunk_bounds(coord: ChunkCoord, eye: Eye) -> Bounds {
    let width = WIDTH as f32;
    let height = HEIGHT as f32;
    let offset = chunk_offset(coord, eye);
    Bounds {
        min: offset,
        max: [offset[0] + width, offset[1] + height, offset[2] + width],
    }
}

fn append_query_box(mesh: &mut MeshBuilder, coord: ChunkCoord, eye: Eye) {
    let bounds = chunk_bounds(coord, eye);
    let corner = [
        [
            bounds.min[0] - QUERY_BOX_MARGIN,
            bounds.min[1] - QUERY_BOX_MARGIN,
            bounds.min[2] - QUERY_BOX_MARGIN,
        ],
        [
            bounds.max[0] + QUERY_BOX_MARGIN,
            bounds.max[1] + QUERY_BOX_MARGIN,
            bounds.max[2] + QUERY_BOX_MARGIN,
        ],
    ];
    for face in QUERY_BOX_FACES {
        let mut positions: [[f32; 3]; 4] = [[0.0; 3]; 4];
        for (i, pick) in face.iter().enumerate() {
            positions[i] = [
                corner[pick[0] as usize][0],
                corner[pick[1] as usize][1],
                corner[pick[2] as usize][2],
            ];
        }
        mesh.quad(positions, [[0.0, 0.0]; 4], [255, 255, 255, 255]);
    }
}

fn read_query_results(gl: &mut dyn Gl, entries: &mut [Sorted<'_>]) {
    for entry in entries {
        if !entry.meshes.waiting {
            continue;
        }
        let mut available: GLuint = 0;
        gl.get_query_object_uiv(entry.meshes.query, QUERY_RESULT_AVAILABLE, &mut available);
        if available == 0 {
            continue;
        }
        entry.meshes.waiting = false;
        let mut samples: GLuint = 0;
        gl.get_query_object_uiv(entry.meshes.query, QUERY_RESULT, &mut samples);
        entry.meshes.visible = samples != 0;
    }
}

fn issue_queries(
    gl: &mut dyn Gl,
    shader: &Shader,
    entries: &mut [Sorted<'_>],
    offset: usize,
    frame: u64,
    eye: Eye,
) {
    let mut boxes = MeshBuilder::default();
    // Zig keeps pointers to the entries' meshes; indices into `entries` are the
    // safe equivalent and preserve the same order.
    let mut queried: Vec<usize> = Vec::new();

    for (index, entry) in (offset..).zip(entries.iter_mut()) {
        if !entry.in_frustum || entry.meshes.waiting {
            continue;
        }
        let step: u64 = (1.0 + entry.distance.sqrt() / QUERY_STAGGER_DISTANCE) as u64;
        if frame % step != index as u64 % step {
            continue;
        }
        append_query_box(&mut boxes, entry.coord, eye);
        queried.push(index - offset);
    }
    if queried.is_empty() {
        return;
    }

    let mesh = GpuMesh::upload(gl, &boxes);

    gl.color_mask(FALSE, FALSE, FALSE, FALSE);
    gl.depth_mask(FALSE);
    shader.set_int(gl, Uniform::UTextured, 0);
    shader.set_int(gl, Uniform::UAlphaTest, 0);
    shader.set_vec3(gl, Uniform::UModelOffset, [0.0, 0.0, 0.0]);
    for (box_index, &entry_index) in queried.iter().enumerate() {
        let meshes = &mut entries[entry_index].meshes;
        if meshes.query == 0 {
            gl.gen_queries(std::slice::from_mut(&mut meshes.query));
        }
        gl.begin_query(QUERY_TARGET, meshes.query);
        mesh.draw_range(
            gl,
            box_index * INDICES_PER_QUERY_BOX,
            INDICES_PER_QUERY_BOX as GLsizei,
        );
        gl.end_query(QUERY_TARGET);
        meshes.waiting = true;
    }
    shader.set_int(gl, Uniform::UAlphaTest, 1);
    shader.set_int(gl, Uniform::UTextured, 1);
    gl.depth_mask(TRUE);
    gl.color_mask(TRUE, TRUE, TRUE, TRUE);

    mesh.deinit(gl);
}

fn draw_visible(gl: &mut dyn Gl, shader: &Shader, entries: &[Sorted<'_>]) -> u32 {
    let mut drawn: u32 = 0;
    for entry in entries {
        if !entry.in_frustum || !entry.meshes.visible {
            continue;
        }
        if entry.meshes.solid.index_count == 0 {
            continue;
        }
        shader.set_vec3(gl, Uniform::UModelOffset, entry.offset);
        entry.meshes.solid.draw(gl);
        drawn += 1;
    }
    drawn
}

#[cfg(test)]
mod tests {
    use rosebed_gl::NullGl;
    use rosebed_render_gl::colorizer::UNTINTED;

    use super::*;

    #[test]
    fn a_block_on_a_chunk_corner_dirties_the_diagonal_chunk_too() {
        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();

        renderer.mark_block_dirty(0, 0);
        assert_eq!(4, renderer.dirty.len());
        assert!(renderer.dirty.contains(&ChunkCoord { x: 0, z: 0 }));
        assert!(renderer.dirty.contains(&ChunkCoord { x: -1, z: 0 }));
        assert!(renderer.dirty.contains(&ChunkCoord { x: 0, z: -1 }));
        assert!(renderer.dirty.contains(&ChunkCoord { x: -1, z: -1 }));

        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_flush_consumes_at_most_its_cap_and_leaves_the_rest_dirty() {
        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();

        for coord in 0..MAX_REBUILDS_PER_FLUSH + 5 {
            renderer.mark_dirty(coord as i32, 0);
        }
        assert_eq!(MAX_REBUILDS_PER_FLUSH + 5, renderer.dirty.len());

        let mut world_map = World::init();

        let deadline = now_ns() + 1_000_000_000;
        renderer
            .flush(
                &mut gl,
                &world_map,
                &UNTINTED,
                chunk_mesher::Options::default(),
                100_000.0,
                100_000.0,
                deadline,
            )
            .unwrap();
        assert!(renderer.dirty.len() >= 5);
        assert!(renderer.dirty.len() < MAX_REBUILDS_PER_FLUSH + 5);

        world_map.deinit();
        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_flush_without_a_deadline_rebuilds_a_single_batch_of_distant_chunks() {
        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();

        for coord in 0..10 {
            renderer.mark_dirty(coord, 0);
        }

        let mut world_map = World::init();

        renderer
            .flush(
                &mut gl,
                &world_map,
                &UNTINTED,
                chunk_mesher::Options::default(),
                100_000.0,
                100_000.0,
                0,
            )
            .unwrap();
        assert_eq!(10 - DISTANT_REBUILDS_PER_BATCH, renderer.dirty.len());

        world_map.deinit();
        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_flush_past_its_deadline_still_rebuilds_a_batch_of_distant_chunks() {
        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();

        for coord in 0..10 {
            renderer.mark_dirty(coord, 0);
        }

        let mut world_map = World::init();

        renderer
            .flush(
                &mut gl,
                &world_map,
                &UNTINTED,
                chunk_mesher::Options::default(),
                100_000.0,
                100_000.0,
                1,
            )
            .unwrap();
        assert_eq!(10 - DISTANT_REBUILDS_PER_BATCH, renderer.dirty.len());

        world_map.deinit();
        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_flush_drains_the_nearest_chunks_first_and_never_starves_the_one_underfoot() {
        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();

        for coord in 0..MAX_REBUILDS_PER_FLUSH * 4 {
            renderer.mark_dirty(coord as i32 + 1, 0);
        }
        renderer.mark_dirty(0, 0);

        let mut world_map = World::init();

        renderer
            .flush(
                &mut gl,
                &world_map,
                &UNTINTED,
                chunk_mesher::Options::default(),
                8.0,
                8.0,
                0,
            )
            .unwrap();

        assert!(!renderer.dirty.contains(&ChunkCoord { x: 0, z: 0 }));
        assert!(renderer.dirty.contains(&ChunkCoord {
            x: (MAX_REBUILDS_PER_FLUSH * 4) as i32,
            z: 0
        }));

        world_map.deinit();
        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_chunk_within_the_immediate_radius_is_rebuilt_even_past_the_attempt_cap() {
        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();

        for coord in 0..MAX_REBUILDS_PER_FLUSH * 2 {
            renderer.mark_dirty(-(coord as i32) - 8, 0);
        }
        renderer.mark_dirty(0, 0);
        renderer.mark_dirty(0, 1);

        let mut world_map = World::init();

        renderer
            .flush(
                &mut gl,
                &world_map,
                &UNTINTED,
                chunk_mesher::Options::default(),
                8.0,
                20.0,
                0,
            )
            .unwrap();

        assert!(!renderer.dirty.contains(&ChunkCoord { x: 0, z: 0 }));
        assert!(!renderer.dirty.contains(&ChunkCoord { x: 0, z: 1 }));

        world_map.deinit();
        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_flush_meshes_a_loaded_chunk_with_the_real_mesher() {
        use rosebed_chunk_mesher::shims::world::block::Block;

        let mut gl = NullGl;
        let mut renderer = ChunkRenderer::default();
        let mut world_map = World::init();
        world_map
            .create_chunk(0, 0)
            .set_block(8, 1, 8, Block::stone);
        renderer.mark_dirty(0, 0);

        let rebuilt = renderer
            .flush(
                &mut gl,
                &world_map,
                &UNTINTED,
                chunk_mesher::Options::default(),
                8.0,
                8.0,
                0,
            )
            .unwrap();

        assert_eq!(1, rebuilt);
        assert!(renderer.has_mesh(0, 0));
        // A lone stone cube shows all six faces, four vertices each.
        assert_eq!(6 * 4, renderer.scratch.solid.vertices.len());
        assert!(renderer.scratch.translucent.vertices.is_empty());

        world_map.deinit();
        renderer.deinit(&mut gl);
    }

    #[test]
    fn a_query_box_wraps_its_chunk_by_the_originals_six_block_margin() {
        let mut boxes = MeshBuilder::default();

        append_query_box(
            &mut boxes,
            ChunkCoord { x: 0, z: 0 },
            Eye { x: 0.0, y: 0.0, z: 0.0 },
        );

        assert_eq!(INDICES_PER_QUERY_BOX, boxes.indices.len());

        let mut min: [f32; 3] = [f32::MAX; 3];
        let mut max: [f32; 3] = [-f32::MAX; 3];
        for vertex in &boxes.vertices {
            let position = [vertex.x, vertex.y, vertex.z];
            for (axis, value) in position.into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }

        let width = WIDTH as f32;
        let height = HEIGHT as f32;
        assert_eq!([-QUERY_BOX_MARGIN; 3], min);
        assert_eq!(
            [
                width + QUERY_BOX_MARGIN,
                height + QUERY_BOX_MARGIN,
                width + QUERY_BOX_MARGIN
            ],
            max
        );
    }

    #[test]
    fn every_query_box_face_winds_outward_so_back_face_culling_keeps_the_near_side() {
        let mut boxes = MeshBuilder::default();

        append_query_box(
            &mut boxes,
            ChunkCoord { x: 3, z: -2 },
            Eye { x: 0.0, y: 0.0, z: 0.0 },
        );

        let mut low: [f32; 3] = [f32::MAX; 3];
        let mut high: [f32; 3] = [-f32::MAX; 3];
        for vertex in &boxes.vertices {
            let position = [vertex.x, vertex.y, vertex.z];
            for (axis, value) in position.into_iter().enumerate() {
                low[axis] = low[axis].min(value);
                high[axis] = high[axis].max(value);
            }
        }
        let center = [
            (low[0] + high[0]) / 2.0,
            (low[1] + high[1]) / 2.0,
            (low[2] + high[2]) / 2.0,
        ];

        let mut face: usize = 0;
        while face < QUERY_BOX_FACES.len() {
            let corners = &boxes.vertices[face * 4..][0..3];
            let a = [corners[0].x, corners[0].y, corners[0].z];
            let b = [corners[1].x, corners[1].y, corners[1].z];
            let c = [corners[2].x, corners[2].y, corners[2].z];
            let edge0 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let edge1 = [c[0] - b[0], c[1] - b[1], c[2] - b[2]];
            let normal = [
                edge0[1] * edge1[2] - edge0[2] * edge1[1],
                edge0[2] * edge1[0] - edge0[0] * edge1[2],
                edge0[0] * edge1[1] - edge0[1] * edge1[0],
            ];
            let outward = [a[0] - center[0], a[1] - center[1], a[2] - center[2]];
            let alignment =
                normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2];
            assert!(alignment > 0.0);
            face += 1;
        }
    }
}
