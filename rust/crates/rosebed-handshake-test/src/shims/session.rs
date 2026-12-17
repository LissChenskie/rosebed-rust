//! Server half adapter for `src/server/Session.zig`.
//!
//! The real port lives in `rosebed-server::session`, but it is wired to
//! `rosebed_server::shims::game::Level` / `world::World`: `player` is
//! `Option<Rc<RefCell<Player>>>` and `outbox` is a `packet::Writer`. This
//! integration test needs one `Level` shared by the server and client halves
//! and reads its fields directly, so it keeps this local adapter with the same
//! public shape (states, peer tracking, chat, windows, travel) driving the
//! flows end to end over the real packet codec. Anything that lives in a
//! large unported subsystem is reduced and marked `PORT-STUB:`.

use std::collections::{HashMap, HashSet};

use rosebed_core::math::Vec3;
use rosebed_net::packet;

use crate::shims::{
    Ptr, Result,
    game::{self, EntityId, Level, Player},
    world::{self, BlockConsts, BlockPos, ChunkCoord, Dimension, Id, ItemConsts, Stack},
};

pub use crate::shims::game::NameBuffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Greeting,
    AwaitingLogin,
    Playing,
    Closed,
}

pub const VIEW_RADIUS: i32 = 8;
pub const CHUNKS_PER_TICK: usize = 8;
pub const OFFLINE_SERVER_ID: &str = "-";
pub const REACH_SQUARED: f64 = 36.0;
pub const TRACK_RANGE: f64 = 160.0;
pub const PLAYER_TRACK_RANGE: f64 = 512.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatLine {
    text: String,
}

