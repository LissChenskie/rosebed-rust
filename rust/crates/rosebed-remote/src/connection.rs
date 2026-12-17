//! Port of `src/remote/Connection.zig`: the client half of the Minecraft Beta
//! 1.7.3 protocol, from the opening handshake to playing.
//!
//! The connection owns the outgoing byte stream, the peers and chat the server
//! reports, and the window that is currently open. It drives the same state
//! machine as the original: `greeting` -> `awaiting_login` -> `playing`, with
//! `closed` reachable from any state through a kick or a protocol error.

use rosebed_core::math::Vec3;
use rosebed_core::world::block_pos::BlockPos;
use rosebed_net::packet;

use crate::shims::game::WireBody;
use crate::shims::world::DimensionExt;
use crate::shims::{assets, game, world};
use crate::Result;

/// `decodeRotation`: a wire angle is a signed byte over a full turn.
const fn decode_rotation(value: i8) -> f32 {
    value as f32 * 360.0 / 256.0
}

/// `decodeMotion`: item spawn motion is in 128ths of a block per tick.
fn decode_motion(value: i8) -> f64 {
    value as f64 / packet::ITEM_MOTION_SCALE
}

/// `decodeVelocity`: entity velocity is in 8000ths of a block per tick.
fn decode_velocity(value: i16) -> f64 {
    value as f64 / packet::VELOCITY_SCALE
}

/// Zig `@intFromFloat` on a float that fits: truncation toward zero, but a
/// trap (here a panic) for NaN or out-of-range values like the safe build.
fn int_from_float(value: f64) -> i32 {
    let truncated = value.trunc();
    assert!(
        truncated >= i32::MIN as f64 && truncated <= i32::MAX as f64,
        "float does not fit in i32"
    );
    value as i32
}

/// Zig `@intCast` from a signed coordinate into the wire's `u8`, which
/// safety-checks in the original.
fn u8_from_i32(value: i32) -> u8 {
    u8::try_from(value).expect("value does not fit in u8")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Greeting,
    AwaitingLogin,
    Playing,
    Closed,
}

#[derive(Clone, Debug, Default)]
pub struct Disconnect {
    pub reason: String,
    pub owned: bool,
}

#[derive(Clone)]
pub struct NameBuffer {
    pub bytes: [u8; packet::MAX_USERNAME as usize],
    pub len: usize,
}

impl Default for NameBuffer {
    fn default() -> NameBuffer {
        NameBuffer { bytes: [0; packet::MAX_USERNAME as usize], len: 0 }
    }
}

