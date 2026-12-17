//! Public adapter surface for [`crate::entity_render`].
//!
//! The renderer is a one-to-one port of `src/render/entity_render.zig`, so it
//! works on small `Copy` render snapshots and block ids instead of the live
//! game objects. Those snapshots live in `src/shims/`; the shim tree itself
//! stays private and this module is the curated, documented view of it:
//!
//! - [`game`] re-exports the entity, mob, projectile and effect snapshots.
//! - [`world`] re-exports the block, item and world types the renderer reads.
//! - [`real`] converts the real [`rosebed_entity::entity::Entity`] port onto a
//!   snapshot and drives the renderer for you.
//! - [`From<&rosebed_entity::entity::Entity>`] is implemented for
//!   [`game::Entity`], so `(&real_entity).into()` works anywhere.
//!
//! Everything the renderer accepts is reachable from here, including the
//! kind-specific data (saddles, fleece colours, slime size, ...) as public
//! fields on the snapshot structs, exactly as the Zig renderer read them.
//!
//! ```
//! use rosebed_entity_render::api::{game, world};
//! use rosebed_render_core::mesh_builder::MeshBuilder;
//!
//! let world_map = world::World::init();
//! let mut mesh = MeshBuilder::default();
//! let pig = game::Pig::spawn(rosebed_core::math::Vec3::ZERO);
//! rosebed_entity_render::entity_render::append_pig(&mut mesh, &world_map, pig, 0.0);
//! assert_eq!(6 * 6 * 4, mesh.vertices.len());
//! ```
//!
//! PORT-STUB: [`game`] re-exports the reduced render snapshots from
//! `src/shims/game.rs`, which documents what is omitted from the real game
//! types (simulation, AI, spawning, drops) and why. [`world`] re-exports the
//! real `rosebed-world` / `rosebed-block` / `rosebed-item` types and the
//! `rosebed-light` engine; only its `ChunkView` and testing helper are local
//! adapters, documented in `src/shims/world.rs`.

pub use crate::entity_render::CameraBasis;

/// Render snapshots for entities, mobs, items, projectiles and effects.
///
/// These are `Copy` stand-ins carrying the fields the renderer reads. They are
/// the same types the public functions in [`crate::entity_render`] take, so a
/// caller outside the crate can construct one and call the matching
/// `append_*` function directly.
pub mod game {
    pub use crate::entity_render::shims::game::*;
}

/// Block, item and world types used by the renderer.
///
/// [`World`](world::World) is the real `rosebed_world::world::World`, and
/// `BlockPos`, `Block`, `Item` and `JavaRandom` are the real ports as well; the
/// module also carries the light-sampling adapter documented in
/// `src/shims/world.rs`.
pub mod world {
    pub use crate::entity_render::shims::world::*;
}

impl From<&rosebed_entity::entity::Entity> for game::Entity {
    /// Copies the fields the renderer reads out of the real entity port.
    fn from(entity: &rosebed_entity::entity::Entity) -> game::Entity {
        game::Entity {
            id: entity.id,
            position: entity.position,
            prev_position: entity.prev_position,
            motion: entity.motion,
            on_ground: entity.on_ground,
            sneaking: entity.sneaking,
            triggers_walking: entity.triggers_walking,
            distance_walked: entity.distance_walked,
            width: entity.width,
            height: entity.height,
            step_height: entity.step_height,
            y_size: entity.y_size,
        }
    }
}

impl game::ItemStack {
    /// A stack holding a block id.
    pub fn block(id: world::Block, count: u8, meta: u16) -> game::ItemStack {
        game::ItemStack {
            id: game::ItemId::Block(id),
            count,
            meta,
        }
    }

    /// A stack holding a true item id.
    pub fn item(id: world::item::Item, count: u8, meta: u16) -> game::ItemStack {
        game::ItemStack {
            id: game::ItemId::Item(id),
            count,
            meta,
        }
    }
}

/// Adapters from the real `rosebed-entity` and `rosebed-world` types.
///
/// These cover the renderers whose whole input is an entity plus the world:
/// shadows and the entity fire overlay. Kind-specific renderers are reached by
/// building the matching [`game`] snapshot (see [`crate::api::real::animal`]
/// for the shared mob base) and calling [`crate::entity_render`] directly.
pub mod real {
    use rosebed_core::math::Vec3;
    use rosebed_entity::entity::Entity as RealEntity;
    use rosebed_render_core::mesh_builder::MeshBuilder;
    use rosebed_world::world::World;

    use crate::entity_render;
    use crate::entity_render::CameraBasis;