impl ChatLine {
    pub fn from_text(text: &str) -> ChatLine {
        ChatLine {
            text: text.to_string(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

#[derive(Clone, Debug)]
pub struct PlayerBody {
    pub name: NameBuffer,
    pub player: Ptr<Player>,
}

#[derive(Clone, Debug)]
pub enum PeerBody {
    Mob(Ptr<game::Animal>),
    Player(PlayerBody),
    Item(game::ItemEntity),
    Boat(game::Boat),
    Minecart(game::Minecart),
    Arrow(game::Arrow),
    Painting(game::Painting),
    Bolt(game::Lightning),
}

#[derive(Clone, Debug)]
pub struct Peer {
    pub id: EntityId,
    pub body: PeerBody,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Tracked {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub yaw: i8,
    pub pitch: i8,
    pub hurt_time: i32,
    pub health: i32,
    pub alive: bool,
    pub motion: [i16; 3],
    pub riding: EntityId,
}

impl Tracked {
    pub fn place(&mut self, now: Tracked) {
        *self = now;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Break {
    pub pos: BlockPos,
    pub data: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Open {
    #[default]
    Player,
    Chest {
        at: BlockPos,
    },
    Furnace {
        at: BlockPos,
    },
    Workbench {
        at: BlockPos,
    },
}

pub const EQUIPMENT_SLOTS: usize = 5;
pub const PLAYER_WINDOW: i8 = 0;
pub const CARRIED_WINDOW: i8 = -1;
pub const CARRIED_SLOT: i16 = -1;
pub const PLAYER_WINDOW_SLOTS: usize = 45;
pub const CRAFTING_GRID: usize = 4;
pub const WORKBENCH_GRID: usize = 9;
pub const LAST_WINDOW_ID: i8 = 100;

pub struct Session {
    pub state: State,
    pub name: NameBuffer,
    pub player: Option<Ptr<Player>>,
    pub outbox: Vec<u8>,
    pub sent_chunks: HashSet<ChunkCoord>,
    pub tracked: HashMap<EntityId, Tracked>,
    pub pending_chat: Option<ChatLine>,
    pub pending_swing: bool,
    pub broke: Option<Break>,
    pub equipment: [Option<Stack>; EQUIPMENT_SLOTS],
    pub crafting: [Option<Stack>; CRAFTING_GRID],
    pub workbench: [Option<Stack>; WORKBENCH_GRID],
    pub carried: Option<Stack>,
    pub open: Open,
    pub window_id: i8,
    pub next_window_id: i8,
    pub progress: [i16; 3],
    pub pending_sign: Option<BlockPos>,
    pub dimension: Dimension,
    pub raining: bool,
    pub sent_health: i16,
    pub kicked: bool,
}

impl Default for Session {
    fn default() -> Session {
        Session {
            state: State::Greeting,
            name: NameBuffer::default(),
            player: None,
            outbox: Vec::new(),
            sent_chunks: HashSet::new(),
            tracked: HashMap::new(),
            pending_chat: None,
            pending_swing: false,
            broke: None,
            equipment: [None; EQUIPMENT_SLOTS],
            crafting: [None; CRAFTING_GRID],
            workbench: [None; WORKBENCH_GRID],
            carried: None,
            open: Open::Player,
            window_id: PLAYER_WINDOW,
            next_window_id: 1,
            progress: [-1; 3],
            pending_sign: None,
            dimension: Dimension::Overworld,
            raining: false,
            sent_health: i16::MAX,
            kicked: false,
        }
    }
}

fn encode(message: &packet::Packet) -> Result<Vec<u8>> {
    Ok(packet::encode_alloc(message)?)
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

fn to_wire_stack(stack: Option<Stack>) -> Option<packet::Stack> {
    stack.map(|stack| packet::Stack {
        id: match stack.id {
            Id::Block(block) => block.raw() as i16,
            Id::Item(item) => item.raw() as i16,
        },
        count: stack.count as i8,
        damage: stack.meta as i16,
    })
}

fn encode_position(value: f64) -> i32 {
    (value * 32.0).round() as i32
}

fn encode_rotation(degrees: f32) -> i8 {
    (degrees * 256.0 / 360.0).round() as i8
}

impl Session {
    pub const CHUNKS_PER_TICK: usize = 8;
    pub const EQUIPMENT_SLOTS: usize = 5;

    pub fn deinit(&mut self) {
        self.tracked.clear();
        self.sent_chunks.clear();
        self.outbox.clear();
    }

    /// `Session.send`: append the encoded packet to the outbox.
    pub fn send(&mut self, message: packet::Packet) -> Result<()> {
        self.outbox.extend(encode(&message)?);
        Ok(())
    }

    pub fn take_outbox(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.outbox)
    }

    pub fn leave(&mut self, level: &mut Level) {
        if let Some(player) = self.player.take() {
            let id = player.base.id;
            level.roster.retain(|other| other.base.id != id);
        }
        self.state = State::Closed;
    }

    // -----------------------------------------------------------------------
    // Incoming packets
    // -----------------------------------------------------------------------

    pub fn handle(&mut self, level: &mut Level, message: packet::Packet) -> Result<()> {
        match self.state {
            State::Closed => Ok(()),
            State::Greeting => match message {
                packet::Packet::Handshake { username: _ } => {
                    self.state = State::AwaitingLogin;
                    self.send(packet::Packet::Handshake {
                        username: OFFLINE_SERVER_ID.to_string(),
                    })
                }
                _ => Ok(()),
            },
            State::AwaitingLogin => match message {
                packet::Packet::Login {
                    protocol_version,
                    username,
                    map_seed: _,
                    dimension,
                } => self.accept_login(level, protocol_version, &username, dimension),
                _ => Ok(()),
            },
            State::Playing => self.handle_playing(level, message),
        }
    }

    fn accept_login(
        &mut self,
        level: &mut Level,
        protocol_version: i32,
        username: &str,
        dimension: i8,
    ) -> Result<()> {
        let _ = protocol_version;
        self.name.set(username);
        self.dimension = if dimension < 0 {
            Dimension::Nether
        } else {
            Dimension::Overworld
        };

        let spawn = level.spawn;
        let mut player = Player::spawn(Vec3::new(
            spawn[0] as f64 + 0.5,
            spawn[1] as f64,
            spawn[2] as f64 + 0.5,
        ));
        player.name = self.name.clone();
        player.base.id = level.entities.mint_id();
        level.enter(player.clone())?;
        self.player = Some(player.clone());
        self.state = State::Playing;

        self.send(packet::Packet::Login {
            protocol_version: player.base.id as i32,
            username: self.name.text().to_string(),
            map_seed: level.generator.world_seed(),
            dimension: if self.dimension == Dimension::Nether {
                -1
            } else {
                0
            },
        })?;
        self.send(packet::Packet::SpawnPosition {
            x: spawn[0],
            y: spawn[1],
            z: spawn[2],
        })?;
        self.send_position()?;
        self.send(packet::Packet::UpdateTime {
            time: level.world_map.time,
        })?;
        Ok(())
    }

    pub fn send_position(&mut self) -> Result<()> {
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        let position = player.base.position;
        self.send(packet::Packet::PlayerLookMove {
            x: position.x,
            y: position.y,
            stance: position.y + 1.62,
            z: position.z,
            yaw: player.yaw,
            pitch: player.pitch,
            on_ground: true,
        })
    }

    fn handle_playing(&mut self, level: &mut Level, message: packet::Packet) -> Result<()> {
        let mut player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };

        match message {
            packet::Packet::KeepAlive => Ok(()),
            packet::Packet::PlayerPosition {
                x,
                y,
                stance: _,
                z,
                on_ground,
            } => {
                player.base.position = Vec3::new(x, y, z);
                player.base.on_ground = on_ground;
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
                player.base.position = Vec3::new(x, y, z);
                player.yaw = yaw;
                player.pitch = pitch;
                player.base.on_ground = on_ground;
                Ok(())
            }
            packet::Packet::PlayerLook {
                yaw,
                pitch,
                on_ground,
            } => {
                player.yaw = yaw;
                player.pitch = pitch;
                player.base.on_ground = on_ground;
                Ok(())
            }
            packet::Packet::Flying { on_ground } => {
                player.base.on_ground = on_ground;
                Ok(())
            }
            packet::Packet::BlockDig {
                status,
                x,
                y,
                z,
                face: _,
            } => self.dig_block(level, status, BlockPos::new(x, y as i32, z)),
            packet::Packet::Place {
                x,
                y,
                z,
                face,
                held,
            } => self.place_block(level, BlockPos::new(x, y as i32, z), face, held),
            packet::Packet::UseEntity {
                player_id: _,
                target_id,
                action,
            } => self.use_entity(level, target_id, action),
            packet::Packet::Chat { message } => self.handle_chat(level, &message),
            packet::Packet::EntityAction {
                entity_id: _,
                state,
            } => {
                if state == packet::EntityAction::START_SNEAKING {
                    player.base.sneaking = true;
                } else if state == packet::EntityAction::STOP_SNEAKING {
                    player.base.sneaking = false;
                }
                Ok(())
            }
            packet::Packet::BlockItemSwitch { slot } => {
                player.inventory.selected = slot.max(0) as u8 % game::INVENTORY_SIZE as u8;
                Ok(())
            }
            packet::Packet::Respawn { dimension: _ } => {
                if player.health <= 0 {
                    player.respawn(level.spawn_position());
                    self.send(packet::Packet::UpdateHealth {
                        health: player.health as i16,
                    })?;
                    self.send_position()?;
                    self.sent_health = player.health as i16;
                }
                Ok(())
            }
            packet::Packet::Animation { animate, .. } => {
                if animate == packet::Animation::SWING {
                    self.pending_swing = true;
                }
                Ok(())
            }
            packet::Packet::WindowClick {
                window_id,
                slot,
                right_click,
                action,
                shift,
                held,
            } => self.window_click(
                level,
                window_id,
                slot,
                right_click != 0,
                shift,
                held,
                action,
            ),
            packet::Packet::CloseWindow { window_id: _ } => self.close_window(level),
            packet::Packet::UpdateSign { x, y, z, lines } => {
                let pos = BlockPos::new(x, y as i32, z);
                let mut post = world::sign::Sign::default();
                for (index, line) in lines.iter().enumerate() {
                    post.set_line(index, line.as_bytes());
                }
                level.world_map.signs.insert(pos, post);
                self.pending_sign = Some(pos);
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn dig_block(&mut self, level: &mut Level, status: packet::Dig, pos: BlockPos) -> Result<()> {
        let block = level.world_map.get_block(pos);
        match status {
            packet::Dig::STARTED if block == world::Block::NOTE_BLOCK => {
                let note = match level.world_map.note_at(pos) {
                    Some(note) => *note,
                    None => world::note::Note::default(),
                };
                self.send_note(
                    pos,
                    level.world_map.instrument_under(pos),
                    note.note,
                )?;
                Ok(())
            }
            _ if status == packet::Dig::FINISHED => {
                if block == world::Block::AIR {
                    return Ok(());
                }
                let metadata = level.world_map.get_block_metadata(pos);
                level.world_map.set_block(pos, world::Block::AIR);
                self.send_block_change(pos, world::Block::AIR, 0)?;
                self.broke = Some(Break {
                    pos,
                    data: block.raw() as i32 | ((metadata as i32) << 8),
                });
                self.award(game::stats::Key::Mined(Id::Block(block)), 1)?;
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn place_block(
        &mut self,
        level: &mut Level,
        pos: BlockPos,
        face: u8,
        held: Option<packet::Stack>,
    ) -> Result<()> {
        let mut player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };

        // Right-clicking an interactive block comes before placing.
        match level.world_map.get_block(pos) {
            world::Block::LEVER => {
                let metadata = level.world_map.get_block_metadata(pos) ^ 8;
                level.world_map.set_block_and_metadata_with_notify(
                    pos,
                    world::Block::LEVER,
                    metadata,
                );
                return Ok(());
            }
            world::Block::NOTE_BLOCK => {
                let instrument = level.world_map.instrument_under(pos);
                let note = level.world_map.notes.entry(pos).or_default();
                note.note = (note.note + 1) % world::note::pitch_count;
                let pitch = note.note;
                self.send_note(pos, instrument, pitch)?;
                return Ok(());
            }
            world::Block::CHEST => {
                return self.open_container(
                    level,
                    Open::Chest { at: pos },
                    packet::Window::CHEST,
                    "Chest",
                );
            }
            world::Block::FURNACE => {
                return self.open_container(
                    level,
                    Open::Furnace { at: pos },
                    packet::Window::FURNACE,
                    "Furnace",
                );
            }
            world::Block::WORKBENCH => {
                return self.open_container(
                    level,
                    Open::Workbench { at: pos },
                    packet::Window::WORKBENCH,
                    "Crafting",
                );
            }
            _ => {}
        }

        let held = match held {
            Some(stack) => from_wire_stack(&stack),
            None => return Ok(()),
        };
        let selected = match player.inventory.selected_stack() {
            Some(stack) => stack,
            None => return Ok(()),
        };
        if held.id != selected.id || held.count > selected.count {
            return Ok(());
        }

        let target = match face {
            0 => BlockPos::new(pos.x, pos.y - 1, pos.z),
            1 => BlockPos::new(pos.x, pos.y + 1, pos.z),
            2 => BlockPos::new(pos.x, pos.y, pos.z - 1),
            3 => BlockPos::new(pos.x, pos.y, pos.z + 1),
            4 => BlockPos::new(pos.x - 1, pos.y, pos.z),
            _ => BlockPos::new(pos.x + 1, pos.y, pos.z),
        };
        if level.world_map.get_block(target) != world::Block::AIR {
            return Ok(());
        }
        let block = match held.id {
            Id::Block(block) => block,
            Id::Item(_) => return Ok(()),
        };
        level.world_map.set_block_with_notify(target, block);
        if let Id::Block(block) = held.id {
            level
                .world_map
                .set_block_metadata(target, held.meta as u8 % 16);
            let _ = block;
        }

        let slot = player.inventory.selected as usize;
        if let Some(stack) = &mut player.inventory.slots[slot] {
            stack.count = stack.count.saturating_sub(1);
            if stack.count == 0 {
                player.inventory.slots[slot] = None;
            }
        }
        self.send_set_slot(
            PLAYER_WINDOW,
            slot as i16 + 36,
            player.inventory.slots[slot],
        )?;
        Ok(())
    }

    fn open_container(
        &mut self,
        level: &mut Level,
        open: Open,
        kind: packet::Window,
        title: &str,
    ) -> Result<()> {
        self.open = open;
        self.window_id = self.next_window_id;
        self.next_window_id += 1;
        let slots = match open {
            Open::Chest { .. } => world::chest::SLOT_COUNT,
            Open::Furnace { .. } => 3,
            Open::Workbench { .. } => 10,
            Open::Player => PLAYER_WINDOW_SLOTS,
        };
        self.send(packet::Packet::OpenWindow {
            window_id: self.window_id,
            kind,
            title: title.to_string(),
            slots: slots as i8,
        })?;
        self.send_window_contents(level)?;
        self.send_set_slot(CARRIED_WINDOW, CARRIED_SLOT, self.carried)
    }

    fn use_entity(&mut self, level: &mut Level, target_id: i32, action: packet::Use) -> Result<()> {
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        let target = target_id as u32;
        let attack = action == packet::Use::ATTACK;

        // A wolf defends its owner against the attacker.
        if attack {
            let wolves: Vec<Ptr<game::Animal>> = level
                .entities
                .mobs
                .iter()
                .filter(|mob| mob.type_id == game::mob::WOLF)
                .cloned()
                .collect();
            for mut wolf in wolves {
                if wolf.tamed && wolf.sitting && wolf.owner_id == target {
                    wolf.sitting = false;
                    wolf.target = Some(game::Target::Player(player.base.id));
                }
            }
        }

        if let Some(struck) = level
            .roster
            .iter()
            .find(|other| other.base.id == target)
            .cloned()
        {
            let mut struck = struck;
            if attack {
                let damage = 1;
                let clear = sight_clear(level, &player, &struck);
                if clear {
                    if level.world_map.pvp {
                        struck.apply_damage(&level.world_map, damage);
                        self.send(packet::Packet::UpdateHealth {
                            health: struck.health as i16,
                        })?;
                    }
                    self.award(
                        game::stats::Key::General(game::stats::General::DamageDealt),
                        damage,
                    )?;
                }
            }
            return Ok(());
        }

        if let Some(mut mob) = level.entities.mob_by_id(target) {
            if attack {
                let damage = held_damage(&player);
                mob.hurt(&mut level.world_map, damage, None);
            } else if mob.type_id == game::mob::SHEEP && !mob.sheared {
                let held = player.inventory.selected_stack();
                if matches!(held, Some(stack) if stack.id == Id::Item(world::Item::SHEARS)) {
                    mob.sheared = true;
                    let dropped = game::ItemEntity::spawn(
                        mob.base.position,
                        Stack {
                            id: Id::Block(world::Block::WOOL),
                            count: 1,
                            meta: mob.fleece_color as u16,
                        },
                        &mut level.world_map.rand,
                    );
                    level.entities.items.push(dropped);
                }
            }
        }
        Ok(())
    }

    fn handle_chat(&mut self, level: &mut Level, message: &str) -> Result<()> {
        if !message.bytes().all(chat_allowed) {
            self.kick("Illegal characters in chat");
            return Ok(());
        }
        let trimmed = message.trim();
        if trimmed.starts_with('/') {
            return self.run_command(level, trimmed);
        }
        self.pending_chat = Some(ChatLine::from_text(&format!(
            "<{}> {}",
            self.name.text(),
            trimmed
        )));
        Ok(())
    }

    fn run_command(&mut self, level: &mut Level, line: &str) -> Result<()> {
        let mut parts = line[1..].split_whitespace();
        match parts.next() {
            Some("time") => {
                if let Some(value) = parts.nth(1) {
                    if let Ok(time) = value.parse::<i64>() {
                        level.world_map.time = time;
                    }
                }
                Ok(())
            }
            Some("weather") => {
                let weather = parts.next().unwrap_or("");
                level.world_map.weather.raining = weather != "clear";
                level.world_map.weather.thundering = weather == "thunder";
                self.send_chat(&format!("Set the weather to {}", weather))
            }
            _ => Ok(()),
        }
    }

    pub fn kick(&mut self, reason: &str) {
        self.kicked = true;
        self.state = State::Closed;
        let _ = self.send(packet::Packet::KickDisconnect {
            reason: reason.to_string(),
        });
    }

    // -----------------------------------------------------------------------
    // Window handling
    // -----------------------------------------------------------------------

    fn send_set_slot(&mut self, window_id: i8, slot: i16, stack: Option<Stack>) -> Result<()> {
        self.send(packet::Packet::SetSlot {
            window_id,
            slot,
            stack: to_wire_stack(stack),
        })
    }

    pub fn send_window_contents(&mut self, level: &mut Level) -> Result<()> {
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        let (window_id, stacks) = match self.open {
            Open::Player => (PLAYER_WINDOW, player_window_stacks(&player)),
            Open::Chest { at } => {
                let chest = level.world_map.add_chest(at)?;
                let mut stacks: Vec<Option<packet::Stack>> = chest
                    .items
                    .iter()
                    .map(|stack| to_wire_stack(*stack))
                    .collect();
                stacks.extend(player_inventory_stacks(&player));
                (self.window_id, stacks)
            }
            Open::Furnace { at } => {
                let fire = level.world_map.furnace_at(at);
                let mut stacks: Vec<Option<packet::Stack>> = Vec::new();
                if let Some(fire) = fire {
                    stacks.push(to_wire_stack(fire.input));
                    stacks.push(to_wire_stack(fire.fuel));
                    stacks.push(to_wire_stack(fire.output));
                } else {
                    stacks.extend([None, None, None]);
                }
                stacks.extend(player_inventory_stacks(&player));
                (self.window_id, stacks)
            }
            Open::Workbench { .. } => {
                let mut stacks: Vec<Option<packet::Stack>> = Vec::new();
                stacks.push(None);
                stacks.extend(self.workbench.iter().map(|stack| to_wire_stack(*stack)));
                stacks.extend(player_inventory_stacks(&player));
                (self.window_id, stacks)
            }
        };
        self.send(packet::Packet::WindowItems { window_id, stacks })
    }

    pub fn sync_window(&mut self, level: &mut Level) -> Result<()> {
        self.send_window_contents(level)?;
        self.send_set_slot(CARRIED_WINDOW, CARRIED_SLOT, self.carried)?;
        if let Open::Furnace { at } = self.open {
            if let Some(fire) = level.world_map.furnace_at(at) {
                let now = [fire.cook_time, fire.burn_time, fire.item_burn_time];
                for (bar, value) in now.iter().enumerate() {
                    if self.progress[bar] != *value {
                        self.progress[bar] = *value;
                        self.send(packet::Packet::UpdateProgressbar {
                            window_id: self.window_id,
                            bar: bar as i16,
                            value: *value,
                        })?;
                    }
                }
            }
        }
        Ok(())
    }

    fn window_click(
        &mut self,
        level: &mut Level,
        window_id: i8,
        slot: i16,
        _right_click: bool,
        shift: bool,
        held: Option<packet::Stack>,
        action: i16,
    ) -> Result<()> {
        let mut player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        let held = match held {
            Some(stack) => Some(from_wire_stack(&stack)),
            None => None,
        };
        let _ = window_id;

        // Crafting result: the server crafts and hands back the result.
        if matches!(self.open, Open::Workbench { .. }) && slot == 0 {
            if let Some(result) = craft_workbench(&self.workbench) {
                if self.carried.is_none() {
                    self.carried = Some(result);
                    rosebed_inventory::crafting::consume(&mut self.workbench);
                    self.send(packet::Packet::Transaction {
                        window_id: self.window_id,
                        action,
                        accepted: true,
                    })?;
                    self.send_window_contents(level)?;
                    self.send_set_slot(CARRIED_WINDOW, CARRIED_SLOT, self.carried)?;
                }
            }
            return Ok(());
        }

        let mut agreed = false;
        if let Open::Chest { at } = self.open {
            if let Some(chest) = level.world_map.chest_at(at) {
                if shift {
                    if let Some(stack) = chest.items[slot as usize].take() {
                        give_stack(player.clone(), stack);
                    }
                    agreed = held.is_none();
                } else if self.carried.is_none() {
                    self.carried = chest.items[slot as usize].take();
                    agreed = self.carried == held;
                }
            }
        } else if self.open == Open::Player {
            if slot >= 36 {
                let index = (slot - 36) as usize;
                if self.carried.is_none() {
                    self.carried = player.inventory.slots[index].take();
                    agreed = self.carried == held;
                }
            } else if slot == CARRIED_SLOT {
                if let Some(stack) = self.carried.take() {
                    let index = player
                        .inventory
                        .slots
                        .iter()
                        .position(|item| item.is_none())
                        .unwrap_or(0);
                    player.inventory.slots[index] = Some(stack);
                }
                agreed = held.is_none();
            }
        }

        self.send(packet::Packet::Transaction {
            window_id: if self.open == Open::Player {
                PLAYER_WINDOW
            } else {
                self.window_id
            },
            action,
            accepted: agreed,
        })?;
        if agreed {
            self.send_set_slot(CARRIED_WINDOW, CARRIED_SLOT, self.carried)?;
            if self.open == Open::Player {
                self.send_set_slot(PLAYER_WINDOW, 36, player.inventory.slots[0])?;
            }
        } else {
            self.send_window_contents(level)?;
        }
        Ok(())
    }

    fn close_window(&mut self, level: &mut Level) -> Result<()> {
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        if let Some(stack) = self.carried.take() {
            level.entities.items.push(game::ItemEntity::spawn(
                player.base.position,
                stack,
                &mut level.world_map.rand,
            ));
        }
        match self.open {
            Open::Workbench { .. } => {
                for item in self.workbench.iter_mut() {
                    if let Some(stack) = item.take() {
                        level.entities.items.push(game::ItemEntity::spawn(
                            player.base.position,
                            stack,
                            &mut level.world_map.rand,
                        ));
                    }
                }
            }
            Open::Player => {
                for item in self.crafting.iter_mut() {
                    if let Some(stack) = item.take() {
                        level.entities.items.push(game::ItemEntity::spawn(
                            player.base.position,
                            stack,
                            &mut level.world_map.rand,
                        ));
                    }
                }
            }
            _ => {}
        }
        self.open = Open::Player;
        self.window_id = PLAYER_WINDOW;
        self.send(packet::Packet::CloseWindow {
            window_id: self.window_id,
        })?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Outgoing helpers
    // -----------------------------------------------------------------------

    pub fn send_block_change(
        &mut self,
        pos: BlockPos,
        block: world::Block,
        metadata: u8,
    ) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        if pos.y < 0 || pos.y >= world::CHUNK_HEIGHT as i32 {
            return Ok(());
        }
        let coord = ChunkCoord {
            x: world::floor_div(pos.x, world::CHUNK_WIDTH as i32),
            z: world::floor_div(pos.z, world::CHUNK_WIDTH as i32),
        };
        if !self.sent_chunks.contains(&coord) {
            return Ok(());
        }
        self.send(packet::Packet::BlockChange {
            x: pos.x,
            y: pos.y as u8,
            z: pos.z,
            block: block.raw(),
            metadata,
        })
    }

    pub const NOTE_RANGE: f64 = 64.0;

    pub fn send_note(
        &mut self,
        pos: BlockPos,
        instrument: world::note::Instrument,
        pitch: u8,
    ) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        let at = Vec3::new(pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5);
        if player.base.position.distance_to(at) > Session::NOTE_RANGE {
            return Ok(());
        }
        self.send(packet::Packet::PlayNoteBlock {
            x: pos.x,
            y: pos.y as i16,
            z: pos.z,
            instrument: world::note::instrument_raw(instrument),
            pitch,
        })
    }

    pub fn send_chat(&mut self, line: &str) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(packet::Packet::Chat {
            message: line.to_string(),
        })
    }

    pub fn take_chat(&mut self) -> Option<ChatLine> {
        self.pending_chat.take()
    }

    pub fn announce(&mut self, who: &str, joined: bool) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        let line = format!(
            "\u{a7}e{} {} the game.",
            who,
            if joined { "joined" } else { "left" }
        );
        self.send(packet::Packet::Chat { message: line })
    }

    pub fn send_swing(&mut self, id: EntityId) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        if !self.tracked.contains_key(&id) {
            return Ok(());
        }
        self.send(packet::Packet::Animation {
            entity_id: id as i32,
            animate: packet::Animation::SWING,
        })
    }

    pub fn take_swing(&mut self) -> bool {
        std::mem::take(&mut self.pending_swing)
    }

    pub fn take_break(&mut self) -> Option<Break> {
        self.broke.take()
    }

    pub fn take_sign(&mut self) -> Option<BlockPos> {
        self.pending_sign.take()
    }

    pub fn send_sign(&mut self, pos: BlockPos, post: &world::sign::Sign) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        self.send(packet::Packet::UpdateSign {
            x: pos.x,
            y: pos.y as i16,
            z: pos.z,
            lines: std::array::from_fn(|index| {
                String::from_utf8_lossy(post.line(index)).into_owned()
            }),
        })
    }

    pub fn report_health(&mut self) -> Result<()> {
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        let health = player.health.clamp(0, i16::MAX as i32) as i16;
        if health == self.sent_health {
            return Ok(());
        }
        self.sent_health = health;
        self.send(packet::Packet::UpdateHealth { health })
    }

    pub fn send_rain_state(&mut self, raining: bool) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        if self.raining == raining {
            return Ok(());
        }
        self.raining = raining;
        self.send(packet::Packet::Bed {
            state: if raining {
                packet::BedState::RAIN_STARTS
            } else {
                packet::BedState::RAIN_STOPS
            },
        })
    }

    pub const WEATHER_RANGE: f64 = 256.0;

    pub fn send_lightning(&mut self, id: EntityId, at: Vec3) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };
        if player.base.position.distance_to(at) > Session::WEATHER_RANGE {
            return Ok(());
        }
        self.send(packet::Packet::Weather {
            entity_id: id as i32,
            kind: packet::WeatherKind::LIGHTNING,
            x: encode_position(at.x),
            y: encode_position(at.y),
            z: encode_position(at.z),
        })
    }

    pub fn send_collect(&mut self, collected: EntityId, by: EntityId) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        if !self.tracked.contains_key(&collected) {
            return Ok(());
        }
        self.send(packet::Packet::Collect {
            collected_id: collected as i32,
            collector_id: by as i32,
        })
    }

    pub fn send_equipment(&mut self, id: EntityId, slot: usize, worn: Option<Stack>) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        if !self.tracked.contains_key(&id) {
            return Ok(());
        }
        self.send(packet::Packet::PlayerInventory {
            entity_id: id as i32,
            slot: slot as i16,
            item_id: match worn {
                Some(stack) => match stack.id {
                    Id::Block(block) => block.raw() as i16,
                    Id::Item(item) => item.raw() as i16,
                },
                None => -1,
            },
            damage: worn.map(|stack| stack.meta as i16).unwrap_or(0),
        })
    }

    pub fn equipment_at(player: &Player, slot: usize) -> Option<Stack> {
        if slot == 0 {
            player.inventory.selected_stack()
        } else {
            player.inventory.armor.get(slot - 1).copied().flatten()
        }
    }

    pub fn refresh_equipment(&mut self, changed: &mut [bool; EQUIPMENT_SLOTS]) -> bool {
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return false,
        };
        let mut any = false;
        for slot in 0..EQUIPMENT_SLOTS {
            let now = Session::equipment_at(&player, slot);
            if self.equipment[slot] != now {
                self.equipment[slot] = now;
                changed[slot] = true;
                any = true;
            }
        }
        any
    }

    // -----------------------------------------------------------------------
    // Peer tracking
    // -----------------------------------------------------------------------

    pub fn collect_world_peers(level: &Level, out: &mut Vec<Peer>) {
        for entry in &level.entities.mobs {
            out.push(Peer {
                id: entry.base.id,
                body: PeerBody::Mob(entry.clone()),
            });
        }
        for item in &level.entities.items {
            out.push(Peer {
                id: item.base.id,
                body: PeerBody::Item(item.clone()),
            });
        }
        for boat in &level.entities.boats {
            out.push(Peer {
                id: boat.base.id,
                body: PeerBody::Boat(boat.clone()),
            });
        }
        for cart in &level.entities.minecarts {
            out.push(Peer {
                id: cart.base.id,
                body: PeerBody::Minecart(cart.clone()),
            });
        }
        for arrow in &level.entities.arrows {
            out.push(Peer {
                id: arrow.base.id,
                body: PeerBody::Arrow(arrow.clone()),
            });
        }
        for painting in &level.entities.paintings {
            out.push(Peer {
                id: painting.base.id,
                body: PeerBody::Painting(painting.clone()),
            });
        }
        for bolt in &level.entities.bolts {
            out.push(Peer {
                id: bolt.base.id,
                body: PeerBody::Bolt(bolt.clone()),
            });
        }
    }

    fn track_range_of(peer: &Peer) -> f64 {
        match &peer.body {
            PeerBody::Player(_) => PLAYER_TRACK_RANGE,
            _ => TRACK_RANGE,
        }
    }

    fn peer_position(peer: &Peer) -> Vec3 {
        match &peer.body {
            PeerBody::Mob(mob) => mob.base.position,
            PeerBody::Player(player) => player.player.base.position,
            PeerBody::Item(item) => item.base.position,
            PeerBody::Boat(boat) => boat.base.position,
            PeerBody::Minecart(cart) => cart.base.position,
            PeerBody::Arrow(arrow) => arrow.base.position,
            PeerBody::Painting(painting) => painting.base.position,
            PeerBody::Bolt(bolt) => bolt.base.position,
        }
    }

    pub fn track_peers(&mut self, peers: &[Peer]) -> Result<()> {
        if self.state != State::Playing {
            return Ok(());
        }
        let me = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };

        let mut seen: HashSet<EntityId> = HashSet::new();
        for peer in peers {
            if peer.id == me.base.id {
                continue;
            }
            let at = Session::peer_position(peer);
            if me.base.position.distance_to(at) > Session::track_range_of(peer) {
                continue;
            }
            seen.insert(peer.id);
            let was = self.tracked.get(&peer.id).copied();
            match was {
                None => self.spawn_peer(peer)?,
                Some(previous) => self.update_peer(peer, previous)?,
            }
        }

        let gone: Vec<EntityId> = self
            .tracked
            .keys()
            .copied()
            .filter(|id| !seen.contains(id))
            .collect();
        for id in gone {
            self.tracked.remove(&id);
            self.send(packet::Packet::DestroyEntity {
                entity_id: id as i32,
            })?;
        }
        Ok(())
    }