impl NameBuffer {
    pub fn set(&mut self, value: &str) {
        let value = value.as_bytes();
        self.len = value.len().min(self.bytes.len());
        self.bytes[..self.len].copy_from_slice(&value[..self.len]);
    }

    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

#[derive(Clone)]
pub struct ChatLine {
    pub bytes: [u8; packet::MAX_CHAT as usize],
    pub len: usize,
}

impl Default for ChatLine {
    fn default() -> ChatLine {
        ChatLine { bytes: [0; packet::MAX_CHAT as usize], len: 0 }
    }
}

impl ChatLine {
    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

pub struct Peer {
    pub id: game::EntityId,
    pub name: NameBuffer,
    pub player: game::Player,
}

#[derive(Clone, Copy, Debug)]
pub struct Awarded {
    pub stat: game::stats::Key,
    pub amount: i8,
}

pub const PLAYER_WINDOW: i8 = 0;
pub const CARRIED_WINDOW: i8 = -1;
pub const CARRIED_SLOT: i16 = -1;
pub const OUTSIDE_SLOT: i16 = -999;
pub const CRAFTING_GRID: usize = 4;
pub const WORKBENCH_GRID: usize = 9;
pub const PLAYER_WINDOW_SLOTS: usize = 45;
pub const CRAFT_RESULT_SLOT: usize = 0;
pub const CRAFT_INPUT_START: usize = 1;
pub const ARMOR_START: usize = 5;
pub const MAIN_START: usize = 9;
pub const HOTBAR_START: usize = 36;

pub const HURT_FLASH_TICKS: i32 = 10;

/// A mutable window slot: the crafting grids, tile entities and minecart chests
/// hold their crates' `Stack`, while the player's inventory holds
/// `rosebed-inventory`'s.
enum SlotTarget<'a> {
    World(&'a mut Option<world::Stack>),
    Minecart(&'a mut Option<rosebed_block::block::Stack>),
    Inventory(&'a mut Option<game::InventoryStack>),
}

impl SlotTarget<'_> {
    fn assign(&mut self, stack: Option<world::Stack>) {
        match self {
            SlotTarget::World(slot) => **slot = stack,
            SlotTarget::Minecart(slot) => {
                **slot = stack.map(|held| rosebed_block::block::Stack {
                    id: rosebed_block::block::Id::from_numeric(held.id.numeric()),
                    count: held.count,
                    meta: held.meta,
                });
            }
            SlotTarget::Inventory(slot) => {
                **slot = stack.map(|held| game::InventoryStack {
                    id: game::InventoryId::from_numeric(held.id.numeric()),
                    count: held.count,
                    meta: held.meta,
                });
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Opened {
    pub id: i8,
    pub kind: packet::Window,
    pub store: usize,
    pub at: [i32; 3],
    pub cart: game::EntityId,
}

pub struct Connection {
    pub state: State,
    pub dimension: world::Dimension,
    pub pending_dimension: Option<world::Dimension>,
    pub entity_id: game::EntityId,
    pub map_seed: i64,
    pub spawn: [i32; 3],
    pub placed: bool,
    pub outbox: Vec<u8>,
    pub disconnect: Option<Disconnect>,
    pub loaded_chunks: usize,
    pub health: i32,
    pub health_seen: bool,
    pub peers: Vec<Peer>,
    pub chat: Vec<ChatLine>,
    pub awarded: Vec<Awarded>,
    pub sneaking: bool,
    pub held_slot: u8,
    pub window_action: i16,
    pub crafting: [Option<world::Stack>; CRAFTING_GRID],
    pub workbench: [Option<world::Stack>; WORKBENCH_GRID],
    pub carried: Option<world::Stack>,
    pub opened: Option<Opened>,
    pub aiming_at: [i32; 3],
    pub aiming_cart: game::EntityId,
    /// The wire-side level [`Connection::handle_with_level`] drives. Its
    /// entity lists persist across packets; see that method for the bridge.
    wire_level: Option<game::Level>,
}

impl Default for Connection {
    fn default() -> Connection {
        Connection {
            state: State::Greeting,
            dimension: world::Dimension::Overworld,
            pending_dimension: None,
            entity_id: game::NO_ID,
            map_seed: 0,
            spawn: [0, 64, 0],
            placed: false,
            outbox: Vec::new(),
            disconnect: None,
            loaded_chunks: 0,
            health: 20,
            health_seen: false,
            peers: Vec::new(),
            chat: Vec::new(),
            awarded: Vec::new(),
            sneaking: false,
            held_slot: 0,
            window_action: 0,
            crafting: [None; CRAFTING_GRID],
            workbench: [None; WORKBENCH_GRID],
            carried: None,
            opened: None,
            aiming_at: [0, 0, 0],
            aiming_cart: game::NO_ID,
            wire_level: None,
        }
    }
}

impl Connection {
    /// `Connection.deinit`: the Rust port owns its collections, so this only
    /// drops what the connection holds.
    pub fn deinit(&mut self) {
        self.peers.clear();
        self.chat.clear();
        self.awarded.clear();
        self.outbox.clear();
        self.disconnect = None;
    }

    /// `Connection.send`: append the encoded packet to the outbox.
    pub fn send(&mut self, message: &packet::Packet) -> packet::WriteResult<()> {
        let mut writer = packet::Writer::new();
        let result = packet::write(&mut writer, message);
        // The Zig writer appends straight into the outbox, so a packet that
        // fails halfway still leaves its partial bytes behind.
        self.outbox.extend_from_slice(writer.as_bytes());
        result
    }

    pub fn take_outbox(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.outbox)
    }

    pub fn begin(&mut self, username: &str) -> packet::WriteResult<()> {
        self.state = State::Greeting;
        self.send(&packet::Packet::Handshake { username: username.to_string() })
    }

    fn fail(&mut self, reason: String, owned: bool) {
        if self.disconnect.is_none() {
            self.disconnect = Some(Disconnect { reason, owned });
        } else if owned {
            drop(reason);
        }
        self.state = State::Closed;
    }

    pub fn handle(
        &mut self,
        level: &mut game::Level,
        username: &str,
        message: packet::Packet,
    ) -> Result<()> {
        if let packet::Packet::KickDisconnect { reason } = &message {
            let copy = reason.clone();
            self.fail(copy, true);
            return Ok(());
        }

        match self.state {
            State::Closed => Ok(()),
            State::Greeting => match message {
                packet::Packet::Handshake { .. } => {
                    self.state = State::AwaitingLogin;
                    self.send(&packet::Packet::Login {
                        protocol_version: packet::PROTOCOL_VERSION,
                        username: username.to_string(),
                        map_seed: 0,
                        dimension: 0,
                    })?;
                    Ok(())
                }
                _ => {
                    self.fail("Server spoke out of turn".to_string(), false);
                    Ok(())
                }
            },
            State::AwaitingLogin => match message {
                packet::Packet::Login { protocol_version, map_seed, dimension, .. } => {
                    self.entity_id = protocol_version as u32;
                    self.map_seed = map_seed;
                    self.dimension = world::Dimension::from_backing_int(dimension as i32);
                    self.state = State::Playing;
                    Ok(())
                }
                _ => {
                    self.fail("Server spoke out of turn".to_string(), false);
                    Ok(())
                }
            },
            State::Playing => self.handle_playing(level, message),
        }
    }

    /// Drive the connection against the workspace `rosebed-level` hub.
    ///
    /// [`Connection::handle`] speaks the reduced wire [`game::Level`]; this
    /// adapter bridges the two hubs instead of asking callers to fork their
    /// state:
    /// - `rosebed_world::World` is the same type in both hubs, so it is
    ///   swapped into the wire level for the call and swapped back afterwards;
    /// - the local players are the same `rosebed_player::Player` type (the
    ///   workspace hub keeps them behind `Rc<RefCell<_>>`), so each one is
    ///   swapped into the wire level and swapped back;
    /// - the wire entity lists stay with the connection across calls.
    ///
    /// Callers that hold a `rosebed_level::level::Level` should prefer this
    /// over [`Connection::handle`] plus a hand-built wire level.
    ///
    /// PORT-STUB: the two hubs carry different entity models. The workspace
    /// hub's manager stores heap-pinned shim animals and shared
    /// `Rc<RefCell<Player>>` occupants, while this wire hub drives value
    /// `rosebed-animal::Animal` bodies and value `rosebed_player::Player`
    /// occupants. The entity types (and their owners) are not
    /// interchangeable, so entities spawned by the connection live in
    /// [`Connection::wire_level`] rather than being merged into the caller's
    /// level.
    pub fn handle_with_level(
        &mut self,
        level: &mut rosebed_level::level::Level,
        username: &str,
        message: packet::Packet,
    ) -> Result<()> {
        self.with_wire_level(level, |connection, wire| {
            connection.handle(wire, username, message)
        })
    }

    /// The wire-side level kept by [`Connection::handle_with_level`], once it
    /// has run. Its entity lists are the entities the server spawned.
    pub fn wire_level(&self) -> Option<&game::Level> {
        self.wire_level.as_ref()
    }

    /// The wire-side level, mutably, for ticking its bodies.
    pub fn wire_level_mut(&mut self) -> Option<&mut game::Level> {
        self.wire_level.as_mut()
    }

    fn with_wire_level<R>(
        &mut self,
        level: &mut rosebed_level::level::Level,
        drive: impl FnOnce(&mut Connection, &mut game::Level) -> R,
    ) -> R {
        let mut wire = match self.wire_level.take() {
            Some(wire) => wire,
            None => {
                let dimension = match level.generator.dimension() {
                    rosebed_core::world::dimension::Dimension::Overworld => {
                        world::Dimension::Overworld
                    }
                    rosebed_core::world::dimension::Dimension::Nether => world::Dimension::Nether,
                };
                game::Level::init(world::Generator::new(
                    dimension,
                    level.generator.world_seed(),
                ))
            }
        };

        std::mem::swap(&mut wire.world_map, &mut level.world_map);

        wire.occupants = level
            .occupants
            .iter()
            .map(|occupant| game::Occupant {
                player: game::Player::spawn(Vec3::ZERO),
                active: occupant.active,
            })
            .collect();
        for (target, source) in level.occupants.iter().zip(wire.occupants.iter_mut()) {
            std::mem::swap(&mut *target.player.borrow_mut(), &mut source.player);
        }

        wire.roster = level.roster.iter().map(|player| player.borrow().base.id).collect();
        wire.spawn = level.spawn;
        wire.tick_count = level.tick_count;

        let result = drive(self, &mut wire);

        std::mem::swap(&mut wire.world_map, &mut level.world_map);
        for (target, source) in level.occupants.iter().zip(wire.occupants.iter_mut()) {
            std::mem::swap(&mut *target.player.borrow_mut(), &mut source.player);
        }
        level.spawn = wire.spawn;
        level.tick_count = wire.tick_count;

        self.wire_level = Some(wire);
        result
    }

    fn handle_playing(&mut self, level: &mut game::Level, message: packet::Packet) -> Result<()> {
        match message {
            packet::Packet::KeepAlive => {}
            packet::Packet::SpawnPosition { x, y, z } => self.spawn = [x, y, z],
            packet::Packet::UpdateTime { time } => level.world_map.time = time,
            packet::Packet::UpdateHealth { health } => {
                self.health = health as i32;
                if !level.occupants.is_empty() {
                    let player = &mut level.occupants[0].player;
                    if self.health_seen {
                        player.set_health(health as i32);
                    } else {
                        player.health = health as i32;
                    }
                    self.health_seen = true;
                }
            }
            packet::Packet::Respawn { dimension } => {
                let target = world::Dimension::from_backing_int(dimension as i32);
                if target != self.dimension {
                    self.dimension = target;
                    self.pending_dimension = Some(target);
                    self.placed = false;
                    self.peers.clear();
                    self.opened = None;
                    return Ok(());
                }
                if !level.occupants.is_empty() {
                    let player = &mut level.occupants[0].player;
                    let position = player.base.position;
                    player.respawn(position);
                    self.health = player.health;
                }
            }
            packet::Packet::Chat { message } => {
                let mut line = ChatLine::default();
                line.len = message.len().min(line.bytes.len());
                line.bytes[..line.len].copy_from_slice(&message.as_bytes()[..line.len]);
                self.chat.push(line);
            }
            packet::Packet::NamedEntitySpawn {
                entity_id,
                name,
                x,
                y,
                z,
                rotation,
                pitch,
                current_item: _,
            } => self.spawn_peer(entity_id as game::EntityId, &name, x, y, z, rotation, pitch),
            packet::Packet::MobSpawn {
                entity_id,
                kind,
                x,
                y,
                z,
                yaw,
                pitch,
                metadata,
            } => spawn_mob(
                level,
                entity_id as game::EntityId,
                kind,
                x,
                y,
                z,
                yaw,
                pitch,
                &metadata,
            ),
            packet::Packet::PickupSpawn {
                entity_id,
                item_id,
                count,
                damage,
                x,
                y,
                z,
                rotation,
                pitch,
                roll,
            } => spawn_item(
                level,
                entity_id as game::EntityId,
                item_id,
                count,
                damage,
                x,
                y,
                z,
                rotation,
                pitch,
                roll,
            ),
            packet::Packet::VehicleSpawn {
                entity_id,
                kind,
                x,
                y,
                z,
                thrower_id,
                speed_x,
                speed_y,
                speed_z,
            } => spawn_vehicle(
                level,
                entity_id as game::EntityId,
                kind,
                x,
                y,
                z,
                thrower_id,
                speed_x,
                speed_y,
                speed_z,
            ),
            packet::Packet::EntityPainting { entity_id, title, x, y, z, direction } => {
                spawn_painting(level, entity_id as game::EntityId, &title, x, y, z, direction)
            }
            packet::Packet::EntityMetadata { entity_id, metadata } => {
                adopt_watched(level, entity_id as game::EntityId, &metadata)
            }
            packet::Packet::PlayerInventory { entity_id, slot, item_id, damage } => {
                self.outfit_peer(entity_id as game::EntityId, slot, item_id, damage)
            }
            packet::Packet::EntityVelocity { entity_id, motion_x, motion_y, motion_z } => {
                if let Some(mut moved) = self.body_by_id(level, entity_id as game::EntityId) {
                    moved.base_mut().motion = Vec3::new(
                        decode_velocity(motion_x),
                        decode_velocity(motion_y),
                        decode_velocity(motion_z),
                    );
                }
            }
            packet::Packet::EntityStatus { entity_id, status } => {
                self.entity_status(level, entity_id as game::EntityId, status)
            }
            packet::Packet::AttachEntity { entity_id, vehicle_id } => self.attach_entity(
                level,
                entity_id as game::EntityId,
                vehicle_id as game::EntityId,
            ),
            packet::Packet::Collect { collected_id, collector_id } => {
                self.collect_item(level, collected_id as game::EntityId, collector_id as game::EntityId)
            }
            packet::Packet::Animation { entity_id, animate } => {
                let id: game::EntityId = entity_id as game::EntityId;
                if animate == packet::Animation::SWING {
                    let Some(peer) = self.peer_by_id(id) else {
                        return Ok(());
                    };
                    peer.player.swing_item();
                } else if animate == packet::Animation::WAKE_UP {
                    if id == self.entity_id {
                        if let Some(occupant) = level.occupants.first_mut() {
                            occupant
                                .player
                                .wake_up(&mut level.world_map, false, false)
                                .map_err(|_| std::io::Error::other("could not wake player"))?;
                        }
                    } else if let Some(peer) = self.peers.iter_mut().find(|peer| peer.id == id) {
                        peer.player
                            .wake_up(&mut level.world_map, false, false)
                            .map_err(|_| std::io::Error::other("could not wake player"))?;
                    }
                }
            }
            packet::Packet::Sleep { entity_id, state, x, y, z } => {
                if state != packet::ENTER_BED_STATE {
                    return Ok(());
                }
                let id: game::EntityId = entity_id as game::EntityId;
                let pos = BlockPos::new(x, y as i32, z);
                if id == self.entity_id {
                    if let Some(occupant) = level.occupants.first_mut() {
                        occupant.player.lay_in_bed(&level.world_map, pos);
                    }
                } else if let Some(peer) = self.peers.iter_mut().find(|peer| peer.id == id) {
                    peer.player.lay_in_bed(&level.world_map, pos);
                }
            }
            packet::Packet::DestroyEntity { entity_id } => {
                let id: game::EntityId = entity_id as game::EntityId;
                self.remove_peer(id);
                level.entities.remove_by_id(id);
            }
            packet::Packet::EntityTeleport { entity_id, x, y, z, yaw, pitch } => {
                if let Some(mut moved) = self.body_by_id(level, entity_id as game::EntityId) {
                    moved.warp(x, y, z, decode_rotation(yaw), decode_rotation(pitch));
                }
            }
            packet::Packet::RelEntityMove { entity_id, dx, dy, dz } => {
                if let Some(mut moved) = self.body_by_id(level, entity_id as game::EntityId) {
                    let (yaw, pitch) = (moved.yaw(), moved.pitch());
                    moved.steer(true, dx, dy, dz, yaw, pitch);
                }
            }
            packet::Packet::EntityLook { entity_id, yaw, pitch } => {
                if let Some(mut moved) = self.body_by_id(level, entity_id as game::EntityId) {
                    moved.steer(false, 0, 0, 0, decode_rotation(yaw), decode_rotation(pitch));
                }
            }
            packet::Packet::RelEntityMoveLook { entity_id, dx, dy, dz, yaw, pitch } => {
                if let Some(mut moved) = self.body_by_id(level, entity_id as game::EntityId) {
                    moved.steer(
                        true,
                        dx,
                        dy,
                        dz,
                        decode_rotation(yaw),
                        decode_rotation(pitch),
                    );
                }
            }
            packet::Packet::PlayerLookMove { x, y: _, stance, z, yaw, pitch, on_ground: _ } => {
                self.place_player(level, x, stance, z, yaw, pitch)
            }
            packet::Packet::PreChunk { x, z, load } => self.pre_chunk(level, x, z, load),
            packet::Packet::MapChunk { x, y, z, size_x, size_y, size_z, compressed } => {
                self.map_chunk(level, x, y, z, size_x, size_y, size_z, &compressed)
            }
            packet::Packet::Statistic { stat_id, amount } => {
                let Some(stat) = game::stats::key_from_stat_id(stat_id as u32) else {
                    return Ok(());
                };
                self.awarded.push(Awarded { stat, amount });
            }
            packet::Packet::PlayNoteBlock { x, y, z, instrument, pitch } => {
                let Some(instrument) = world::note_instrument_from_backing_int(instrument)
                else {
                    return Ok(());
                };
                level.world_map.play_note_at(BlockPos::new(x, y as i32, z), instrument, pitch)
            }
            packet::Packet::Explosion { x, y, z, radius, broken } => {
                self.show_blast(level, x, y, z, radius, &broken)
            }
            packet::Packet::Weather { entity_id, kind, x, y, z } => {
                if kind != packet::WeatherKind::LIGHTNING {
                    return Ok(());
                }
                let at = Vec3::new(
                    game::Remote::decode(x),
                    game::Remote::decode(y),
                    game::Remote::decode(z),
                );
                level.entities.show_lightning(
                    entity_id as game::EntityId,
                    at,
                    &mut level.world_map.rand,
                );
            }
            packet::Packet::Bed { state } => {
                if state == packet::BedState::RAIN_STARTS {
                    level.world_map.weather.raining = true;
                } else if state == packet::BedState::RAIN_STOPS {
                    level.world_map.weather.raining = false;
                }
                if state != packet::BedState::NOT_VALID {
                    return Ok(());
                }
                let mut line = ChatLine::default();
                line.len = BED_NOT_VALID_LINE.len().min(line.bytes.len());
                line.bytes[..line.len].copy_from_slice(&BED_NOT_VALID_LINE.as_bytes()[..line.len]);
                self.chat.push(line);
            }
            packet::Packet::MapData { kind, map_id, data } => {
                if kind != world::Item::map.raw() as i16 {
                    return Ok(());
                }
                let map = level.world_map.map_data(map_id);
                map.apply_payload(&data);
            }
            packet::Packet::UpdateSign { x, y, z, lines } => {
                let y: i32 = y as i32;
                let post = level.world_map.add_sign(BlockPos::new(x, y, z));
                for (index, text) in lines.iter().enumerate() {
                    post.set_line(index, text.as_bytes());
                }
            }
            packet::Packet::OpenWindow { window_id, kind, title: _, slots } => {
                self.open_window(level, window_id, kind, slots)
            }
            packet::Packet::CloseWindow { window_id: _ } => self.close_open_window(),
            packet::Packet::SetSlot { window_id, slot, stack } => {
                self.set_slot(level, window_id, slot, stack)
            }
            packet::Packet::WindowItems { window_id, stacks } => {
                self.set_window_contents(level, window_id, &stacks)
            }
            packet::Packet::UpdateProgressbar { window_id, bar, value } => {
                self.set_progress(level, window_id, bar, value)
            }
            packet::Packet::BlockChange { x, y, z, block, metadata } => {
                self.block_change(level, x, y, z, block, metadata)
            }
            packet::Packet::DoorChange { effect, x, y, z, data } => {
                let Some(effect) = world::AuxSfx::from_id(effect) else {
                    return Ok(());
                };
                level.world_map.play_aux_sfx(effect, BlockPos::new(x, y as i32, z), data);
            }
            packet::Packet::MultiBlockChange { chunk_x, chunk_z, coordinates, types, metadata } => {
                self.multi_block_change(level, chunk_x, chunk_z, &coordinates, &types, &metadata)
            }
            _ => {}
        }
        Ok(())
    }

    /// `Connection.tickBodies`: tick the remote peers, mobs, vehicles and the
    /// server-driven entities under the world's weather.
    pub fn tick_bodies(&mut self, level: &mut game::Level) -> Result<()> {
        level.world_map.weather.tick_strength();

        level.entities.tick_lightning(&mut level.world_map, &mut level.roster);

        for peer in &mut self.peers {
            peer.player.tick_remote();
        }

        for entry in &mut level.entities.mobs {
            (game::mob::get(entry.type_id).tick)(&mut entry.animal, &mut level.world_map);
        }

        for vehicle in &mut level.entities.boats {
            vehicle.base.begin_tick();
            vehicle.prev_yaw = vehicle.yaw;
            vehicle.prev_pitch = vehicle.pitch;
            game::step_remote(vehicle);
        }

        for vehicle in &mut level.entities.minecarts {
            vehicle.base.begin_tick();
            vehicle.prev_yaw = vehicle.yaw;
            vehicle.prev_pitch = vehicle.pitch;
            game::step_remote(vehicle);
        }

        level.entities.tick_items(&mut level.world_map, &level.roster);
        level.entities.tick_primed(&mut level.world_map, &level.roster);
        level.entities.tick_arrows(&mut level.world_map, &level.roster);
        level.entities.tick_fireballs(&mut level.world_map, &level.roster);
        level.entities.tick_thrown(&mut level.world_map, &level.roster);
        level.entities.tick_hooks(&mut level.world_map, &level.roster);
        tick_remote_falling_blocks(level);
        Ok(())
    }

    pub fn peer_by_id(&mut self, id: game::EntityId) -> Option<&mut Peer> {
        self.peers.iter_mut().find(|peer| peer.id == id)
    }

    fn remove_peer(&mut self, id: game::EntityId) {
        if let Some(index) = self.peers.iter().position(|peer| peer.id == id) {
            self.peers.remove(index);
        }
    }

    /// `Connection.playerById`: the local player first, then a peer.
    ///
    /// `occupants` is passed separately instead of the whole `Level` so the
    /// caller can keep using `level.world_map` while the player is borrowed.
    fn player_by_id<'a>(
        &'a mut self,
        occupants: &'a mut Vec<game::Occupant>,
        id: game::EntityId,
    ) -> Option<&'a mut game::Player> {
        if id == self.entity_id {
            if occupants.is_empty() {
                return None;
            }
            return Some(&mut occupants[0].player);
        }
        let peer = self.peer_by_id(id)?;
        Some(&mut peer.player)
    }

    fn body_by_id<'a>(
        &'a mut self,
        level: &'a mut game::Level,
        id: game::EntityId,
    ) -> Option<Body<'a>> {
        if let Some(peer) = self.peers.iter_mut().find(|peer| peer.id == id) {
            if peer.player.base.remote.is_none() {
                return None;
            }
            return Some(Body::Player(&mut peer.player));
        }
        if let Some(index) =
            level.entities.mobs.iter().position(|entry| entry.animal.base.id == id)
        {
            let entry = &mut level.entities.mobs[index];
            if entry.animal.base.remote.is_none() {
                return None;
            }
            return Some(Body::Animal(&mut entry.animal));
        }

        // `Entities.wire_kinds` order: items, arrows, fireballs, thrown,
        // falling blocks, primed tnt, boats, minecarts, hooks. Re-borrowing by
        // index keeps each collection's borrow from outliving its probe.
        macro_rules! wire_body {
            ($list:ident, $variant:ident) => {
                if let Some(index) = level
                    .entities
                    .$list
                    .iter()
                    .position(|entity| entity.base.id == id && entity.base.remote.is_some())
                {
                    return Some(Body::$variant(&mut level.entities.$list[index]));
                }
            };
        }

        wire_body!(items, Item);
        wire_body!(arrows, Arrow);
        wire_body!(fireballs, Fireball);
        wire_body!(thrown, Thrown);
        wire_body!(falling_blocks, FallingBlock);
        wire_body!(primed, PrimedTnt);
        wire_body!(boats, Boat);
        wire_body!(minecarts, Minecart);
        wire_body!(hooks, Hook);
        None
    }

    fn spawn_peer(
        &mut self,
        id: game::EntityId,
        name: &str,
        x: i32,
        y: i32,
        z: i32,
        rotation: i8,
        pitch: i8,
    ) {
        self.remove_peer(id);

        let mut peer = Peer {
            id,
            name: NameBuffer::default(),
            player: game::Player::spawn(Vec3::ZERO),
        };
        peer.name.set(name);
        peer.player.base.id = id;

        {
            let mut placed = Body::Player(&mut peer.player);
            placed.place(x, y, z, decode_rotation(rotation), decode_rotation(pitch));
        }

        self.peers.push(peer);
    }

    fn outfit_peer(
        &mut self,
        entity_id: game::EntityId,
        slot: i16,
        item_id: i16,
        damage: i16,
    ) {
        let Some(peer) = self.peer_by_id(entity_id) else {
            return;
        };
        let worn: Option<game::InventoryStack> = if item_id < 0 {
            None
        } else {
            Some(game::InventoryStack {
                id: game::InventoryId::from_numeric(item_id),
                count: 1,
                meta: damage as u16,
            })
        };

        if slot == 0 {
            let selected = peer.player.inventory.selected as usize;
            peer.player.inventory.slots[selected] = worn;
            return;
        }
        let armour = slot - 1;
        if armour < 0 || armour >= game::ARMOR_SIZE as i16 {
            return;
        }
        peer.player.inventory.armor[armour as usize] = worn;
    }

    fn entity_status(
        &mut self,
        level: &mut game::Level,
        id: game::EntityId,
        status: packet::EntityStatus,
    ) {
        let game::Level { world_map, entities, occupants, .. } = level;
        if let Some(player) = self.player_by_id(occupants, id) {
            if status == packet::EntityStatus::HURT {
                player.hurt_time = HURT_FLASH_TICKS;
                player.limb_swing_amount = 1.5;
                player.play_hurt_sound(world_map);
            } else if status == packet::EntityStatus::DEATH {
                player.play_hurt_sound(world_map);
                player.health = 0;
                player.death_time = 1;
            }
            return;
        }

        if status == packet::EntityStatus::WOLF_SHAKE {
            if entities.mob_by_id(id).is_some_and(|entry| entry.type_id == game::mob::WOLF) {
                // PORT-STUB: the real `Wolf` lives in `rosebed-monsters-rare`
                // over that crate's shim animal, so the shake animation state
                // is kept beside this connection's base `Animal`.
                entities.wolf_shake.insert(
                    id,
                    game::WolfShake { shaking: true, running: false, time: 0.0, prev_time: 0.0 },
                );
            }
            return;
        }

        let Some(entry) = entities.mob_by_id(id) else {
            return;
        };
        if status == packet::EntityStatus::HURT {
            entry.animal.hurt_time = HURT_FLASH_TICKS;
            entry.animal.limb_swing_amount = 1.5;
            if let Some(sound) = entry.animal.hurt_sound {
                let pitch =
                    (world_map.rand.next_float() - world_map.rand.next_float()) * 0.2 + 1.0;
                world_map.play_sound_effect(
                    entry.animal.base.position,
                    sound,
                    entry.animal.sound_volume,
                    pitch,
                );
            }
        } else if status == packet::EntityStatus::DEATH {
            if let Some(sound) = entry.animal.death_sound {
                let pitch =
                    (world_map.rand.next_float() - world_map.rand.next_float()) * 0.2 + 1.0;
                world_map.play_sound_effect(
                    entry.animal.base.position,
                    sound,
                    entry.animal.sound_volume,
                    pitch,
                );
            }
            entry.animal.health = 0;
            entry.animal.death_time = 1;
        }
    }

    fn attach_entity(
        &mut self,
        level: &mut game::Level,
        id: game::EntityId,
        vehicle: game::EntityId,
    ) {
        if id == self.entity_id {
            if !level.occupants.is_empty() {
                level.occupants[0].player.riding = vehicle;
            }
            return;
        }
        let Some(peer) = self.peer_by_id(id) else {
            return;
        };
        peer.player.riding = vehicle;
    }

    fn collect_item(
        &mut self,
        level: &mut game::Level,
        collected: game::EntityId,
        collector: game::EntityId,
    ) {
        let _ = collector;
        let Some(index) = level
            .entities
            .items
            .iter()
            .position(|dropped| dropped.base.id == collected)
        else {
            return;
        };
        let dropped = level.entities.items.remove(index);
        level.entities.pickups.push(game::spawn_pickup(&dropped));
        let pitch = game::ItemEntity::pickup_pitch(&mut level.world_map.rand);
        level.world_map.play_sound_effect(
            dropped.base.position,
            assets::sounds::random::POP,
            game::item_entity::PICKUP_VOLUME,
            pitch,
        );
    }

    fn place_player(
        &mut self,
        level: &mut game::Level,
        x: f64,
        y: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
    ) {
        let player = &mut level.occupants[0].player;
        player.base.position = Vec3::new(x, y, z);
        player.base.prev_position = player.base.position;
        player.base.motion = Vec3::ZERO;
        player.yaw = yaw;
        player.pitch = pitch;
        player.prev_yaw = yaw;
        player.prev_pitch = pitch;
        self.placed = true;
    }

    fn pre_chunk(&mut self, level: &mut game::Level, chunk_x: i32, chunk_z: i32, load: bool) {
        if load {
            level.world_map.create_chunk(chunk_x, chunk_z);
            return;
        }
        level.world_map.forget_chunk(chunk_x, chunk_z);
        if self.loaded_chunks > 0 {
            self.loaded_chunks -= 1;
        }
    }

    fn map_chunk(
        &mut self,
        level: &mut game::Level,
        x: i32,
        y: i16,
        z: i32,
        size_x: u8,
        size_y: u8,
        size_z: u8,
        compressed: &[u8],
    ) {
        let width = world::CHUNK_WIDTH as i32;
        let coord = world::ChunkCoord {
            x: x.div_euclid(width),
            z: z.div_euclid(width),
        };

        if size_x as usize != world::CHUNK_WIDTH
            || size_z as usize != world::CHUNK_WIDTH
            || size_y as usize != world::CHUNK_HEIGHT
        {
            return self.map_chunk_box(level, coord, x, y, z, size_x, size_y, size_z, compressed);
        }

        let chunk = level.world_map.create_chunk(coord.x, coord.z);
        if world::chunk_payload::decompress_full(chunk, compressed).is_err() {
            return;
        }

        level.world_map.mark_decorated(coord.x, coord.z);
        self.loaded_chunks += 1;
    }

    fn map_chunk_box(
        &mut self,
        level: &mut game::Level,
        coord: world::ChunkCoord,
        x: i32,
        y: i16,
        z: i32,
        size_x: u8,
        size_y: u8,
        size_z: u8,
        compressed: &[u8],
    ) {
        let width = world::CHUNK_WIDTH as i32;
        let Some(chunk) = level.world_map.get_chunk_mut(coord.x, coord.z) else {
            return;
        };

        if y < 0 {
            return;
        }
        let payload_box = world::chunk_payload::Box {
            x: x.rem_euclid(width) as u32,
            y: y as u32,
            z: z.rem_euclid(width) as u32,
            size_x: size_x as u32,
            size_y: size_y as u32,
            size_z: size_z as u32,
        };
        if world::chunk_payload::decompress_box(chunk, payload_box, compressed).is_err() {
            return;
        }

        for bx in payload_box.x..payload_box.x + payload_box.size_x {
            for bz in payload_box.z..payload_box.z + payload_box.size_z {
                level.world_map.mark_changed(BlockPos::new(
                    coord.x * width + bx as i32,
                    payload_box.y as i32,
                    coord.z * width + bz as i32,
                ));
            }
        }
    }

    fn block_change(
        &mut self,
        level: &mut game::Level,
        x: i32,
        y: u8,
        z: i32,
        block: u8,
        metadata: u8,
    ) {
        let pos = BlockPos::new(x, y as i32, z);
        level.world_map.set_block(pos, world::Block::from_id(block));
        level.world_map.set_block_metadata(pos, metadata & 0x0f);
        level.world_map.mark_changed(pos);
    }

    fn multi_block_change(
        &mut self,
        level: &mut game::Level,
        chunk_x: i32,
        chunk_z: i32,
        coordinates: &[i16],
        types: &[u8],
        metadata: &[u8],
    ) {
        let width = world::CHUNK_WIDTH as i32;
        for ((packed_xz, block), meta) in coordinates.iter().zip(types).zip(metadata) {
            let raw: u16 = *packed_xz as u16;
            let local_x: i32 = ((raw >> 12) & 0x0f) as i32;
            let local_z: i32 = ((raw >> 8) & 0x0f) as i32;
            let y: i32 = (raw & 0xff) as i32;
            self.block_change(
                level,
                chunk_x * width + local_x,
                y as u8,
                chunk_z * width + local_z,
                *block,
                *meta,
            );
        }
    }

    pub fn report_position(&mut self, player: &game::Player) -> packet::WriteResult<()> {
        if self.state != State::Playing || !self.placed {
            return Ok(());
        }
        self.send(&packet::Packet::PlayerLookMove {
            x: player.base.position.x,
            y: player.base.position.y,
            stance: player.base.position.y + game::PLAYER_EYE_HEIGHT,
            z: player.base.position.z,
            yaw: player.yaw,
            pitch: player.pitch,
            on_ground: player.base.on_ground,
        })
    }

    pub fn take_chat(&mut self) -> Vec<ChatLine> {
        std::mem::take(&mut self.chat)
    }

    pub fn take_awards(&mut self) -> Vec<Awarded> {
        std::mem::take(&mut self.awarded)
    }

    pub fn take_dimension_change(&mut self) -> Option<world::Dimension> {
        let target = self.pending_dimension?;
        self.pending_dimension = None;
        Some(target)
    }

    pub fn say(&mut self, message: &str) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::Chat { message: message.to_string() })
    }

