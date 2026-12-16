# Rust port status

rosebed is a complete Minecraft Beta 1.7.3 client + server written in Zig. The Rust port lives in `rust/` and is being done module by module, keeping the Zig sources as the reference implementation.

Files: 198. Ported: 13. In progress: 6. Zig source total: 3333,8 KB.

Rust crates:

- `rust/crates/rosebed-core` - math, JavaRandom, NBT, deflate, Weather, BlockPos, RegionFile, Timer, websocket
- subagent crates being integrated: packet, process/audio pool, MeshBuilder/item lighting, block

How to continue: pick the next leaf by dependency order (see the table), port it faithfully, carry over every Zig test, run `cargo test` in `rust/`, then update this file.

| File | KB | Status |
|---|---:|---|
| `src/audio/Manager.zig` | 15,2 | not started |
| `src/audio/Pool.zig` | 4 | in progress |
| `src/audio/root.zig` | 0,1 | not started |
| `src/client/app.zig` | 238 | not started |
| `src/client/Link.zig` | 4,9 | not started |
| `src/client/main.zig` | 0,6 | not started |
| `src/client/WebLink.zig` | 7,4 | not started |
| `src/core/process.zig` | 6,4 | in progress |
| `src/core/root.zig` | 0,1 | not started |
| `src/core/Timer.zig` | 3 | done |
| `src/game/achievements.zig` | 11,4 | not started |
| `src/game/bed.zig` | 1,2 | not started |
| `src/game/commands.zig` | 12,9 | not started |
| `src/game/crafting.zig` | 36,1 | not started |
| `src/game/Entities.zig` | 204,2 | not started |
| `src/game/Entity.zig` | 17 | not started |
| `src/game/entity/Animal.zig` | 52,3 | not started |
| `src/game/entity/Arrow.zig` | 15,5 | not started |
| `src/game/entity/Boat.zig` | 12 | not started |
| `src/game/entity/Chicken.zig` | 11,5 | not started |
| `src/game/entity/Cow.zig` | 5,7 | not started |
| `src/game/entity/Creeper.zig` | 20,8 | not started |
| `src/game/entity/FallingBlock.zig` | 1,2 | not started |
| `src/game/entity/Fireball.zig` | 6,8 | not started |
| `src/game/entity/FishHook.zig` | 15,1 | not started |
| `src/game/entity/Ghast.zig` | 12,2 | not started |
| `src/game/entity/Giant.zig` | 6,9 | not started |
| `src/game/entity/ItemEntity.zig` | 8,1 | not started |
| `src/game/entity/Lightning.zig` | 3,5 | not started |
| `src/game/entity/Minecart.zig` | 27,7 | not started |
| `src/game/entity/Monster.zig` | 10,8 | not started |
| `src/game/entity/Painting.zig` | 11,2 | not started |
| `src/game/entity/Particle.zig` | 31,9 | not started |
| `src/game/entity/PickupFx.zig` | 2,3 | not started |
| `src/game/entity/Pig.zig` | 7,3 | not started |
| `src/game/entity/PigZombie.zig` | 14,7 | not started |
| `src/game/entity/PrimedTnt.zig` | 4,6 | not started |
| `src/game/entity/projectile.zig` | 3,1 | not started |
| `src/game/entity/Sheep.zig` | 10,5 | not started |
| `src/game/entity/Skeleton.zig` | 14,4 | not started |
| `src/game/entity/Slime.zig` | 24,6 | not started |
| `src/game/entity/Spider.zig` | 16,1 | not started |
| `src/game/entity/Squid.zig` | 13,4 | not started |
| `src/game/entity/Thrown.zig` | 7,1 | not started |
| `src/game/entity/Wolf.zig` | 44,5 | not started |
| `src/game/entity/Zombie.zig` | 13,4 | not started |
| `src/game/explosion.zig` | 9,8 | not started |
| `src/game/Freecam.zig` | 2,9 | not started |
| `src/game/interact.zig` | 18,9 | not started |
| `src/game/Inventory.zig` | 10,7 | not started |
| `src/game/Level.zig` | 36,6 | not started |
| `src/game/mob.zig` | 8,5 | not started |
| `src/game/mob_spawner.zig` | 10,9 | not started |
| `src/game/options_file.zig` | 13,3 | not started |
| `src/game/physics.zig` | 24,1 | not started |
| `src/game/Player.zig` | 72,6 | not started |
| `src/game/raycast.zig` | 8,1 | not started |
| `src/game/root.zig` | 3,4 | not started |
| `src/game/Settings.zig` | 6,6 | not started |
| `src/game/spawner.zig` | 45,6 | not started |
| `src/game/stats.zig` | 17,3 | not started |
| `src/game/stats_file.zig` | 10,7 | not started |
| `src/game/Window.zig` | 12,7 | not started |
| `src/game/wire.zig` | 0,9 | not started |
| `src/math/Aabb.zig` | 7,1 | done |
| `src/math/Frustum.zig` | 3,3 | done |
| `src/math/Mat4.zig` | 9,7 | done |
| `src/math/root.zig` | 0,3 | not started |
| `src/math/util.zig` | 3,9 | done |
| `src/math/Vec3.zig` | 9,2 | done |
| `src/net/packet.zig` | 79,3 | in progress |
| `src/net/root.zig` | 0,1 | not started |
| `src/net/websocket.zig` | 7 | done |
| `src/remote/Connection.zig` | 58,5 | not started |
| `src/remote/root.zig` | 0,1 | not started |
| `src/render/achievement_toast.zig` | 4,5 | not started |
| `src/render/anaglyph.zig` | 2,2 | not started |
| `src/render/Atlas.zig` | 10,9 | not started |
| `src/render/button.zig` | 2,9 | not started |
| `src/render/chat.zig` | 11,8 | not started |
| `src/render/chunk_mesher.zig` | 147,5 | not started |
| `src/render/ChunkRenderer.zig` | 21 | not started |
| `src/render/Colorizer.zig` | 2,9 | not started |
| `src/render/debug_graph.zig` | 3,6 | not started |
| `src/render/debug_overlay.zig` | 4 | not started |
| `src/render/entity_render.zig` | 145,8 | not started |
| `src/render/Font.zig` | 3 | not started |
| `src/render/GpuMesh.zig` | 2,2 | not started |
| `src/render/gui.zig` | 21,3 | not started |
| `src/render/held_item.zig` | 14,4 | not started |
| `src/render/hud.zig` | 8,7 | not started |
| `src/render/item_lighting.zig` | 2 | done |
| `src/render/lightning.zig` | 5,8 | not started |
| `src/render/map_render.zig` | 8,4 | not started |
| `src/render/menu.zig` | 3,8 | not started |
| `src/render/mesh_testing.zig` | 0,9 | not started |
| `src/render/MeshBuilder.zig` | 4 | done |
| `src/render/mob_model.zig` | 47 | not started |
| `src/render/overlay.zig` | 1,3 | not started |
| `src/render/portal_overlay.zig` | 0,8 | not started |
| `src/render/pumpkin_blur.zig` | 0,4 | not started |
| `src/render/root.zig` | 2,8 | not started |
| `src/render/screen.zig` | 1,6 | not started |
| `src/render/screen/achievements.zig` | 20,4 | not started |
| `src/render/screen/chest.zig` | 7,2 | not started |
| `src/render/screen/confirm.zig` | 2 | not started |
| `src/render/screen/container.zig` | 10,8 | not started |
| `src/render/screen/controls.zig` | 4,4 | not started |
| `src/render/screen/crafting.zig` | 3,2 | not started |
| `src/render/screen/create_world.zig` | 7,7 | not started |
| `src/render/screen/death.zig` | 2,1 | not started |
| `src/render/screen/dispenser.zig` | 3,4 | not started |
| `src/render/screen/edit_sign.zig` | 4,5 | not started |
| `src/render/screen/furnace.zig` | 5,2 | not started |
| `src/render/screen/inventory.zig` | 7,8 | not started |
| `src/render/screen/loading.zig` | 1,6 | not started |
| `src/render/screen/mojang.zig` | 1 | not started |
| `src/render/screen/multiplayer.zig` | 5,8 | not started |
| `src/render/screen/options.zig` | 6,8 | not started |
| `src/render/screen/scroll_list.zig` | 5 | not started |
| `src/render/screen/select_world.zig` | 10,5 | not started |
| `src/render/screen/stats.zig` | 21,1 | not started |
| `src/render/screen/texture_packs.zig` | 8,4 | not started |
| `src/render/screen/title.zig` | 6 | not started |
| `src/render/screen/video_settings.zig` | 6,1 | not started |
| `src/render/screenshot.zig` | 2,8 | not started |
| `src/render/selection.zig` | 8,3 | not started |
| `src/render/Shader.zig` | 3,4 | not started |
| `src/render/sign_render.zig` | 8,7 | not started |
| `src/render/sky.zig` | 24,1 | not started |
| `src/render/SkyRenderer.zig` | 7,1 | not started |
| `src/render/terrain_shader.zig` | 0,9 | not started |
| `src/render/text_field.zig` | 3,6 | not started |
| `src/render/text_wrap.zig` | 2,8 | not started |
| `src/render/texture_pack.zig` | 15,9 | not started |
| `src/render/TextureFx.zig` | 19,6 | not started |
| `src/render/Textures.zig` | 8,8 | not started |
| `src/render/touch.zig` | 13,8 | not started |
| `src/render/underwater.zig` | 0,7 | not started |
| `src/render/weather.zig` | 7,6 | not started |
| `src/server/handshake_test.zig` | 72,1 | not started |
| `src/server/main.zig` | 33 | not started |
| `src/server/root.zig` | 0,2 | not started |
| `src/server/Session.zig` | 100,1 | not started |
| `src/world/block.zig` | 124,4 | in progress |
| `src/world/block_update.zig` | 48,6 | not started |
| `src/world/BlockPos.zig` | 0,9 | done |
| `src/world/chest.zig` | 2,6 | not started |
| `src/world/Chunk.zig` | 2,6 | not started |
| `src/world/chunk_nbt.zig` | 13 | not started |
| `src/world/chunk_payload.zig` | 12,3 | not started |
| `src/world/ChunkView.zig` | 6,1 | not started |
| `src/world/deflate.zig` | 2,1 | done |
| `src/world/dispenser.zig` | 4,9 | not started |
| `src/world/entity_nbt.zig` | 37,2 | not started |
| `src/world/farming.zig` | 14,6 | not started |
| `src/world/fluid.zig` | 23,2 | not started |
| `src/world/furnace.zig` | 10,3 | not started |
| `src/world/gen/biome.zig` | 1,8 | not started |
| `src/world/gen/caves.zig` | 13,2 | not started |
| `src/world/gen/Climate.zig` | 4,5 | not started |
| `src/world/gen/decorate.zig` | 49,1 | not started |
| `src/world/gen/density.zig` | 2,6 | not started |
| `src/world/gen/dungeons.zig` | 11,3 | not started |
| `src/world/gen/generator.zig` | 4,2 | not started |
| `src/world/gen/lakes.zig` | 9,2 | not started |
| `src/world/gen/NetherGenerator.zig` | 21,3 | not started |
| `src/world/gen/PerlinNoise.zig` | 8,7 | not started |
| `src/world/gen/PerlinOctaves.zig` | 3 | not started |
| `src/world/gen/SimplexNoise.zig` | 4,9 | not started |
| `src/world/gen/SimplexOctaves.zig` | 3,3 | not started |
| `src/world/gen/springs.zig` | 5,7 | not started |
| `src/world/gen/TerrainGenerator.zig` | 23,7 | not started |
| `src/world/item.zig` | 35,1 | not started |
| `src/world/JavaRandom.zig` | 5,2 | done |
| `src/world/jukebox.zig` | 5,3 | not started |
| `src/world/leaf_decay.zig` | 7,8 | not started |
| `src/world/light.zig` | 21,6 | not started |
| `src/world/map.zig` | 16,7 | not started |
| `src/world/mob_spawner.zig` | 5 | not started |
| `src/world/nbt.zig` | 8,9 | done |
| `src/world/NibbleArray.zig` | 0,7 | not started |
| `src/world/note.zig` | 6,5 | not started |
| `src/world/pathfinder.zig` | 17 | not started |
| `src/world/piston.zig` | 24,9 | not started |
| `src/world/portal.zig` | 19,6 | not started |
| `src/world/rail.zig` | 13,4 | not started |
| `src/world/random_tick.zig` | 17,1 | not started |
| `src/world/redstone.zig` | 51,8 | not started |
| `src/world/RegionFile.zig` | 11,2 | done |
| `src/world/root.zig` | 3,7 | not started |
| `src/world/save.zig` | 43,6 | not started |
| `src/world/sign.zig` | 3,5 | not started |
| `src/world/testing.zig` | 1,9 | not started |
| `src/world/tile.zig` | 3,6 | not started |
| `src/world/tnt.zig` | 2,8 | not started |
| `src/world/Weather.zig` | 4,4 | done |
| `src/world/World.zig` | 79,4 | not started |