    fn spawn_peer(&mut self, peer: &Peer) -> Result<()> {
        let position = Session::peer_position(peer);
        let (x, y, z) = (
            encode_position(position.x),
            encode_position(position.y),
            encode_position(position.z),
        );
        match &peer.body {
            PeerBody::Mob(mob) => {
                let metadata = watched_mob(mob);
                self.send(packet::Packet::MobSpawn {
                    entity_id: peer.id as i32,
                    kind: mob.type_id,
                    x,
                    y,
                    z,
                    yaw: 0,
                    pitch: 0,
                    metadata,
                })?;
            }
            PeerBody::Player(body) => {
                self.send(packet::Packet::NamedEntitySpawn {
                    entity_id: peer.id as i32,
                    name: body.name.text().to_string(),
                    x,
                    y,
                    z,
                    rotation: encode_rotation(body.player.yaw),
                    pitch: 0,
                    current_item: 0,
                })?;
            }
            PeerBody::Item(item) => {
                let stack = item.stack;
                self.send(packet::Packet::PickupSpawn {
                    entity_id: peer.id as i32,
                    item_id: match stack.id {
                        Id::Block(block) => block.raw() as i16,
                        Id::Item(item) => item.raw() as i16,
                    },
                    count: stack.count as i8,
                    damage: stack.meta as i16,
                    x,
                    y,
                    z,
                    rotation: 0,
                    pitch: 0,
                    roll: 0,
                })?;
            }
            PeerBody::Boat(boat) => {
                self.send(packet::Packet::VehicleSpawn {
                    entity_id: peer.id as i32,
                    kind: packet::Vehicle::BOAT,
                    x,
                    y,
                    z,
                    thrower_id: 0,
                    speed_x: 0,
                    speed_y: 0,
                    speed_z: 0,
                })?;
                let _ = boat;
            }
            PeerBody::Minecart(cart) => {
                let kind = match cart.kind {
                    game::MinecartKind::Rideable => packet::Vehicle::MINECART,
                    game::MinecartKind::Chest => packet::Vehicle::MINECART_CHEST,
                    game::MinecartKind::Furnace => packet::Vehicle::MINECART_FURNACE,
                };
                self.send(packet::Packet::VehicleSpawn {
                    entity_id: peer.id as i32,
                    kind,
                    x,
                    y,
                    z,
                    thrower_id: 0,
                    speed_x: 0,
                    speed_y: 0,
                    speed_z: 0,
                })?;
            }
            PeerBody::Arrow(arrow) => {
                self.send(packet::Packet::VehicleSpawn {
                    entity_id: peer.id as i32,
                    kind: packet::Vehicle::ARROW,
                    x,
                    y,
                    z,
                    thrower_id: arrow.owner as i32,
                    speed_x: 0,
                    speed_y: 0,
                    speed_z: 0,
                })?;
            }
            PeerBody::Painting(painting) => {
                self.send(packet::Packet::EntityPainting {
                    entity_id: peer.id as i32,
                    title: painting.art.title().to_string(),
                    x: painting.tile[0],
                    y: painting.tile[1],
                    z: painting.tile[2],
                    direction: painting.direction as i32,
                })?;
            }
            PeerBody::Bolt(bolt) => {
                self.send(packet::Packet::Weather {
                    entity_id: peer.id as i32,
                    kind: packet::WeatherKind::LIGHTNING,
                    x,
                    y,
                    z,
                })?;
                let _ = bolt;
            }
        }

        self.tracked.insert(
            peer.id,
            Tracked {
                x,
                y,
                z,
                hurt_time: 0,
                health: match &peer.body {
                    PeerBody::Mob(mob) => mob.health,
                    _ => i32::MAX,
                },
                alive: true,
                ..Tracked::default()
            },
        );
        Ok(())
    }