    pub fn report_swing(&mut self) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::Animation {
            entity_id: self.entity_id as i32,
            animate: packet::Animation::SWING,
        })
    }

    pub fn open_window_id(&self) -> i8 {
        match self.opened {
            Some(open) => open.id,
            None => PLAYER_WINDOW,
        }
    }

    pub fn report_window_click(
        &mut self,
        slot: i16,
        right_click: bool,
        shift: bool,
        carried: Option<world::Stack>,
    ) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.window_action = self.window_action.wrapping_add(1);
        self.send(&packet::Packet::WindowClick {
            window_id: self.open_window_id(),
            slot,
            right_click: if right_click { 1 } else { 0 },
            action: self.window_action,
            shift,
            held: game::wire::to_stack(carried),
        })
    }

    pub fn report_sign(
        &mut self,
        pos: BlockPos,
        post: &world::sign::Sign,
    ) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&game::wire::sign_packet(pos, post))
    }

    pub fn report_close_window(&mut self) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        let id = self.open_window_id();
        self.close_open_window();
        self.send(&packet::Packet::CloseWindow { window_id: id })
    }

    fn player_slot(
        level: &mut game::Level,
        slot: usize,
        store: usize,
    ) -> Option<SlotTarget<'_>> {
        if level.occupants.is_empty() {
            return None;
        }
        let player = &mut level.occupants[0].player;

        let offset = slot - store;
        let main_rows = game::INVENTORY_SIZE - game::HOTBAR_SIZE;
        if offset < main_rows {
            return Some(SlotTarget::Inventory(
                &mut player.inventory.slots[game::HOTBAR_SIZE + offset],
            ));
        }
        if offset < game::INVENTORY_SIZE {
            return Some(SlotTarget::Inventory(
                &mut player.inventory.slots[offset - main_rows],
            ));
        }
        None
    }

    fn store_slot<'a>(
        &'a mut self,
        level: &'a mut game::Level,
        open: Opened,
        slot: usize,
    ) -> Option<SlotTarget<'a>> {
        match open.kind {
            packet::Window::WORKBENCH => {
                if slot == CRAFT_RESULT_SLOT {
                    return None;
                }
                Some(SlotTarget::World(&mut self.workbench[slot - CRAFT_INPUT_START]))
            }
            packet::Window::FURNACE => {
                let fire = level.world_map.furnace_at(BlockPos::new(
                    open.at[0],
                    open.at[1],
                    open.at[2],
                ))?;
                match slot {
                    0 => Some(SlotTarget::World(&mut fire.input)),
                    1 => Some(SlotTarget::World(&mut fire.fuel)),
                    2 => Some(SlotTarget::World(&mut fire.output)),
                    _ => None,
                }
            }
            packet::Window::DISPENSER => {
                let trap = level.world_map.dispenser_at(BlockPos::new(
                    open.at[0],
                    open.at[1],
                    open.at[2],
                ))?;
                Some(SlotTarget::World(trap.slot(slot)))
            }
            packet::Window::CHEST => {
                if open.cart != game::NO_ID {
                    let cart = level.entities.minecart_by_id(open.cart)?;
                    return Some(SlotTarget::Minecart(cart.slot(slot)));
                }
                let pair = level.world_map.chest_pair_at(BlockPos::new(
                    open.at[0],
                    open.at[1],
                    open.at[2],
                ));
                let half = if slot < world::chest::slot_count {
                    pair.upper
                } else {
                    pair.lower?
                };
                let box_ = level.world_map.chest_at(half)?;
                Some(SlotTarget::World(box_.slot(slot % world::chest::slot_count)))
            }
            _ => None,
        }
    }

    fn window_slot<'a>(
        &'a mut self,
        level: &'a mut game::Level,
        slot: usize,
    ) -> Option<SlotTarget<'a>> {
        if let Some(open) = self.opened {
            if slot < open.store {
                return self.store_slot(level, open, slot);
            }
            return Self::player_slot(level, slot, open.store);
        }

        if slot == CRAFT_RESULT_SLOT {
            return None;
        }
        if slot < ARMOR_START {
            return Some(SlotTarget::World(&mut self.crafting[slot - CRAFT_INPUT_START]));
        }

        if level.occupants.is_empty() {
            return None;
        }
        let player = &mut level.occupants[0].player;

        if slot < MAIN_START {
            return Some(SlotTarget::Inventory(&mut player.inventory.armor[slot - ARMOR_START]));
        }
        if slot < HOTBAR_START {
            return Some(SlotTarget::Inventory(&mut player.inventory.slots[slot]));
        }
        if slot < PLAYER_WINDOW_SLOTS {
            return Some(SlotTarget::Inventory(
                &mut player.inventory.slots[slot - HOTBAR_START],
            ));
        }
        None
    }

    fn open_window(
        &mut self,
        level: &mut game::Level,
        window_id: i8,
        kind: packet::Window,
        slots: i8,
    ) {
        let store: usize = slots.max(0) as usize;
        let mut open = Opened {
            id: window_id,
            kind,
            store,
            at: self.aiming_at,
            cart: self.aiming_cart,
        };
        if kind == packet::Window::WORKBENCH {
            open.store = WORKBENCH_GRID + 1;
            self.workbench = [None; WORKBENCH_GRID];
        }

        match kind {
            packet::Window::FURNACE => {
                level.world_map.add_furnace(BlockPos::new(open.at[0], open.at[1], open.at[2]));
            }
            packet::Window::DISPENSER => {
                level.world_map.add_dispenser(BlockPos::new(open.at[0], open.at[1], open.at[2]));
            }
            packet::Window::CHEST => {
                if open.cart == game::NO_ID {
                    let pair = level.world_map.chest_pair_at(BlockPos::new(
                        open.at[0],
                        open.at[1],
                        open.at[2],
                    ));
                    level.world_map.add_chest(pair.upper);
                    if let Some(at) = pair.lower {
                        level.world_map.add_chest(at);
                    }
                }
            }
            _ => {}
        }

        self.opened = Some(open);
        self.window_action = 0;
    }

    pub fn aim_at_block(&mut self, pos: BlockPos) {
        self.aiming_at = [pos.x, pos.y, pos.z];
        self.aiming_cart = game::NO_ID;
    }

    pub fn aim_at_minecart(&mut self, id: game::EntityId) {
        self.aiming_cart = id;
    }

    pub fn close_open_window(&mut self) {
        self.opened = None;
        self.window_action = 0;
    }

    fn set_slot(
        &mut self,
        level: &mut game::Level,
        window_id: i8,
        slot: i16,
        stack: Option<packet::Stack>,
    ) {
        if window_id == CARRIED_WINDOW && slot == CARRIED_SLOT {
            self.carried = game::wire::from_stack(stack);
            return;
        }
        if window_id != self.open_window_id() || slot < 0 {
            return;
        }
        let Some(mut target) = self.window_slot(level, slot as usize) else {
            return;
        };
        target.assign(game::wire::from_stack(stack));
    }

    fn show_blast(
        &mut self,
        level: &mut game::Level,
        x: f64,
        y: f64,
        z: f64,
        radius: f32,
        broken: &[[i8; 3]],
    ) {
        let at = Vec3::new(x, y, z);
        let pitch = game::explosion::blast_pitch(&mut level.world_map.rand);
        level.world_map.play_sound_effect(
            at,
            assets::sounds::random::EXPLODE,
            game::explosion::BLAST_VOLUME,
            pitch,
        );

        let origin: [i32; 3] = [int_from_float(x), int_from_float(y), int_from_float(z)];

        for offset in broken {
            let cell = Vec3::new(
                (origin[0] + offset[0] as i32) as f64 + level.world_map.rand.next_double(),
                (origin[1] + offset[1] as i32) as f64 + level.world_map.rand.next_double(),
                (origin[2] + offset[2] as i32) as f64 + level.world_map.rand.next_double(),
            );
            let away = cell.sub(at);
            let reach = (away.x * away.x + away.y * away.y + away.z * away.z).sqrt();
            if reach <= 0.0 {
                continue;
            }

            let mut speed = BLAST_DRIFT / (reach / radius as f64 + BLAST_FALLOFF);
            // The product is rounded in f32 before widening, as in the original.
            speed *= (level.world_map.rand.next_float() * level.world_map.rand.next_float()
                + 0.3) as f64;
            let drift = Vec3::new(
                away.x / reach * speed,
                away.y / reach * speed,
                away.z / reach * speed,
            );
            let rand = &mut level.world_map.rand;
            level
                .entities
                .particles
                .push(game::particle::spawn_explode(cell, drift, rand));
            let rand = &mut level.world_map.rand;
            level
                .entities
                .particles
                .push(game::particle::spawn_smoke(cell, drift, rand));
        }
    }

    fn set_progress(
        &mut self,
        level: &mut game::Level,
        window_id: i8,
        bar: i16,
        value: i16,
    ) {
        let Some(open) = self.opened else {
            return;
        };
        if window_id != open.id || open.kind != packet::Window::FURNACE {
            return;
        }

        let Some(fire) =
            level.world_map.furnace_at(BlockPos::new(open.at[0], open.at[1], open.at[2]))
        else {
            return;
        };
        match bar {
            0 => fire.cook_time = value,
            1 => fire.burn_time = value,
            2 => fire.item_burn_time = value,
            _ => {}
        }
    }

    fn set_window_contents(
        &mut self,
        level: &mut game::Level,
        window_id: i8,
        stacks: &[Option<packet::Stack>],
    ) {
        for (slot, stack) in stacks.iter().enumerate() {
            self.set_slot(level, window_id, slot as i16, *stack);
        }
    }

    pub fn report_use(
        &mut self,
        target: game::EntityId,
        attack: bool,
    ) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::UseEntity {
            player_id: self.entity_id as i32,
            target_id: target as i32,
            action: if attack { packet::Use::ATTACK } else { packet::Use::INTERACT },
        })
    }

    pub fn report_sneak(&mut self, sneaking: bool) -> packet::WriteResult<()> {
        if self.state != State::Playing || sneaking == self.sneaking {
            return Ok(());
        }
        self.sneaking = sneaking;
        self.send(&packet::Packet::EntityAction {
            entity_id: self.entity_id as i32,
            state: if sneaking {
                packet::EntityAction::START_SNEAKING
            } else {
                packet::EntityAction::STOP_SNEAKING
            },
        })
    }

    pub fn report_held_slot(&mut self, slot: u8) -> packet::WriteResult<()> {
        let slot = slot & 0x0f;
        if self.state != State::Playing || slot == self.held_slot {
            return Ok(());
        }
        self.held_slot = slot;
        self.send(&packet::Packet::BlockItemSwitch { slot: slot as i16 })
    }

    pub fn report_respawn(&mut self) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::Respawn { dimension: 0 })
    }

    pub fn report_dig_start(&mut self, pos: BlockPos, face: u8) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::BlockDig {
            status: packet::Dig::STARTED,
            x: pos.x,
            y: u8_from_i32(pos.y),
            z: pos.z,
            face,
        })
    }

    pub fn report_dig(&mut self, pos: BlockPos, face: u8) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::BlockDig {
            status: packet::Dig::FINISHED,
            x: pos.x,
            y: u8_from_i32(pos.y),
            z: pos.z,
            face,
        })
    }

    pub fn report_use_in_air(&mut self, held: Option<packet::Stack>) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(&packet::Packet::Place {
            x: -1,
            y: packet::IN_AIR_FACE,
            z: -1,
            face: packet::IN_AIR_FACE,
            held,
        })
    }

    pub fn report_place(
        &mut self,
        pos: BlockPos,
        face: u8,
        held: Option<packet::Stack>,
    ) -> packet::WriteResult<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.aim_at_block(pos);
        self.send(&packet::Packet::Place {
            x: pos.x,
            y: u8_from_i32(pos.y),
            z: pos.z,
            face,
            held,
        })
    }
}

