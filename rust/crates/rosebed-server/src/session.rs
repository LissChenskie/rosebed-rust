//! Rust port of `src/server/Session.zig`.
//!
//! The session state machine, player management, entity tracking and packet
//! handling are ported operation for operation. The workspace crates supply
//! the block, item, chunk, inventory, map, tile, statistic and command types;
//! [`crate::shims`] adapts the few integration layers that no single crate
//! owns.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fmt::Write as _;
use std::rc::Rc;

use rosebed_core::math::{self, Vec3};
use rosebed_net::packet::{self, Packet};

use crate::shims::game::{self, PlayerRef, Window};
use crate::shims::world::{self, BlockConsts, BlockPos, ChunkDims};

pub const VIEW_RADIUS: i32 = 8;
pub const CHUNKS_PER_TICK: usize = 8;
pub const OFFLINE_SERVER_ID: &str = "-";
pub const REACH_SQUARED: f64 = 36.0;
pub const JOIN_COLOUR: &str = "\u{00a7}e";

pub type SessionResult<T = ()> = Result<T, packet::WriteError>;

fn write_packet(outbox: &mut packet::Writer, message: &Packet) -> SessionResult {
    packet::write(outbox, message)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Greeting,
    AwaitingLogin,
    Playing,
    Closed,
}

pub const MAX_CHAT_IN: usize = 100;
pub const TRACK_RANGE: f64 = 160.0;
pub const PLAYER_TRACK_RANGE: f64 = 512.0;
pub const CLOSE_TRACK_RANGE: f64 = 64.0;
pub const MOVE_STEP_THRESHOLD: i32 = 8;
pub const RELATIVE_MOVE_LIMIT: i32 = 128;
pub const PLAYER_UPDATE_PERIOD: u32 = 2;
pub const MOB_UPDATE_PERIOD: u32 = 3;
pub const VEHICLE_UPDATE_PERIOD: u32 = 5;
pub const FIREBALL_UPDATE_PERIOD: u32 = 10;
pub const TNT_UPDATE_PERIOD: u32 = 10;
pub const SLOW_UPDATE_PERIOD: u32 = 20;
pub const STILL_UPDATE_PERIOD: u32 = u32::MAX;
pub const RESYNC_PERIOD: u32 = 400;
pub const KEEP_ALIVE_PERIOD: u32 = 20;
pub const EQUIPMENT_SLOTS: usize = 5;
pub const PLAYER_WINDOW: i8 = 0;
pub const CARRIED_WINDOW: i8 = -1;
pub const CARRIED_SLOT: i16 = -1;
pub const PLAYER_WINDOW_SLOTS: usize = 45;
pub const LAST_WINDOW_ID: i8 = 100;
pub const MAX_WATCHED_BYTES: usize = 256;
pub const VELOCITY_EPSILON: f64 = 0.02;
pub const MAP_ITEM_ID: i16 = world::Item::map.raw() as i16;
pub const WEATHER_RANGE: f64 = 512.0;
pub const BED_REACH_X: f64 = 3.0;
pub const BED_REACH_Y: f64 = 2.0;
pub const NOTE_RANGE: f64 = 64.0;
pub const BLAST_RANGE: f64 = 64.0;
pub const MAX_STAT_STEP: i32 = i8::MAX as i32;

pub const MAX_CHAT: usize = packet::MAX_CHAT as usize;
pub const MAX_USERNAME: usize = packet::MAX_USERNAME as usize;

fn chat_allowed(c: u8) -> bool {
    (32..127).contains(&c) && c != b'`'
}

#[derive(Clone)]
pub struct ChatLine {
    pub bytes: [u8; MAX_CHAT],
    pub len: usize,
}

impl Default for ChatLine {
    fn default() -> ChatLine {
        ChatLine {
            bytes: [0; MAX_CHAT],
            len: 0,
        }
    }
}

impl ChatLine {
    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

#[derive(Clone)]
pub struct NameBuffer {
    pub bytes: [u8; MAX_USERNAME],
    pub len: usize,
}

impl Default for NameBuffer {
    fn default() -> NameBuffer {
        NameBuffer {
            bytes: [0; MAX_USERNAME],
            len: 0,
        }
    }
}

impl NameBuffer {
    pub fn set(&mut self, value: &[u8]) {
        self.len = value.len().min(self.bytes.len());
        self.bytes[..self.len].copy_from_slice(&value[..self.len]);
    }

    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

/// A fixed-capacity encoding of an entity's watched metadata.
#[derive(Clone, Copy)]
pub struct Snapshot {
    pub bytes: [u8; MAX_WATCHED_BYTES],
    pub len: usize,
}

impl Default for Snapshot {
    fn default() -> Snapshot {
        Snapshot {
            bytes: [0; MAX_WATCHED_BYTES],
            len: 0,
        }
    }
}

impl Snapshot {
    pub fn text(&self) -> &[u8] {
        &self.bytes[..self.len]
    }
}

pub struct Peer {
    pub id: game::EntityId,
    pub body: PeerBody,
}

pub enum PeerBody {
    Player {
        name: rosebed_player::player::Name,
        player: PlayerRef,
    },
    Mob(game::Mob),
    Item(game::ItemEntity),
    Arrow(game::Arrow),
    Fireball(game::Fireball),
    Thrown(game::Thrown),
    FallingBlock(game::FallingBlock),
    PrimedTnt(game::PrimedTntEntity),
    Boat(game::Boat),
    Minecart(game::Minecart),
    Hook(game::FishHook),
    Painting(game::Painting),
}

impl Peer {
    pub fn position(&self) -> Vec3 {
        match &self.body {
            PeerBody::Player { player, .. } => player.borrow().base.position,
            PeerBody::Mob(entry) => entry.animal.base.position,
            PeerBody::Painting(hung) => hung.base.position,
            _ => self.base_entity().map(|base| base.position).unwrap_or(Vec3::ZERO),
        }
    }

    pub fn yaw(&self) -> f32 {
        match &self.body {
            PeerBody::Player { player, .. } => player.borrow().yaw,
            PeerBody::Mob(entry) => entry.animal.yaw,
            PeerBody::Item(_)
            | PeerBody::FallingBlock(_)
            | PeerBody::PrimedTnt(_)
            | PeerBody::Painting(_) => 0.0,
            _ => 0.0,
        }
    }

    pub fn pitch(&self) -> f32 {
        match &self.body {
            PeerBody::Player { player, .. } => player.borrow().pitch,
            PeerBody::Mob(entry) => entry.animal.pitch,
            PeerBody::Item(_)
            | PeerBody::FallingBlock(_)
            | PeerBody::PrimedTnt(_)
            | PeerBody::Painting(_) => 0.0,
            _ => 0.0,
        }
    }

    fn base_entity(&self) -> Option<&game::Entity> {
        Some(match &self.body {
            PeerBody::Player { .. } => return None,
            PeerBody::Mob(entry) => &entry.animal.base,
            PeerBody::Item(it) => &it.base,
            PeerBody::Arrow(it) => &it.base,
            PeerBody::Fireball(it) => &it.base,
            PeerBody::Thrown(it) => &it.base,
            PeerBody::FallingBlock(it) => &it.base,
            PeerBody::PrimedTnt(it) => &it.base,
            PeerBody::Boat(it) => &it.base,
            PeerBody::Minecart(it) => &it.base,
            PeerBody::Hook(it) => &it.base,
            PeerBody::Painting(it) => &it.base,
        })
    }

    fn mob(&self) -> Option<&game::Mob> {
        match &self.body {
            PeerBody::Mob(entry) => Some(entry),
            _ => None,
        }
    }

    fn is_mob(&self) -> bool {
        matches!(self.body, PeerBody::Mob(_))
    }
}

pub fn peer_hurt_time(peer: &Peer) -> i32 {
    match &peer.body {
        PeerBody::Player { player, .. } => player.borrow().hurt_time,
        PeerBody::Mob(entry) => entry.animal.hurt_time,
        _ => 0,
    }
}

pub fn peer_alive(peer: &Peer) -> bool {
    match &peer.body {
        PeerBody::Player { player, .. } => player.borrow().health > 0,
        PeerBody::Mob(entry) => entry.animal.health > 0,
        _ => true,
    }
}

pub fn peer_riding(peer: &Peer) -> game::EntityId {
    match &peer.body {
        PeerBody::Mob(entry) => entry.animal.riding,
        _ => game::NO_ID,
    }
}

pub fn peer_motion(peer: &Peer) -> Vec3 {
    match &peer.body {
        PeerBody::Player { player, .. } => player.borrow().base.motion,
        PeerBody::Mob(entry) => entry.animal.base.motion,
        PeerBody::Painting(_) => Vec3::ZERO,
        _ => peer.base_entity().map(|base| base.motion).unwrap_or(Vec3::ZERO),
    }
}

pub fn sends_motion(peer: &Peer) -> bool {
    match &peer.body {
        PeerBody::Item(_)
        | PeerBody::Boat(_)
        | PeerBody::Minecart(_)
        | PeerBody::FallingBlock(_)
        | PeerBody::PrimedTnt(_)
        | PeerBody::Hook(_)
        | PeerBody::Thrown(_) => true,
        PeerBody::Mob(entry) => entry.type_id == game::mob::SQUID,
        _ => false,
    }
}

pub fn track_range(peer: &Peer) -> f64 {
    match &peer.body {
        PeerBody::Player { .. } => PLAYER_TRACK_RANGE,
        PeerBody::Item(_)
        | PeerBody::Arrow(_)
        | PeerBody::Fireball(_)
        | PeerBody::Thrown(_)
        | PeerBody::Hook(_) => CLOSE_TRACK_RANGE,
        _ => TRACK_RANGE,
    }
}

pub fn update_period(peer: &Peer) -> u32 {
    match &peer.body {
        PeerBody::Player { .. } => PLAYER_UPDATE_PERIOD,
        PeerBody::Mob(_) => MOB_UPDATE_PERIOD,
        PeerBody::Hook(_) | PeerBody::Boat(_) | PeerBody::Minecart(_) => VEHICLE_UPDATE_PERIOD,
        PeerBody::Fireball(_) | PeerBody::Thrown(_) => FIREBALL_UPDATE_PERIOD,
        PeerBody::PrimedTnt(_) => TNT_UPDATE_PERIOD,
        PeerBody::Item(_) | PeerBody::Arrow(_) | PeerBody::FallingBlock(_) => SLOW_UPDATE_PERIOD,
        PeerBody::Painting(_) => STILL_UPDATE_PERIOD,
    }
}

#[derive(Clone)]
pub struct Tracked {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub yaw: i8,
    pub pitch: i8,
    pub period: u32,
    pub updates: u32,
    pub since_resync: u32,
    pub hurt_time: i32,
    pub alive: bool,
    pub riding: game::EntityId,
    pub motion: Vec3,
    pub watched: Snapshot,
    pub seen: bool,
}

impl Default for Tracked {
    fn default() -> Tracked {
        Tracked {
            x: 0,
            y: 0,
            z: 0,
            yaw: 0,
            pitch: 0,
            period: PLAYER_UPDATE_PERIOD,
            updates: 0,
            since_resync: 0,
            hurt_time: 0,
            alive: true,
            riding: game::NO_ID,
            motion: Vec3::ZERO,
            watched: Snapshot::default(),
            seen: true,
        }
    }
}

impl Tracked {
    pub fn place(&mut self, now: &Tracked) {
        self.x = now.x;
        self.y = now.y;
        self.z = now.z;
        self.yaw = now.yaw;
        self.pitch = now.pitch;
        self.seen = true;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Player,
    Workbench,
    Chest(world::ChestPair),
    Furnace(BlockPos),
    Dispenser(BlockPos),
    Minecart(game::EntityId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Break {
    pub pos: BlockPos,
    pub data: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepChange {
    LayDown([i32; 3]),
    WakeUp,
}

pub struct Session {
    pub state: State,
    pub name: NameBuffer,
    pub player: Option<PlayerRef>,
    pub outbox: packet::Writer,
    pub sent_chunks: HashSet<world::ChunkCoord>,
    pub tracked: HashMap<game::EntityId, Tracked>,
    pub own_hurt_time: i32,
    pub own_alive: bool,
    pub sent_health: i16,
    pub sent_bed: Option<[i32; 3]>,
    pub pending_chat: Option<ChatLine>,
    pub pending_swing: bool,
    pub broke: Option<Break>,
    pub equipment: [Option<world::Stack>; EQUIPMENT_SLOTS],
    pub riding: game::EntityId,
    pub crafting: [Option<world::Stack>; game::CRAFTING_GRID],
    pub workbench: [Option<world::Stack>; game::WORKBENCH_GRID],
    pub carried: Option<world::Stack>,
    pub mirror: [Option<world::Stack>; game::MAX_WINDOW_SLOTS],
    pub mirror_used: usize,
    pub mirror_carried: Option<world::Stack>,
    pub open: Open,
    pub window_id: i8,
    pub next_window_id: i8,
    pub progress: [i16; 3],
    pub pending_sign: Option<BlockPos>,
    pub quiet_ticks: u32,
    pub last_height: f64,
    pub dimension: world::Dimension,
    pub raining: bool,
    pub emptied_on_death: bool,
    pub kicked: bool,
}

impl Default for Session {
    fn default() -> Session {
        Session {
            state: State::Greeting,
            name: NameBuffer::default(),
            player: None,
            outbox: packet::Writer::new(),
            sent_chunks: HashSet::new(),
            tracked: HashMap::new(),
            own_hurt_time: 0,
            own_alive: true,
            sent_health: i16::MAX,
            sent_bed: None,
            pending_chat: None,
            pending_swing: false,
            broke: None,
            equipment: [None; EQUIPMENT_SLOTS],
            riding: game::NO_ID,
            crafting: [None; game::CRAFTING_GRID],
            workbench: [None; game::WORKBENCH_GRID],
            carried: None,
            mirror: [None; game::MAX_WINDOW_SLOTS],
            mirror_used: 0,
            mirror_carried: None,
            open: Open::Player,
            window_id: PLAYER_WINDOW,
            next_window_id: 1,
            progress: [-1; 3],
            pending_sign: None,
            quiet_ticks: 0,
            last_height: 0.0,
            dimension: world::Dimension::Overworld,
            raining: false,
            emptied_on_death: false,
            kicked: false,
        }
    }
}

pub fn deinit(_session: &mut Session) {
    // Rust's collections free themselves; the Zig allocator teardown has no
    // counterpart.
}

// ---------------------------------------------------------------------------
// Entity tracking
// ---------------------------------------------------------------------------

fn within_track_range(watcher: Vec3, peer: &Peer) -> bool {
    let reach = track_range(peer);
    let at = peer.position();
    (watcher.x - at.x).abs() <= reach && (watcher.z - at.z).abs() <= reach
}

pub fn collect_world_peers(level: &game::Level, out: &mut Vec<Peer>) {
    for entry in &level.entities.mobs {
        out.push(Peer {
            id: entry.animal.base.id,
            body: PeerBody::Mob(entry.clone()),
        });
    }
    for kind in game::Entities::WIRE_KINDS {
        match kind {
            game::WireKind::Item => {
                for entity in &level.entities.items {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Item(entity.clone()),
                    });
                }
            }
            game::WireKind::Arrow => {
                for entity in &level.entities.arrows {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Arrow(entity.clone()),
                    });
                }
            }
            game::WireKind::Fireball => {
                for entity in &level.entities.fireballs {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Fireball(entity.clone()),
                    });
                }
            }
            game::WireKind::Thrown => {
                for entity in &level.entities.thrown {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Thrown(entity.clone()),
                    });
                }
            }
            game::WireKind::FallingBlock => {
                for entity in &level.entities.falling_blocks {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::FallingBlock(entity.clone()),
                    });
                }
            }
            game::WireKind::PrimedTnt => {
                for entity in &level.entities.primed {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::PrimedTnt(entity.clone()),
                    });
                }
            }
            game::WireKind::Boat => {
                for entity in &level.entities.boats {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Boat(entity.clone()),
                    });
                }
            }
            game::WireKind::Minecart => {
                for entity in &level.entities.minecarts {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Minecart(entity.clone()),
                    });
                }
            }
            game::WireKind::Hook => {
                for entity in &level.entities.hooks {
                    out.push(Peer {
                        id: entity.base.id,
                        body: PeerBody::Hook(entity.clone()),
                    });
                }
            }
        }
    }
    for hung in &level.entities.paintings {
        out.push(Peer {
            id: hung.base.id,
            body: PeerBody::Painting(hung.clone()),
        });
    }
}