    fn update_peer(&mut self, peer: &Peer, previous: Tracked) -> Result<()> {
        let position = Session::peer_position(peer);
        let (x, y, z) = (
            encode_position(position.x),
            encode_position(position.y),
            encode_position(position.z),
        );
        let yaw = encode_rotation(match &peer.body {
            PeerBody::Player(body) => body.player.yaw,
            _ => 0.0,
        });
        if (x, y, z) != (previous.x, previous.y, previous.z) {
            self.send(packet::Packet::EntityTeleport {
                entity_id: peer.id as i32,
                x,
                y,
                z,
                yaw,
                pitch: 0,
            })?;
        } else if yaw != previous.yaw {
            self.send(packet::Packet::EntityLook {
                entity_id: peer.id as i32,
                yaw,
                pitch: 0,
            })?;
        }

        match &peer.body {
            PeerBody::Mob(mob) => {
                if mob.health != previous.health {
                    let status = if mob.health <= 0 {
                        packet::EntityStatus::DEATH
                    } else {
                        packet::EntityStatus::HURT
                    };
                    self.send(packet::Packet::EntityStatus {
                        entity_id: peer.id as i32,
                        status,
                    })?;
                }
                self.send(packet::Packet::EntityMetadata {
                    entity_id: peer.id as i32,
                    metadata: watched_mob(mob),
                })?;
            }
            PeerBody::Player(_) => {}
            _ => {}
        }

        self.tracked.insert(
            peer.id,
            Tracked {
                x,
                y,
                z,
                yaw,
                hurt_time: match &peer.body {
                    PeerBody::Mob(mob) => mob.hurt_time,
                    _ => 0,
                },
                health: match &peer.body {
                    PeerBody::Mob(mob) => mob.health,
                    _ => i32::MAX,
                },
                alive: match &peer.body {
                    PeerBody::Mob(mob) => mob.health > 0,
                    _ => true,
                },
                ..previous
            },
        );
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Chunks
    // -----------------------------------------------------------------------

    pub fn stream_chunks(&mut self, level: &mut Level, per_tick: usize) -> Result<usize> {
        if self.state != State::Playing {
            return Ok(0);
        }
        let player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(0),
        };
        let centre = ChunkCoord {
            x: world::floor_div(
                player.base.position.x.floor() as i32,
                world::CHUNK_WIDTH as i32,
            ),
            z: world::floor_div(
                player.base.position.z.floor() as i32,
                world::CHUNK_WIDTH as i32,
            ),
        };

        let mut candidates = Vec::new();
        for dx in -VIEW_RADIUS..=VIEW_RADIUS {
            for dz in -VIEW_RADIUS..=VIEW_RADIUS {
                let coord = ChunkCoord {
                    x: centre.x + dx,
                    z: centre.z + dz,
                };
                if !self.sent_chunks.contains(&coord) {
                    candidates.push(coord);
                }
            }
        }
        candidates.sort_by_key(|coord| {
            (coord.x - centre.x) * (coord.x - centre.x)
                + (coord.z - centre.z) * (coord.z - centre.z)
        });

        let mut sent = 0;
        for coord in candidates {
            if sent >= per_tick {
                break;
            }
            let chunk = level.world_map.create_chunk(coord.x, coord.z)?.clone();
            self.send(packet::Packet::PreChunk {
                x: coord.x,
                z: coord.z,
                load: true,
            })?;
            self.send(packet::Packet::MapChunk {
                x: coord.x * world::CHUNK_WIDTH as i32,
                y: 0,
                z: coord.z * world::CHUNK_WIDTH as i32,
                size_x: world::CHUNK_WIDTH as u8,
                size_y: world::CHUNK_HEIGHT as u8,
                size_z: world::CHUNK_WIDTH as u8,
                compressed: serialize_chunk(&chunk),
            })?;
            self.sent_chunks.insert(coord);
            sent += 1;
        }
        Ok(sent)
    }