    use super::game;

    /// The renderer snapshot of a real entity.
    pub fn snapshot(entity: &RealEntity) -> game::Entity {
        entity.into()
    }

    /// The renderer's mob base for a real entity.
    ///
    /// The entity's position, size and walking state are copied; view angles,
    /// limb swing and hurt/death timers start neutral and can be filled in on
    /// the returned struct's public fields.
    pub fn animal(entity: &RealEntity) -> game::Animal {
        let mut animal = game::Animal::spawn(
            entity.position,
            game::Spec {
                width: entity.width,
                height: entity.height,
            },
        );
        animal.base = entity.into();
        animal
    }

    /// Draws an entity's ground shadow, exactly like
    /// [`crate::entity_render::append_entity_shadow`].
    pub fn append_entity_shadow(
        mesh: &mut MeshBuilder,
        world_map: &World,
        base: &RealEntity,
        size: f32,
        opacity: f32,
        viewer: Vec3,
        partial_ticks: f32,
    ) {
        entity_render::append_entity_shadow(
            mesh,
            world_map,
            base.into(),
            size,
            opacity,
            viewer,
            partial_ticks,
        );
    }

    /// Draws the fire overlay around an entity, exactly like
    /// [`crate::entity_render::append_entity_fire`].
    pub fn append_entity_fire(
        mesh: &mut MeshBuilder,
        base: &RealEntity,
        basis: CameraBasis,
        partial_ticks: f32,
    ) {
        entity_render::append_entity_fire(mesh, base.into(), basis, partial_ticks);
    }
}

#[cfg(test)]
mod tests {
    use rosebed_core::math::Vec3;
    use rosebed_entity::entity::Entity;
    use rosebed_render_core::mesh_builder::MeshBuilder;

    use super::{game, real, world};

    #[test]
    fn a_real_entity_becomes_the_renderers_snapshot() {
        let mut entity = Entity::init(Vec3::new(8.0, 64.0, 8.0), 0.6, 1.8);
        entity.begin_tick();
        entity.position = Vec3::new(8.5, 64.0, 8.5);
        entity.motion = Vec3::new(0.1, -0.2, 0.3);
        entity.on_ground = true;
        entity.sneaking = true;
        entity.distance_walked = 1.25;

        let snapshot: game::Entity = (&entity).into();
        assert_eq!(entity.id, snapshot.id);
        assert_eq!(entity.position.x, snapshot.position.x);
        assert_eq!(entity.prev_position.y, snapshot.prev_position.y);
        assert_eq!(entity.motion.z, snapshot.motion.z);
        assert_eq!(entity.on_ground, snapshot.on_ground);
        assert_eq!(entity.sneaking, snapshot.sneaking);
        assert_eq!(entity.distance_walked, snapshot.distance_walked);
        assert_eq!(entity.width, snapshot.width);
        assert_eq!(entity.height, snapshot.height);

        let animal = real::animal(&entity);
        assert_eq!(snapshot.position, animal.base.position);
        assert_eq!(entity.height, animal.base.height);
    }

    #[test]
    fn a_real_entity_casts_a_shadow_and_burns_through_the_public_adapters() {
        let mut world_map = world::testing::flat_world(64);
        world_map.set_block_light(world::BlockPos::new(8, 64, 8), 15);

        let entity = Entity::init(Vec3::new(8.5, 64.0, 8.5), 0.6, 1.8);

        let mut shadow = MeshBuilder::default();
        real::append_entity_shadow(
            &mut shadow,
            &world_map,
            &entity,
            0.5,
            1.0,
            Vec3::new(8.5, 66.0, 8.5),
            0.0,
        );
        assert_eq!(4, shadow.vertices.len());
        for vertex in &shadow.vertices {
            assert!(vertex.color[3] > 0);
        }

        let mut fire = MeshBuilder::default();
        real::append_entity_fire(
            &mut fire,
            &entity,
            super::CameraBasis::from_look(0.0, 0.0),
            0.0,
        );
        assert!(!fire.vertices.is_empty());
    }

    #[test]
    fn the_snapshot_types_reach_the_original_renderers() {
        let world_map = world::World::init();

        let mut pig = MeshBuilder::default();
        crate::entity_render::append_pig(&mut pig, &world_map, game::Pig::spawn(Vec3::ZERO), 0.0);
        assert_eq!(6 * 6 * 4, pig.vertices.len());

        let stack = game::ItemStack::block(world::Block::stone, 21, 0);
        assert_eq!(21, stack.count);
        assert_eq!(4, crate::entity_render::copies_for(stack.count));
    }
}