fn tick_remote_falling_blocks(level: &mut game::Level) {
    let mut index: usize = 0;
    while index < level.entities.falling_blocks.len() {
        if level.entities.falling_blocks[index].tick(&level.world_map) != game::FallingOutcome::Falling {
            level.entities.falling_blocks.swap_remove(index);
            continue;
        }
        index += 1;
    }
}

fn spawn_mob(
    level: &mut game::Level,
    id: game::EntityId,
    kind: u8,
    x: i32,
    y: i32,
    z: i32,
    yaw: i8,
    pitch: i8,
    metadata: &packet::Metadata,
) {
    let Some(type_id) = game::mob::by_wire_id(kind) else {
        return;
    };
    level.entities.remove_mob(id);

    let mob_type = game::mob::get(type_id);
    let mut animal = (mob_type.spawn)(Vec3::ZERO, &mut level.world_map.rand);

    game::mob::adopt(type_id, &mut animal, metadata);

    {
        let mut placed = Body::Animal(&mut animal);
        placed.place(x, y, z, decode_rotation(yaw), decode_rotation(pitch));
    }

    // The Zig `errdefer kind.destroy(animal, gpa)` only fires on an allocation
    // failure in `adoptMobAs`; the Rust collections cannot fail there.
    level.entities.adopt_mob_as(type_id, animal, id);
}