    // -----------------------------------------------------------------------
    // Travel
    // -----------------------------------------------------------------------

    /// `Session.travel`: hand the player over to the other dimension. The
    /// destination is searched for an existing portal (or one is built) by the
    /// real `rosebed-nether::portal::place_into`, bridged through its shim
    /// `World` because that crate cannot depend on this test's container.
    pub fn travel(
        &mut self,
        from: &mut Level,
        to: &mut Level,
        dimension: Dimension,
        x: f64,
        y: f64,
        z: f64,
    ) -> Result<()> {
        let mut player = match &self.player {
            Some(player) => player.clone(),
            None => return Ok(()),
        };

        let stale: Vec<EntityId> = self.tracked.keys().copied().collect();
        for id in stale {
            self.send(packet::Packet::DestroyEntity {
                entity_id: id as i32,
            })?;
        }
        self.tracked.clear();
        self.sent_chunks.clear();

        let id = player.base.id;
        from.roster.retain(|other| other.base.id != id);

        // The portal search reads and writes blocks around the landing spot,
        // so make sure those chunks exist first (the Zig `ensureDecorated`).
        let centre_x = world::floor_div(x.floor() as i32, world::CHUNK_WIDTH as i32);
        let centre_z = world::floor_div(z.floor() as i32, world::CHUNK_WIDTH as i32);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let _ = to.world_map.create_chunk(centre_x + dx, centre_z + dz);
            }
        }

        let landed = place_into_portal(&mut to.world_map, Vec3::new(x, y, z));

        let keep_id = player.base.id;
        player.base.position = landed;
        player.base.prev_position = landed;
        player.base.motion = Vec3::new(0.0, 0.0, 0.0);
        to.enter(player.clone())?;
        player.base.id = keep_id;

        self.dimension = dimension;
        self.open = Open::Player;
        self.window_id = PLAYER_WINDOW;
        self.progress = [-1; 3];

        self.send(packet::Packet::Respawn {
            dimension: if dimension == Dimension::Nether {
                -1
            } else {
                0
            },
        })?;
        self.send_position()?;
        self.send(packet::Packet::UpdateTime {
            time: to.world_map.time,
        })?;
        self.send_window_contents(to)?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Stats
    // -----------------------------------------------------------------------

    pub const MAX_STAT_STEP: i32 = i8::MAX as i32;

    pub fn award(&mut self, stat: game::stats::Key, amount: i32) -> Result<()> {
        if self.state != State::Playing || amount == 0 {
            return Ok(());
        }
        let mut left = amount;
        while left != 0 {
            let step = left.clamp(-Self::MAX_STAT_STEP, Self::MAX_STAT_STEP);
            left -= step;
            self.send(packet::Packet::Statistic {
                stat_id: stat_id(stat),
                amount: step as i8,
            })?;
        }
        Ok(())
    }
}