impl Session {
pub fn track_peers(&mut self, peers: &[Peer]) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let Some(mine) = self.player.clone() else {
        return Ok(());
    };

    self.report_own_status(&mine.borrow())?;

    for entry in self.tracked.values_mut() {
        entry.seen = false;
    }

    for peer in peers {
        if peer.id == mine.borrow().base.id {
            continue;
        }
        if peer.is_mob() && game::mob::get(peer.mob().unwrap().type_id).wire_id.is_none() {
            continue;
        }
        if !within_track_range(mine.borrow().base.position, peer) {
            continue;
        }
        self.track_one(peer)?;
    }

    let stale: Vec<game::EntityId> = self
        .tracked
        .iter()
        .filter(|(_, entry)| !entry.seen)
        .map(|(id, _)| *id)
        .collect();

    for id in stale {
        self.tracked.remove(&id);
        self.send(Packet::DestroyEntity {
            entity_id: id as i32,
        })?;
    }
    Ok(())
}

fn track_one(&mut self, peer: &Peer) -> SessionResult {
    let at = peer.position();
    let now = Tracked {
        x: encode_position(at.x),
        y: encode_position(at.y),
        z: encode_position(at.z),
        yaw: encode_rotation(peer.yaw()),
        pitch: encode_rotation(peer.pitch()),
        ..Tracked::default()
    };

    if !self.tracked.contains_key(&peer.id) {
        let entry = Tracked {
            period: update_period(peer),
            hurt_time: peer_hurt_time(peer),
            alive: peer_alive(peer),
            motion: peer_motion(peer),
            ..now.clone()
        };
        self.tracked.insert(peer.id, entry);
        return self.spawn_peer(peer, now);
    }

    let mut entry = self.tracked.get(&peer.id).unwrap().clone();
    entry.seen = true;
    if peer.is_mob() {
        report_watched(&mut self.outbox, peer, &mut entry)?;
    }
    report_status(&mut self.outbox, peer, &mut entry)?;
    report_riding(&mut self.outbox, peer, &mut entry)?;

    entry.since_resync += 1;
    entry.updates += 1;
    if entry.updates % entry.period != 0 {
        self.tracked.insert(peer.id, entry);
        return Ok(());
    }

    report_velocity(&mut self.outbox, peer, &mut entry)?;

    let was = entry.clone();
    let dx = now.x - was.x;
    let dy = now.y - was.y;
    let dz = now.z - was.z;

    // EntityTrackerEntry weighs the encoded position, not the step just taken. The effect
    // is a fresh delta on nearly every update, which is what keeps a peer gliding rather
    // than hopping a quarter block at a time, so the oddity is load-bearing.
    let moved = now.x.abs() >= MOVE_STEP_THRESHOLD
        || now.y.abs() >= MOVE_STEP_THRESHOLD
        || now.z.abs() >= MOVE_STEP_THRESHOLD;
    let turned = ((now.yaw as i32) - was.yaw as i32).abs() >= MOVE_STEP_THRESHOLD
        || ((now.pitch as i32) - was.pitch as i32).abs() >= MOVE_STEP_THRESHOLD;

    let fits = dx.abs() < RELATIVE_MOVE_LIMIT
        && dy.abs() < RELATIVE_MOVE_LIMIT
        && dz.abs() < RELATIVE_MOVE_LIMIT
        && was.since_resync <= RESYNC_PERIOD;
    if !fits {
        entry.since_resync = 0;
        entry.place(&now);
        self.tracked.insert(peer.id, entry);
        return self.send(Packet::EntityTeleport {
            entity_id: peer.id as i32,
            x: now.x,
            y: now.y,
            z: now.z,
            yaw: now.yaw,
            pitch: now.pitch,
        });
    }

    if moved && turned {
        entry.place(&now);
        self.tracked.insert(peer.id, entry);
        return self.send(Packet::RelEntityMoveLook {
            entity_id: peer.id as i32,
            dx: dx as i8,
            dy: dy as i8,
            dz: dz as i8,
            yaw: now.yaw,
            pitch: now.pitch,
        });
    }
    if moved {
        entry.x = now.x;
        entry.y = now.y;
        entry.z = now.z;
        self.tracked.insert(peer.id, entry);
        return self.send(Packet::RelEntityMove {
            entity_id: peer.id as i32,
            dx: dx as i8,
            dy: dy as i8,
            dz: dz as i8,
        });
    }
    if turned {
        entry.yaw = now.yaw;
        entry.pitch = now.pitch;
        self.tracked.insert(peer.id, entry);
        return self.send(Packet::EntityLook {
            entity_id: peer.id as i32,
            yaw: now.yaw,
            pitch: now.pitch,
        });
    }
    self.tracked.insert(peer.id, entry);
    Ok(())
}

}

fn encode_motion(value: f64) -> i8 {
    (value * packet::ITEM_MOTION_SCALE) as i32 as i8
}

fn encode_fireball_speed(value: f64) -> i16 {
    (value * packet::FIREBALL_SPEED_SCALE) as i32 as i16
}

fn falling_vehicle_kind(block: world::Block) -> Option<packet::Vehicle> {
    if block == world::Block::SAND {
        Some(packet::Vehicle::FALLING_SAND)
    } else if block == world::Block::GRAVEL {
        Some(packet::Vehicle::FALLING_GRAVEL)
    } else {
        None
    }
}

impl Session {
fn spawn_peer(&mut self, peer: &Peer, now: Tracked) -> SessionResult {
    match &peer.body {
        PeerBody::Player { name, player } => {
            self.send(Packet::NamedEntitySpawn {
                entity_id: peer.id as i32,
                name: String::from_utf8_lossy(name.text()).into_owned(),
                x: now.x,
                y: now.y,
                z: now.z,
                rotation: now.yaw,
                pitch: now.pitch,
                current_item: held_numeric_id(&player.borrow()),
            })?;
            for slot in 0..EQUIPMENT_SLOTS {
                let worn = equipment_at(&player.borrow(), slot);
                self.send_equipment(peer.id, slot, worn)?;
            }
        }
        PeerBody::Mob(body) => {
            let mut watched = packet::Watched::default();
            game::mob::watch(body.type_id, &body.animal, &mut watched);

            self.send(Packet::MobSpawn {
                entity_id: peer.id as i32,
                kind: game::mob::get(body.type_id).wire_id.unwrap(),
                x: now.x,
                y: now.y,
                z: now.z,
                yaw: now.yaw,
                pitch: now.pitch,
                metadata: watched.view(),
            })?;

            if let Some(entry) = self.tracked.get_mut(&peer.id) {
                watched_bytes(peer.id, body, &mut entry.watched);
            }
        }
        PeerBody::Item(dropped) => {
            self.send(Packet::PickupSpawn {
                entity_id: peer.id as i32,
                item_id: dropped.stack.id.numeric(),
                count: dropped.stack.count as i8,
                damage: dropped.stack.meta as i16,
                x: now.x,
                y: now.y,
                z: now.z,
                rotation: encode_motion(dropped.base.motion.x),
                pitch: encode_motion(dropped.base.motion.y),
                roll: encode_motion(dropped.base.motion.z),
            })?;
        }
        PeerBody::Arrow(shot) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: packet::Vehicle::ARROW,
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: if shot.owner != game::NO_ID {
                    shot.owner as i32
                } else {
                    peer.id as i32
                },
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::Fireball(shot) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: packet::Vehicle::FIREBALL,
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: shot.shooter as i32,
                speed_x: encode_fireball_speed(shot.acceleration.x),
                speed_y: encode_fireball_speed(shot.acceleration.y),
                speed_z: encode_fireball_speed(shot.acceleration.z),
            })?;
        }
        PeerBody::Thrown(projectile) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: match projectile.kind {
                    game::ThrownKind::Egg => packet::Vehicle::EGG,
                    game::ThrownKind::Snowball => packet::Vehicle::SNOWBALL,
                },
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: 0,
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::FallingBlock(falling) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: falling_vehicle_kind(falling.block_id).unwrap_or(packet::Vehicle::FALLING_SAND),
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: 0,
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::PrimedTnt(_) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: packet::Vehicle::PRIMED_TNT,
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: 0,
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::Boat(_) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: packet::Vehicle::BOAT,
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: 0,
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::Minecart(cart) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: match cart.kind {
                    world::MinecartKind::Empty => packet::Vehicle::MINECART,
                    world::MinecartKind::Chest => packet::Vehicle::MINECART_CHEST,
                    world::MinecartKind::Furnace => packet::Vehicle::MINECART_FURNACE,
                },
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: 0,
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::Hook(_) => {
            self.send(Packet::VehicleSpawn {
                entity_id: peer.id as i32,
                kind: packet::Vehicle::FISH_HOOK,
                x: now.x,
                y: now.y,
                z: now.z,
                thrower_id: 0,
                speed_x: 0,
                speed_y: 0,
                speed_z: 0,
            })?;
        }
        PeerBody::Painting(hung) => {
            self.send(Packet::EntityPainting {
                entity_id: peer.id as i32,
                title: hung.art.info().title.to_string(),
                x: hung.tile[0],
                y: hung.tile[1],
                z: hung.tile[2],
                direction: hung.direction,
            })?;
        }
    }
    Ok(())
}

}

fn held_numeric_id(player: &game::Player) -> i16 {
    let Some(held) = player.inventory.selected_stack() else {
        return 0;
    };
    held.id.numeric()
}

impl Session {
fn report_own_status(&mut self, mine: &game::Player) -> SessionResult {
    if mine.hurt_time > self.own_hurt_time {
        self.send(Packet::EntityStatus {
            entity_id: mine.base.id as i32,
            status: packet::EntityStatus::HURT,
        })?;
    }
    self.own_hurt_time = mine.hurt_time;

    let alive_now = mine.health > 0;
    if self.own_alive && !alive_now {
        self.send(Packet::EntityStatus {
            entity_id: mine.base.id as i32,
            status: packet::EntityStatus::DEATH,
        })?;
    }
    self.own_alive = alive_now;
    Ok(())
}

}

fn report_status(outbox: &mut packet::Writer, peer: &Peer, entry: &mut Tracked) -> SessionResult {
    let hurt_now = peer_hurt_time(peer);
    if hurt_now > entry.hurt_time {
        write_packet(outbox, &Packet::EntityStatus {
            entity_id: peer.id as i32,
            status: packet::EntityStatus::HURT,
        })?;
    }
    entry.hurt_time = hurt_now;

    let alive_now = peer_alive(peer);
    if entry.alive && !alive_now {
        write_packet(outbox, &Packet::EntityStatus {
            entity_id: peer.id as i32,
            status: packet::EntityStatus::DEATH,
        })?;
    }
    entry.alive = alive_now;
    Ok(())
}

fn report_velocity(outbox: &mut packet::Writer, peer: &Peer, entry: &mut Tracked) -> SessionResult {
    if !sends_motion(peer) {
        return Ok(());
    }

    let motion = peer_motion(peer);
    let dx = motion.x - entry.motion.x;
    let dy = motion.y - entry.motion.y;
    let dz = motion.z - entry.motion.z;
    let change = dx * dx + dy * dy + dz * dz;

    let stopped = motion.x == 0.0 && motion.y == 0.0 && motion.z == 0.0;
    if change <= VELOCITY_EPSILON * VELOCITY_EPSILON && !(change > 0.0 && stopped) {
        return Ok(());
    }

    entry.motion = motion;
    write_packet(outbox, &Packet::EntityVelocity {
        entity_id: peer.id as i32,
        motion_x: encode_velocity(motion.x),
        motion_y: encode_velocity(motion.y),
        motion_z: encode_velocity(motion.z),
    })
}