fn spawn_item(
    level: &mut game::Level,
    id: game::EntityId,
    item_id: i16,
    count: i8,
    damage: i16,
    x: i32,
    y: i32,
    z: i32,
    rotation: i8,
    pitch: i8,
    roll: i8,
) {
    level.entities.remove_by_id(id);

    let mut dropped = game::ItemEntity {
        base: game::Entity::init(
            Vec3::ZERO,
            game::item_entity::WIDTH,
            game::item_entity::HEIGHT,
        ),
        // The wire id space and `rosebed-block`'s are both the vanilla numeric
        // id space (`world::Id` is the world shim's pair over it).
        stack: rosebed_block::block::Stack {
            id: rosebed_block::block::Id::from_numeric(item_id),
            count: count.max(0) as u8,
            meta: damage as u16,
        },
        age: 0,
        health: game::item_entity::MAX_HEALTH,
        fire: 0,
        pickup_delay: 10,
        hover: 0.0,
    };
    dropped.base.id = id;

    {
        let mut placed = Body::Item(&mut dropped);
        placed.place(x, y, z, 0.0, 0.0);
    }
    dropped.base.motion = Vec3::new(
        decode_motion(rotation),
        decode_motion(pitch),
        decode_motion(roll),
    );

    level.entities.items.push(dropped);
}