fn chat_allowed(c: u8) -> bool {
    (0x20..=0x7e).contains(&c) || c == b'\t'
}

/// Run the real `world.portal.placeInto` over a mirror of this test's chunks.
/// `rosebed-nether` is below `rosebed-world`, so it carries its own minimal
/// `World`; its chunk type is the same `rosebed_chunk::chunk::Chunk` used here,
/// which makes the bridge a plain clone in and out.
fn place_into_portal(world_map: &mut world::World, from: Vec3) -> Vec3 {
    let mut mirror = rosebed_nether::shim::world::World::new();
    for (coord, chunk) in &world_map.chunks {
        mirror.chunks.insert((coord.x, coord.z), chunk.clone());
    }

    let landed = rosebed_nether::portal::place_into(&mut mirror, &mut world_map.rand, from);

    for ((x, z), chunk) in mirror.chunks {
        world_map.chunks.insert(world::ChunkCoord { x, z }, chunk);
    }
    landed
}

fn held_damage(player: &Player) -> i32 {
    match player.inventory.selected_stack() {
        Some(stack) => match stack.id {
            Id::Item(item) => match item {
                world::Item::SWORD_DIAMOND => 4,
                _ => 1,
            },
            _ => 1,
        },
        None => 1,
    }
}

/// A coarse line-of-sight check: sample the segment between the attacker's eye
/// and the target's centre for solid blocks.
fn sight_clear(level: &Level, from: &Player, to: &Player) -> bool {
    let start = from.eye_position();
    let end = Vec3::new(
        to.base.position.x,
        to.base.position.y + Player::HEIGHT / 2.0,
        to.base.position.z,
    );
    for step in 1..20 {
        let t = step as f64 / 20.0;
        let at = start.add(end.sub(start).scale(t));
        let pos = BlockPos::new(
            at.x.floor() as i32,
            at.y.floor() as i32,
            at.z.floor() as i32,
        );
        if level.world_map.get_block(pos).is_solid() {
            return false;
        }
    }
    true
}