fn report_riding(outbox: &mut packet::Writer, peer: &Peer, entry: &mut Tracked) -> SessionResult {
    let mount = peer_riding(peer);
    if mount == entry.riding {
        return Ok(());
    }

    entry.riding = mount;
    write_packet(outbox, &Packet::AttachEntity {
        entity_id: peer.id as i32,
        vehicle_id: if mount == game::NO_ID { -1 } else { mount as i32 },
    })
}

fn report_watched(outbox: &mut packet::Writer, peer: &Peer, entry: &mut Tracked) -> SessionResult {
    let Some(body) = peer.mob() else { return Ok(()) };
    let mut fresh = Snapshot::default();
    if !watched_bytes(peer.id, body, &mut fresh) {
        return Ok(());
    }
    if entry.watched.text() == fresh.text() {
        return Ok(());
    }

    entry.watched = fresh;
    outbox.write_all(fresh.text());
    Ok(())
}

fn watched_bytes(id: game::EntityId, entry: &game::Mob, out: &mut Snapshot) -> bool {
    let mut watched = packet::Watched::default();
    game::mob::watch(entry.type_id, &entry.animal, &mut watched);

    let mut writer = packet::Writer::new();
    let message = Packet::EntityMetadata {
        entity_id: id as i32,
        metadata: watched.view(),
    };
    if packet::write(&mut writer, &message).is_err() {
        return false;
    }

    let bytes = writer.as_bytes();
    if bytes.len() > MAX_WATCHED_BYTES {
        return false;
    }
    out.bytes[..bytes.len()].copy_from_slice(bytes);
    out.len = bytes.len();
    true
}

fn encode_velocity(value: f64) -> i16 {
    (value * packet::VELOCITY_SCALE) as i32 as i16
}

fn encode_position(value: f64) -> i32 {
    math::util::floor_double(value * 32.0)
}

fn encode_rotation(degrees: f32) -> i8 {
    (degrees * 256.0 / 360.0).floor() as i32 as i8
}

// ---------------------------------------------------------------------------
// Ticking
// ---------------------------------------------------------------------------

impl Session {
pub fn tick_player(&mut self, level: &mut game::Level) -> SessionResult<bool> {
    if self.state != State::Playing {
        return Ok(false);
    }
    let Some(player) = self.player.clone() else {
        return Ok(false);
    };

    let dy = player.borrow().base.position.y - self.last_height;
    self.last_height = player.borrow().base.position.y;
    player.borrow_mut().tick_environment(&level.world_map, dy);
    self.tick_sleep(level)?;
    self.tick_carried_maps(level)?;

    if player.borrow().health > 0 {
        self.emptied_on_death = false;
        return Ok(player.borrow_mut().tick_portal() == game::PortalStep::Travel);
    }
    if self.emptied_on_death {
        return Ok(false);
    }
    self.emptied_on_death = true;
    self.spill_on_death(level)?;
    Ok(false)
}

}

fn holds_map(player: &game::Player, stack: world::Stack) -> bool {
    for carried in &player.inventory.slots {
        let Some(held) = carried else { continue };
        if held.id == stack.id && held.meta == stack.meta {
            return true;
        }
    }
    false
}

impl Session {
fn tick_carried_maps(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let carried: Vec<(usize, world::Stack)> = {
        let borrowed = player.borrow();
        borrowed
            .inventory
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, carried)| {
                let stack = (*carried)?;
                if stack.id != world::Id::Item(world::Item::map) {
                    return None;
                }
                Some((slot, stack))
            })
            .collect()
    };

    for (slot, stack) in carried {
        let id = stack.meta as i16;
        let states: Vec<world::map::ViewerState> = level
            .occupants
            .iter()
            .map(|occupant| {
                let held = occupant.player.borrow();
                world::map::ViewerState {
                    id: held.base.id,
                    x: held.base.position.x,
                    z: held.base.position.z,
                    dimension: world::to_map_dimension(self.dimension),
                    alive: !held.is_dead(),
                    holding: holds_map(&held, stack),
                }
            })
            .collect();

        let yaw = player.borrow().yaw;
        let selected = player.borrow().inventory.selected as usize;
        let player_id = player.borrow().base.id;

        let data = level.world_map.map_data(id);
        data.update_markers(yaw, &states);
        if slot == selected {
            // PORT-STUB: `rosebed-map`'s `MapData::update_colors` is the real
            // port, but it takes rosebed-map's own `World` shim (rosebed-world
            // depends on rosebed-map, so the real world cannot be passed the
            // other way), and `data` is borrowed from that world. The payload
            // is marked dirty so markers still go out.
            data.mark_dirty();
        }

        let mut payload = Vec::new();
        if !data.build_payload(player_id, &mut payload) {
            continue;
        }
        self.send(Packet::MapData {
            kind: MAP_ITEM_ID,
            map_id: id,
            data: payload,
        })?;
    }
    Ok(())
}

}

impl Session {
fn tick_sleep(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    player.borrow_mut().tick_sleep();
    if !player
        .borrow_mut()
        .tick_sleep_wake(&mut level.world_map)
        .unwrap_or(false)
    {
        return Ok(());
    }

    self.last_height = player.borrow().base.position.y;
    self.send_position()
}

pub fn travel(
    &mut self,
    from: &mut game::Level,
    to: &mut game::Level,
    target: world::Dimension,
    x: f64,
    y: f64,
    z: f64,
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let stale: Vec<game::EntityId> = self.tracked.keys().copied().collect();
    for id in stale {
        self.send(Packet::DestroyEntity {
            entity_id: id as i32,
        })?;
    }
    self.tracked.clear();
    self.sent_chunks.clear();

    from.leave(&player);

    let centre_x = world::floor_div(math::util::floor_double(x), world::Chunk::WIDTH);
    let centre_z = world::floor_div(math::util::floor_double(z), world::Chunk::WIDTH);
    for dx in -1..=1 {
        for dz in -1..=1 {
            to.world_map
                .ensure_decorated(&mut to.generator, centre_x + dx, centre_z + dz);
        }
    }
    let landed = {
        // Zig passes `&world_map` and `&mut world_map.rand` together; Rust
        // cannot alias them, so the RNG moves out and back.
        let mut rand = to.world_map.rand.clone();
        let landed = world::portal::place_into(&mut to.world_map, &mut rand, Vec3::new(x, y, z));
        to.world_map.rand = rand;
        landed
    };

    let keep_id = player.borrow().base.id;
    {
        let mut borrowed = player.borrow_mut();
        borrowed.base.position = landed;
        borrowed.base.prev_position = landed;
        borrowed.base.motion = Vec3::ZERO;
        borrowed.fall_distance = 0.0;
    }
    to.enter(player.clone());
    player.borrow_mut().base.id = keep_id;

    self.dimension = target;
    self.last_height = player.borrow().base.position.y;
    self.open = Open::Player;
    self.window_id = PLAYER_WINDOW;
    self.progress = [-1; 3];

    self.send(Packet::Respawn {
        dimension: target.as_i8(),
    })?;
    self.send_position()?;
    self.send(Packet::UpdateTime {
        time: to.world_map.time,
    })?;
    self.send_window_contents(to)
}

fn spill_on_death(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let (x, y, z) = {
        let borrowed = player.borrow();
        (
            math::util::floor_double(borrowed.base.position.x),
            math::util::floor_double(borrowed.base.position.y),
            math::util::floor_double(borrowed.base.position.z),
        )
    };
    let at = BlockPos::new(x, y, z);

    let mut spilled: Vec<world::Stack> = Vec::new();
    {
        let mut borrowed = player.borrow_mut();
        for slot in &mut borrowed.inventory.slots {
            if let Some(stack) = slot.take() {
                spilled.push(stack);
            }
        }
        for slot in &mut borrowed.inventory.armor {
            if let Some(stack) = slot.take() {
                spilled.push(stack);
            }
        }
    }
    for slot in &mut self.crafting {
        if let Some(stack) = slot.take() {
            spilled.push(stack);
        }
    }
    for slot in &mut self.workbench {
        if let Some(stack) = slot.take() {
            spilled.push(stack);
        }
    }
    if let Some(stack) = self.carried.take() {
        spilled.push(stack);
    }

    for stack in spilled {
        level.drop_stack_at(at, stack);
    }
    Ok(())
}

pub fn ping_if_quiet(&mut self) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    self.quiet_ticks += 1;
    if self.quiet_ticks <= KEEP_ALIVE_PERIOD {
        return Ok(());
    }
    self.quiet_ticks = 0;
    self.send(Packet::KeepAlive)
}

pub fn report_health(&mut self) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let health: i16 = player.borrow().health.clamp(0, i16::MAX as i32) as i16;
    if health == self.sent_health {
        return Ok(());
    }

    let lost = self.sent_health as i32 - health as i32;
    let was_alive = self.sent_health > 0 && self.sent_health != i16::MAX;

    self.sent_health = health;
    self.send(Packet::UpdateHealth { health })?;

    if lost > 0 && was_alive {
        self.award(
            game::stats::Key::General(game::stats::General::DamageTaken),
            lost,
        )?;
    }
    if health <= 0 && was_alive {
        self.award(game::stats::Key::General(game::stats::General::Deaths), 1)?;
    }
    Ok(())
}

}

// ---------------------------------------------------------------------------
// Outbox and lifecycle
// ---------------------------------------------------------------------------

impl Session {
pub fn send(&mut self, message: Packet) -> SessionResult {
    packet::write(&mut self.outbox, &message)
}

pub fn take_outbox(&mut self) -> Vec<u8> {
    let writer = std::mem::replace(&mut self.outbox, packet::Writer::new());
    writer.into_bytes()
}

pub fn kick(&mut self, reason: &str) -> SessionResult {
    self.send(Packet::KickDisconnect {
        reason: reason.to_string(),
    })?;
    self.state = State::Closed;
    self.kicked = true;
    Ok(())
}

pub fn handle(&mut self, level: &mut game::Level, message: Packet) -> SessionResult {
    match self.state {
        State::Closed => Ok(()),
        State::Greeting => match message {
            Packet::Handshake { .. } => {
                self.state = State::AwaitingLogin;
                self.send(Packet::Handshake {
                    username: OFFLINE_SERVER_ID.to_string(),
                })
            }
            _ => self.kick("Protocol error"),
        },
        State::AwaitingLogin => match message {
            Packet::Login {
                protocol_version,
                username,
                ..
            } => self.accept_login(level, protocol_version, &username),
            _ => self.kick("Protocol error"),
        },
        State::Playing => self.handle_playing(level, message),
    }
}

fn accept_login(&mut self, level: &mut game::Level, protocol: i32, username: &str) -> SessionResult {
    if protocol != packet::PROTOCOL_VERSION {
        let reason = if protocol > packet::PROTOCOL_VERSION {
            "Outdated server!"
        } else {
            "Outdated client!"
        };
        return self.kick(reason);
    }

    self.name.set(username.as_bytes());

    let player = Rc::new(std::cell::RefCell::new(game::Player::spawn(spawn_placement(
        level,
    ))));
    player.borrow_mut().name.set(self.name.text());
    level.enter(player.clone());
    self.last_height = player.borrow().base.position.y;
    self.player = Some(player.clone());
    self.state = State::Playing;

    self.send(Packet::Login {
        protocol_version: player.borrow().base.id as i32,
        username: String::new(),
        map_seed: level.generator.world_seed(),
        dimension: self.dimension.as_i8(),
    })?;
    self.send(Packet::SpawnPosition {
        x: level.spawn[0],
        y: level.spawn[1],
        z: level.spawn[2],
    })?;
    self.send_position()?;
    self.send(Packet::UpdateTime {
        time: level.world_map.time,
    })?;
    self.send_window_contents(level)
}

}

fn spawn_placement(level: &game::Level) -> Vec3 {
    Vec3::new(
        level.spawn[0] as f64 + 0.5,
        level.spawn[1] as f64,
        level.spawn[2] as f64 + 0.5,
    )
}

impl Session {
fn respawn_player(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    if player.borrow().health > 0 {
        return Ok(());
    }

    let placement = self.respawn_placement(level)?;
    player.borrow_mut().respawn(placement);
    self.last_height = player.borrow().base.position.y;
    self.sent_health = i16::MAX;
    self.send_position()?;
    self.send(Packet::Respawn {
        dimension: self.dimension.as_i8(),
    })?;
    self.report_health()
}

pub fn send_position(&mut self) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let borrowed = player.borrow();
    self.send(Packet::PlayerLookMove {
        x: borrowed.base.position.x,
        y: borrowed.base.position.y + game::EYE_HEIGHT,
        stance: borrowed.base.position.y,
        z: borrowed.base.position.z,
        yaw: borrowed.yaw,
        pitch: borrowed.pitch,
        on_ground: false,
    })
}

fn handle_playing(&mut self, level: &mut game::Level, message: Packet) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    self.quiet_ticks = 0;
    match message {
        Packet::KeepAlive => {}
        Packet::Flying { on_ground } => {
            player.borrow_mut().base.on_ground = on_ground;
        }
        Packet::PlayerPosition {
            x,
            y,
            z,
            on_ground,
            ..
        } => {
            move_to(&mut player.borrow_mut(), x, y, z);
            player.borrow_mut().base.on_ground = on_ground;
        }
        Packet::PlayerLook {
            yaw,
            pitch,
            on_ground,
        } => {
            let mut borrowed = player.borrow_mut();
            borrowed.yaw = yaw;
            borrowed.pitch = pitch;
            borrowed.base.on_ground = on_ground;
        }
        Packet::PlayerLookMove {
            x,
            y,
            z,
            yaw,
            pitch,
            on_ground,
            ..
        } => {
            {
                let mut borrowed = player.borrow_mut();
                move_to(&mut borrowed, x, y, z);
                borrowed.yaw = yaw;
                borrowed.pitch = pitch;
                borrowed.base.on_ground = on_ground;
            }
        }
        Packet::BlockItemSwitch { slot } => {
            if slot >= 0 && slot < rosebed_inventory::inventory::hotbar_size as i16 {
                player.borrow_mut().inventory.selected = slot as u8;
            }
        }
        Packet::Animation { animate, .. } => {
            if animate == packet::Animation::SWING {
                self.pending_swing = true;
            }
        }
        Packet::UseEntity {
            target_id, action, ..
        } => self.use_entity(level, target_id as u32, action)?,
        Packet::EntityAction { state, .. } => {
            let mut borrowed = player.borrow_mut();
            match state {
                packet::EntityAction::START_SNEAKING => borrowed.base.sneaking = true,
                packet::EntityAction::STOP_SNEAKING => borrowed.base.sneaking = false,
                _ => {}
            }
        }
        Packet::BlockDig {
            status,
            x,
            y,
            z,
            face,
        } => self.dig_block(level, status, x, y, z, face)?,
        Packet::Place { x, y, z, face, .. } => self.place_block(level, x, y, z, face)?,
        Packet::Chat { message } => self.handle_chat(level, &message)?,
        Packet::Respawn { .. } => self.respawn_player(level)?,
        Packet::WindowClick {
            window_id,
            slot,
            right_click,
            action,
            shift,
            held,
        } => self.window_click(level, window_id, slot, right_click, action, shift, held)?,
        Packet::UpdateSign { x, y, z, lines } => self.update_sign(level, x, y, z, &lines)?,
        Packet::CloseWindow { .. } => self.close_window(level)?,
        Packet::KickDisconnect { .. } => self.state = State::Closed,
        _ => {}
    }
    Ok(())
}

}