fn spawn_painting(
    level: &mut game::Level,
    id: game::EntityId,
    title: &str,
    x: i32,
    y: i32,
    z: i32,
    direction: i32,
) {
    level.entities.remove_by_id(id);

    let Some(art) = game::painting::Art::by_title(title) else {
        return;
    };
    let facing: u8 = (direction as u32 & 0x3) as u8;

    let mut hung = game::painting::Painting::place([x, y, z], facing, art);
    hung.id = id;
    level.entities.paintings.push(hung);
}

fn spawn_vehicle(
    level: &mut game::Level,
    id: game::EntityId,
    kind: packet::Vehicle,
    x: i32,
    y: i32,
    z: i32,
    thrower_id: i32,
    speed_x: i16,
    speed_y: i16,
    speed_z: i16,
) {
    level.entities.remove_by_id(id);

    match kind {
        packet::Vehicle::BOAT => {
            let mut boat = game::boat::spawn(Vec3::ZERO);
            boat.base.id = id;
            Body::Boat(&mut boat).place(x, y, z, 0.0, 0.0);
            level.entities.boats.push(boat);
        }
        packet::Vehicle::MINECART
        | packet::Vehicle::MINECART_CHEST
        | packet::Vehicle::MINECART_FURNACE => {
            let cart_kind = match kind {
                packet::Vehicle::MINECART_CHEST => game::MinecartKind::Chest,
                packet::Vehicle::MINECART_FURNACE => game::MinecartKind::Furnace,
                _ => game::MinecartKind::Empty,
            };
            let mut cart = game::minecart::spawn(Vec3::ZERO, cart_kind);
            cart.base.id = id;
            Body::Minecart(&mut cart).place(x, y, z, 0.0, 0.0);
            level.entities.minecarts.push(cart);
        }
        packet::Vehicle::ARROW => {
            let mut shot = game::Arrow::new(game::Entity::init(
                Vec3::ZERO,
                game::arrow::SIZE,
                game::arrow::SIZE,
            ));
            shot.owner = thrower_id as u32;
            shot.base.id = id;
            Body::Arrow(&mut shot).place(x, y, z, 0.0, 0.0);
            level.entities.arrows.push(shot);
        }
        packet::Vehicle::FIREBALL => {
            let mut shot = game::Fireball::new(game::Entity::init(
                Vec3::ZERO,
                game::fireball::SIZE,
                game::fireball::SIZE,
            ));
            shot.shooter = thrower_id as u32;
            shot.acceleration = Vec3::new(
                speed_x as f64 / packet::FIREBALL_SPEED_SCALE,
                speed_y as f64 / packet::FIREBALL_SPEED_SCALE,
                speed_z as f64 / packet::FIREBALL_SPEED_SCALE,
            );
            shot.base.id = id;
            Body::Fireball(&mut shot).place(x, y, z, 0.0, 0.0);
            level.entities.fireballs.push(shot);
        }
        packet::Vehicle::EGG | packet::Vehicle::SNOWBALL => {
            let kind = if kind == packet::Vehicle::EGG {
                game::ThrownKind::Egg
            } else {
                game::ThrownKind::Snowball
            };
            let mut projectile = game::Thrown::new(
                kind,
                game::Entity::init(Vec3::ZERO, game::thrown::SIZE, game::thrown::SIZE),
            );
            projectile.owner = thrower_id as u32;
            projectile.base.id = id;
            Body::Thrown(&mut projectile).place(x, y, z, 0.0, 0.0);
            level.entities.thrown.push(projectile);
        }
        packet::Vehicle::PRIMED_TNT => {
            let mut lit = game::PrimedTnt::spawn(
                Vec3::ZERO,
                world::tnt::FUSE_TICKS,
                &mut level.world_map.rand,
            );
            lit.base.id = id;
            Body::PrimedTnt(&mut lit).place(x, y, z, 0.0, 0.0);
            level.entities.primed.push(lit);
        }
        packet::Vehicle::FALLING_SAND | packet::Vehicle::FALLING_GRAVEL => {
            let block = if kind == packet::Vehicle::FALLING_SAND {
                world::Block::sand
            } else {
                world::Block::gravel
            };
            let mut falling = game::FallingBlock::spawn(Vec3::ZERO, block);
            falling.base.id = id;
            Body::FallingBlock(&mut falling).place(x, y, z, 0.0, 0.0);
            level.entities.falling_blocks.push(falling);
        }
        packet::Vehicle::FISH_HOOK => {
            let mut hook = game::FishHook::default();
            hook.base = game::Entity::init(
                Vec3::ZERO,
                game::fish_hook::SIZE,
                game::fish_hook::SIZE,
            );
            hook.angler = thrower_id as u32;
            hook.base.id = id;
            Body::Hook(&mut hook).place(x, y, z, 0.0, 0.0);
            level.entities.hooks.push(hook);
        }
        _ => {}
    }
}

fn adopt_watched(level: &mut game::Level, id: game::EntityId, metadata: &packet::Metadata) {
    let Some(entry) = level.entities.mob_by_id(id) else {
        return;
    };
    game::mob::adopt(entry.type_id, &mut entry.animal, metadata);
}