fn give_stack(mut player: Ptr<Player>, stack: Stack) {
    for slot in &mut player.inventory.slots {
        if slot.is_none() {
            *slot = Some(stack);
            return;
        }
    }
}

fn craft_workbench(grid: &[Option<Stack>; WORKBENCH_GRID]) -> Option<Stack> {
    // The real recipe table from `src/game/crafting.zig`, ported in
    // `rosebed-inventory::crafting`.
    rosebed_inventory::crafting::find_match(
        grid,
        rosebed_inventory::crafting::workbench_grid_size,
    )
}

pub fn player_inventory_stacks(player: &Player) -> Vec<Option<packet::Stack>> {
    let mut stacks = Vec::with_capacity(PLAYER_WINDOW_SLOTS);
    // Crafting output and grid.
    stacks.extend([None, None, None, None, None]);
    // Armour.
    for slot in &player.inventory.armor {
        stacks.push(to_wire_stack(*slot));
    }
    // Main inventory (rows 9..35) then the hotbar.
    for index in 9..game::INVENTORY_SIZE {
        stacks.push(to_wire_stack(player.inventory.slots[index]));
    }
    for index in 0..9 {
        stacks.push(to_wire_stack(player.inventory.slots[index]));
    }
    stacks
}

pub fn player_window_stacks(player: &Player) -> Vec<Option<packet::Stack>> {
    player_inventory_stacks(player)
}