fn move_to(player: &mut game::Player, x: f64, y: f64, z: f64) {
    player.base.position = Vec3::new(x, y, z);
    player.base.prev_position = player.base.position;
}

// ---------------------------------------------------------------------------
// Interacting with entities
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Sight {
    at: Vec3,
    eye_height: f64,
}

fn entity_sight_of(level: &mut game::Level, id: game::EntityId) -> Option<Sight> {
    if let Some(entry) = level.entities.mob_by_id(id) {
        return Some(Sight {
            at: entry.animal.base.position,
            eye_height: entry.animal.eye_height(),
        });
    }
    if let Some(boat) = level.entities.boat_by_id(id) {
        return Some(Sight {
            at: boat.base.position,
            eye_height: 0.0,
        });
    }
    if let Some(cart) = level.entities.minecart_by_id(id) {
        return Some(Sight {
            at: cart.base.position,
            eye_height: 0.0,
        });
    }
    None
}

fn within_use_range(player: &game::Player, world_map: &world::World, seen: Sight) -> bool {
    if player.base.position.distance_squared_to(seen.at) > REACH_SQUARED {
        return false;
    }

    let eye = player.eye_position();
    let to_target = Vec3::new(
        seen.at.x - eye.x,
        seen.at.y + seen.eye_height - eye.y,
        seen.at.z - eye.z,
    );
    let reach = to_target.length_squared().sqrt();
    if reach == 0.0 {
        return true;
    }

    let along = Vec3::new(to_target.x / reach, to_target.y / reach, to_target.z / reach);
    game::raycast::cast_collision(world_map, eye, along, reach).is_none()
}

fn target_of(level: &mut game::Level, id: game::EntityId) -> Option<game::Target> {
    if level.entities.mob_by_id(id).is_some() {
        return Some(game::Target::Mob(id));
    }
    if level.entities.boat_by_id(id).is_some() {
        return Some(game::Target::Boat(id));
    }
    if level.entities.minecart_by_id(id).is_some() {
        return Some(game::Target::Minecart(id));
    }
    for hung in &level.entities.paintings {
        if hung.base.id == id {
            return Some(game::Target::Painting(id));
        }
    }
    None
}

fn held_damage(player: &game::Player) -> i32 {
    let Some(stack) = player.inventory.selected_stack() else {
        return 1;
    };
    match stack.id {
        world::Id::Item(held) => held.damage_vs_entity(),
        world::Id::Block(_) => 1,
    }
}

impl Session {
fn interact_minecart(&mut self, level: &mut game::Level, cart_id: game::EntityId) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let Some(kind) = level.entities.minecart_by_id(cart_id).map(|cart| cart.kind) else {
        return Ok(());
    };
    match kind {
        world::MinecartKind::Empty => {
            let player_id = player.borrow().base.id;
            if !level.entities.board_minecart(cart_id, player_id) {
                return Ok(());
            }
            player.borrow_mut().riding = cart_id;
        }
        world::MinecartKind::Chest => {
            self.open_container(
                level,
                Open::Minecart(cart_id),
                packet::Window::CHEST,
                game::Minecart::INVENTORY_NAME,
            )?;
        }
        world::MinecartKind::Furnace => {
            let holds_coal = {
                let borrowed = player.borrow();
                borrowed
                    .inventory
                    .selected_stack()
                    .is_some_and(|stack| stack.id == world::Id::Item(world::Item::coal))
            };
            if holds_coal {
                self.consume_held();
                if let Some(cart) = level.entities.minecart_by_id(cart_id) {
                    cart.fuel += game::Minecart::COAL_FUEL;
                }
            }
            if let Some(cart) = level.entities.minecart_by_id(cart_id) {
                let at = player.borrow().base.position;
                cart.push = Vec3::new(cart.base.position.x - at.x, 0.0, cart.base.position.z - at.z);
            }
        }
    }
    Ok(())
}

fn damage_held(&mut self, amount: u16) {
    let Some(player) = self.player.clone() else {
        return;
    };
    let mut borrowed = player.borrow_mut();
    let selected = borrowed.inventory.selected as usize;
    let slot = &mut borrowed.inventory.slots[selected];
    let Some(mut stack) = *slot else {
        return;
    };
    stack.damage(amount);
    *slot = if stack.count == 0 { None } else { Some(stack) };
}

fn interact_entity(&mut self, level: &mut game::Level, id: game::EntityId) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    if let Some(boat) = level.entities.boat_by_id(id) {
        player.borrow_mut().riding = boat.base.id;
        return Ok(());
    }
    if level.entities.minecart_by_id(id).is_some() {
        return self.interact_minecart(level, id);
    }

    let Some(mob_type) = level.entities.mob_by_id(id).map(|entry| entry.type_id) else {
        return Ok(());
    };
    let held: Option<world::Item> = player.borrow().inventory.selected_stack().and_then(|stack| match stack.id {
        world::Id::Item(item) => Some(item),
        world::Id::Block(_) => None,
    });

    if mob_type == game::mob::PIG {
        let saddled = level.entities.mob_by_id(id).unwrap().animal.pig.saddled;
        if saddled {
            player.borrow_mut().riding = id;
            return Ok(());
        }
        let Some(held) = held else { return Ok(()) };
        if held != world::Item::saddle {
            return Ok(());
        }
        level.entities.mob_by_id_mut(id).unwrap().animal.pig.saddled = true;
        self.consume_held();
        return Ok(());
    }

    if mob_type == game::mob::SHEEP {
        if held != Some(world::Item::shears) {
            return Ok(());
        }
        let drops = level
            .entities
            .mob_by_id_mut(id)
            .unwrap()
            .animal
            .sheep
            .shear(&mut level.world_map.rand);
        let Some(drops) = drops else { return Ok(()) };
        let sheep = level.entities.mob_by_id(id).unwrap().animal.sheep.clone();
        level
            .entities
            .drop_sheared_wool(&sheep, &drops, &mut level.world_map.rand);
        self.damage_held(1);
        return Ok(());
    }

    if mob_type == game::mob::WOLF {
        let mut wolf = level.entities.mob_by_id(id).unwrap().animal.wolf.clone();
        let view = game::Entities::view_of(&player.borrow());
        let used = wolf.interact_with(&view, held, &mut level.world_map.rand);
        level.entities.mob_by_id_mut(id).unwrap().animal.wolf = wolf;
        let Some(used) = used else { return Ok(()) };
        match used {
            game::WolfUse::Tamed | game::WolfUse::Refused => {
                self.consume_held();
                let animal = level.entities.mob_by_id(id).unwrap().animal.clone();
                level.entities.spawn_treat_reaction(
                    &animal,
                    used == game::WolfUse::Tamed,
                    &mut level.world_map.rand,
                );
            }
            game::WolfUse::Fed => self.consume_held(),
            game::WolfUse::Sat | game::WolfUse::Stood => {}
        }
        return Ok(());
    }

    if mob_type == game::mob::COW {
        let Some(held) = held else { return Ok(()) };
        let Some(milked) = game::Cow::interact(held) else {
            return Ok(());
        };
        let mut borrowed = player.borrow_mut();
        let selected = borrowed.inventory.selected as usize;
        borrowed.inventory.slots[selected] = Some(world::Stack {
            id: world::Id::Item(milked),
            count: 1,
            meta: 0,
        });
    }
    Ok(())
}

fn use_entity(
    &mut self,
    level: &mut game::Level,
    id: game::EntityId,
    click: packet::Use,
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    if click == packet::Use::INTERACT {
        let Some(seen) = entity_sight_of(level, id) else {
            return Ok(());
        };
        if !within_use_range(&player.borrow(), &level.world_map, seen) {
            return Ok(());
        }
        return self.interact_entity(level, id);
    }
    if click != packet::Use::ATTACK {
        return Ok(());
    }

    if let Some(struck) = game::Entities::player_by_id(&level.roster, id) {
        if Rc::ptr_eq(&struck, &player) {
            return Ok(());
        }
        let seen = Sight {
            at: struck.borrow().base.position,
            eye_height: game::EYE_HEIGHT,
        };
        if !within_use_range(&player.borrow(), &level.world_map, seen) {
            return Ok(());
        }
        let mut damage = held_damage(&player.borrow());
        if damage <= 0 {
            return Ok(());
        }
        if player.borrow().base.motion.y < 0.0 {
            damage += 1;
        }
        if level.world_map.pvp {
            let attacker = game::Attacker {
                position: Vec3::ZERO,
                player: player.borrow().base.id,
                mob: game::NO_ID,
                mob_type: None,
            };
            game::Wolf::defend_owner(&mut level.entities, &struck, attacker, true);
            let source = player.borrow().base.position;
            struck.borrow_mut().hurt_from(&level.world_map, damage, source);
        }
        return self.award(
            game::stats::Key::General(game::stats::General::DamageDealt),
            damage,
        );
    }

    let Some(target) = target_of(level, id) else {
        return Ok(());
    };

    let seen: Option<Sight> = match target {
        game::Target::Player(_) => return Ok(()),
        game::Target::Mob(_) => level.entities.mob_by_id(id).map(|entry| Sight {
            at: entry.animal.base.position,
            eye_height: entry.animal.eye_height(),
        }),
        game::Target::Boat(_) => level.entities.boat_by_id(id).map(|boat| Sight {
            at: boat.base.position,
            eye_height: 0.0,
        }),
        game::Target::Minecart(_) => level.entities.minecart_by_id(id).map(|cart| Sight {
            at: cart.base.position,
            eye_height: 0.0,
        }),
        game::Target::Painting(_) => level
            .entities
            .paintings
            .iter()
            .find(|hung| hung.base.id == id)
            .map(|hung| Sight {
                at: hung.base.position,
                eye_height: 0.0,
            }),
    };
    let Some(seen) = seen else { return Ok(()) };
    if !within_use_range(&player.borrow(), &level.world_map, seen) {
        return Ok(());
    }

    let mut damage = held_damage(&player.borrow());
    if damage <= 0 {
        return Ok(());
    }
    if player.borrow().base.motion.y < 0.0 {
        damage += 1;
    }

    let source = game::Attacker {
        position: player.borrow().base.position,
        player: player.borrow().base.id,
        mob: game::NO_ID,
        mob_type: None,
    };
    let mut rand = level.world_map.rand.clone();
    let landed = level
        .entities
        .hurt_target(&level.world_map, target, damage, Some(source), &mut rand);
    level.world_map.rand = rand;
    if landed {
        self.award(
            game::stats::Key::General(game::stats::General::DamageDealt),
            damage,
        )?;
    }
    Ok(())
}

}

// ---------------------------------------------------------------------------
// Chat and commands
// ---------------------------------------------------------------------------

struct FixedBuf<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl fmt::Write for FixedBuf<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if self.len + text.len() > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.len..self.len + text.len()].copy_from_slice(text.as_bytes());
        self.len += text.len();
        Ok(())
    }
}

impl Session {
fn handle_chat(&mut self, level: &mut game::Level, message: &str) -> SessionResult {
    if message.len() > MAX_CHAT_IN {
        return self.kick("Chat message too long");
    }

    let trimmed = message.trim_matches(' ');
    for c in trimmed.bytes() {
        if !chat_allowed(c) {
            return self.kick("Illegal characters in chat");
        }
    }
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.starts_with('/') {
        return self.run_command(level, trimmed);
    }

    let mut line = ChatLine::default();
    let written = {
        let mut fixed = FixedBuf {
            buf: &mut line.bytes,
            len: 0,
        };
        if write!(
            fixed,
            "<{}> {}",
            String::from_utf8_lossy(self.name.text()),
            trimmed
        )
        .is_err()
        {
            return Ok(());
        }
        fixed.len
    };
    line.len = written;
    self.pending_chat = Some(line);
    Ok(())
}

fn run_command(&mut self, level: &mut game::Level, line: &str) -> SessionResult {
    match game::commands::parse(line) {
        game::commands::Result::Weather(asked) => {
            if !self.dimension.has_sky() {
                return self.send_chat(game::commands::NO_SKY_LINE);
            }

            game::commands::apply_weather(&mut level.world_map.weather, asked);

            let said = format!("Set the weather to {}", game::commands::tag_name(asked.sky));
            self.send_chat(&said)
        }
        _ => Ok(()),
    }
}

}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

