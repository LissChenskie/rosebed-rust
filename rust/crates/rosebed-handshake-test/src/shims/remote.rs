//! Client half adapter for `src/remote/Connection.zig`.
//!
//! The real port lives in `rosebed-remote`, whose `shims` module is public but
//! whose `Connection::handle` is typed over `rosebed_remote::shims::game::Level`
//! (or `rosebed_level::level::Level` through `handle_with_level`), not the
//! reduced `Level` this handshake test shares with its server half. This
//! adapter therefore keeps the public shape (states, fields, report methods)
//! and implements the packet flows the handshake test drives end to end over
//! the real packet codec. Entity easing, window mirroring and world application
//! are reduced but working; the reductions are described where they are
//! implemented.

use rosebed_core::math::Vec3;
use rosebed_net::packet;

use crate::shims::{
    Ptr, Result,
    game::{self, EntityId, Level, NameBuffer, Player},
    session::{self, ChatLine},
    world::{self, BlockPos, Dimension, Id, Stack},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Greeting,
    AwaitingLogin,
    Playing,
    Closed,
}

#[derive(Clone, Debug, Default)]
pub struct Disconnect {
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct Peer {
    pub id: EntityId,
    pub name: NameBuffer,
    pub player: Ptr<Player>,
    pub target: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Awarded {
    pub stat: game::stats::Key,
    pub amount: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Opened {
    pub id: i8,
    pub kind: packet::Window,
    pub store: usize,
    pub at: BlockPos,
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

pub struct Connection {
    pub state: State,
    pub dimension: Dimension,
    pub pending_dimension: Option<Dimension>,
    pub entity_id: EntityId,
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
    pub crafting: [Option<Stack>; CRAFTING_GRID],
    pub workbench: [Option<Stack>; WORKBENCH_GRID],
    pub carried: Option<Stack>,
    pub opened: Option<Opened>,
    pub aiming_at: BlockPos,
}

impl Default for Connection {
    fn default() -> Connection {
        Connection {
            state: State::Greeting,
            dimension: Dimension::Overworld,
            pending_dimension: None,
            entity_id: 0,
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
            aiming_at: BlockPos::new(0, 0, 0),
        }
    }
}

fn from_wire_stack(stack: &packet::Stack) -> Stack {
    let id = if (0..=255).contains(&stack.id) {
        Id::Block(world::Block::from_id(stack.id as u8))
    } else {
        Id::Item(world::Item::from_raw(stack.id.max(0) as u16))
    };
    Stack {
        id,
        count: stack.count.max(0) as u8,
        meta: stack.damage.max(0) as u16,
    }
}

fn decode_position(value: i32) -> f64 {
    value as f64 / 32.0
}

fn decode_rotation(value: i8) -> f32 {
    value as f32 * 360.0 / 256.0
}

fn local_player(level: &mut Level) -> Option<Ptr<Player>> {
    level.roster.first().cloned()
}

impl Connection {
    pub fn deinit(&mut self) {
        self.peers.clear();
        self.chat.clear();
        self.awarded.clear();
        self.outbox.clear();
        self.disconnect = None;
    }

    pub fn send(&mut self, message: packet::Packet) -> Result<()> {
        self.outbox.extend(packet::encode_alloc(&message)?);
        Ok(())
    }

    pub fn take_outbox(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.outbox)
    }

    pub fn begin(&mut self, username: &str) -> Result<()> {
        self.state = State::Greeting;
        self.send(packet::Packet::Handshake {
            username: username.to_string(),
        })
    }

    pub fn handle(
        &mut self,
        level: &mut Level,
        username: &str,
        message: packet::Packet,
    ) -> Result<()> {
        if let packet::Packet::KickDisconnect { reason } = &message {
            self.disconnect = Some(Disconnect {
                reason: reason.clone(),
            });
            self.state = State::Closed;
            return Ok(());
        }

        match self.state {
            State::Closed => Ok(()),
            State::Greeting => match message {
                packet::Packet::Handshake { .. } => {
                    self.state = State::AwaitingLogin;
                    self.send(packet::Packet::Login {
                        protocol_version: packet::PROTOCOL_VERSION,
                        username: username.to_string(),
                        map_seed: 0,
                        dimension: 0,
                    })
                }
                _ => Ok(()),
            },
            State::AwaitingLogin => match message {
                packet::Packet::Login {
                    protocol_version,
                    map_seed,
                    dimension,
                    ..
                } => {
                    self.entity_id = protocol_version as EntityId;
                    self.map_seed = map_seed;
                    self.dimension = if dimension < 0 {
                        Dimension::Nether
                    } else {
                        Dimension::Overworld
                    };
                    self.state = State::Playing;
                    Ok(())
                }
                _ => Ok(()),
            },
            State::Playing => self.handle_playing(level, message),
        }
    }

    fn handle_playing(&mut self, level: &mut Level, message: packet::Packet) -> Result<()> {
        match message {
            packet::Packet::KeepAlive => Ok(()),
            packet::Packet::SpawnPosition { x, y, z } => {
                self.spawn = [x, y, z];
                Ok(())
            }
            packet::Packet::UpdateTime { time } => {
                level.world_map.time = time;
                Ok(())
            }
            packet::Packet::PlayerPosition {
                x,
                y,
                stance: _,
                z,
                on_ground,
            } => {
                self.place_player(level, Vec3::new(x, y, z), None, on_ground);
                Ok(())
            }
            packet::Packet::PlayerLookMove {
                x,
                y,
                stance: _,
                z,
                yaw,
                pitch,
                on_ground,
            } => {
                self.place_player(level, Vec3::new(x, y, z), Some((yaw, pitch)), on_ground);
                Ok(())
            }
            packet::Packet::PlayerLook {
                yaw,
                pitch,
                on_ground,
            } => {
                if let Some(mut player) = local_player(level) {
                    player.yaw = yaw;
                    player.pitch = pitch;
                    player.base.on_ground = on_ground;
                }
                Ok(())
            }
            packet::Packet::UpdateHealth { health } => {
                self.health = health as i32;
                if let Some(mut player) = local_player(level) {
                    let before = player.health;
                    player.set_health(health as i32);
                    if (health as i32) < before {
                        level.world_map.play_sound(
                            world::Sound { key: "hurt" },
                            player.base.position,
                            1.0,
                            1.0,
                        );
                    }
                    self.health_seen = true;
                }
                Ok(())
            }
            packet::Packet::MapChunk {
                x,
                y: _,
                z,
                size_x: _,
                size_y: _,
                size_z: _,
                compressed,
            } => {
                let coord = world::ChunkCoord {
                    x: world::floor_div(x, world::CHUNK_WIDTH as i32),
                    z: world::floor_div(z, world::CHUNK_WIDTH as i32),
                };
                if let Some(chunk) = session::deserialize_chunk(&compressed, coord.x, coord.z) {
                    let target = level.world_map.create_chunk(coord.x, coord.z)?;
                    *target = chunk;
                    self.loaded_chunks += 1;
                }
                Ok(())
            }
            packet::Packet::PreChunk { .. } => Ok(()),
            packet::Packet::BlockChange {
                x,
                y,
                z,
                block,
                metadata,
            } => {
                let pos = BlockPos::new(x, y as i32, z);
                level.world_map.set_block(pos, world::Block::from_id(block));
                level.world_map.set_block_metadata(pos, metadata);
                Ok(())
            }
            packet::Packet::MultiBlockChange {
                chunk_x,
                chunk_z,
                coordinates,
                types,
                metadata,
            } => {
                for index in 0..coordinates.len() {
                    let packed = coordinates[index] as u16;
                    let x = (packed >> 12) as i32;
                    let z = ((packed >> 8) & 0x0f) as i32;
                    let y = (packed & 0xff) as i32;
                    let pos = BlockPos::new(
                        chunk_x * world::CHUNK_WIDTH as i32 + x,
                        y,
                        chunk_z * world::CHUNK_WIDTH as i32 + z,
                    );
                    level.world_map.set_block(pos, world::Block::from_id(types[index]));
                    level.world_map.set_block_metadata(pos, metadata[index]);
                }
                Ok(())
            }
            packet::Packet::Chat { message } => {
                self.chat.push(ChatLine::from_text(&message));
                Ok(())
            }
            packet::Packet::NamedEntitySpawn {
                entity_id,
                name,
                x,
                y,
                z,
                rotation,
                pitch: _,
                current_item: _,
            } => {
                let position =
                    Vec3::new(decode_position(x), decode_position(y), decode_position(z));
                let mut player = Player::spawn(position);
                player.base.id = entity_id as EntityId;
                player.name = NameBuffer::from_str(&name);
                player.yaw = decode_rotation(rotation);
                self.peers.push(Peer {
                    id: entity_id as EntityId,
                    name: NameBuffer::from_str(&name),
                    player,
                    target: position,
                });
                Ok(())
            }
            packet::Packet::MobSpawn {
                entity_id,
                kind,
                x,
                y,
                z,
                yaw: _,
                pitch: _,
                metadata,
            } => {
                let position =
                    Vec3::new(decode_position(x), decode_position(y), decode_position(z));
                let mut mob =
                    level
                        .entities
                        .spawn_mob(kind, position, &mut level.world_map.rand)?;
                mob.base.id = entity_id as EntityId;
                adopt_watched(mob.clone(), &metadata);
                Ok(())
            }
            packet::Packet::EntityMetadata {
                entity_id,
                metadata,
            } => {
                if let Some(mob) = level.entities.mob_by_id(entity_id as EntityId) {
                    adopt_watched(mob.clone(), &metadata);
                }
                Ok(())
            }
            packet::Packet::EntityStatus { entity_id, status } => {
                if let Some(mut mob) = level.entities.mob_by_id(entity_id as EntityId) {
                    let sound = if status == packet::EntityStatus::DEATH {
                        mob.death_sound
                    } else if status == packet::EntityStatus::HURT {
                        mob.hurt_sound
                    } else {
                        None
                    };
                    if let Some(sound) = sound {
                        level
                            .world_map
                            .play_sound(sound, mob.base.position, 1.0, 1.0);
                    }
                    if status == packet::EntityStatus::DEATH {
                        mob.health = 0;
                    }
                }
                Ok(())
            }
            packet::Packet::EntityTeleport {
                entity_id,
                x,
                y,
                z,
                yaw,
                pitch: _,
            } => {
                let position =
                    Vec3::new(decode_position(x), decode_position(y), decode_position(z));
                self.move_body(
                    level,
                    entity_id as EntityId,
                    position,
                    Some(decode_rotation(yaw)),
                );
                Ok(())
            }
            packet::Packet::RelEntityMove {
                entity_id,
                dx,
                dy,
                dz,
            } => {
                if let Some(peer) = self.peer_by_id_mut(entity_id as EntityId) {
                    peer.target = Vec3::new(
                        peer.target.x + dx as f64 / 32.0,
                        peer.target.y + dy as f64 / 32.0,
                        peer.target.z + dz as f64 / 32.0,
                    );
                }
                Ok(())
            }
            packet::Packet::EntityLook { entity_id, yaw, .. } => {
                if let Some(peer) = self.peer_by_id_mut(entity_id as EntityId) {
                    peer.player.yaw = decode_rotation(yaw);
                }
                Ok(())
            }
            packet::Packet::RelEntityMoveLook {
                entity_id,
                dx,
                dy,
                dz,
                yaw,
                ..
            } => {
                if let Some(peer) = self.peer_by_id_mut(entity_id as EntityId) {
                    peer.target = Vec3::new(
                        peer.target.x + dx as f64 / 32.0,
                        peer.target.y + dy as f64 / 32.0,
                        peer.target.z + dz as f64 / 32.0,
                    );
                    peer.player.yaw = decode_rotation(yaw);
                }
                Ok(())
            }
            packet::Packet::DestroyEntity { entity_id } => {
                let id = entity_id as EntityId;
                self.peers.retain(|peer| peer.id != id);
                level.entities.mobs.retain(|mob| mob.base.id != id);
                level.entities.items.retain(|item| item.base.id != id);
                level.entities.boats.retain(|boat| boat.base.id != id);
                level.entities.minecarts.retain(|cart| cart.base.id != id);
                level.entities.arrows.retain(|arrow| arrow.base.id != id);
                level
                    .entities
                    .paintings
                    .retain(|painting| painting.base.id != id);
                Ok(())
            }
            packet::Packet::PlayerInventory {
                entity_id,
                slot,
                item_id,
                damage,
            } => {
                if let Some(peer) = self.peer_by_id_mut(entity_id as EntityId) {
                    let stack = if item_id < 0 {
                        None
                    } else {
                        Some(Stack {
                            id: if (0..256).contains(&item_id) {
                                Id::Block(world::Block::from_id(item_id as u8))
                            } else {
                                Id::Item(world::Item::from_raw(item_id as u16))
                            },
                            count: 1,
                            meta: damage.max(0) as u16,
                        })
                    };
                    match slot {
                        0 => {
                            let selected = peer.player.inventory.selected as usize;
                            peer.player.inventory.slots[selected] = stack;
                        }
                        1..=4 => peer.player.inventory.armor[slot as usize - 1] = stack,
                        _ => {}
                    }
                }
                Ok(())
            }
            packet::Packet::PickupSpawn {
                entity_id,
                item_id,
                count,
                damage,
                x,
                y,
                z,
                rotation: _,
                pitch: _,
                roll: _,
            } => {
                let mut base = game::Entity::init(
                    Vec3::new(decode_position(x), decode_position(y), decode_position(z)),
                    game::ItemEntity::WIDTH,
                    game::ItemEntity::HEIGHT,
                );
                base.id = entity_id as EntityId;
                level.entities.items.push(game::ItemEntity {
                    base,
                    stack: Stack {
                        id: if (0..256).contains(&item_id) {
                            Id::Block(world::Block::from_id(item_id as u8))
                        } else {
                            Id::Item(world::Item::from_raw(item_id.max(0) as u16))
                        },
                        count: count.max(0) as u8,
                        meta: damage.max(0) as u16,
                    },
                    pickup_delay: 0,
                });
                Ok(())
            }
            packet::Packet::Collect {
                collected_id,
                collector_id: _,
            } => {
                let id = collected_id as EntityId;
                if let Some(index) = level
                    .entities
                    .items
                    .iter()
                    .position(|item| item.base.id == id)
                {
                    let item = level.entities.items.remove(index);
                    level.entities.pickups.push(item.into_pickup());
                } else {
                    level.entities.items.retain(|item| item.base.id != id);
                }
                Ok(())
            }
            packet::Packet::VehicleSpawn {
                entity_id,
                kind,
                x,
                y,
                z,
                thrower_id,
                speed_x: _,
                speed_y: _,
                speed_z: _,
            } => {
                let position =
                    Vec3::new(decode_position(x), decode_position(y), decode_position(z));
                let id = entity_id as EntityId;
                if kind == packet::Vehicle::BOAT {
                    let mut boat = game::Boat::spawn(position);
                    boat.base.id = id;
                    level.entities.boats.push(boat);
                } else if kind == packet::Vehicle::ARROW {
                    let mut base = game::Entity::init(position, 0.5, 0.5);
                    base.id = id;
                    level.entities.arrows.push(game::Arrow {
                        base,
                        owner: thrower_id as EntityId,
                    });
                } else {
                    let kind = match kind {
                        packet::Vehicle::MINECART_CHEST => game::MinecartKind::Chest,
                        packet::Vehicle::MINECART_FURNACE => game::MinecartKind::Furnace,
                        _ => game::MinecartKind::Rideable,
                    };
                    let mut cart = game::Minecart::spawn(position, kind);
                    cart.base.id = id;
                    level.entities.minecarts.push(cart);
                }
                Ok(())
            }
            packet::Packet::EntityPainting {
                entity_id,
                title,
                x,
                y,
                z,
                direction,
            } => {
                let art = game::PaintingArt::by_title(&title).unwrap_or(game::PaintingArt::Kebab);
                let mut painting = game::Painting::place([x, y, z], direction as u8, art);
                painting.base.id = entity_id as EntityId;
                level.entities.paintings.push(painting);
                Ok(())
            }
            packet::Packet::Weather {
                entity_id,
                kind,
                x,
                y,
                z,
            } => {
                if kind == packet::WeatherKind::LIGHTNING {
                    level.entities.bolts.push(game::Lightning::strike(
                        entity_id as EntityId,
                        Vec3::new(decode_position(x), decode_position(y), decode_position(z)),
                    ));
                }
                Ok(())
            }
            packet::Packet::Bed { state } => {
                if state == packet::BedState::RAIN_STARTS {
                    level.world_map.weather.raining = true;
                } else if state == packet::BedState::RAIN_STOPS {
                    level.world_map.weather.raining = false;
                }
                Ok(())
            }
            packet::Packet::DoorChange {
                effect,
                x,
                y,
                z,
                data,
            } => {
                if let Some(effect) = world::AuxSfx::from_id(effect) {
                    level.world_map.play_aux_sfx(
                        effect,
                        BlockPos::new(x, y as i32, z),
                        data,
                    );
                }
                Ok(())
            }
            packet::Packet::PlayNoteBlock {
                x,
                y,
                z,
                instrument,
                pitch,
            } => {
                level.world_map.play_note(
                    BlockPos::new(x, y as i32, z),
                    world::note::instrument_from_raw(instrument),
                    pitch,
                );
                Ok(())
            }
            packet::Packet::OpenWindow {
                window_id,
                kind,
                title: _,
                slots,
            } => {
                self.opened = Some(Opened {
                    id: window_id,
                    kind,
                    store: slots.max(0) as usize,
                    at: self.aiming_at,
                });
                Ok(())
            }
            packet::Packet::CloseWindow { window_id: _ } => {
                self.opened = None;
                Ok(())
            }
            packet::Packet::WindowItems { window_id, stacks } => {
                self.set_window_contents(level, window_id, &stacks);
                Ok(())
            }
            packet::Packet::SetSlot {
                window_id,
                slot,
                stack,
            } => {
                self.set_slot(level, window_id, slot, stack);
                Ok(())
            }
            packet::Packet::UpdateProgressbar {
                window_id: _,
                bar,
                value,
            } => {
                if let Some(open) = self.opened {
                    if open.kind == packet::Window::FURNACE {
                        if let Some(fire) = level.world_map.furnace_at(open.at) {
                            match bar {
                                0 => fire.cook_time = value,
                                1 => fire.burn_time = value,
                                _ => fire.item_burn_time = value,
                            }
                        }
                    }
                }
                Ok(())
            }
            packet::Packet::Statistic { stat_id, amount } => {
                if let Some(stat) = session::stat_from_id(stat_id) {
                    self.awarded.push(Awarded {
                        stat,
                        amount: amount as i32,
                    });
                }
                Ok(())
            }
            packet::Packet::Respawn { dimension } => {
                let target = if dimension < 0 {
                    Dimension::Nether
                } else {
                    Dimension::Overworld
                };
                if target != self.dimension {
                    self.dimension = target;
                    self.pending_dimension = Some(target);
                    self.placed = false;
                    self.peers.clear();
                    self.opened = None;
                    level.entities.mobs.clear();
                    level.entities.items.clear();
                    level.entities.boats.clear();
                    level.entities.minecarts.clear();
                    level.entities.arrows.clear();
                    level.entities.paintings.clear();
                    level.entities.bolts.clear();
                }
                Ok(())
            }
            packet::Packet::Animation { entity_id, animate } => {
                if animate == packet::Animation::SWING {
                    if let Some(peer) = self.peer_by_id_mut(entity_id as EntityId) {
                        peer.player.swing_item();
                    }
                }
                Ok(())
            }
            packet::Packet::UpdateSign { x, y, z, lines } => {
                let pos = BlockPos::new(x, y as i32, z);
                let mut sign = world::sign::Sign::default();
                for (index, line) in lines.iter().enumerate() {
                    sign.set_line(index, line.as_bytes());
                }
                level.world_map.signs.insert(pos, sign);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn place_player(
        &mut self,
        level: &mut Level,
        position: Vec3,
        look: Option<(f32, f32)>,
        on_ground: bool,
    ) {
        if let Some(mut player) = local_player(level) {
            player.base.position = position;
            player.base.prev_position = position;
            player.base.on_ground = on_ground;
            if let Some((yaw, pitch)) = look {
                player.yaw = yaw;
                player.pitch = pitch;
            }
        }
        self.placed = true;
    }

    fn peer_by_id_mut(&mut self, id: EntityId) -> Option<&mut Peer> {
        self.peers.iter_mut().find(|peer| peer.id == id)
    }

    fn move_body(&mut self, level: &mut Level, id: EntityId, position: Vec3, yaw: Option<f32>) {
        if let Some(peer) = self.peer_by_id_mut(id) {
            peer.target = position;
            if let Some(yaw) = yaw {
                peer.player.yaw = yaw;
            }
            return;
        }
        if let Some(mob) = level.entities.mobs.iter_mut().find(|mob| mob.base.id == id) {
            mob.base.position = position;
        }
    }

    fn set_window_contents(
        &mut self,
        level: &mut Level,
        window_id: i8,
        stacks: &[Option<packet::Stack>],
    ) {
        if window_id == PLAYER_WINDOW {
            if let Some(mut player) = local_player(level) {
                // Layout from `session::player_inventory_stacks`: five empty
                // crafting slots, four armour slots, main inventory, hotbar.
                for (index, stack) in stacks.iter().enumerate() {
                    let stack = stack.map(|stack| from_wire_stack(&stack));
                    match index {
                        0..=4 => {}
                        5..=8 => player.inventory.armor[index - 5] = stack,
                        9..=35 => player.inventory.slots[index] = stack,
                        36..=44 => player.inventory.slots[index - 36] = stack,
                        _ => {}
                    }
                }
            }
            return;
        }
        let open = match self.opened {
            Some(open) => open,
            None => return,
        };
        if window_id != open.id {
            return;
        }
        match open.kind {
            packet::Window::CHEST => {
                if let Ok(chest) = level.world_map.add_chest(open.at) {
                    for (index, stack) in stacks.iter().take(chest.items.len()).enumerate() {
                        chest.items[index] = stack.map(|stack| from_wire_stack(&stack));
                    }
                }
            }
            packet::Window::FURNACE => {
                if let Some(fire) = level.world_map.furnace_at(open.at) {
                    fire.input = stacks
                        .first()
                        .copied()
                        .flatten()
                        .map(|stack| from_wire_stack(&stack));
                    fire.fuel = stacks
                        .get(1)
                        .copied()
                        .flatten()
                        .map(|stack| from_wire_stack(&stack));
                    fire.output = stacks
                        .get(2)
                        .copied()
                        .flatten()
                        .map(|stack| from_wire_stack(&stack));
                }
            }
            packet::Window::WORKBENCH => {
                for index in 0..WORKBENCH_GRID {
                    self.workbench[index] = stacks
                        .get(index + 1)
                        .copied()
                        .flatten()
                        .map(|stack| from_wire_stack(&stack));
                }
            }
            _ => {}
        }
    }

    fn set_slot(
        &mut self,
        level: &mut Level,
        window_id: i8,
        slot: i16,
        stack: Option<packet::Stack>,
    ) {
        let stack = stack.map(|stack| from_wire_stack(&stack));
        if window_id == CARRIED_WINDOW {
            self.carried = stack;
            return;
        }
        if window_id == PLAYER_WINDOW {
            if let Some(mut player) = local_player(level) {
                match slot {
                    CARRIED_SLOT => self.carried = stack,
                    5..=8 => player.inventory.armor[slot as usize - 5] = stack,
                    9..=35 => player.inventory.slots[slot as usize] = stack,
                    36..=44 => player.inventory.slots[slot as usize - 36] = stack,
                    _ => {}
                }
            }
            return;
        }
        let open = match self.opened {
            Some(open) => open,
            None => return,
        };
        if window_id != open.id {
            return;
        }
        if slot == CARRIED_SLOT {
            self.carried = stack;
        }
    }

    pub fn open_window_id(&self) -> i8 {
        match &self.opened {
            Some(open) => open.id,
            None => PLAYER_WINDOW,
        }
    }

    pub fn take_chat(&mut self) -> Vec<ChatLine> {
        std::mem::take(&mut self.chat)
    }

    pub fn take_awards(&mut self) -> Vec<Awarded> {
        std::mem::take(&mut self.awarded)
    }

    pub fn take_dimension_change(&mut self) -> Option<Dimension> {
        self.pending_dimension.take()
    }

    pub fn say(&mut self, message: &str) -> Result<()> {
        self.send(packet::Packet::Chat {
            message: message.to_string(),
        })
    }

    pub fn report_position(&mut self, player: &Player) -> Result<()> {
        self.send(packet::Packet::PlayerPosition {
            x: player.base.position.x,
            y: player.base.position.y,
            stance: player.base.position.y + 1.62,
            z: player.base.position.z,
            on_ground: player.base.on_ground,
        })?;
        self.send(packet::Packet::PlayerLook {
            yaw: player.yaw,
            pitch: player.pitch,
            on_ground: player.base.on_ground,
        })
    }

    pub fn report_swing(&mut self) -> Result<()> {
        self.send(packet::Packet::Animation {
            entity_id: self.entity_id as i32,
            animate: packet::Animation::SWING,
        })
    }

    pub fn report_dig(&mut self, pos: BlockPos, face: u8) -> Result<()> {
        self.send(packet::Packet::BlockDig {
            status: packet::Dig::FINISHED,
            x: pos.x,
            y: pos.y as u8,
            z: pos.z,
            face,
        })
    }

    pub fn report_dig_start(&mut self, pos: BlockPos, face: u8) -> Result<()> {
        self.send(packet::Packet::BlockDig {
            status: packet::Dig::STARTED,
            x: pos.x,
            y: pos.y as u8,
            z: pos.z,
            face,
        })
    }

    pub fn report_place(
        &mut self,
        pos: BlockPos,
        face: u8,
        held: Option<packet::Stack>,
    ) -> Result<()> {
        self.aiming_at = pos;
        self.send(packet::Packet::Place {
            x: pos.x,
            y: pos.y as u8,
            z: pos.z,
            face,
            held,
        })
    }

    pub fn report_use(&mut self, target: EntityId, attack: bool) -> Result<()> {
        self.send(packet::Packet::UseEntity {
            player_id: self.entity_id as i32,
            target_id: target as i32,
            action: if attack {
                packet::Use::ATTACK
            } else {
                packet::Use::INTERACT
            },
        })
    }

    pub fn report_sneak(&mut self, sneaking: bool) -> Result<()> {
        self.sneaking = sneaking;
        self.send(packet::Packet::EntityAction {
            entity_id: self.entity_id as i32,
            state: if sneaking {
                packet::EntityAction::START_SNEAKING
            } else {
                packet::EntityAction::STOP_SNEAKING
            },
        })
    }

    pub fn report_held_slot(&mut self, slot: u8) -> Result<()> {
        self.held_slot = slot;
        self.send(packet::Packet::BlockItemSwitch { slot: slot as i16 })
    }

    pub fn report_respawn(&mut self) -> Result<()> {
        self.send(packet::Packet::Respawn {
            dimension: if self.dimension == Dimension::Nether {
                -1
            } else {
                0
            },
        })
    }

    pub fn report_window_click(
        &mut self,
        slot: i16,
        right_click: bool,
        shift: bool,
        held: Option<packet::Stack>,
    ) -> Result<()> {
        self.window_action = self.window_action.wrapping_add(1);
        self.send(packet::Packet::WindowClick {
            window_id: self.open_window_id(),
            slot,
            right_click: right_click as i8,
            action: self.window_action,
            shift,
            held,
        })
    }

    pub fn report_close_window(&mut self) -> Result<()> {
        self.send(packet::Packet::CloseWindow {
            window_id: self.open_window_id(),
        })?;
        self.opened = None;
        Ok(())
    }

    pub fn report_sign(&mut self, pos: BlockPos, post: &world::sign::Sign) -> Result<()> {
        self.send(packet::Packet::UpdateSign {
            x: pos.x,
            y: pos.y as i16,
            z: pos.z,
            lines: std::array::from_fn(|index| {
                String::from_utf8_lossy(post.line(index)).into_owned()
            }),
        })
    }

    pub fn tick_bodies(&mut self, level: &mut Level) -> Result<()> {
        for peer in &mut self.peers {
            let before = peer.player.base.position;
            let target = peer.target;
            let next = before.add(target.sub(before).scale(0.5));
            peer.player.base.prev_position = before;
            peer.player.base.position = next;

            let moved = next.distance_to(before);
            if moved > 1.0e-4 {
                peer.player.limb_swing_amount =
                    (peer.player.limb_swing_amount + moved as f32 * 5.0).min(1.0);
                peer.player.limb_swing += moved as f32 * 20.0;
            } else {
                peer.player.limb_swing_amount = (peer.player.limb_swing_amount - 0.1).max(0.0);
            }

            if peer.player.is_swinging {
                peer.player.swing_ticks += 1;
                if peer.player.swing_ticks >= 6 {
                    peer.player.is_swinging = false;
                }
            }
        }

        for mob in &mut level.entities.mobs {
            if mob.hurt_time > 0 {
                mob.hurt_time -= 1;
            }
        }

        level.world_map.weather.tick_strength();

        for bolt in &mut level.entities.bolts {
            bolt.age += 1;
        }
        level.entities.bolts.retain(|bolt| bolt.is_visible());

        Ok(())
    }
}

fn adopt_watched(mut mob: Ptr<game::Animal>, metadata: &packet::Metadata) {
    if let Some(flags) = metadata.byte_at(0) {
        mob.saddled = flags & 1 != 0;
        mob.sheared = flags & 2 != 0;
        mob.sitting = flags & 4 != 0;
        mob.tamed = flags & 8 != 0;
    }
    if let Some(size) = metadata.int_at(1) {
        mob.set_size(size as u8);
    }
    if let Some(color) = metadata.byte_at(2) {
        mob.fleece_color = color as u8;
    }
    if let Some(hurt) = metadata.int_at(3) {
        mob.hurt_time = hurt;
    }
    if let Some(owner) = metadata.int_at(4) {
        mob.owner_id = owner as EntityId;
    }
}