fn stat_id(stat: game::stats::Key) -> i32 {
    match stat {
        game::stats::Key::General(general) => match general {
            game::stats::General::DamageDealt => 1,
            game::stats::General::DamageTaken => 2,
            game::stats::General::PlayerKills => 3,
            game::stats::General::Deaths => 4,
            game::stats::General::MinutesPlayed => 5,
        },
        game::stats::Key::Mined(id) => 1000 + numeric_id(id),
        game::stats::Key::Placed(id) => 2000 + numeric_id(id),
        game::stats::Key::Crafted(id) => 3000 + numeric_id(id),
        game::stats::Key::Killed(_) => 4000,
    }
}

pub fn stat_from_id(id: i32) -> Option<game::stats::Key> {
    Some(match id {
        1 => game::stats::Key::General(game::stats::General::DamageDealt),
        2 => game::stats::Key::General(game::stats::General::DamageTaken),
        3 => game::stats::Key::General(game::stats::General::PlayerKills),
        4 => game::stats::Key::General(game::stats::General::Deaths),
        5 => game::stats::Key::General(game::stats::General::MinutesPlayed),
        id if id >= 1000 && id < 2000 => game::stats::Key::Mined(from_numeric_id(id - 1000)),
        id if id >= 2000 && id < 3000 => game::stats::Key::Placed(from_numeric_id(id - 2000)),
        id if id >= 3000 && id < 4000 => game::stats::Key::Crafted(from_numeric_id(id - 3000)),
        _ => return None,
    })
}

fn numeric_id(id: Id) -> i32 {
    match id {
        Id::Block(block) => block.raw() as i32,
        Id::Item(item) => 256 + item.raw() as i32,
    }
}

fn from_numeric_id(value: i32) -> Id {
    if value > 255 {
        Id::Item(world::Item::from_raw((value - 256) as u16))
    } else {
        Id::Block(world::Block::from_id(value as u8))
    }
}

/// The chunk payload the session streams: a plain dump of the chunk arrays
/// (blocks, metadata, sky light, block light).
pub fn serialize_chunk(chunk: &world::Chunk) -> Vec<u8> {
    let mut out = Vec::with_capacity(chunk.blocks.len() + chunk.metadata.data.len() * 3);
    out.extend(chunk.blocks.iter().map(|block| block.id()));
    out.extend_from_slice(&chunk.metadata.data);
    out.extend_from_slice(&chunk.sky_light.data);
    out.extend_from_slice(&chunk.block_light.data);
    out
}

pub fn deserialize_chunk(bytes: &[u8], x: i32, z: i32) -> Option<world::Chunk> {
    let size = world::CHUNK_WIDTH * world::CHUNK_WIDTH * world::CHUNK_HEIGHT;
    let nibble = size.div_ceil(2);
    if bytes.len() != size + nibble * 3 {
        return None;
    }
    let mut chunk = world::Chunk::init(x, z);
    for (index, raw) in bytes[..size].iter().enumerate() {
        chunk.blocks[index] = world::Block::from_id(*raw);
    }
    chunk
        .metadata
        .data
        .copy_from_slice(&bytes[size..size + nibble]);
    chunk
        .sky_light
        .data
        .copy_from_slice(&bytes[size + nibble..size + nibble * 2]);
    chunk
        .block_light
        .data
        .copy_from_slice(&bytes[size + nibble * 2..]);
    Some(chunk)
}

pub fn watched_mob(mob: &game::Animal) -> packet::Metadata {
    let mut watched = packet::Watched::default();
    let mut flags: i8 = 0;
    if mob.saddled {
        flags |= 1;
    }
    if mob.sheared {
        flags |= 2;
    }
    if mob.sitting {
        flags |= 4;
    }
    if mob.tamed {
        flags |= 8;
    }
    watched.add(0, packet::MetadataValue::Byte(flags));
    watched.add(1, packet::MetadataValue::Int(mob.size as i32));
    watched.add(2, packet::MetadataValue::Byte(mob.fleece_color as i8));
    watched.add(3, packet::MetadataValue::Int(mob.hurt_time));
    watched.add(4, packet::MetadataValue::Int(mob.owner_id as i32));
    watched.view()
}