impl Session {
pub fn current_window(&mut self, level: &mut game::Level) -> Window {
    let mut window = Window::new();
    let Some(player) = self.player.clone() else {
        return window;
    };
    let player_ptr = std::cell::RefCell::as_ptr(&player);

    match self.open {
        Open::Player => {
            window.add_grid(&mut self.crafting, game::CRAFTING_SIDE);
            for piece in 0..rosebed_inventory::inventory::armor_size {
                window.add(game::Slot {
                    stack: Some(unsafe { &mut (*player_ptr).inventory.armor[piece] as *mut _ }),
                    kind: game::WindowKind::Armor,
                    armor: Some(game::armor_slot_from_index(piece)),
                });
            }
        }
        Open::Workbench => window.add_grid(&mut self.workbench, game::WORKBENCH_SIDE),
        Open::Chest(pair) => {
            let Some(upper) = level.world_map.chest_at(pair.upper) else {
                return window;
            };
            window.add_store(&mut upper.items, game::WindowKind::Chest);
            if let Some(at) = pair.lower {
                let Some(lower) = level.world_map.chest_at(at) else {
                    return window;
                };
                window.add_store(&mut lower.items, game::WindowKind::Chest);
            }
        }
        Open::Furnace(at) => {
            let Some(fire) = level.world_map.furnace_at(at) else {
                return window;
            };
            window.add(game::Slot {
                stack: Some(&mut fire.input as *mut _),
                ..game::Slot::default()
            });
            window.add(game::Slot {
                stack: Some(&mut fire.fuel as *mut _),
                ..game::Slot::default()
            });
            window.add(game::Slot {
                stack: Some(&mut fire.output as *mut _),
                kind: game::WindowKind::Output,
                ..game::Slot::default()
            });
            window.store_count = window.count;
        }
        Open::Dispenser(at) => {
            let Some(trap) = level.world_map.dispenser_at(at) else {
                return window;
            };
            window.add_store(&mut trap.items, game::WindowKind::Chest);
        }
        Open::Minecart(id) => {
            let Some(cart) = level.entities.minecart_by_id(id) else {
                return window;
            };
            window.add_store(&mut cart.items, game::WindowKind::Chest);
        }
    }

    window.add_player(unsafe { &mut (*player_ptr).inventory });
    window
}

pub fn send_window_contents(&mut self, level: &mut game::Level) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let window = self.current_window(level);
    if window.count == 0 {
        return Ok(());
    }

    let mut stacks: [Option<packet::Stack>; game::MAX_WINDOW_SLOTS] = [None; game::MAX_WINDOW_SLOTS];
    for slot in 0..window.count {
        let held = window.stack_at(slot);
        stacks[slot] = game::wire::to_stack(held);
        self.mirror[slot] = held;
    }
    self.mirror_used = window.count;

    self.send(Packet::WindowItems {
        window_id: self.window_id,
        stacks: stacks[..window.count].to_vec(),
    })?;
    self.send_carried()
}

fn send_carried(&mut self) -> SessionResult {
    self.mirror_carried = self.carried;
    self.send(Packet::SetSlot {
        window_id: CARRIED_WINDOW,
        slot: CARRIED_SLOT,
        stack: game::wire::to_stack(self.carried),
    })
}

pub fn sync_window(&mut self, level: &mut game::Level) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let window = self.current_window(level);
    if window.count != self.mirror_used {
        return self.send_window_contents(level);
    }

    for slot in 0..window.count {
        let held = window.stack_at(slot);
        if same_stack(self.mirror[slot], held) {
            continue;
        }
        self.mirror[slot] = held;
        self.send(Packet::SetSlot {
            window_id: self.window_id,
            slot: slot as i16,
            stack: game::wire::to_stack(held),
        })?;
    }

    if !same_stack(self.mirror_carried, self.carried) {
        self.send_carried()?;
    }
    self.send_progress(level)
}

fn send_progress(&mut self, level: &mut game::Level) -> SessionResult {
    let at = match self.open {
        Open::Furnace(spot) => spot,
        _ => {
            self.progress = [-1; 3];
            return Ok(());
        }
    };
    let Some(fire) = level.world_map.furnace_at(at) else {
        return Ok(());
    };
    let now: [i16; 3] = [fire.cook_time, fire.burn_time, fire.item_burn_time];

    for (bar, value) in now.iter().enumerate() {
        if self.progress[bar] == *value {
            continue;
        }
        self.progress[bar] = *value;
        self.send(Packet::UpdateProgressbar {
            window_id: self.window_id,
            bar: bar as i16,
            value: *value,
        })?;
    }
    Ok(())
}

fn take_window_id(&mut self) -> i8 {
    self.next_window_id += 1;
    if self.next_window_id > LAST_WINDOW_ID {
        self.next_window_id = 1;
    }
    self.next_window_id
}

fn open_container(
    &mut self,
    level: &mut game::Level,
    open: Open,
    kind: packet::Window,
    title: &str,
) -> SessionResult {
    self.open = open;
    self.window_id = self.take_window_id();
    self.progress = [-1; 3];

    let window = self.current_window(level);
    if window.count == 0 {
        self.open = Open::Player;
        self.window_id = PLAYER_WINDOW;
        return Ok(());
    }

    self.send(Packet::OpenWindow {
        window_id: self.window_id,
        kind,
        title: title.to_string(),
        slots: window.store_count as i8,
    })?;
    self.send_window_contents(level)
}

fn mint_crafted_map(&mut self, level: &mut game::Level, window: &mut Window) {
    let Some(player) = self.player.clone() else {
        return;
    };
    if window.grid_is_empty() {
        return;
    }

    let Some(result) = game::crafting::find_match(window.grid_slice_public(), window.grid_side) else {
        return;
    };
    if result.id != world::Id::Item(world::Item::map) {
        return;
    }

    let id = level.world_map.next_map_id();
    window.minted_map = Some(id as u16);

    let (center_x, center_z) = {
        let borrowed = player.borrow();
        (
            math::util::floor_double(borrowed.base.position.x),
            math::util::floor_double(borrowed.base.position.z),
        )
    };
    let data = level.world_map.map_data(id);
    data.center_x = center_x;
    data.center_z = center_z;
    data.scale = world::map::default_scale;
    data.dimension = world::to_map_dimension(self.dimension);
    data.mark_dirty();
}

fn window_click(
    &mut self,
    level: &mut game::Level,
    window_id: i8,
    slot: i16,
    right_click: i8,
    action: i16,
    shift: bool,
    held: Option<packet::Stack>,
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    if window_id != self.window_id {
        return Ok(());
    }

    let mut window = self.current_window(level);
    if window.count == 0 {
        return Ok(());
    }
    self.mint_crafted_map(level, &mut window);

    let outcome = window.click(
        slot,
        if right_click == 0 {
            game::Click::Left
        } else {
            game::Click::Right
        },
        shift,
        &mut self.carried,
    );

    if let Some(made) = outcome.crafted {
        self.award(game::stats::Key::Crafted(made.id), made.count as i32)?;
    }
    if let Some(made) = outcome.smelted {
        self.award(game::stats::Key::Crafted(made.id), made.count as i32)?;
    }

    if let Some(stack) = outcome.thrown {
        let mut rand = level.world_map.rand.clone();
        level
            .entities
            .throw_from_player(&player.borrow(), stack, &mut rand);
        level.world_map.rand = rand;
        self.award(game::stats::Key::General(game::stats::General::Drop), 1)?;
    }

    let agreed = same_stack(game::wire::from_stack(held), self.carried);
    self.send(Packet::Transaction {
        window_id,
        action,
        accepted: agreed,
    })?;
    if agreed {
        return self.sync_window(level);
    }
    self.send_window_contents(level)
}

fn close_window(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let mut spilled: Vec<world::Stack> = Vec::new();
    for slot in &mut self.crafting {
        if let Some(stack) = slot.take() {
            spilled.push(stack);
        }
    }
    for slot in &mut self.workbench {
        if let Some(stack) = slot.take() {
            spilled.push(stack);
        }
    }
    if let Some(stack) = self.carried.take() {
        spilled.push(stack);
    }

    for stack in spilled {
        let mut rand = level.world_map.rand.clone();
        level
            .entities
            .throw_from_player(&player.borrow(), stack, &mut rand);
        level.world_map.rand = rand;
    }

    self.open = Open::Player;
    self.window_id = PLAYER_WINDOW;
    self.progress = [-1; 3];
    self.send_window_contents(level)
}

}

pub fn equipment_at(player: &game::Player, slot: usize) -> Option<world::Stack> {
    if slot == 0 {
        return player.inventory.selected_stack();
    }
    player.inventory.armor[slot - 1]
}

fn same_stack(a: Option<world::Stack>, b: Option<world::Stack>) -> bool {
    let Some(left) = a else { return b.is_none() };
    let Some(right) = b else { return false };
    left.id == right.id && left.count == right.count && left.meta == right.meta
}

impl Session {
pub fn refresh_equipment(&mut self, changed: &mut [bool; EQUIPMENT_SLOTS]) -> bool {
    *changed = [false; EQUIPMENT_SLOTS];
    let Some(player) = self.player.clone() else {
        return false;
    };

    let mut any = false;
    for slot in 0..EQUIPMENT_SLOTS {
        let worn = equipment_at(&player.borrow(), slot);
        if same_stack(self.equipment[slot], worn) {
            continue;
        }
        self.equipment[slot] = worn;
        changed[slot] = true;
        any = true;
    }
    any
}

pub fn send_equipment(
    &mut self,
    id: game::EntityId,
    slot: usize,
    worn: Option<world::Stack>,
) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if !self.tracked.contains_key(&id) {
        return Ok(());
    }
    self.send(Packet::PlayerInventory {
        entity_id: id as i32,
        slot: slot as i16,
        item_id: worn.map(|stack| stack.id.numeric()).unwrap_or(-1),
        damage: worn.map(|stack| stack.meta as i16).unwrap_or(0),
    })
}

}

// ---------------------------------------------------------------------------
// Statistics and world events
// ---------------------------------------------------------------------------

impl Session {
pub fn award(&mut self, stat: game::stats::Key, amount: i32) -> SessionResult {
    if self.state != State::Playing || amount == 0 {
        return Ok(());
    }

    let mut left = amount;
    while left != 0 {
        let step = left.clamp(-MAX_STAT_STEP, MAX_STAT_STEP);
        left -= step;
        self.send(Packet::Statistic {
            stat_id: game::stats::stat_id(stat) as i32,
            amount: step as i8,
        })?;
    }
    Ok(())
}

pub fn send_rain_state(&mut self, raining: bool) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if self.raining == raining {
        return Ok(());
    }

    self.raining = raining;
    self.send(Packet::Bed {
        state: if raining {
            packet::BedState::RAIN_STARTS
        } else {
            packet::BedState::RAIN_STOPS
        },
    })
}

pub fn send_lightning(&mut self, id: game::EntityId, at: Vec3) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    if player.borrow().base.position.distance_to(at) > WEATHER_RANGE {
        return Ok(());
    }

    self.send(Packet::Weather {
        entity_id: id as i32,
        kind: packet::WeatherKind::LIGHTNING,
        x: encode_position(at.x),
        y: encode_position(at.y),
        z: encode_position(at.z),
    })
}

pub fn send_note(
    &mut self,
    pos: BlockPos,
    instrument: world::note::Instrument,
    pitch: u8,
) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let at = Vec3::new(
        pos.x as f64 + 0.5,
        pos.y as f64 + 0.5,
        pos.z as f64 + 0.5,
    );
    if player.borrow().base.position.distance_to(at) > NOTE_RANGE {
        return Ok(());
    }

    self.send(Packet::PlayNoteBlock {
        x: pos.x,
        y: pos.y as i16,
        z: pos.z,
        instrument: instrument as u8,
        pitch,
    })
}

pub fn send_blast(&mut self, blast: game::Blast, broken: &[[i8; 3]]) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    if player.borrow().base.position.distance_to(blast.at) > BLAST_RANGE {
        return Ok(());
    }

    self.send(Packet::Explosion {
        x: blast.at.x,
        y: blast.at.y,
        z: blast.at.z,
        radius: blast.size,
        broken: broken.to_vec(),
    })
}

pub fn send_collect(&mut self, collected: game::EntityId, by: game::EntityId) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if !self.tracked.contains_key(&collected) {
        return Ok(());
    }
    self.send(Packet::Collect {
        collected_id: collected as i32,
        collector_id: by as i32,
    })
}

pub fn send_riding(&mut self) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let riding = player.borrow().riding;
    if riding == self.riding {
        return Ok(());
    }

    self.riding = riding;
    let entity_id = player.borrow().base.id;
    self.send(Packet::AttachEntity {
        entity_id: entity_id as i32,
        vehicle_id: if riding == game::NO_ID { -1 } else { riding as i32 },
    })
}

pub fn take_break(&mut self) -> Option<Break> {
    self.broke.take()
}

pub fn take_swing(&mut self) -> bool {
    let pending = self.pending_swing;
    self.pending_swing = false;
    pending
}

pub fn send_swing(&mut self, id: game::EntityId) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if !self.tracked.contains_key(&id) {
        return Ok(());
    }
    self.send(Packet::Animation {
        entity_id: id as i32,
        animate: packet::Animation::SWING,
    })
}

pub fn take_chat(&mut self) -> Option<ChatLine> {
    self.pending_chat.take()
}

pub fn announce(&mut self, who: &str, joined: bool) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }

    let line = format!(
        "{}{} {} the game.",
        JOIN_COLOUR,
        who,
        if joined { "joined" } else { "left" }
    );
    if line.len() > MAX_CHAT {
        return Ok(());
    }

    self.send(Packet::Chat { message: line })
}

pub fn send_chat(&mut self, line: &str) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    self.send(Packet::Chat {
        message: line.to_string(),
    })
}

}

// ---------------------------------------------------------------------------
// Blocks and items
// ---------------------------------------------------------------------------

fn within_reach(player: &game::Player, pos: BlockPos) -> bool {
    let dx = player.base.position.x - (pos.x as f64 + 0.5);
    let dy = player.base.position.y - (pos.y as f64 + 0.5);
    let dz = player.base.position.z - (pos.z as f64 + 0.5);
    dx * dx + dy * dy + dz * dz <= REACH_SQUARED
}