const BLAST_DRIFT: f64 = 0.5;
const BLAST_FALLOFF: f64 = 0.1;

pub const BED_NOT_VALID_LINE: &str = "Your home bed was missing or obstructed";

/// A view over one of the entity types the server can move, mirroring the Zig
/// `Body` union: every variant is a pointer to a live entity, and the shared
/// methods reach its `Entity` and (when present) its yaw/pitch pair.
enum Body<'a> {
    Player(&'a mut game::Player),
    Animal(&'a mut game::Animal),
    Item(&'a mut game::ItemEntity),
    Arrow(&'a mut game::Arrow),
    Fireball(&'a mut game::Fireball),
    Thrown(&'a mut game::Thrown),
    FallingBlock(&'a mut game::FallingBlock),
    PrimedTnt(&'a mut game::PrimedTnt),
    Boat(&'a mut game::Boat),
    Minecart(&'a mut game::Minecart),
    Hook(&'a mut game::FishHook),
}

macro_rules! over_body {
    ($self:expr, $it:ident => $body:expr) => {
        match $self {
            Body::Player($it) => $body,
            Body::Animal($it) => $body,
            Body::Item($it) => $body,
            Body::Arrow($it) => $body,
            Body::Fireball($it) => $body,
            Body::Thrown($it) => $body,
            Body::FallingBlock($it) => $body,
            Body::PrimedTnt($it) => $body,
            Body::Boat($it) => $body,
            Body::Minecart($it) => $body,
            Body::Hook($it) => $body,
        }
    };
}

impl<'a> Body<'a> {
    /// `Body.target`: the remote easing state every wire entity carries.
    fn target(&mut self) -> &mut game::Remote {
        over_body!(self, it => it.base_mut().remote.as_mut().expect("wire body has no remote"))
    }

    fn base_mut(&mut self) -> &mut game::Entity {
        over_body!(self, it => it.base_mut())
    }

    fn yaw(&self) -> f32 {
        over_body!(self, it => it.yaw().unwrap_or(0.0))
    }

    fn pitch(&self) -> f32 {
        over_body!(self, it => it.pitch().unwrap_or(0.0))
    }

    /// `Body.increments`: how many easing steps a body gets per update.
    fn increments(&self) -> i32 {
        match self {
            Body::Player(_) | Body::Animal(_) => game::Remote::INCREMENTS_PER_UPDATE,
            Body::Boat(_) => {
                game::Remote::INCREMENTS_PER_UPDATE + game::Remote::BOAT_EXTRA_INCREMENTS
            }
            Body::Minecart(_) => {
                game::Remote::INCREMENTS_PER_UPDATE + game::Remote::MINECART_EXTRA_INCREMENTS
            }
            _ => 0,
        }
    }

    fn eases(&self) -> bool {
        self.increments() > 0
    }

    fn steer(&mut self, moved: bool, dx: i8, dy: i8, dz: i8, facing: f32, tilt: f32) {
        let increments = self.increments();
        {
            let aim = self.target();
            if moved {
                aim.shift_by(dx, dy, dz, facing, tilt);
            } else {
                aim.yaw = facing as f64;
                aim.pitch = tilt as f64;
            }
            aim.increments = increments;
        }
        if !self.eases() {
            self.snap_to_target();
        }
    }

    fn warp(&mut self, x: i32, y: i32, z: i32, facing: f32, tilt: f32) {
        let eases = self.eases();
        let increments = self.increments();
        self.target().teleport_to(x, y, z, facing, tilt, eases);
        self.target().increments = increments;
        if !self.eases() {
            self.snap_to_target();
        }
    }

    fn snap_to_target(&mut self) {
        let (position, yaw, pitch) = {
            let aim = self.target();
            aim.increments = 0;
            (aim.position, aim.yaw as f32, aim.pitch as f32)
        };
        over_body!(self, it => {
            it.base_mut().position = position;
            it.set_yaw(yaw);
            it.set_pitch(pitch);
        })
    }

    fn place(&mut self, x: i32, y: i32, z: i32, facing: f32, tilt: f32) {
        {
            let base = self.base_mut();
            base.remote = Some(game::Remote::at(x, y, z));
            base.position = base.remote.as_ref().unwrap().position;
            base.prev_position = base.position;
        }
        over_body!(self, it => {
            it.set_yaw(facing);
            it.set_pitch(tilt);
            it.set_prev_yaw_pitch(facing, tilt);
            it.set_render_yaw_pair(facing);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TESTING_USERNAME: &str = "Tester";

    fn test_level() -> game::Level {
        game::Level::init(world::Generator::new(world::Dimension::Overworld, 1))
    }

    fn workspace_level() -> rosebed_level::level::Level {
        use std::cell::RefCell;
        use std::rc::Rc;

        use rosebed_level::level::world as workspace_world;

        let mut level = rosebed_level::level::Level::init(workspace_world::Generator::init(
            workspace_world::Dimension::Overworld,
            1,
        ));
        level.attach();
        level.enter(Rc::new(RefCell::new(game::Player::spawn(Vec3::ZERO))));
        level
    }

    fn drain(connection: &mut Connection, out: &mut Vec<packet::Packet>) {
        let bytes = connection.take_outbox();

        let mut reader = packet::Reader::new(&bytes);
        while reader.remaining() > 0 {
            let id = packet::read_id(&mut reader).unwrap();
            out.push(packet::read_body(&mut reader, id).unwrap());
        }
    }

    #[test]
    fn opening_a_connection_sends_the_handshake_the_server_expects_first() {
        let mut connection = Connection::default();

        connection.begin(TESTING_USERNAME).unwrap();

        let mut sent: Vec<packet::Packet> = Vec::new();
        drain(&mut connection, &mut sent);

        assert_eq!(1, sent.len());
        match &sent[0] {
            packet::Packet::Handshake { username } => {
                assert_eq!(TESTING_USERNAME, username);
            }
            other => panic!("unexpected packet {:?}", other.id()),
        }
    }

    #[test]
    fn the_servers_handshake_is_answered_with_a_protocol_14_login() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.begin(TESTING_USERNAME).unwrap();
        let _opening = connection.take_outbox();

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::Handshake { username: "-".to_string() },
            )
            .unwrap();
        assert_eq!(State::AwaitingLogin, connection.state);

        let mut sent: Vec<packet::Packet> = Vec::new();
        drain(&mut connection, &mut sent);

        assert_eq!(1, sent.len());
        match &sent[0] {
            packet::Packet::Login { protocol_version, username, .. } => {
                assert_eq!(packet::PROTOCOL_VERSION, *protocol_version);
                assert_eq!(TESTING_USERNAME, username);
            }
            other => panic!("unexpected packet {:?}", other.id()),
        }
    }

    #[test]
    fn the_login_reply_carries_the_entity_id_and_seed_the_server_chose() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::AwaitingLogin;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::Login {
                    protocol_version: 77,
                    username: String::new(),
                    map_seed: -4242,
                    dimension: 0,
                },
            )
            .unwrap();

        assert_eq!(State::Playing, connection.state);
        assert_eq!(77, connection.entity_id);
        assert_eq!(-4242, connection.map_seed);
    }

    #[test]
    fn a_kick_at_any_point_closes_the_connection_and_keeps_the_reason() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::AwaitingLogin;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::KickDisconnect { reason: "Outdated client!".to_string() },
            )
            .unwrap();

        assert_eq!(State::Closed, connection.state);
        assert_eq!("Outdated client!", connection.disconnect.as_ref().unwrap().reason);
    }

    #[test]
    fn a_server_that_talks_out_of_turn_is_treated_as_broken() {
        let mut level = test_level();

        let mut connection = Connection::default();

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::UpdateTime { time: 1 },
            )
            .unwrap();

        assert_eq!(State::Closed, connection.state);
        assert!(connection.disconnect.is_some());
    }

    #[test]
    fn a_map_chunk_from_the_server_becomes_a_real_chunk_in_the_world() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::Playing;

        let mut source = world::Chunk::init(2, -3);
        for x in 0..world::CHUNK_WIDTH as u32 {
            for z in 0..world::CHUNK_WIDTH as u32 {
                source.set_block(x, 40, z, world::Block::stone);
                source.set_sky_light(x, 41, z, 15);
            }
        }
        source.set_block_metadata(1, 40, 2, 6);

        let compressed = world::chunk_payload::compress_full(&source).unwrap();

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::PreChunk { x: 2, z: -3, load: true },
            )
            .unwrap();
        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::MapChunk {
                    x: 2 * world::CHUNK_WIDTH as i32,
                    y: 0,
                    z: -3 * world::CHUNK_WIDTH as i32,
                    size_x: world::CHUNK_WIDTH as u8,
                    size_y: world::CHUNK_HEIGHT as u8,
                    size_z: world::CHUNK_WIDTH as u8,
                    compressed,
                },
            )
            .unwrap();

        assert_eq!(1, connection.loaded_chunks);
        assert!(level.world_map.is_decorated(2, -3));
        assert_eq!(
            world::Block::stone,
            level.world_map.get_block(BlockPos::new(2 * 16 + 5, 40, -3 * 16 + 5))
        );
        assert_eq!(
            6,
            level.world_map.get_block_metadata(BlockPos::new(2 * 16 + 1, 40, -3 * 16 + 2))
        );
        assert_eq!(
            15,
            level.world_map.get_sky_light(BlockPos::new(2 * 16 + 3, 41, -3 * 16 + 3))
        );
    }

    struct AuxSfxLog {
        last: Option<world::AuxSfx>,
        pos: BlockPos,
        data: i32,
        count: usize,
    }

    impl Default for AuxSfxLog {
        fn default() -> AuxSfxLog {
            AuxSfxLog { last: None, pos: BlockPos::new(0, 0, 0), data: 0, count: 0 }
        }
    }

    impl AuxSfxLog {
        fn record(context: *mut (), effect: world::AuxSfx, pos: BlockPos, data: i32) {
            let this = unsafe { &mut *(context as *mut AuxSfxLog) };
            this.last = Some(effect);
            this.pos = pos;
            this.data = data;
            this.count += 1;
        }

        fn sink(&mut self) -> world::AuxSfxSink {
            world::AuxSfxSink {
                context: self as *mut AuxSfxLog as *mut (),
                play: Self::record,
            }
        }
    }

    #[test]
    fn an_aux_sound_effect_from_the_server_is_played_out_on_this_client() {
        let mut level = test_level();

        let mut heard = AuxSfxLog::default();
        level.world_map.aux_sfx_sink = Some(heard.sink());

        let mut connection = Connection::default();
        connection.state = State::Playing;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::DoorChange {
                    effect: world::AuxSfx::BlockBreak as i32,
                    x: 5,
                    y: 70,
                    z: -6,
                    data: 0x0301,
                },
            )
            .unwrap();

        assert_eq!(Some(world::AuxSfx::BlockBreak), heard.last);
        assert_eq!(5, heard.pos.x);
        assert_eq!(70, heard.pos.y);
        assert_eq!(-6, heard.pos.z);
        assert_eq!(0x0301, heard.data);
        assert_eq!(1, heard.count);
    }

    #[test]
    fn an_aux_sound_effect_this_build_does_not_know_is_dropped_rather_than_guessed_at() {
        let mut level = test_level();

        let mut heard = AuxSfxLog::default();
        level.world_map.aux_sfx_sink = Some(heard.sink());

        let mut connection = Connection::default();
        connection.state = State::Playing;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::DoorChange { effect: 4242, x: 0, y: 0, z: 0, data: 0 },
            )
            .unwrap();

        assert_eq!(0, heard.count);
    }

    #[test]
    fn a_partial_chunk_from_the_server_is_laid_into_the_chunk_already_loaded() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::Playing;

        let chunk = level.world_map.create_chunk(2, -3);
        chunk.set_block(5, 40, 6, world::Block::stone);
        chunk.set_block(5, 41, 6, world::Block::dirt);
        chunk.set_block_metadata(5, 41, 6, 3);

        let payload_box = world::chunk_payload::Box { x: 5, y: 40, z: 6, size_x: 1, size_y: 2, size_z: 1 };
        let compressed = world::chunk_payload::compress_box(chunk, payload_box).unwrap();

        chunk.set_block(5, 40, 6, world::Block::air);
        chunk.set_block(5, 41, 6, world::Block::air);
        chunk.set_block_metadata(5, 41, 6, 0);

        let before = connection.loaded_chunks;
        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::MapChunk {
                    x: 2 * world::CHUNK_WIDTH as i32 + 5,
                    y: 40,
                    z: -3 * world::CHUNK_WIDTH as i32 + 6,
                    size_x: 1,
                    size_y: 2,
                    size_z: 1,
                    compressed,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::stone,
            level.world_map.get_block(BlockPos::new(2 * 16 + 5, 40, -3 * 16 + 6))
        );
        assert_eq!(
            world::Block::dirt,
            level.world_map.get_block(BlockPos::new(2 * 16 + 5, 41, -3 * 16 + 6))
        );
        assert_eq!(
            3,
            level.world_map.get_block_metadata(BlockPos::new(2 * 16 + 5, 41, -3 * 16 + 6))
        );
        assert_eq!(before, connection.loaded_chunks);
    }

    #[test]
    fn a_partial_chunk_for_ground_this_client_has_never_seen_is_dropped() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::Playing;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::MapChunk {
                    x: 40 * world::CHUNK_WIDTH as i32,
                    y: 40,
                    z: 40 * world::CHUNK_WIDTH as i32,
                    size_x: 1,
                    size_y: 2,
                    size_z: 1,
                    compressed: Vec::new(),
                },
            )
            .unwrap();

        assert!(level.world_map.get_chunk(40, 40).is_none());
    }

    #[test]
    fn a_block_change_from_the_server_lands_in_the_world() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::Playing;

        level.world_map.create_chunk(0, 0);
        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::BlockChange {
                    x: 5,
                    y: 70,
                    z: 6,
                    block: world::Block::planks.id(),
                    metadata: 3,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::planks,
            level.world_map.get_block(BlockPos::new(5, 70, 6))
        );
        assert_eq!(
            3,
            level.world_map.get_block_metadata(BlockPos::new(5, 70, 6))
        );
    }

    #[test]
    fn a_multi_block_change_unpacks_each_coordinate_the_way_vanilla_packs_it() {
        let mut level = test_level();

        let mut connection = Connection::default();
        connection.state = State::Playing;

        level.world_map.create_chunk(1, 1);

        let packed_a: i16 = ((3u16 << 12) | (9 << 8) | 64) as i16;
        let packed_b: i16 = ((15u16 << 12) | (0 << 8) | 100) as i16;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::MultiBlockChange {
                    chunk_x: 1,
                    chunk_z: 1,
                    coordinates: vec![packed_a, packed_b],
                    types: vec![
                        world::Block::stone.id(),
                        world::Block::glass.id(),
                    ],
                    metadata: vec![0, 2],
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::stone,
            level.world_map.get_block(BlockPos::new(16 + 3, 64, 16 + 9))
        );
        assert_eq!(
            world::Block::glass,
            level.world_map.get_block(BlockPos::new(16 + 15, 100, 16 + 0))
        );
        assert_eq!(
            2,
            level.world_map.get_block_metadata(BlockPos::new(16 + 15, 100, 16 + 0))
        );
    }

    #[test]
    fn the_position_the_server_sends_is_applied_to_the_player_and_acknowledged() {
        let mut level = test_level();
        level.attach();

        level.enter(game::Player::spawn(Vec3::ZERO));

        let mut connection = Connection::default();
        connection.state = State::Playing;

        connection
            .handle(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::PlayerLookMove {
                    x: 12.5,
                    y: 70.0 + game::PLAYER_EYE_HEIGHT,
                    stance: 70.0,
                    z: -8.25,
                    yaw: 33.0,
                    pitch: -7.0,
                    on_ground: false,
                },
            )
            .unwrap();

        assert!(connection.placed);
        let player = &level.occupants[0].player;
        assert!((player.base.position.x - 12.5).abs() < 1.0e-9);
        assert!((player.base.position.y - 70.0).abs() < 1.0e-9);
        assert!((player.yaw - 33.0).abs() < 1.0e-6);

        connection.report_position(&level.occupants[0].player).unwrap();

        let mut sent: Vec<packet::Packet> = Vec::new();
        drain(&mut connection, &mut sent);

        assert_eq!(1, sent.len());
        match &sent[0] {
            packet::Packet::PlayerLookMove { y, stance, .. } => {
                assert!((*y - 70.0).abs() < 1.0e-9);
                assert!((*stance - (70.0 + game::PLAYER_EYE_HEIGHT)).abs() < 1.0e-9);
            }
            other => panic!("unexpected packet {:?}", other.id()),
        }
    }

    #[test]
    fn nothing_is_reported_before_the_server_has_placed_the_player() {
        let mut connection = Connection::default();
        connection.state = State::Playing;

        let player = game::Player::spawn(Vec3::new(1.0, 2.0, 3.0));
        connection.report_position(&player).unwrap();

        let bytes = connection.take_outbox();
        assert_eq!(0, bytes.len());
    }

    #[test]
    fn handle_with_level_bridges_the_workspace_level() {
        let mut level = workspace_level();
        level.world_map.create_chunk(0, 0);

        let mut connection = Connection::default();
        connection.state = State::Playing;

        connection
            .handle_with_level(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::BlockChange {
                    x: 5,
                    y: 70,
                    z: 6,
                    block: world::Block::planks.id(),
                    metadata: 3,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::planks,
            level.world_map.get_block(BlockPos::new(5, 70, 6))
        );
        assert_eq!(3, level.world_map.get_block_metadata(BlockPos::new(5, 70, 6)));

        connection
            .handle_with_level(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::PlayerLookMove {
                    x: 12.5,
                    y: 70.0 + game::PLAYER_EYE_HEIGHT,
                    stance: 70.0,
                    z: -8.25,
                    yaw: 33.0,
                    pitch: -7.0,
                    on_ground: false,
                },
            )
            .unwrap();

        assert!(connection.placed);
        let player = level.occupants[0].player.borrow();
        assert!((player.base.position.x - 12.5).abs() < 1.0e-9);
        assert!((player.base.position.y - 70.0).abs() < 1.0e-9);
        assert!((player.yaw - 33.0).abs() < 1.0e-6);
    }

    #[test]
    fn handle_with_level_keeps_wire_entities_across_packets() {
        let mut level = workspace_level();

        let mut connection = Connection::default();
        connection.state = State::Playing;

        connection
            .handle_with_level(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::PickupSpawn {
                    entity_id: 9,
                    item_id: world::Block::stone.id() as i16,
                    count: 1,
                    damage: 0,
                    x: 0,
                    y: 64,
                    z: 0,
                    rotation: 0,
                    pitch: 0,
                    roll: 0,
                },
            )
            .unwrap();

        let wire = connection.wire_level().unwrap();
        assert_eq!(1, wire.entities.items.len());
        assert_eq!(9, wire.entities.items[0].base.id);

        connection
            .handle_with_level(
                &mut level,
                TESTING_USERNAME,
                packet::Packet::DestroyEntity { entity_id: 9 },
            )
            .unwrap();

        assert!(connection.wire_level().unwrap().entities.items.is_empty());
    }
}