impl Session {
fn dig_block(
    &mut self,
    level: &mut game::Level,
    status: packet::Dig,
    x: i32,
    y: u8,
    z: i32,
    face: u8,
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let height = y as i32;
    let pos = BlockPos::new(x, height, z);
    if !within_reach(&player.borrow(), pos) {
        return Ok(());
    }

    if status == packet::Dig::STARTED {
        if face <= 5 {
            level
                .world_map
                .on_block_hit(pos, world::side_from_face(face).unwrap());
        }

        let punched = level.world_map.get_block(pos);
        if punched == world::Block::TNT && holding_flint_and_steel(&player.borrow()) {
            world::tnt::mark_lit(&mut level.world_map, pos);
            return Ok(());
        }
        world::note::on_punched(&mut level.world_map, pos);
        return Ok(());
    }
    if status != packet::Dig::FINISHED {
        return Ok(());
    }

    let broken = level.world_map.get_block(pos);
    if broken == world::Block::AIR {
        return Ok(());
    }

    let meta = level.world_map.get_block_metadata(pos);
    self.broke = Some(Break {
        pos,
        data: (broken.id() as u32 | (meta as u32) << 8) as i32,
    });
    let lit_tnt = broken == world::Block::TNT && world::tnt::is_lit(meta);
    level.world_map.set_block_with_notify(pos, world::Block::AIR);
    if lit_tnt {
        world::tnt::prime_by_player(&mut level.world_map, pos);
    }
    level.world_map.remove_sign(pos);
    level.world_map.remove_note(pos);
    let held = player.borrow().inventory.selected_stack();
    let held_registry = world::to_registry_stack(held);
    let harvested = broken.harvestable_with(held_registry);
    if harvested {
        self.award(game::stats::Key::Mined(world::Id::Block(broken)), 1)?;
    }
    if lit_tnt {
        return Ok(());
    }

    let drop = if harvested {
        broken.harvest_drop(meta, held_registry, &mut level.world_map.rand)
    } else {
        broken.drop(meta, &mut level.world_map.rand)
    };
    if let Some(dropped) = drop {
        level.drop_stack_at(pos, world::from_registry_stack(dropped));
    }
    if harvested {
        let mut extra: [rosebed_block::block::Stack; 3] = std::array::from_fn(|_| {
            rosebed_block::block::Stack::new(rosebed_block::block::Id::from_numeric(0), 0)
        });
        let drops = broken.bonus_drops(meta, &mut level.world_map.rand, &mut extra);
        for dropped in drops {
            level.drop_stack_at(pos, world::from_registry_stack(*dropped));
        }
    }
    Ok(())
}

}

fn holding_flint_and_steel(player: &game::Player) -> bool {
    let Some(stack) = player.inventory.selected_stack() else {
        return false;
    };
    stack.id == world::Id::Item(world::Item::flint_and_steel)
}

impl Session {
fn activate_block(&mut self, level: &mut game::Level, pos: BlockPos) -> SessionResult<bool> {
    let standing = level.world_map.get_block(pos);
    if standing == world::Block::WORKBENCH {
        self.open_container(level, Open::Workbench, packet::Window::WORKBENCH, "Crafting")?;
        return Ok(true);
    }
    if standing == world::Block::CHEST {
        if level.world_map.chest_is_blocked(pos) {
            return Ok(true);
        }
        let pair = level.world_map.chest_pair_at(pos);
        level.world_map.add_chest(pair.upper);
        if let Some(at) = pair.lower {
            level.world_map.add_chest(at);
        }
        let title = if pair.lower.is_none() { "Chest" } else { "Large chest" };
        self.open_container(level, Open::Chest(pair), packet::Window::CHEST, title)?;
        return Ok(true);
    }
    if standing == world::Block::FURNACE || standing == world::Block::BURNING_FURNACE {
        level.world_map.add_furnace(pos);
        self.open_container(level, Open::Furnace(pos), packet::Window::FURNACE, "Furnace")?;
        return Ok(true);
    }
    if standing == world::Block::DISPENSER {
        level.world_map.add_dispenser(pos);
        self.open_container(level, Open::Dispenser(pos), packet::Window::DISPENSER, "Trap")?;
        return Ok(true);
    }

    if standing == world::Block::DOOR_WOOD {
        world::block_update::toggle_door(&mut level.world_map, pos);
        return Ok(true);
    }
    if standing == world::Block::DOOR_IRON {
        return Ok(true);
    }
    if standing == world::Block::TRAPDOOR {
        world::block_update::toggle_trapdoor(&mut level.world_map, pos);
        return Ok(true);
    }
    if matches!(
        standing,
        world::Block::LEVER | world::Block::BUTTON | world::Block::REPEATER_OFF | world::Block::REPEATER_ON
    ) {
        let _ = world::redstone::activate(&mut level.world_map, pos);
        return Ok(true);
    }
    if standing == world::Block::NOTE_BLOCK {
        return Ok(world::note::on_activated(
            &mut level.world_map,
            pos,
            world::Block::NOTE_BLOCK,
        ));
    }
    if standing == world::Block::BED {
        self.sleep_in_bed(level, pos)?;
        return Ok(true);
    }
    if standing == world::Block::JUKEBOX || standing == world::Block::CAKE {
        return Ok(true);
    }
    let Some(hook) = standing.def().on_activated else {
        return Ok(false);
    };
    Ok(hook(&mut level.world_map, pos, standing))
}

fn hold_stack(&mut self, held: world::Item) {
    let Some(player) = self.player.clone() else {
        return;
    };
    let mut borrowed = player.borrow_mut();
    let selected = borrowed.inventory.selected as usize;
    borrowed.inventory.slots[selected] = Some(world::Stack {
        id: world::Id::Item(held),
        count: 1,
        meta: 0,
    });
}

fn use_bucket(
    &mut self,
    level: &mut game::Level,
    fill: world::item::Fill,
    pos: BlockPos,
    face: world::Side,
) -> SessionResult {
    match fill {
        world::item::Fill::Empty => {
            let Some(scooped) = world::block_update::scoop_liquid(&mut level.world_map, pos) else {
                return Ok(());
            };
            self.hold_stack(scooped.bucket_item());
        }
        world::item::Fill::Milk => self.hold_stack(world::Item::bucket),
        world::item::Fill::Water | world::item::Fill::Lava => {
            let step = face.step();
            let target = pos.offset(step[0], step[1], step[2]);
            if !world::block_update::pour_liquid(&mut level.world_map, target, fill) {
                return Ok(());
            }
            self.hold_stack(world::Item::bucket);
        }
    }
    Ok(())
}

fn use_item_on(
    &mut self,
    level: &mut game::Level,
    held: world::Item,
    stack: world::Stack,
    pos: BlockPos,
    face: world::Side,
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    if let Some(fill) = held.bucket_fill() {
        return self.use_bucket(level, fill, pos, face);
    }

    // PORT-STUB: the real `rosebed-item` `Def.on_use` hook takes
    // `rosebed_item::item::World`, an empty stand-in that crate keeps because
    // it cannot depend on `rosebed-world` (a cycle), so the server's `World`
    // cannot be handed to it. No ported item registers an `on_use` hook, so
    // no behaviour is lost.

    if held == world::Item::door_wood || held == world::Item::door_iron {
        if face != world::Side::Up {
            return Ok(());
        }
        let leaf = if held == world::Item::door_wood {
            world::Block::DOOR_WOOD
        } else {
            world::Block::DOOR_IRON
        };
        if !world::block_update::place_door(&mut level.world_map, pos.offset(0, 1, 0), leaf, player.borrow().yaw) {
            return Ok(());
        }
        self.consume_held();
    } else if held == world::Item::sign {
        self.place_sign(level, pos, face)?;
    } else if held == world::Item::dye {
        if stack.meta != world::item::dye_meta_bone {
            return Ok(());
        }
        if !world::farming::apply_bone_meal(&mut level.world_map, pos) {
            return Ok(());
        }
        self.consume_held();
    } else if held == world::Item::bed {
        if face != world::Side::Up {
            return Ok(());
        }
        if !world::block_update::place_bed(&mut level.world_map, pos.offset(0, 1, 0), player.borrow().yaw) {
            return Ok(());
        }
        self.consume_held();
    } else if held == world::Item::flint_and_steel {
        let target = world::block_update::placement_target(&level.world_map, pos, face);
        if target.pos.y < 0 || target.pos.y >= world::Chunk::HEIGHT {
            return Ok(());
        }
        if level.world_map.get_block(target.pos) == world::Block::AIR {
            level
                .world_map
                .set_block_with_notify(target.pos, world::Block::FIRE);
        }
        self.damage_held(1);
    } else if held == world::Item::painting {
        let Some(facing) = game::Painting::direction_from_face(face) else {
            return Ok(());
        };
        let mut rand = level.world_map.rand.clone();
        let hung = game::Painting::pick_art(
            [pos.x, pos.y, pos.z],
            facing,
            &level.world_map,
            &level.entities.paintings,
            &mut rand,
        );
        level.world_map.rand = rand;
        let Some(hung) = hung else { return Ok(()) };
        level.entities.spawn_painting(hung);
        self.consume_held();
    } else if held == world::Item::boat {
        let on_snow = level.world_map.get_block(pos) == world::Block::SNOW_LAYER;
        let floor = if on_snow { pos.y - 1 } else { pos.y };
        level.entities.spawn_boat(Vec3::new(
            pos.x as f64 + 0.5,
            floor as f64 + 1.0,
            pos.z as f64 + 0.5,
        ));
        self.consume_held();
    } else if held == world::Item::fishing_rod {
        self.use_fishing_rod(level)?;
    } else {
        if let Some(kind) = held.minecart_kind() {
            if !world::is_rail(level.world_map.get_block(pos)) {
                return Ok(());
            }
            level.entities.spawn_minecart(
                Vec3::new(pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5),
                kind,
            );
            self.consume_held();
            return Ok(());
        }
        if held.record_name().is_some() {
            if level.world_map.get_block(pos) != world::Block::JUKEBOX {
                return Ok(());
            }
            if level.world_map.get_block_metadata(pos) != 0 {
                return Ok(());
            }
            world::jukebox::insert_record(&mut level.world_map, pos, held);
            self.consume_held();
        }
    }
    Ok(())
}

fn use_fishing_rod(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let mut rand = level.world_map.rand.clone();
    let reeled = level.entities.reel_hook(&player.borrow(), &mut rand);
    level.world_map.rand = rand;
    if let Some(what) = reeled {
        self.damage_held(what as u16);
        return Ok(());
    }
    let mut rand = level.world_map.rand.clone();
    level.entities.cast_hook(&player.borrow(), &mut rand);
    level.world_map.rand = rand;
    Ok(())
}

fn use_item_in_air(&mut self, level: &mut game::Level) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let Some(stack) = player.borrow().inventory.selected_stack() else {
        return Ok(());
    };
    let held = match stack.id {
        world::Id::Item(id) => id,
        world::Id::Block(_) => return Ok(()),
    };

    if let Some(amount) = held.heal_amount() {
        player.borrow_mut().heal(amount as i32);
        self.consume_held();
        if held == world::Item::mushroom_stew {
            self.hold_stack(world::Item::bowl);
        }
        return Ok(());
    }
    if held == world::Item::fishing_rod {
        return self.use_fishing_rod(level);
    }
    if let Some(kind) = game::thrown_kind(Some(held)) {
        self.consume_held();
        let mut rand = level.world_map.rand.clone();
        level.entities.throw_item(kind, &player.borrow(), &mut rand);
        level.world_map.rand = rand;
        return Ok(());
    }
    if held != world::Item::bow {
        return Ok(());
    }
    if !player
        .borrow_mut()
        .inventory
        .consume_item(world::Id::Item(world::Item::arrow))
    {
        return Ok(());
    }
    let mut rand = level.world_map.rand.clone();
    level.entities.shoot_arrow(&player.borrow(), &mut rand);
    level.world_map.rand = rand;
    Ok(())
}

fn place_sign(&mut self, level: &mut game::Level, pos: BlockPos, face: world::Side) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    if face == world::Side::Down {
        return Ok(());
    }
    if !level.world_map.get_block(pos).material().is_solid() {
        return Ok(());
    }

    let target = world::block_update::placement_target(&level.world_map, pos, face);
    if target.pos.y < 0 || target.pos.y >= world::Chunk::HEIGHT {
        return Ok(());
    }
    if !level.world_map.get_block(target.pos).is_replaceable() {
        return Ok(());
    }

    if face == world::Side::Up {
        let facing = world::block::sign_post_facing_from_yaw(player.borrow().yaw);
        level
            .world_map
            .set_block_and_metadata_with_notify(target.pos, world::Block::SIGN_POST, facing);
    } else {
        level.world_map.set_block_and_metadata_with_notify(
            target.pos,
            world::Block::WALL_SIGN,
            face as u8,
        );
    }

    level.world_map.add_sign(target.pos);
    self.consume_held();
    Ok(())
}

fn sleep_in_bed(&mut self, level: &mut game::Level, pos: BlockPos) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };

    let Some(found) = world::block_update::bed_pillow_at(&level.world_map, pos) else {
        return Ok(());
    };
    let pillow = found.at;

    if self.dimension == world::Dimension::Nether {
        game::bed::blow_up(level, pillow, found.metadata);
        return Ok(());
    }

    if world::block::bed_is_occupied(found.metadata) {
        if any_sleeper_in(level, pillow) {
            return self.send_chat(game::bed::OCCUPIED_LINE);
        }
        world::block_update::set_bed_occupied(
            &mut level.world_map,
            BlockPos::new(pillow[0], pillow[1], pillow[2]),
            false,
        );
    }

    let at = BlockPos::new(pillow[0], pillow[1], pillow[2]);
    match player
        .borrow_mut()
        .sleep_in_bed_at(&level.world_map, game::player_dimension(self.dimension), at)
    {
        game::SleepStatus::Ok => {
            world::block_update::set_bed_occupied(&mut level.world_map, at, true);
        }
        game::SleepStatus::NotPossibleNow => {
            self.send_chat(game::bed::NO_SLEEP_LINE)?;
        }
        _ => {}
    }
    Ok(())
}

}

fn any_sleeper_in(level: &game::Level, pillow: [i32; 3]) -> bool {
    for occupant in &level.occupants {
        let player = occupant.player.borrow();
        if player.sleeping && player.bed == Some(pillow) {
            return true;
        }
    }
    false
}

impl Session {
pub fn send_sleep(&mut self, id: game::EntityId, bed: [i32; 3]) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if id != self.player_id() && !self.tracked.contains_key(&id) {
        return Ok(());
    }
    self.send(Packet::Sleep {
        entity_id: id as i32,
        state: packet::ENTER_BED_STATE,
        x: bed[0],
        y: bed[1] as i8,
        z: bed[2],
    })
}

pub fn send_wake_up(&mut self, id: game::EntityId) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if id != self.player_id() && !self.tracked.contains_key(&id) {
        return Ok(());
    }
    self.send(Packet::Animation {
        entity_id: id as i32,
        animate: packet::Animation::WAKE_UP,
    })
}

fn player_id(&self) -> game::EntityId {
    let Some(player) = self.player.clone() else {
        return game::NO_ID;
    };
    player.borrow().base.id
}

pub fn take_sleep_change(&mut self) -> Option<SleepChange> {
    let Some(player) = self.player.clone() else {
        return None;
    };
    let bed = {
        let borrowed = player.borrow();
        if borrowed.sleeping {
            borrowed.bed
        } else {
            None
        }
    };
    if bed == self.sent_bed {
        return None;
    }
    self.sent_bed = bed;
    match bed {
        Some(spot) => Some(SleepChange::LayDown(spot)),
        None => Some(SleepChange::WakeUp),
    }
}

fn respawn_placement(&mut self, level: &mut game::Level) -> SessionResult<Vec3> {
    let Some(player) = self.player.clone() else {
        return Ok(spawn_placement(level));
    };

    let spawn_point = player.borrow().spawn_point;
    if let Some(bed) = spawn_point {
        if let Some(spot) =
            world::block_update::bed_respawn_spot(&level.world_map, BlockPos::new(bed[0], bed[1], bed[2]), 0)
        {
            return Ok(Vec3::new(
                spot[0] as f64 + 0.5,
                spot[1] as f64,
                spot[2] as f64 + 0.5,
            ));
        }
        player.borrow_mut().spawn_point = None;
        self.send(Packet::Bed {
            state: packet::BedState::NOT_VALID,
        })?;
    }
    Ok(spawn_placement(level))
}

fn consume_held(&mut self) {
    let Some(player) = self.player.clone() else {
        return;
    };
    let mut borrowed = player.borrow_mut();
    let selected = borrowed.inventory.selected as usize;
    let slot = &mut borrowed.inventory.slots[selected];
    let Some(stack) = *slot else {
        return;
    };
    if stack.count <= 1 {
        *slot = None;
        return;
    }
    slot.as_mut().unwrap().count = stack.count - 1;
}

fn place_block(
    &mut self,
    level: &mut game::Level,
    x: i32,
    y: u8,
    z: i32,
    face: u8,
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    if face == packet::IN_AIR_FACE {
        return self.use_item_in_air(level);
    }
    if face > 5 {
        return Ok(());
    }

    let hit_y = y as i32;
    let hit = BlockPos::new(x, hit_y, z);
    if !within_reach(&player.borrow(), hit) {
        return Ok(());
    }
    if self.activate_block(level, hit)? {
        return Ok(());
    }

    let Some(stack) = player.borrow().inventory.selected_stack() else {
        return Ok(());
    };
    let placed = match stack.id {
        world::Id::Block(id) => id,
        world::Id::Item(id) => match id.placed_block() {
            // The item registry has its own `Block` shim; the server names
            // blocks with the world shim's type.
            Some(block) => world::Block::from_id(block.id()),
            None => {
                let side = world::side_from_face(face).unwrap();
                return self.use_item_on(level, id, stack, hit, side);
            }
        },
    };
    if placed == world::Block::AIR {
        return Ok(());
    }

    let side = world::side_from_face(face).unwrap();
    let target = world::block_update::placement_target(&level.world_map, hit, side);
    if target.pos.y < 0 || target.pos.y >= world::Chunk::HEIGHT {
        return Ok(());
    }
    if !within_reach(&player.borrow(), target.pos) {
        return Ok(());
    }
    if !level.world_map.get_block(target.pos).is_replaceable() {
        return Ok(());
    }
    if !world::block_update::can_place_on_side(&level.world_map, target.pos, placed, target.face) {
        return Ok(());
    }
    if placed == world::Block::CHEST && !level.world_map.can_place_chest_at(target.pos) {
        return Ok(());
    }

    let meta = world::block_update::placement_metadata(
        &level.world_map,
        target.pos,
        placed,
        target.face,
        (stack.meta & 15) as u8,
    );
    level
        .world_map
        .set_block_and_metadata_with_notify(target.pos, placed, meta);
    self.consume_held();
    Ok(())
}

}

// ---------------------------------------------------------------------------
// Chunk streaming and signs
// ---------------------------------------------------------------------------

impl Session {
pub fn watches_chunk(&self, coord: world::ChunkCoord) -> bool {
    if self.state != State::Playing {
        return false;
    }
    self.sent_chunks.contains(&coord)
}

pub fn send_block_change(
    &mut self,
    pos: BlockPos,
    block: world::Block,
    metadata: u8,
) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    if pos.y < 0 || pos.y >= world::Chunk::HEIGHT {
        return Ok(());
    }

    let width = world::Chunk::WIDTH;
    let coord = world::ChunkCoord {
        x: world::floor_div(pos.x, width),
        z: world::floor_div(pos.z, width),
    };
    if !self.sent_chunks.contains(&coord) {
        return Ok(());
    }

    self.send(Packet::BlockChange {
        x: pos.x,
        y: pos.y as u8,
        z: pos.z,
        block: block.id(),
        metadata,
    })
}

}

fn player_chunk(player: &game::Player) -> world::ChunkCoord {
    let width = world::Chunk::WIDTH;
    world::ChunkCoord {
        x: world::floor_div(math::util::floor_double(player.base.position.x), width),
        z: world::floor_div(math::util::floor_double(player.base.position.z), width),
    }
}

impl Session {
pub fn stream_chunks(
    &mut self,
    level: &mut game::Level,
    budget: usize,
) -> SessionResult<usize> {
    if self.state != State::Playing {
        return Ok(0);
    }
    let Some(player) = self.player.clone() else {
        return Ok(0);
    };
    let centre = player_chunk(&player.borrow());

    let mut sent: usize = 0;
    let mut ring: i32 = 0;
    while ring <= VIEW_RADIUS {
        let mut offset_x: i32 = -ring;
        while offset_x <= ring {
            let mut offset_z: i32 = -ring;
            while offset_z <= ring {
                if offset_x.abs().max(offset_z.abs()) != ring {
                    offset_z += 1;
                    continue;
                }

                let coord = world::ChunkCoord {
                    x: centre.x + offset_x,
                    z: centre.z + offset_z,
                };
                if self.sent_chunks.contains(&coord) {
                    offset_z += 1;
                    continue;
                }

                self.send_chunk(level, coord)?;
                self.sent_chunks.insert(coord);

                sent += 1;
                if sent >= budget {
                    return Ok(sent);
                }
                offset_z += 1;
            }
            offset_x += 1;
        }
        ring += 1;
    }
    Ok(sent)
}

fn send_chunk(&mut self, level: &mut game::Level, coord: world::ChunkCoord) -> SessionResult {
    for dx in -1..=1 {
        for dz in -1..=1 {
            level
                .world_map
                .ensure_decorated(&mut level.generator, coord.x + dx, coord.z + dz);
        }
    }

    let Some(chunk) = level.world_map.get_chunk(coord.x, coord.z) else {
        return Ok(());
    };

    self.send(Packet::PreChunk {
        x: coord.x,
        z: coord.z,
        load: true,
    })?;

    let compressed = world::chunk_payload::compress_full(chunk)
        .expect("in-memory zlib compression cannot fail");

    self.send(Packet::MapChunk {
        x: coord.x * world::Chunk::WIDTH,
        y: 0,
        z: coord.z * world::Chunk::WIDTH,
        size_x: world::chunk_payload::SIZE_X,
        size_y: world::chunk_payload::SIZE_Y,
        size_z: world::chunk_payload::SIZE_Z,
        compressed,
    })?;

    self.send_signs_in(level, coord)
}

fn send_signs_in(
    &mut self,
    level: &game::Level,
    coord: world::ChunkCoord,
) -> SessionResult {
    let width = world::Chunk::WIDTH;
    for (at, post) in &level.world_map.signs {
        if world::floor_div(at.x, width) != coord.x || world::floor_div(at.z, width) != coord.z {
            continue;
        }
        self.send_sign(*at, post)?;
    }
    Ok(())
}

pub fn send_sign(&mut self, pos: BlockPos, post: &world::sign::Sign) -> SessionResult {
    if self.state != State::Playing {
        return Ok(());
    }
    self.send(game::wire::sign_packet(pos, post))
}

pub fn sees_chunk_at(&self, x: i32, z: i32) -> bool {
    let width = world::Chunk::WIDTH;
    self.sent_chunks.contains(&world::ChunkCoord {
        x: world::floor_div(x, width),
        z: world::floor_div(z, width),
    })
}

fn update_sign(
    &mut self,
    level: &mut game::Level,
    x: i32,
    y: i16,
    z: i32,
    lines: &[String; 4],
) -> SessionResult {
    let Some(player) = self.player.clone() else {
        return Ok(());
    };
    let height = y as i32;
    let pos = BlockPos::new(x, height, z);
    if !within_reach(&player.borrow(), pos) {
        return Ok(());
    }
    if !level.world_map.get_block(pos).is_sign() {
        return Ok(());
    }

    let post = level.world_map.add_sign(pos);
    for (index, text) in lines.iter().enumerate() {
        post.set_line(index, text.as_bytes());
    }
    self.pending_sign = Some(pos);
    Ok(())
}

pub fn take_sign(&mut self) -> Option<BlockPos> {
    self.pending_sign.take()
}

pub fn leave(&mut self, level: &mut game::Level) {
    let Some(player) = self.player.clone() else {
        return;
    };
    level.leave(&player);
    self.player = None;
    self.state = State::Closed;
}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::game::Level;
    use crate::shims::world::{BlockConsts, ChunkDims};

    fn test_level() -> Level {
        let mut level = Level::init(world::Generator::init(world::Dimension::Overworld, 99));
        level.spawn = [8, 64, 8];
        level
    }

    fn login(level: &mut Level, session: &mut Session) {
        session
            .handle(level, Packet::Handshake { username: "Steve".into() })
            .unwrap();
        session
            .handle(
                level,
                Packet::Login {
                    protocol_version: packet::PROTOCOL_VERSION,
                    username: "Steve".into(),
                    map_seed: 0,
                    dimension: 0,
                },
            )
            .unwrap();
    }

    fn drain(session: &mut Session, out: &mut Vec<Packet>) {
        let bytes = session.take_outbox();
        let mut reader = packet::Reader::new(&bytes);
        while reader.remaining() > 0 {
            let id = packet::read_id(&mut reader).unwrap();
            out.push(packet::read_body(&mut reader, id).unwrap());
        }
    }

    fn joined_session(level: &mut Level, session: &mut Session) {
        session
            .handle(level, Packet::Handshake { username: "Digger".into() })
            .unwrap();
        session
            .handle(
                level,
                Packet::Login {
                    protocol_version: packet::PROTOCOL_VERSION,
                    username: "Digger".into(),
                    map_seed: 0,
                    dimension: 0,
                },
            )
            .unwrap();
        let joining = session.take_outbox();
        drop(joining);
    }

    fn stone_floor_level() -> Level {
        let mut level = test_level();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                let chunk = level.world_map.create_chunk(chunk_x, chunk_z);
                for x in 0..world::Chunk::WIDTH {
                    for z in 0..world::Chunk::WIDTH {
                        chunk.set_block(x as u32, 63, z as u32, world::Block::STONE);
                    }
                }
            }
        }
        level
    }

    fn mob_peers(level: &Level, out: &mut Vec<Peer>) {
        out.clear();
        for entry in &level.entities.mobs {
            out.push(Peer {
                id: entry.animal.base.id,
                body: PeerBody::Mob(entry.clone()),
            });
        }
    }

    #[test]
    fn a_handshake_is_answered_with_the_offline_server_id() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();

        session
            .handle(&mut level, Packet::Handshake { username: "Steve".into() })
            .unwrap();
        assert_eq!(State::AwaitingLogin, session.state);

        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        assert_eq!(1, replies.len());
        match &replies[0] {
            Packet::Handshake { username } => assert_eq!(OFFLINE_SERVER_ID, username),
            other => panic!("unexpected packet {other:?}"),
        }
    }

    #[test]
    fn a_login_on_the_right_protocol_is_answered_with_the_joining_sequence() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();
        login(&mut level, &mut session);

        assert_eq!(State::Playing, session.state);
        assert_eq!(b"Steve", session.name.text());
        assert_eq!(1, level.occupants.len());

        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        let expected = [
            packet::Id::Handshake,
            packet::Id::Login,
            packet::Id::SpawnPosition,
            packet::Id::PlayerLookMove,
            packet::Id::UpdateTime,
            packet::Id::WindowItems,
            packet::Id::SetSlot,
        ];
        assert_eq!(expected.len(), replies.len());
        for (want, got) in expected.iter().zip(replies.iter()) {
            assert_eq!(*want, got.id());
        }

        match &replies[1] {
            Packet::Login { map_seed, .. } => {
                assert_eq!(level.generator.world_seed(), *map_seed);
            }
            other => panic!("unexpected packet {other:?}"),
        }
        match &replies[2] {
            Packet::SpawnPosition { x, .. } => assert_eq!(8, *x),
            other => panic!("unexpected packet {other:?}"),
        }

        session.leave(&mut level);
    }

    #[test]
    fn a_login_carries_the_entity_id_the_level_handed_the_player() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();
        login(&mut level, &mut session);

        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        let announced: u32 = match &replies[1] {
            Packet::Login { protocol_version, .. } => *protocol_version as u32,
            other => panic!("unexpected packet {other:?}"),
        };
        assert_eq!(session.player.as_ref().unwrap().borrow().base.id, announced);
        assert_ne!(game::NO_ID, announced);

        session.leave(&mut level);
    }

    #[test]
    fn an_outdated_protocol_is_kicked_with_the_message_vanilla_uses() {
        let mut level = test_level();
        level.attach();

        for protocol in [13, 15] {
            let mut session = Session::default();

            session.state = State::AwaitingLogin;
            session
                .handle(
                    &mut level,
                    Packet::Login {
                        protocol_version: protocol,
                        username: "Steve".into(),
                        map_seed: 0,
                        dimension: 0,
                    },
                )
                .unwrap();

            assert_eq!(State::Closed, session.state);
            assert_eq!(0, level.occupants.len());

            let mut replies = Vec::new();
            drain(&mut session, &mut replies);

            let wanted = if protocol < packet::PROTOCOL_VERSION {
                "Outdated client!"
            } else {
                "Outdated server!"
            };
            match &replies[0] {
                Packet::KickDisconnect { reason } => assert_eq!(wanted, reason),
                other => panic!("unexpected packet {other:?}"),
            }
        }
    }

    #[test]
    fn a_packet_out_of_turn_is_a_protocol_error() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();
        session
            .handle(
                &mut level,
                Packet::Chat {
                    message: "hello".into(),
                },
            )
            .unwrap();

        assert_eq!(State::Closed, session.state);
        assert!(session.kicked);
    }

    #[test]
    fn the_position_the_server_sends_puts_the_eye_line_in_y_and_the_feet_in_stance() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();
        login(&mut level, &mut session);

        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        match &replies[3] {
            Packet::PlayerLookMove {
                x, y, stance, ..
            } => {
                assert!((*x - 8.5).abs() < 1.0e-9);
                assert!((*stance - 64.0).abs() < 1.0e-9);
                assert!((*y - (64.0 + game::EYE_HEIGHT)).abs() < 1.0e-9);
            }
            other => panic!("unexpected packet {other:?}"),
        }

        session.leave(&mut level);
    }

    #[test]
    fn a_moving_client_drags_its_player_along_behind_it() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();
        login(&mut level, &mut session);

        session
            .handle(
                &mut level,
                Packet::PlayerLookMove {
                    x: 40.25,
                    y: 70.0,
                    stance: 70.0 + game::EYE_HEIGHT,
                    z: -12.5,
                    yaw: 90.0,
                    pitch: -20.0,
                    on_ground: true,
                },
            )
            .unwrap();

        let player = session.player.clone().unwrap();
        let borrowed = player.borrow();
        assert!((borrowed.base.position.x - 40.25).abs() < 1.0e-9);
        assert!((borrowed.base.position.y - 70.0).abs() < 1.0e-9);
        assert!((borrowed.base.position.z - -12.5).abs() < 1.0e-9);
        assert!((borrowed.yaw - 90.0).abs() < 1.0e-6);
        assert!(borrowed.base.on_ground);
        drop(borrowed);

        level.tick();
        assert!((level.players().views[0].position.x - 40.25).abs() < 1.0e-9);

        session.leave(&mut level);
    }

    #[test]
    fn a_quiet_client_is_prodded_with_a_keep_alive_a_talkative_one_is_left_alone() {
        let mut level = test_level();
        level.attach();

        let mut session = Session::default();
        login(&mut level, &mut session);
        let joining = session.take_outbox();
        drop(joining);

        let mut replies = Vec::new();

        for _ in 0..KEEP_ALIVE_PERIOD {
            session.ping_if_quiet().unwrap();
        }
        drain(&mut session, &mut replies);
        assert_eq!(0, replies.len());

        session.ping_if_quiet().unwrap();
        drain(&mut session, &mut replies);
        assert_eq!(1, replies.len());
        assert_eq!(packet::Id::KeepAlive, replies[0].id());

        for _ in 0..KEEP_ALIVE_PERIOD * 2 {
            session.handle(&mut level, Packet::KeepAlive).unwrap();
            session.ping_if_quiet().unwrap();
        }
        replies.clear();
        drain(&mut session, &mut replies);
        assert_eq!(0, replies.len());

        session.leave(&mut level);
    }

    #[test]
    fn a_finished_dig_takes_the_block_out_of_the_world_and_leaves_its_drop() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);

        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::FINISHED,
                    x: 8,
                    y: 63,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::AIR,
            level.world_map.get_block(BlockPos::new(8, 63, 8))
        );
        assert_eq!(1, level.entities.items.len());
        assert_eq!(
            world::Id::Block(world::Block::COBBLESTONE),
            level.entities.items[0].stack.id
        );

        session.leave(&mut level);
    }

    #[test]
    fn punching_tnt_with_flint_and_steel_lights_it_instead_of_dropping_it() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        let player = session.player.clone().unwrap();
        {
            let mut borrowed = player.borrow_mut();
            borrowed.base.position = Vec3::new(8.5, 64.0, 8.5);
            let selected = borrowed.inventory.selected as usize;
            borrowed.inventory.slots[selected] = Some(world::Stack {
                id: world::Id::Item(world::Item::flint_and_steel),
                count: 1,
                meta: 0,
            });
        }
        level
            .world_map
            .set_block_with_notify(BlockPos::new(8, 64, 8), world::Block::TNT);

        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::STARTED,
                    x: 8,
                    y: 64,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();
        assert!(world::tnt::is_lit(
            level.world_map.get_block_metadata(BlockPos::new(8, 64, 8))
        ));

        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::FINISHED,
                    x: 8,
                    y: 64,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::AIR,
            level.world_map.get_block(BlockPos::new(8, 64, 8))
        );
        assert_eq!(0, level.entities.items.len());
        assert_eq!(1, level.world_map.primed.len());

        session.leave(&mut level);
    }

    #[test]
    fn punching_tnt_bare_handed_still_drops_it_as_an_item() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);
        level
            .world_map
            .set_block_with_notify(BlockPos::new(8, 64, 8), world::Block::TNT);

        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::STARTED,
                    x: 8,
                    y: 64,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();
        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::FINISHED,
                    x: 8,
                    y: 64,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();

        assert_eq!(0, level.world_map.primed.len());
        assert_eq!(1, level.entities.items.len());
        assert_eq!(
            world::Id::Block(world::Block::TNT),
            level.entities.items[0].stack.id
        );

        session.leave(&mut level);
    }

    #[test]
    fn a_dig_that_has_only_started_leaves_the_block_alone() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);
        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::STARTED,
                    x: 8,
                    y: 63,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::STONE,
            level.world_map.get_block(BlockPos::new(8, 63, 8))
        );

        session.leave(&mut level);
    }

    #[test]
    fn starting_a_dig_on_the_block_under_a_fire_puts_the_fire_out() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);
        level
            .world_map
            .set_block_with_notify(BlockPos::new(8, 64, 8), world::Block::FIRE);

        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::STARTED,
                    x: 8,
                    y: 63,
                    z: 8,
                    face: 1,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::AIR,
            level.world_map.get_block(BlockPos::new(8, 64, 8))
        );
        assert_eq!(
            world::Block::STONE,
            level.world_map.get_block(BlockPos::new(8, 63, 8))
        );

        session.leave(&mut level);
    }

    #[test]
    fn a_block_out_of_arms_reach_cannot_be_dug() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);
        assert_eq!(
            world::Block::STONE,
            level.world_map.get_block(BlockPos::new(8, 63, 28))
        );

        session
            .handle(
                &mut level,
                Packet::BlockDig {
                    status: packet::Dig::FINISHED,
                    x: 8,
                    y: 63,
                    z: 28,
                    face: 1,
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::STONE,
            level.world_map.get_block(BlockPos::new(8, 63, 28))
        );

        session.leave(&mut level);
    }

    #[test]
    fn a_place_puts_the_held_block_against_the_face_the_client_clicked() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        let holder = session.player.clone().unwrap();
        {
            let mut borrowed = holder.borrow_mut();
            borrowed.base.position = Vec3::new(8.5, 64.0, 8.5);
            let selected = borrowed.inventory.selected as usize;
            borrowed.inventory.slots[selected] = Some(world::Stack {
                id: world::Id::Block(world::Block::PLANKS),
                count: 1,
                meta: 0,
            });
        }

        session
            .handle(
                &mut level,
                Packet::Place {
                    x: 8,
                    y: 63,
                    z: 8,
                    face: 1,
                    held: Some(packet::Stack {
                        id: world::Block::PLANKS.id() as i16,
                        count: 1,
                        damage: 0,
                    }),
                },
            )
            .unwrap();

        assert_eq!(
            world::Block::PLANKS,
            level.world_map.get_block(BlockPos::new(8, 64, 8))
        );
        let selected = holder.borrow().inventory.selected as usize;
        assert!(holder.borrow().inventory.slots[selected].is_none());

        session.leave(&mut level);
    }

    #[test]
    fn an_empty_hand_and_an_item_that_is_not_a_block_place_nothing() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);

        session
            .handle(
                &mut level,
                Packet::Place {
                    x: 8,
                    y: 63,
                    z: 8,
                    face: 1,
                    held: None,
                },
            )
            .unwrap();
        assert_eq!(
            world::Block::AIR,
            level.world_map.get_block(BlockPos::new(8, 64, 8))
        );

        session
            .handle(
                &mut level,
                Packet::Place {
                    x: 8,
                    y: 63,
                    z: 8,
                    face: 1,
                    held: Some(packet::Stack {
                        id: 280,
                        count: 1,
                        damage: 0,
                    }),
                },
            )
            .unwrap();
        assert_eq!(
            world::Block::AIR,
            level.world_map.get_block(BlockPos::new(8, 64, 8))
        );

        session.leave(&mut level);
    }

    #[test]
    fn a_mob_is_spawned_once_then_only_its_changes_are_sent_after_that() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);
        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);

        let animal = level.entities.spawn_mob(
            game::mob::SHEEP,
            Vec3::new(9.5, 64.0, 8.5),
            &mut level.world_map.rand,
        );
        level
            .entities
            .mob_by_id_mut(animal)
            .unwrap()
            .animal
            .sheep
            .fleece_color = 12;

        let mut peers = Vec::new();
        mob_peers(&level, &mut peers);

        session.track_peers(&peers).unwrap();

        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        assert_eq!(1, replies.len());
        match &replies[0] {
            Packet::MobSpawn {
                kind, metadata, ..
            } => {
                assert_eq!(game::SHEEP_WIRE_ID, *kind);
                assert_eq!(
                    Some(12),
                    metadata.byte_at(game::SHEEP_WATCHED_FLEECE)
                );
            }
            other => panic!("unexpected packet {other:?}"),
        }

        session.track_peers(&peers).unwrap();
        let quiet = session.take_outbox();
        assert_eq!(0, quiet.len());

        level
            .entities
            .mob_by_id_mut(animal)
            .unwrap()
            .animal
            .sheep
            .sheared = true;
        mob_peers(&level, &mut peers);
        session.track_peers(&peers).unwrap();

        let mut updates = Vec::new();
        drain(&mut session, &mut updates);

        assert_eq!(1, updates.len());
        match &updates[0] {
            Packet::EntityMetadata {
                entity_id,
                metadata,
            } => {
                assert_eq!(animal as i32, *entity_id);
                assert_eq!(
                    Some(12 | 16),
                    metadata.byte_at(game::SHEEP_WATCHED_FLEECE)
                );
            }
            other => panic!("unexpected packet {other:?}"),
        }

        session.leave(&mut level);
    }

    #[test]
    fn a_block_change_only_reaches_a_player_who_has_been_sent_that_chunk() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);

        session
            .send_block_change(BlockPos::new(8, 63, 8), world::Block::STONE, 0)
            .unwrap();
        let unsent = session.take_outbox();
        assert_eq!(0, unsent.len());

        session
            .sent_chunks
            .insert(world::ChunkCoord { x: 0, z: 0 });
        session
            .send_block_change(BlockPos::new(8, 63, 8), world::Block::STONE, 5)
            .unwrap();

        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        assert_eq!(1, replies.len());
        match &replies[0] {
            Packet::BlockChange {
                x,
                y,
                block,
                metadata,
                ..
            } => {
                assert_eq!(8, *x);
                assert_eq!(63, *y);
                assert_eq!(world::Block::STONE.id(), *block);
                assert_eq!(5, *metadata);
            }
            other => panic!("unexpected packet {other:?}"),
        }

        session.leave(&mut level);
    }

    #[test]
    fn a_jockey_riding_its_spider_is_attached_to_it_on_the_wire() {
        let mut level = stone_floor_level();
        level.attach();

        let mut session = Session::default();
        joined_session(&mut level, &mut session);
        session.player.clone().unwrap().borrow_mut().base.position =
            Vec3::new(8.5, 64.0, 8.5);

        let spider = level.entities.spawn_mob(
            game::mob::SPIDER,
            Vec3::new(9.5, 64.0, 8.5),
            &mut level.world_map.rand,
        );
        let jockey = level.entities.spawn_mob(
            game::mob::SKELETON,
            Vec3::new(9.5, 64.0, 8.5),
            &mut level.world_map.rand,
        );
        level
            .entities
            .mob_by_id_mut(jockey)
            .unwrap()
            .animal
            .riding = spider;

        let mut peers = Vec::new();
        mob_peers(&level, &mut peers);

        session.track_peers(&peers).unwrap();
        let introductions = session.take_outbox();
        drop(introductions);

        session.track_peers(&peers).unwrap();
        let mut replies = Vec::new();
        drain(&mut session, &mut replies);

        assert_eq!(1, replies.len());
        match &replies[0] {
            Packet::AttachEntity {
                entity_id,
                vehicle_id,
            } => {
                assert_eq!(jockey as i32, *entity_id);
                assert_eq!(spider as i32, *vehicle_id);
            }
            other => panic!("unexpected packet {other:?}"),
        }

        level
            .entities
            .mob_by_id_mut(jockey)
            .unwrap()
            .animal
            .riding = game::NO_ID;
        mob_peers(&level, &mut peers);
        session.track_peers(&peers).unwrap();

        let mut loosed = Vec::new();
        drain(&mut session, &mut loosed);

        assert_eq!(1, loosed.len());
        match &loosed[0] {
            Packet::AttachEntity { vehicle_id, .. } => assert_eq!(-1, *vehicle_id),
            other => panic!("unexpected packet {other:?}"),
        }

        session.leave(&mut level);
    }
}
