//! Port of `src/net/packet.zig`: the Minecraft Beta 1.7.3 packet ids, payload
//! types and the big-endian wire codec used by both the client and the server.
//!
//! Every packet id, field order, integer width and endianness mirrors the Zig
//! original. Zig's allocators become owned `String`/`Vec` values, and error
//! unions become [`Result`] with [`ReadError`]/[`WriteError`].

use std::fmt;

pub const PROTOCOL_VERSION: i32 = 14;

/// Packet ids, exactly the set the protocol defines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Id {
    KeepAlive = 0,
    Login = 1,
    Handshake = 2,
    Chat = 3,
    UpdateTime = 4,
    PlayerInventory = 5,
    SpawnPosition = 6,
    UseEntity = 7,
    UpdateHealth = 8,
    Respawn = 9,
    Flying = 10,
    PlayerPosition = 11,
    PlayerLook = 12,
    PlayerLookMove = 13,
    BlockDig = 14,
    Place = 15,
    BlockItemSwitch = 16,
    Sleep = 17,
    Animation = 18,
    EntityAction = 19,
    NamedEntitySpawn = 20,
    PickupSpawn = 21,
    Collect = 22,
    VehicleSpawn = 23,
    MobSpawn = 24,
    EntityPainting = 25,
    StanceUpdate = 27,
    EntityVelocity = 28,
    DestroyEntity = 29,
    Entity = 30,
    RelEntityMove = 31,
    EntityLook = 32,
    RelEntityMoveLook = 33,
    EntityTeleport = 34,
    EntityStatus = 38,
    AttachEntity = 39,
    EntityMetadata = 40,
    PreChunk = 50,
    MapChunk = 51,
    MultiBlockChange = 52,
    BlockChange = 53,
    PlayNoteBlock = 54,
    Explosion = 60,
    DoorChange = 61,
    Bed = 70,
    Weather = 71,
    OpenWindow = 100,
    CloseWindow = 101,
    WindowClick = 102,
    SetSlot = 103,
    WindowItems = 104,
    UpdateProgressbar = 105,
    Transaction = 106,
    UpdateSign = 130,
    MapData = 131,
    Statistic = 200,
    KickDisconnect = 255,
}

impl Id {
    /// Every id in declaration order.
    pub const ALL: &'static [Id] = &[
        Id::KeepAlive,
        Id::Login,
        Id::Handshake,
        Id::Chat,
        Id::UpdateTime,
        Id::PlayerInventory,
        Id::SpawnPosition,
        Id::UseEntity,
        Id::UpdateHealth,
        Id::Respawn,
        Id::Flying,
        Id::PlayerPosition,
        Id::PlayerLook,
        Id::PlayerLookMove,
        Id::BlockDig,
        Id::Place,
        Id::BlockItemSwitch,
        Id::Sleep,
        Id::Animation,
        Id::EntityAction,
        Id::NamedEntitySpawn,
        Id::PickupSpawn,
        Id::Collect,
        Id::VehicleSpawn,
        Id::MobSpawn,
        Id::EntityPainting,
        Id::StanceUpdate,
        Id::EntityVelocity,
        Id::DestroyEntity,
        Id::Entity,
        Id::RelEntityMove,
        Id::EntityLook,
        Id::RelEntityMoveLook,
        Id::EntityTeleport,
        Id::EntityStatus,
        Id::AttachEntity,
        Id::EntityMetadata,
        Id::PreChunk,
        Id::MapChunk,
        Id::MultiBlockChange,
        Id::BlockChange,
        Id::PlayNoteBlock,
        Id::Explosion,
        Id::DoorChange,
        Id::Bed,
        Id::Weather,
        Id::OpenWindow,
        Id::CloseWindow,
        Id::WindowClick,
        Id::SetSlot,
        Id::WindowItems,
        Id::UpdateProgressbar,
        Id::Transaction,
        Id::UpdateSign,
        Id::MapData,
        Id::Statistic,
        Id::KickDisconnect,
    ];

    /// The wire byte for this id.
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// The id a wire byte names, or `None` for an id the protocol does not
    /// define.
    pub fn from_u8(raw: u8) -> Option<Id> {
        Some(match raw {
            0 => Id::KeepAlive,
            1 => Id::Login,
            2 => Id::Handshake,
            3 => Id::Chat,
            4 => Id::UpdateTime,
            5 => Id::PlayerInventory,
            6 => Id::SpawnPosition,
            7 => Id::UseEntity,
            8 => Id::UpdateHealth,
            9 => Id::Respawn,
            10 => Id::Flying,
            11 => Id::PlayerPosition,
            12 => Id::PlayerLook,
            13 => Id::PlayerLookMove,
            14 => Id::BlockDig,
            15 => Id::Place,
            16 => Id::BlockItemSwitch,
            17 => Id::Sleep,
            18 => Id::Animation,
            19 => Id::EntityAction,
            20 => Id::NamedEntitySpawn,
            21 => Id::PickupSpawn,
            22 => Id::Collect,
            23 => Id::VehicleSpawn,
            24 => Id::MobSpawn,
            25 => Id::EntityPainting,
            27 => Id::StanceUpdate,
            28 => Id::EntityVelocity,
            29 => Id::DestroyEntity,
            30 => Id::Entity,
            31 => Id::RelEntityMove,
            32 => Id::EntityLook,
            33 => Id::RelEntityMoveLook,
            34 => Id::EntityTeleport,
            38 => Id::EntityStatus,
            39 => Id::AttachEntity,
            40 => Id::EntityMetadata,
            50 => Id::PreChunk,
            51 => Id::MapChunk,
            52 => Id::MultiBlockChange,
            53 => Id::BlockChange,
            54 => Id::PlayNoteBlock,
            60 => Id::Explosion,
            61 => Id::DoorChange,
            70 => Id::Bed,
            71 => Id::Weather,
            100 => Id::OpenWindow,
            101 => Id::CloseWindow,
            102 => Id::WindowClick,
            103 => Id::SetSlot,
            104 => Id::WindowItems,
            105 => Id::UpdateProgressbar,
            106 => Id::Transaction,
            130 => Id::UpdateSign,
            131 => Id::MapData,
            200 => Id::Statistic,
            255 => Id::KickDisconnect,
            _ => return None,
        })
    }
}

impl TryFrom<u8> for Id {
    type Error = ();

    fn try_from(raw: u8) -> Result<Self, Self::Error> {
        Id::from_u8(raw).ok_or(())
    }
}

/// Which side may send a packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Direction {
    pub to_client: bool,
    pub to_server: bool,
}

/// The directions vanilla registers each packet for.
pub fn direction(id: Id) -> Direction {
    match id {
        Id::KeepAlive => Direction { to_client: true, to_server: true },
        Id::Login => Direction { to_client: true, to_server: true },
        Id::Handshake => Direction { to_client: true, to_server: true },
        Id::Chat => Direction { to_client: true, to_server: true },
        Id::UpdateTime => Direction { to_client: true, to_server: false },
        Id::PlayerInventory => Direction { to_client: true, to_server: false },
        Id::SpawnPosition => Direction { to_client: true, to_server: false },
        Id::UseEntity => Direction { to_client: false, to_server: true },
        Id::UpdateHealth => Direction { to_client: true, to_server: false },
        Id::Respawn => Direction { to_client: true, to_server: true },
        Id::Flying => Direction { to_client: true, to_server: true },
        Id::PlayerPosition => Direction { to_client: true, to_server: true },
        Id::PlayerLook => Direction { to_client: true, to_server: true },
        Id::PlayerLookMove => Direction { to_client: true, to_server: true },
        Id::BlockDig => Direction { to_client: false, to_server: true },
        Id::Place => Direction { to_client: false, to_server: true },
        Id::BlockItemSwitch => Direction { to_client: false, to_server: true },
        Id::Sleep => Direction { to_client: true, to_server: false },
        Id::Animation => Direction { to_client: true, to_server: true },
        Id::EntityAction => Direction { to_client: false, to_server: true },
        Id::NamedEntitySpawn => Direction { to_client: true, to_server: false },
        Id::PickupSpawn => Direction { to_client: true, to_server: false },
        Id::Collect => Direction { to_client: true, to_server: false },
        Id::VehicleSpawn => Direction { to_client: true, to_server: false },
        Id::MobSpawn => Direction { to_client: true, to_server: false },
        Id::EntityPainting => Direction { to_client: true, to_server: false },
        Id::StanceUpdate => Direction { to_client: false, to_server: true },
        Id::EntityVelocity => Direction { to_client: true, to_server: false },
        Id::DestroyEntity => Direction { to_client: true, to_server: false },
        Id::Entity => Direction { to_client: true, to_server: false },
        Id::RelEntityMove => Direction { to_client: true, to_server: false },
        Id::EntityLook => Direction { to_client: true, to_server: false },
        Id::RelEntityMoveLook => Direction { to_client: true, to_server: false },
        Id::EntityTeleport => Direction { to_client: true, to_server: false },
        Id::EntityStatus => Direction { to_client: true, to_server: false },
        Id::AttachEntity => Direction { to_client: true, to_server: false },
        Id::EntityMetadata => Direction { to_client: true, to_server: false },
        Id::PreChunk => Direction { to_client: true, to_server: false },
        Id::MapChunk => Direction { to_client: true, to_server: false },
        Id::MultiBlockChange => Direction { to_client: true, to_server: false },
        Id::BlockChange => Direction { to_client: true, to_server: false },
        Id::PlayNoteBlock => Direction { to_client: true, to_server: false },
        Id::Explosion => Direction { to_client: true, to_server: false },
        Id::DoorChange => Direction { to_client: true, to_server: false },
        Id::Bed => Direction { to_client: true, to_server: false },
        Id::Weather => Direction { to_client: true, to_server: false },
        Id::OpenWindow => Direction { to_client: true, to_server: false },
        Id::CloseWindow => Direction { to_client: true, to_server: true },
        Id::WindowClick => Direction { to_client: false, to_server: true },
        Id::SetSlot => Direction { to_client: true, to_server: false },
        Id::WindowItems => Direction { to_client: true, to_server: false },
        Id::UpdateProgressbar => Direction { to_client: true, to_server: false },
        Id::Transaction => Direction { to_client: true, to_server: true },
        Id::UpdateSign => Direction { to_client: true, to_server: true },
        Id::MapData => Direction { to_client: true, to_server: false },
        Id::Statistic => Direction { to_client: true, to_server: false },
        Id::KickDisconnect => Direction { to_client: true, to_server: true },
    }
}

// The protocol enum types below are not restricted to the known values: the
// original keeps unknown values as-is (its enums have a `_` arm), so they are
// newtypes over their backing integer with the known values as constants.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Animation(pub i8);

impl Animation {
    pub const SWING: Animation = Animation(1);
    pub const HURT: Animation = Animation(2);
    pub const WAKE_UP: Animation = Animation(3);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntityStatus(pub i8);

impl EntityStatus {
    pub const HURT: EntityStatus = EntityStatus(2);
    pub const DEATH: EntityStatus = EntityStatus(3);
    pub const WOLF_SMOKE: EntityStatus = EntityStatus(6);
    pub const WOLF_HEARTS: EntityStatus = EntityStatus(7);
    pub const WOLF_SHAKE: EntityStatus = EntityStatus(8);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dig(pub u8);

impl Dig {
    pub const STARTED: Dig = Dig(0);
    pub const FINISHED: Dig = Dig(2);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Use(pub i8);

impl Use {
    pub const INTERACT: Use = Use(0);
    pub const ATTACK: Use = Use(1);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntityAction(pub i8);

impl EntityAction {
    pub const START_SNEAKING: EntityAction = EntityAction(1);
    pub const STOP_SNEAKING: EntityAction = EntityAction(2);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window(pub i8);

impl Window {
    pub const CHEST: Window = Window(0);
    pub const WORKBENCH: Window = Window(1);
    pub const FURNACE: Window = Window(2);
    pub const DISPENSER: Window = Window(3);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BedState(pub i8);

impl BedState {
    pub const NOT_VALID: BedState = BedState(0);
    pub const RAIN_STARTS: BedState = BedState(1);
    pub const RAIN_STOPS: BedState = BedState(2);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherKind(pub i8);

impl WeatherKind {
    pub const LIGHTNING: WeatherKind = WeatherKind(1);
}

pub const ENTER_BED_STATE: i8 = 0;
pub const IN_AIR_FACE: u8 = 255;

pub const MAX_USERNAME: u16 = 16;
pub const MAX_HANDSHAKE_NAME: u16 = 32;
pub const MAX_CHAT: u16 = 119;
pub const MAX_KICK_REASON: u16 = 100;
pub const MAX_ART_TITLE: u16 = 13;
pub const MAX_WINDOW_TITLE: u16 = 64;
pub const MAX_SIGN_LINE: u16 = 15;
pub const SIGN_LINES: usize = 4;
pub const MAX_WINDOW_SLOTS: i16 = 256;
pub const MAX_EXPLOSION_BLOCKS: i32 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vehicle(pub u8);

impl Vehicle {
    pub const BOAT: Vehicle = Vehicle(1);
    pub const MINECART: Vehicle = Vehicle(10);
    pub const MINECART_CHEST: Vehicle = Vehicle(11);
    pub const MINECART_FURNACE: Vehicle = Vehicle(12);
    pub const PRIMED_TNT: Vehicle = Vehicle(50);
    pub const ARROW: Vehicle = Vehicle(60);
    pub const SNOWBALL: Vehicle = Vehicle(61);
    pub const EGG: Vehicle = Vehicle(62);
    pub const FIREBALL: Vehicle = Vehicle(63);
    pub const FALLING_SAND: Vehicle = Vehicle(70);
    pub const FALLING_GRAVEL: Vehicle = Vehicle(71);
    pub const FISH_HOOK: Vehicle = Vehicle(90);
}

pub const FIREBALL_SPEED_SCALE: f64 = 8000.0;
pub const ITEM_MOTION_SCALE: f64 = 128.0;
pub const VELOCITY_SCALE: f64 = 8000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
}

pub const MAX_METADATA_TEXT: u16 = 64;
pub const METADATA_END: u8 = 127;

/// The kind of a metadata entry (the top three bits of its header).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MetadataKind {
    Byte = 0,
    Short = 1,
    Int = 2,
    Float = 3,
    Text = 4,
    Stack = 5,
    Coords = 6,
}

impl MetadataKind {
    pub fn from_u8(raw: u8) -> Option<MetadataKind> {
        Some(match raw {
            0 => MetadataKind::Byte,
            1 => MetadataKind::Short,
            2 => MetadataKind::Int,
            3 => MetadataKind::Float,
            4 => MetadataKind::Text,
            5 => MetadataKind::Stack,
            6 => MetadataKind::Coords,
            _ => return None,
        })
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MetadataValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Float(f32),
    Text(String),
    Stack(Stack),
    Coords([i32; 3]),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetadataEntry {
    /// Only the low five bits are on the wire.
    pub key: u8,
    pub value: MetadataValue,
}

/// The watched fields attached to an entity, in wire order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metadata {
    pub entries: Vec<MetadataEntry>,
}

impl Metadata {
    pub fn find(&self, key: u8) -> Option<&MetadataValue> {
        self.entries.iter().find(|entry| entry.key == key).map(|entry| &entry.value)
    }

    pub fn byte_at(&self, key: u8) -> Option<i8> {
        match self.find(key)? {
            MetadataValue::Byte(raw) => Some(*raw),
            _ => None,
        }
    }

    pub fn int_at(&self, key: u8) -> Option<i32> {
        match self.find(key)? {
            MetadataValue::Int(raw) => Some(*raw),
            _ => None,
        }
    }

    pub fn text_at(&self, key: u8) -> Option<&str> {
        match self.find(key)? {
            MetadataValue::Text(raw) => Some(raw),
            _ => None,
        }
    }
}

/// A fixed-capacity builder for metadata, mirroring the Zig `Watched` helper.
#[derive(Clone, Debug, Default)]
pub struct Watched {
    entries: Vec<MetadataEntry>,
}

impl Watched {
    pub const MAX_WATCHED: usize = 32;

    pub fn add(&mut self, key: u8, value: MetadataValue) {
        assert!(self.entries.len() < Self::MAX_WATCHED);
        self.entries.push(MetadataEntry { key, value });
    }

    /// The Zig original returns a borrowed view; owning Rust values make this
    /// a clone instead.
    pub fn view(&self) -> Metadata {
        Metadata { entries: self.entries.clone() }
    }
}

/// One packet, tagged by the same discriminant as [`Id`].
#[derive(Clone, Debug, PartialEq)]
pub enum Packet {
    KeepAlive,
    Login {
        protocol_version: i32,
        username: String,
        map_seed: i64,
        dimension: i8,
    },
    Handshake {
        username: String,
    },
    Chat {
        message: String,
    },
    UpdateTime {
        time: i64,
    },
    PlayerInventory {
        entity_id: i32,
        slot: i16,
        item_id: i16,
        damage: i16,
    },
    SpawnPosition {
        x: i32,
        y: i32,
        z: i32,
    },
    UseEntity {
        player_id: i32,
        target_id: i32,
        action: Use,
    },
    UpdateHealth {
        health: i16,
    },
    Respawn {
        dimension: i8,
    },
    Flying {
        on_ground: bool,
    },
    PlayerPosition {
        x: f64,
        y: f64,
        stance: f64,
        z: f64,
        on_ground: bool,
    },
    PlayerLook {
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    },
    PlayerLookMove {
        x: f64,
        y: f64,
        stance: f64,
        z: f64,
        yaw: f32,
        pitch: f32,
        on_ground: bool,
    },
    BlockDig {
        status: Dig,
        x: i32,
        y: u8,
        z: i32,
        face: u8,
    },
    Place {
        x: i32,
        y: u8,
        z: i32,
        face: u8,
        held: Option<Stack>,
    },
    BlockItemSwitch {
        slot: i16,
    },
    Sleep {
        entity_id: i32,
        state: i8,
        x: i32,
        y: i8,
        z: i32,
    },
    Animation {
        entity_id: i32,
        animate: Animation,
    },
    EntityAction {
        entity_id: i32,
        state: EntityAction,
    },
    NamedEntitySpawn {
        entity_id: i32,
        name: String,
        x: i32,
        y: i32,
        z: i32,
        rotation: i8,
        pitch: i8,
        current_item: i16,
    },
    PickupSpawn {
        entity_id: i32,
        item_id: i16,
        count: i8,
        damage: i16,
        x: i32,
        y: i32,
        z: i32,
        rotation: i8,
        pitch: i8,
        roll: i8,
    },
    Collect {
        collected_id: i32,
        collector_id: i32,
    },
    VehicleSpawn {
        entity_id: i32,
        kind: Vehicle,
        x: i32,
        y: i32,
        z: i32,
        thrower_id: i32,
        speed_x: i16,
        speed_y: i16,
        speed_z: i16,
    },
    MobSpawn {
        entity_id: i32,
        kind: u8,
        x: i32,
        y: i32,
        z: i32,
        yaw: i8,
        pitch: i8,
        metadata: Metadata,
    },
    EntityPainting {
        entity_id: i32,
        title: String,
        x: i32,
        y: i32,
        z: i32,
        direction: i32,
    },
    StanceUpdate {
        stride: f32,
        yaw: f32,
        pitch: f32,
        lift: f32,
        on_ground: bool,
        sneaking: bool,
    },
    EntityVelocity {
        entity_id: i32,
        motion_x: i16,
        motion_y: i16,
        motion_z: i16,
    },
    DestroyEntity {
        entity_id: i32,
    },
    Entity {
        entity_id: i32,
    },
    RelEntityMove {
        entity_id: i32,
        dx: i8,
        dy: i8,
        dz: i8,
    },
    EntityLook {
        entity_id: i32,
        yaw: i8,
        pitch: i8,
    },
    RelEntityMoveLook {
        entity_id: i32,
        dx: i8,
        dy: i8,
        dz: i8,
        yaw: i8,
        pitch: i8,
    },
    EntityTeleport {
        entity_id: i32,
        x: i32,
        y: i32,
        z: i32,
        yaw: i8,
        pitch: i8,
    },
    EntityStatus {
        entity_id: i32,
        status: EntityStatus,
    },
    AttachEntity {
        entity_id: i32,
        vehicle_id: i32,
    },
    EntityMetadata {
        entity_id: i32,
        metadata: Metadata,
    },
    PreChunk {
        x: i32,
        z: i32,
        load: bool,
    },
    MapChunk {
        x: i32,
        y: i16,
        z: i32,
        size_x: u8,
        size_y: u8,
        size_z: u8,
        compressed: Vec<u8>,
    },
    MultiBlockChange {
        chunk_x: i32,
        chunk_z: i32,
        coordinates: Vec<i16>,
        types: Vec<u8>,
        metadata: Vec<u8>,
    },
    BlockChange {
        x: i32,
        y: u8,
        z: i32,
        block: u8,
        metadata: u8,
    },
    PlayNoteBlock {
        x: i32,
        y: i16,
        z: i32,
        instrument: u8,
        pitch: u8,
    },
    Explosion {
        x: f64,
        y: f64,
        z: f64,
        radius: f32,
        broken: Vec<[i8; 3]>,
    },
    DoorChange {
        effect: i32,
        x: i32,
        y: i8,
        z: i32,
        data: i32,
    },
    Bed {
        state: BedState,
    },
    Weather {
        entity_id: i32,
        kind: WeatherKind,
        x: i32,
        y: i32,
        z: i32,
    },
    OpenWindow {
        window_id: i8,
        kind: Window,
        title: String,
        slots: i8,
    },
    CloseWindow {
        window_id: i8,
    },
    WindowClick {
        window_id: i8,
        slot: i16,
        right_click: i8,
        action: i16,
        shift: bool,
        held: Option<Stack>,
    },
    SetSlot {
        window_id: i8,
        slot: i16,
        stack: Option<Stack>,
    },
    WindowItems {
        window_id: i8,
        stacks: Vec<Option<Stack>>,
    },
    UpdateProgressbar {
        window_id: i8,
        bar: i16,
        value: i16,
    },
    Transaction {
        window_id: i8,
        action: i16,
        accepted: bool,
    },
    UpdateSign {
        x: i32,
        y: i16,
        z: i32,
        lines: [String; SIGN_LINES],
    },
    MapData {
        kind: i16,
        map_id: i16,
        data: Vec<u8>,
    },
    Statistic {
        stat_id: i32,
        amount: i8,
    },
    KickDisconnect {
        reason: String,
    },
}

impl Packet {
    /// The id this packet is tagged with.
    pub fn id(&self) -> Id {
        match self {
            Packet::KeepAlive => Id::KeepAlive,
            Packet::Login { .. } => Id::Login,
            Packet::Handshake { .. } => Id::Handshake,
            Packet::Chat { .. } => Id::Chat,
            Packet::UpdateTime { .. } => Id::UpdateTime,
            Packet::PlayerInventory { .. } => Id::PlayerInventory,
            Packet::SpawnPosition { .. } => Id::SpawnPosition,
            Packet::UseEntity { .. } => Id::UseEntity,
            Packet::UpdateHealth { .. } => Id::UpdateHealth,
            Packet::Respawn { .. } => Id::Respawn,
            Packet::Flying { .. } => Id::Flying,
            Packet::PlayerPosition { .. } => Id::PlayerPosition,
            Packet::PlayerLook { .. } => Id::PlayerLook,
            Packet::PlayerLookMove { .. } => Id::PlayerLookMove,
            Packet::BlockDig { .. } => Id::BlockDig,
            Packet::Place { .. } => Id::Place,
            Packet::BlockItemSwitch { .. } => Id::BlockItemSwitch,
            Packet::Sleep { .. } => Id::Sleep,
            Packet::Animation { .. } => Id::Animation,
            Packet::EntityAction { .. } => Id::EntityAction,
            Packet::NamedEntitySpawn { .. } => Id::NamedEntitySpawn,
            Packet::PickupSpawn { .. } => Id::PickupSpawn,
            Packet::Collect { .. } => Id::Collect,
            Packet::VehicleSpawn { .. } => Id::VehicleSpawn,
            Packet::MobSpawn { .. } => Id::MobSpawn,
            Packet::EntityPainting { .. } => Id::EntityPainting,
            Packet::StanceUpdate { .. } => Id::StanceUpdate,
            Packet::EntityVelocity { .. } => Id::EntityVelocity,
            Packet::DestroyEntity { .. } => Id::DestroyEntity,
            Packet::Entity { .. } => Id::Entity,
            Packet::RelEntityMove { .. } => Id::RelEntityMove,
            Packet::EntityLook { .. } => Id::EntityLook,
            Packet::RelEntityMoveLook { .. } => Id::RelEntityMoveLook,
            Packet::EntityTeleport { .. } => Id::EntityTeleport,
            Packet::EntityStatus { .. } => Id::EntityStatus,
            Packet::AttachEntity { .. } => Id::AttachEntity,
            Packet::EntityMetadata { .. } => Id::EntityMetadata,
            Packet::PreChunk { .. } => Id::PreChunk,
            Packet::MapChunk { .. } => Id::MapChunk,
            Packet::MultiBlockChange { .. } => Id::MultiBlockChange,
            Packet::BlockChange { .. } => Id::BlockChange,
            Packet::PlayNoteBlock { .. } => Id::PlayNoteBlock,
            Packet::Explosion { .. } => Id::Explosion,
            Packet::DoorChange { .. } => Id::DoorChange,
            Packet::Bed { .. } => Id::Bed,
            Packet::Weather { .. } => Id::Weather,
            Packet::OpenWindow { .. } => Id::OpenWindow,
            Packet::CloseWindow { .. } => Id::CloseWindow,
            Packet::WindowClick { .. } => Id::WindowClick,
            Packet::SetSlot { .. } => Id::SetSlot,
            Packet::WindowItems { .. } => Id::WindowItems,
            Packet::UpdateProgressbar { .. } => Id::UpdateProgressbar,
            Packet::Transaction { .. } => Id::Transaction,
            Packet::UpdateSign { .. } => Id::UpdateSign,
            Packet::MapData { .. } => Id::MapData,
            Packet::Statistic { .. } => Id::Statistic,
            Packet::KickDisconnect { .. } => Id::KickDisconnect,
        }
    }

    /// A vehicle spawn with the optional fields left at their Zig defaults.
    pub fn vehicle_spawn(entity_id: i32, kind: Vehicle, x: i32, y: i32, z: i32) -> Packet {
        Packet::VehicleSpawn {
            entity_id,
            kind,
            x,
            y,
            z,
            thrower_id: 0,
            speed_x: 0,
            speed_y: 0,
            speed_z: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    UnknownPacketId,
    WrongDirection,
    StringTooLong,
    NegativeLength,
    InvalidUtf16,
    InvalidUtf8Text,
    UnknownMetadataType,
    EndOfStream,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            ReadError::UnknownPacketId => "unknown packet id",
            ReadError::WrongDirection => "packet sent in the wrong direction",
            ReadError::StringTooLong => "string too long",
            ReadError::NegativeLength => "negative length",
            ReadError::InvalidUtf16 => "invalid UTF-16 text",
            ReadError::InvalidUtf8Text => "invalid UTF-8 text",
            ReadError::UnknownMetadataType => "unknown metadata type",
            ReadError::EndOfStream => "end of stream",
        };
        f.write_str(message)
    }
}

impl std::error::Error for ReadError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    StringTooLong,
    InvalidUtf8,
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            WriteError::StringTooLong => "string too long",
            WriteError::InvalidUtf8 => "invalid UTF-8 text",
        };
        f.write_str(message)
    }
}

impl std::error::Error for WriteError {}

pub type ReadResult<T> = Result<T, ReadError>;
pub type WriteResult<T> = Result<T, WriteError>;

/// A cursor over a fixed byte slice, the Rust stand-in for `std.Io.Reader`.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Reader { bytes, pos: 0 }
    }

    /// Bytes consumed so far.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Bytes left unread.
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn take(&mut self, length: usize) -> ReadResult<&'a [u8]> {
        let end = self.pos.checked_add(length).ok_or(ReadError::EndOfStream)?;
        if end > self.bytes.len() {
            return Err(ReadError::EndOfStream);
        }
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn take_array<const N: usize>(&mut self) -> ReadResult<[u8; N]> {
        let slice = self.take(N)?;
        let mut out = [0u8; N];
        out.copy_from_slice(slice);
        Ok(out)
    }

    pub fn read_slice_all(&mut self, out: &mut [u8]) -> ReadResult<()> {
        out.copy_from_slice(self.take(out.len())?);
        Ok(())
    }

    pub fn take_u8(&mut self) -> ReadResult<u8> {
        Ok(self.take_array::<1>()?[0])
    }

    pub fn take_i8(&mut self) -> ReadResult<i8> {
        Ok(self.take_u8()? as i8)
    }

    pub fn take_u16(&mut self) -> ReadResult<u16> {
        Ok(u16::from_be_bytes(self.take_array()?))
    }

    pub fn take_i16(&mut self) -> ReadResult<i16> {
        Ok(i16::from_be_bytes(self.take_array()?))
    }

    pub fn take_u32(&mut self) -> ReadResult<u32> {
        Ok(u32::from_be_bytes(self.take_array()?))
    }

    pub fn take_i32(&mut self) -> ReadResult<i32> {
        Ok(i32::from_be_bytes(self.take_array()?))
    }

    pub fn take_u64(&mut self) -> ReadResult<u64> {
        Ok(u64::from_be_bytes(self.take_array()?))
    }

    pub fn take_i64(&mut self) -> ReadResult<i64> {
        Ok(i64::from_be_bytes(self.take_array()?))
    }
}

/// An append-only big-endian byte sink, the Rust stand-in for `std.Io.Writer`.
#[derive(Clone, Debug, Default)]
pub struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Writer { bytes: Vec::new() }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn write_all(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub fn write_u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    pub fn write_i8(&mut self, value: i8) {
        self.write_u8(value as u8);
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_all(&value.to_be_bytes());
    }

    pub fn write_i16(&mut self, value: i16) {
        self.write_u16(value as u16);
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_all(&value.to_be_bytes());
    }

    pub fn write_i32(&mut self, value: i32) {
        self.write_u32(value as u32);
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_all(&value.to_be_bytes());
    }

    pub fn write_i64(&mut self, value: i64) {
        self.write_u64(value as u64);
    }
}

fn read_string(r: &mut Reader<'_>, limit: u16) -> ReadResult<String> {
    let length = r.take_i16()?;
    if length < 0 {
        return Err(ReadError::NegativeLength);
    }
    let length = length as u16;
    if length > limit {
        return Err(ReadError::StringTooLong);
    }

    let mut units = Vec::with_capacity(length as usize);
    for _ in 0..length {
        units.push(r.take_u16()?);
    }

    String::from_utf16(&units).map_err(|_| ReadError::InvalidUtf16)
}

fn write_string(w: &mut Writer, text: &str, limit: u16) -> WriteResult<()> {
    // A Rust `&str` is always valid UTF-8, so `WriteError::InvalidUtf8` can
    // never be produced here; it stays in the error type for parity.
    let length = text.encode_utf16().count();
    if length > limit as usize {
        return Err(WriteError::StringTooLong);
    }

    w.write_i16(length as i16);
    for unit in text.encode_utf16() {
        w.write_u16(unit);
    }
    Ok(())
}

fn read_utf8(r: &mut Reader<'_>, limit: u16) -> ReadResult<String> {
    let length = r.take_u16()?;
    if length > limit {
        return Err(ReadError::StringTooLong);
    }

    let text = r.take(length as usize)?;
    std::str::from_utf8(text).map(str::to_owned).map_err(|_| ReadError::InvalidUtf8Text)
}

fn write_utf8(w: &mut Writer, text: &str, limit: u16) -> WriteResult<()> {
    if text.len() > limit as usize {
        return Err(WriteError::StringTooLong);
    }
    w.write_u16(text.len() as u16);
    w.write_all(text.as_bytes());
    Ok(())
}

fn read_stack(r: &mut Reader<'_>) -> ReadResult<Option<Stack>> {
    let item_id = r.take_i16()?;
    if item_id < 0 {
        return Ok(None);
    }
    Ok(Some(Stack {
        id: item_id,
        count: r.take_i8()?,
        damage: r.take_i16()?,
    }))
}

fn write_stack(w: &mut Writer, held: Option<Stack>) {
    let Some(stack) = held else {
        w.write_i16(-1);
        return;
    };
    w.write_i16(stack.id);
    w.write_i8(stack.count);
    w.write_i16(stack.damage);
}

fn read_metadata(r: &mut Reader<'_>) -> ReadResult<Metadata> {
    let mut entries = Vec::new();

    loop {
        let header = r.take_u8()?;
        if header == METADATA_END {
            break;
        }

        let kind = MetadataKind::from_u8(header >> 5).ok_or(ReadError::UnknownMetadataType)?;
        let key = header & 0x1f;

        let value = match kind {
            MetadataKind::Byte => MetadataValue::Byte(r.take_i8()?),
            MetadataKind::Short => MetadataValue::Short(r.take_i16()?),
            MetadataKind::Int => MetadataValue::Int(r.take_i32()?),
            MetadataKind::Float => MetadataValue::Float(f32::from_bits(r.take_u32()?)),
            MetadataKind::Text => MetadataValue::Text(read_string(r, MAX_METADATA_TEXT)?),
            MetadataKind::Stack => MetadataValue::Stack(Stack {
                id: r.take_i16()?,
                count: r.take_i8()?,
                damage: r.take_i16()?,
            }),
            MetadataKind::Coords => {
                MetadataValue::Coords([r.take_i32()?, r.take_i32()?, r.take_i32()?])
            }
        };

        entries.push(MetadataEntry { key, value });
    }

    Ok(Metadata { entries })
}

fn write_metadata(w: &mut Writer, metadata: &Metadata) -> WriteResult<()> {
    for entry in &metadata.entries {
        let kind = match entry.value {
            MetadataValue::Byte(_) => MetadataKind::Byte,
            MetadataValue::Short(_) => MetadataKind::Short,
            MetadataValue::Int(_) => MetadataKind::Int,
            MetadataValue::Float(_) => MetadataKind::Float,
            MetadataValue::Text(_) => MetadataKind::Text,
            MetadataValue::Stack(_) => MetadataKind::Stack,
            MetadataValue::Coords(_) => MetadataKind::Coords,
        };
        w.write_u8((kind.as_u8() << 5) | (entry.key & 0x1f));
        match &entry.value {
            MetadataValue::Byte(raw) => w.write_i8(*raw),
            MetadataValue::Short(raw) => w.write_i16(*raw),
            MetadataValue::Int(raw) => w.write_i32(*raw),
            MetadataValue::Float(raw) => w.write_u32(raw.to_bits()),
            MetadataValue::Text(raw) => write_string(w, raw, MAX_METADATA_TEXT)?,
            MetadataValue::Stack(raw) => {
                w.write_i16(raw.id);
                w.write_i8(raw.count);
                w.write_i16(raw.damage);
            }
            MetadataValue::Coords(raw) => {
                for axis in raw {
                    w.write_i32(*axis);
                }
            }
        }
    }
    w.write_u8(METADATA_END);
    Ok(())
}

fn take_bytes(r: &mut Reader<'_>, length: usize) -> ReadResult<Vec<u8>> {
    let mut buffer = vec![0u8; length];
    r.read_slice_all(&mut buffer)?;
    Ok(buffer)
}

pub fn read_id(r: &mut Reader<'_>) -> ReadResult<Id> {
    let raw = r.take_u8()?;
    Id::from_u8(raw).ok_or(ReadError::UnknownPacketId)
}

pub fn read(r: &mut Reader<'_>, from_client: bool) -> ReadResult<Packet> {
    let packet_id = read_id(r)?;
    let allowed = direction(packet_id);
    if from_client && !allowed.to_server {
        return Err(ReadError::WrongDirection);
    }
    if !from_client && !allowed.to_client {
        return Err(ReadError::WrongDirection);
    }
    read_body(r, packet_id)
}

/// Reads as many whole packets as `bytes` holds and appends them to `out`.
///
/// Returns how many bytes were consumed; a trailing partial packet is left
/// unconsumed.
pub fn drain(bytes: &[u8], from_client: bool, out: &mut Vec<Packet>) -> ReadResult<usize> {
    let mut reader = Reader::new(bytes);
    let mut consumed = 0;

    loop {
        match read(&mut reader, from_client) {
            Ok(message) => {
                out.push(message);
                consumed = reader.position();
            }
            Err(ReadError::EndOfStream) => return Ok(consumed),
            Err(other) => return Err(other),
        }
    }
}

pub fn read_body(r: &mut Reader<'_>, packet_id: Id) -> ReadResult<Packet> {
    match packet_id {
        Id::KeepAlive => Ok(Packet::KeepAlive),
        Id::Login => {
            let protocol_version = r.take_i32()?;
            let username = read_string(r, MAX_USERNAME)?;
            let map_seed = r.take_i64()?;
            let dimension = r.take_i8()?;
            Ok(Packet::Login { protocol_version, username, map_seed, dimension })
        }
        Id::Handshake => Ok(Packet::Handshake { username: read_string(r, MAX_HANDSHAKE_NAME)? }),
        Id::Chat => Ok(Packet::Chat { message: read_string(r, MAX_CHAT)? }),
        Id::UpdateTime => Ok(Packet::UpdateTime { time: r.take_i64()? }),
        Id::SpawnPosition => {
            Ok(Packet::SpawnPosition { x: r.take_i32()?, y: r.take_i32()?, z: r.take_i32()? })
        }
        Id::UpdateHealth => Ok(Packet::UpdateHealth { health: r.take_i16()? }),
        Id::Respawn => Ok(Packet::Respawn { dimension: r.take_i8()? }),
        Id::Flying => Ok(Packet::Flying { on_ground: r.take_u8()? != 0 }),
        Id::PlayerPosition => Ok(Packet::PlayerPosition {
            x: f64::from_bits(r.take_u64()?),
            y: f64::from_bits(r.take_u64()?),
            stance: f64::from_bits(r.take_u64()?),
            z: f64::from_bits(r.take_u64()?),
            on_ground: r.take_u8()? != 0,
        }),
        Id::PlayerLook => Ok(Packet::PlayerLook {
            yaw: f32::from_bits(r.take_u32()?),
            pitch: f32::from_bits(r.take_u32()?),
            on_ground: r.take_u8()? != 0,
        }),
        Id::PlayerLookMove => Ok(Packet::PlayerLookMove {
            x: f64::from_bits(r.take_u64()?),
            y: f64::from_bits(r.take_u64()?),
            stance: f64::from_bits(r.take_u64()?),
            z: f64::from_bits(r.take_u64()?),
            yaw: f32::from_bits(r.take_u32()?),
            pitch: f32::from_bits(r.take_u32()?),
            on_ground: r.take_u8()? != 0,
        }),
        Id::BlockDig => Ok(Packet::BlockDig {
            status: Dig(r.take_u8()?),
            x: r.take_i32()?,
            y: r.take_u8()?,
            z: r.take_i32()?,
            face: r.take_u8()?,
        }),
        Id::Place => Ok(Packet::Place {
            x: r.take_i32()?,
            y: r.take_u8()?,
            z: r.take_i32()?,
            face: r.take_u8()?,
            held: read_stack(r)?,
        }),
        Id::BlockItemSwitch => Ok(Packet::BlockItemSwitch { slot: r.take_i16()? }),
        Id::Animation => Ok(Packet::Animation {
            entity_id: r.take_i32()?,
            animate: Animation(r.take_i8()?),
        }),
        Id::NamedEntitySpawn => {
            let entity_id = r.take_i32()?;
            let name = read_string(r, MAX_USERNAME)?;
            Ok(Packet::NamedEntitySpawn {
                entity_id,
                name,
                x: r.take_i32()?,
                y: r.take_i32()?,
                z: r.take_i32()?,
                rotation: r.take_i8()?,
                pitch: r.take_i8()?,
                current_item: r.take_i16()?,
            })
        }
        Id::MobSpawn => {
            let entity_id = r.take_i32()?;
            let kind = r.take_u8()?;
            let x = r.take_i32()?;
            let y = r.take_i32()?;
            let z = r.take_i32()?;
            let yaw = r.take_i8()?;
            let pitch = r.take_i8()?;
            Ok(Packet::MobSpawn {
                entity_id,
                kind,
                x,
                y,
                z,
                yaw,
                pitch,
                metadata: read_metadata(r)?,
            })
        }
        Id::DestroyEntity => Ok(Packet::DestroyEntity { entity_id: r.take_i32()? }),
        Id::Entity => Ok(Packet::Entity { entity_id: r.take_i32()? }),
        Id::RelEntityMove => Ok(Packet::RelEntityMove {
            entity_id: r.take_i32()?,
            dx: r.take_i8()?,
            dy: r.take_i8()?,
            dz: r.take_i8()?,
        }),
        Id::EntityLook => Ok(Packet::EntityLook {
            entity_id: r.take_i32()?,
            yaw: r.take_i8()?,
            pitch: r.take_i8()?,
        }),
        Id::RelEntityMoveLook => Ok(Packet::RelEntityMoveLook {
            entity_id: r.take_i32()?,
            dx: r.take_i8()?,
            dy: r.take_i8()?,
            dz: r.take_i8()?,
            yaw: r.take_i8()?,
            pitch: r.take_i8()?,
        }),
        Id::EntityTeleport => Ok(Packet::EntityTeleport {
            entity_id: r.take_i32()?,
            x: r.take_i32()?,
            y: r.take_i32()?,
            z: r.take_i32()?,
            yaw: r.take_i8()?,
            pitch: r.take_i8()?,
        }),
        Id::EntityMetadata => {
            let entity_id = r.take_i32()?;
            Ok(Packet::EntityMetadata { entity_id, metadata: read_metadata(r)? })
        }
        Id::PreChunk => Ok(Packet::PreChunk {
            x: r.take_i32()?,
            z: r.take_i32()?,
            load: r.take_u8()? != 0,
        }),
        Id::MapChunk => {
            let x = r.take_i32()?;
            let y = r.take_i16()?;
            let z = r.take_i32()?;
            let size_x = u16::from(r.take_u8()?) + 1;
            let size_y = u16::from(r.take_u8()?) + 1;
            let size_z = u16::from(r.take_u8()?) + 1;
            let length = r.take_i32()?;
            if length < 0 {
                return Err(ReadError::NegativeLength);
            }
            // The Zig original `@intCast`s these into `u8` fields, which
            // safety-checks in debug builds; a wire byte of 255 panics there.
            let size_x = u8::try_from(size_x).expect("chunk size does not fit in u8");
            let size_y = u8::try_from(size_y).expect("chunk size does not fit in u8");
            let size_z = u8::try_from(size_z).expect("chunk size does not fit in u8");
            Ok(Packet::MapChunk {
                x,
                y,
                z,
                size_x,
                size_y,
                size_z,
                compressed: take_bytes(r, length as usize)?,
            })
        }
        Id::MultiBlockChange => {
            let chunk_x = r.take_i32()?;
            let chunk_z = r.take_i32()?;
            let count = r.take_i16()? as u16;

            let mut coordinates = Vec::with_capacity(count as usize);
            for _ in 0..count {
                coordinates.push(r.take_i16()?);
            }

            let types = take_bytes(r, count as usize)?;
            let metadata = take_bytes(r, count as usize)?;

            Ok(Packet::MultiBlockChange { chunk_x, chunk_z, coordinates, types, metadata })
        }
        Id::BlockChange => Ok(Packet::BlockChange {
            x: r.take_i32()?,
            y: r.take_u8()?,
            z: r.take_i32()?,
            block: r.take_u8()?,
            metadata: r.take_u8()?,
        }),
        Id::PlayerInventory => Ok(Packet::PlayerInventory {
            entity_id: r.take_i32()?,
            slot: r.take_i16()?,
            item_id: r.take_i16()?,
            damage: r.take_i16()?,
        }),
        Id::UseEntity => Ok(Packet::UseEntity {
            player_id: r.take_i32()?,
            target_id: r.take_i32()?,
            action: Use(r.take_i8()?),
        }),
        Id::Sleep => Ok(Packet::Sleep {
            entity_id: r.take_i32()?,
            state: r.take_i8()?,
            x: r.take_i32()?,
            y: r.take_i8()?,
            z: r.take_i32()?,
        }),
        Id::EntityAction => Ok(Packet::EntityAction {
            entity_id: r.take_i32()?,
            state: EntityAction(r.take_i8()?),
        }),
        Id::PickupSpawn => Ok(Packet::PickupSpawn {
            entity_id: r.take_i32()?,
            item_id: r.take_i16()?,
            count: r.take_i8()?,
            damage: r.take_i16()?,
            x: r.take_i32()?,
            y: r.take_i32()?,
            z: r.take_i32()?,
            rotation: r.take_i8()?,
            pitch: r.take_i8()?,
            roll: r.take_i8()?,
        }),
        Id::Collect => Ok(Packet::Collect {
            collected_id: r.take_i32()?,
            collector_id: r.take_i32()?,
        }),
        Id::VehicleSpawn => {
            let entity_id = r.take_i32()?;
            let kind = Vehicle(r.take_u8()?);
            let x = r.take_i32()?;
            let y = r.take_i32()?;
            let z = r.take_i32()?;
            let thrower_id = r.take_i32()?;
            let mut speed_x = 0;
            let mut speed_y = 0;
            let mut speed_z = 0;
            if thrower_id > 0 {
                speed_x = r.take_i16()?;
                speed_y = r.take_i16()?;
                speed_z = r.take_i16()?;
            }
            Ok(Packet::VehicleSpawn {
                entity_id,
                kind,
                x,
                y,
                z,
                thrower_id,
                speed_x,
                speed_y,
                speed_z,
            })
        }
        Id::EntityPainting => {
            let entity_id = r.take_i32()?;
            let title = read_string(r, MAX_ART_TITLE)?;
            Ok(Packet::EntityPainting {
                entity_id,
                title,
                x: r.take_i32()?,
                y: r.take_i32()?,
                z: r.take_i32()?,
                direction: r.take_i32()?,
            })
        }
        Id::StanceUpdate => Ok(Packet::StanceUpdate {
            stride: f32::from_bits(r.take_u32()?),
            yaw: f32::from_bits(r.take_u32()?),
            pitch: f32::from_bits(r.take_u32()?),
            lift: f32::from_bits(r.take_u32()?),
            on_ground: r.take_u8()? != 0,
            sneaking: r.take_u8()? != 0,
        }),
        Id::EntityVelocity => Ok(Packet::EntityVelocity {
            entity_id: r.take_i32()?,
            motion_x: r.take_i16()?,
            motion_y: r.take_i16()?,
            motion_z: r.take_i16()?,
        }),
        Id::EntityStatus => Ok(Packet::EntityStatus {
            entity_id: r.take_i32()?,
            status: EntityStatus(r.take_i8()?),
        }),
        Id::AttachEntity => Ok(Packet::AttachEntity {
            entity_id: r.take_i32()?,
            vehicle_id: r.take_i32()?,
        }),
        Id::PlayNoteBlock => Ok(Packet::PlayNoteBlock {
            x: r.take_i32()?,
            y: r.take_i16()?,
            z: r.take_i32()?,
            instrument: r.take_u8()?,
            pitch: r.take_u8()?,
        }),
        Id::Explosion => {
            let x = f64::from_bits(r.take_u64()?);
            let y = f64::from_bits(r.take_u64()?);
            let z = f64::from_bits(r.take_u64()?);
            let radius = f32::from_bits(r.take_u32()?);
            let count = r.take_i32()?;
            if count < 0 {
                return Err(ReadError::NegativeLength);
            }
            if count > MAX_EXPLOSION_BLOCKS {
                return Err(ReadError::StringTooLong);
            }

            let mut broken = Vec::with_capacity(count as usize);
            for _ in 0..count {
                broken.push([r.take_i8()?, r.take_i8()?, r.take_i8()?]);
            }
            Ok(Packet::Explosion { x, y, z, radius, broken })
        }
        Id::DoorChange => Ok(Packet::DoorChange {
            effect: r.take_i32()?,
            x: r.take_i32()?,
            y: r.take_i8()?,
            z: r.take_i32()?,
            data: r.take_i32()?,
        }),
        Id::Bed => Ok(Packet::Bed { state: BedState(r.take_i8()?) }),
        Id::Weather => Ok(Packet::Weather {
            entity_id: r.take_i32()?,
            kind: WeatherKind(r.take_i8()?),
            x: r.take_i32()?,
            y: r.take_i32()?,
            z: r.take_i32()?,
        }),
        Id::OpenWindow => {
            let window_id = r.take_i8()?;
            let kind = Window(r.take_i8()?);
            let title = read_utf8(r, MAX_WINDOW_TITLE)?;
            let slots = r.take_i8()?;
            Ok(Packet::OpenWindow { window_id, kind, title, slots })
        }
        Id::CloseWindow => Ok(Packet::CloseWindow { window_id: r.take_i8()? }),
        Id::WindowClick => Ok(Packet::WindowClick {
            window_id: r.take_i8()?,
            slot: r.take_i16()?,
            right_click: r.take_i8()?,
            action: r.take_i16()?,
            shift: r.take_u8()? != 0,
            held: read_stack(r)?,
        }),
        Id::SetSlot => Ok(Packet::SetSlot {
            window_id: r.take_i8()?,
            slot: r.take_i16()?,
            stack: read_stack(r)?,
        }),
        Id::WindowItems => {
            let window_id = r.take_i8()?;
            let count = r.take_i16()?;
            if count < 0 {
                return Err(ReadError::NegativeLength);
            }
            if count > MAX_WINDOW_SLOTS {
                return Err(ReadError::StringTooLong);
            }

            let mut stacks = Vec::with_capacity(count as usize);
            for _ in 0..count {
                stacks.push(read_stack(r)?);
            }
            Ok(Packet::WindowItems { window_id, stacks })
        }
        Id::UpdateProgressbar => Ok(Packet::UpdateProgressbar {
            window_id: r.take_i8()?,
            bar: r.take_i16()?,
            value: r.take_i16()?,
        }),
        Id::Transaction => Ok(Packet::Transaction {
            window_id: r.take_i8()?,
            action: r.take_i16()?,
            accepted: r.take_u8()? != 0,
        }),
        Id::UpdateSign => {
            let x = r.take_i32()?;
            let y = r.take_i16()?;
            let z = r.take_i32()?;

            let mut lines: [String; SIGN_LINES] = std::array::from_fn(|_| String::new());
            for line in &mut lines {
                *line = read_string(r, MAX_SIGN_LINE)?;
            }
            Ok(Packet::UpdateSign { x, y, z, lines })
        }
        Id::MapData => {
            let kind = r.take_i16()?;
            let map_id = r.take_i16()?;
            let length = r.take_u8()?;
            let data = take_bytes(r, length as usize)?;
            Ok(Packet::MapData { kind, map_id, data })
        }
        Id::Statistic => Ok(Packet::Statistic { stat_id: r.take_i32()?, amount: r.take_i8()? }),
        Id::KickDisconnect => {
            Ok(Packet::KickDisconnect { reason: read_string(r, MAX_KICK_REASON)? })
        }
    }
}

pub fn write(w: &mut Writer, packet: &Packet) -> WriteResult<()> {
    w.write_u8(packet.id().as_u8());
    match packet {
        Packet::KeepAlive => {}
        Packet::Login { protocol_version, username, map_seed, dimension } => {
            w.write_i32(*protocol_version);
            write_string(w, username, MAX_USERNAME)?;
            w.write_i64(*map_seed);
            w.write_i8(*dimension);
        }
        Packet::Handshake { username } => write_string(w, username, MAX_HANDSHAKE_NAME)?,
        Packet::Chat { message } => write_string(w, message, MAX_CHAT)?,
        Packet::UpdateTime { time } => w.write_i64(*time),
        Packet::SpawnPosition { x, y, z } => {
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
        }
        Packet::UpdateHealth { health } => w.write_i16(*health),
        Packet::Respawn { dimension } => w.write_i8(*dimension),
        Packet::Flying { on_ground } => w.write_u8(u8::from(*on_ground)),
        Packet::PlayerPosition { x, y, stance, z, on_ground } => {
            w.write_u64(x.to_bits());
            w.write_u64(y.to_bits());
            w.write_u64(stance.to_bits());
            w.write_u64(z.to_bits());
            w.write_u8(u8::from(*on_ground));
        }
        Packet::PlayerLook { yaw, pitch, on_ground } => {
            w.write_u32(yaw.to_bits());
            w.write_u32(pitch.to_bits());
            w.write_u8(u8::from(*on_ground));
        }
        Packet::PlayerLookMove { x, y, stance, z, yaw, pitch, on_ground } => {
            w.write_u64(x.to_bits());
            w.write_u64(y.to_bits());
            w.write_u64(stance.to_bits());
            w.write_u64(z.to_bits());
            w.write_u32(yaw.to_bits());
            w.write_u32(pitch.to_bits());
            w.write_u8(u8::from(*on_ground));
        }
        Packet::BlockDig { status, x, y, z, face } => {
            w.write_u8(status.0);
            w.write_i32(*x);
            w.write_u8(*y);
            w.write_i32(*z);
            w.write_u8(*face);
        }
        Packet::Place { x, y, z, face, held } => {
            w.write_i32(*x);
            w.write_u8(*y);
            w.write_i32(*z);
            w.write_u8(*face);
            write_stack(w, *held);
        }
        Packet::BlockItemSwitch { slot } => w.write_i16(*slot),
        Packet::Animation { entity_id, animate } => {
            w.write_i32(*entity_id);
            w.write_i8(animate.0);
        }
        Packet::NamedEntitySpawn {
            entity_id,
            name,
            x,
            y,
            z,
            rotation,
            pitch,
            current_item,
        } => {
            w.write_i32(*entity_id);
            write_string(w, name, MAX_USERNAME)?;
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
            w.write_i8(*rotation);
            w.write_i8(*pitch);
            w.write_i16(*current_item);
        }
        Packet::MobSpawn { entity_id, kind, x, y, z, yaw, pitch, metadata } => {
            w.write_i32(*entity_id);
            w.write_u8(*kind);
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
            w.write_i8(*yaw);
            w.write_i8(*pitch);
            write_metadata(w, metadata)?;
        }
        Packet::DestroyEntity { entity_id } => w.write_i32(*entity_id),
        Packet::Entity { entity_id } => w.write_i32(*entity_id),
        Packet::RelEntityMove { entity_id, dx, dy, dz } => {
            w.write_i32(*entity_id);
            w.write_i8(*dx);
            w.write_i8(*dy);
            w.write_i8(*dz);
        }
        Packet::EntityLook { entity_id, yaw, pitch } => {
            w.write_i32(*entity_id);
            w.write_i8(*yaw);
            w.write_i8(*pitch);
        }
        Packet::RelEntityMoveLook { entity_id, dx, dy, dz, yaw, pitch } => {
            w.write_i32(*entity_id);
            w.write_i8(*dx);
            w.write_i8(*dy);
            w.write_i8(*dz);
            w.write_i8(*yaw);
            w.write_i8(*pitch);
        }
        Packet::EntityTeleport { entity_id, x, y, z, yaw, pitch } => {
            w.write_i32(*entity_id);
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
            w.write_i8(*yaw);
            w.write_i8(*pitch);
        }
        Packet::EntityMetadata { entity_id, metadata } => {
            w.write_i32(*entity_id);
            write_metadata(w, metadata)?;
        }
        Packet::PreChunk { x, z, load } => {
            w.write_i32(*x);
            w.write_i32(*z);
            w.write_u8(u8::from(*load));
        }
        Packet::MapChunk { x, y, z, size_x, size_y, size_z, compressed } => {
            w.write_i32(*x);
            w.write_i16(*y);
            w.write_i32(*z);
            w.write_u8(size_x - 1);
            w.write_u8(size_y - 1);
            w.write_u8(size_z - 1);
            w.write_i32(i32::try_from(compressed.len()).expect("chunk payload too long"));
            w.write_all(compressed);
        }
        Packet::MultiBlockChange { chunk_x, chunk_z, coordinates, types, metadata } => {
            w.write_i32(*chunk_x);
            w.write_i32(*chunk_z);
            let count = u16::try_from(coordinates.len()).expect("too many block changes");
            w.write_i16(count as i16);
            for coordinate in coordinates {
                w.write_i16(*coordinate);
            }
            w.write_all(types);
            w.write_all(metadata);
        }
        Packet::BlockChange { x, y, z, block, metadata } => {
            w.write_i32(*x);
            w.write_u8(*y);
            w.write_i32(*z);
            w.write_u8(*block);
            w.write_u8(*metadata);
        }
        Packet::PlayerInventory { entity_id, slot, item_id, damage } => {
            w.write_i32(*entity_id);
            w.write_i16(*slot);
            w.write_i16(*item_id);
            w.write_i16(*damage);
        }
        Packet::UseEntity { player_id, target_id, action } => {
            w.write_i32(*player_id);
            w.write_i32(*target_id);
            w.write_i8(action.0);
        }
        Packet::Sleep { entity_id, state, x, y, z } => {
            w.write_i32(*entity_id);
            w.write_i8(*state);
            w.write_i32(*x);
            w.write_i8(*y);
            w.write_i32(*z);
        }
        Packet::EntityAction { entity_id, state } => {
            w.write_i32(*entity_id);
            w.write_i8(state.0);
        }
        Packet::PickupSpawn {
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
        } => {
            w.write_i32(*entity_id);
            w.write_i16(*item_id);
            w.write_i8(*count);
            w.write_i16(*damage);
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
            w.write_i8(*rotation);
            w.write_i8(*pitch);
            w.write_i8(*roll);
        }
        Packet::Collect { collected_id, collector_id } => {
            w.write_i32(*collected_id);
            w.write_i32(*collector_id);
        }
        Packet::VehicleSpawn {
            entity_id,
            kind,
            x,
            y,
            z,
            thrower_id,
            speed_x,
            speed_y,
            speed_z,
        } => {
            w.write_i32(*entity_id);
            w.write_u8(kind.0);
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
            w.write_i32(*thrower_id);
            if *thrower_id > 0 {
                w.write_i16(*speed_x);
                w.write_i16(*speed_y);
                w.write_i16(*speed_z);
            }
        }
        Packet::EntityPainting { entity_id, title, x, y, z, direction } => {
            w.write_i32(*entity_id);
            write_string(w, title, MAX_ART_TITLE)?;
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
            w.write_i32(*direction);
        }
        Packet::StanceUpdate { stride, yaw, pitch, lift, on_ground, sneaking } => {
            w.write_u32(stride.to_bits());
            w.write_u32(yaw.to_bits());
            w.write_u32(pitch.to_bits());
            w.write_u32(lift.to_bits());
            w.write_u8(u8::from(*on_ground));
            w.write_u8(u8::from(*sneaking));
        }
        Packet::EntityVelocity { entity_id, motion_x, motion_y, motion_z } => {
            w.write_i32(*entity_id);
            w.write_i16(*motion_x);
            w.write_i16(*motion_y);
            w.write_i16(*motion_z);
        }
        Packet::EntityStatus { entity_id, status } => {
            w.write_i32(*entity_id);
            w.write_i8(status.0);
        }
        Packet::AttachEntity { entity_id, vehicle_id } => {
            w.write_i32(*entity_id);
            w.write_i32(*vehicle_id);
        }
        Packet::PlayNoteBlock { x, y, z, instrument, pitch } => {
            w.write_i32(*x);
            w.write_i16(*y);
            w.write_i32(*z);
            w.write_u8(*instrument);
            w.write_u8(*pitch);
        }
        Packet::Explosion { x, y, z, radius, broken } => {
            w.write_u64(x.to_bits());
            w.write_u64(y.to_bits());
            w.write_u64(z.to_bits());
            w.write_u32(radius.to_bits());
            w.write_i32(i32::try_from(broken.len()).expect("too many broken blocks"));
            for offset in broken {
                w.write_i8(offset[0]);
                w.write_i8(offset[1]);
                w.write_i8(offset[2]);
            }
        }
        Packet::DoorChange { effect, x, y, z, data } => {
            w.write_i32(*effect);
            w.write_i32(*x);
            w.write_i8(*y);
            w.write_i32(*z);
            w.write_i32(*data);
        }
        Packet::Bed { state } => w.write_i8(state.0),
        Packet::Weather { entity_id, kind, x, y, z } => {
            w.write_i32(*entity_id);
            w.write_i8(kind.0);
            w.write_i32(*x);
            w.write_i32(*y);
            w.write_i32(*z);
        }
        Packet::OpenWindow { window_id, kind, title, slots } => {
            w.write_i8(*window_id);
            w.write_i8(kind.0);
            write_utf8(w, title, MAX_WINDOW_TITLE)?;
            w.write_i8(*slots);
        }
        Packet::CloseWindow { window_id } => w.write_i8(*window_id),
        Packet::WindowClick { window_id, slot, right_click, action, shift, held } => {
            w.write_i8(*window_id);
            w.write_i16(*slot);
            w.write_i8(*right_click);
            w.write_i16(*action);
            w.write_u8(u8::from(*shift));
            write_stack(w, *held);
        }
        Packet::SetSlot { window_id, slot, stack } => {
            w.write_i8(*window_id);
            w.write_i16(*slot);
            write_stack(w, *stack);
        }
        Packet::WindowItems { window_id, stacks } => {
            w.write_i8(*window_id);
            w.write_i16(i16::try_from(stacks.len()).expect("too many window slots"));
            for slot in stacks {
                write_stack(w, *slot);
            }
        }
        Packet::UpdateProgressbar { window_id, bar, value } => {
            w.write_i8(*window_id);
            w.write_i16(*bar);
            w.write_i16(*value);
        }
        Packet::Transaction { window_id, action, accepted } => {
            w.write_i8(*window_id);
            w.write_i16(*action);
            w.write_u8(u8::from(*accepted));
        }
        Packet::UpdateSign { x, y, z, lines } => {
            w.write_i32(*x);
            w.write_i16(*y);
            w.write_i32(*z);
            for line in lines {
                write_string(w, line, MAX_SIGN_LINE)?;
            }
        }
        Packet::MapData { kind, map_id, data } => {
            w.write_i16(*kind);
            w.write_i16(*map_id);
            w.write_u8(u8::try_from(data.len()).expect("map data too long"));
            w.write_all(data);
        }
        Packet::Statistic { stat_id, amount } => {
            w.write_i32(*stat_id);
            w.write_i8(*amount);
        }
        Packet::KickDisconnect { reason } => write_string(w, reason, MAX_KICK_REASON)?,
    }
    Ok(())
}

pub fn encode_alloc(packet: &Packet) -> WriteResult<Vec<u8>> {
    let mut writer = Writer::new();
    write(&mut writer, packet)?;
    Ok(writer.into_bytes())
}

pub fn decode(bytes: &[u8], from_client: bool) -> ReadResult<Packet> {
    let mut reader = Reader::new(bytes);
    read(&mut reader, from_client)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Golden {
        hex: &'static str,
        packet: Packet,
    }

    fn metadata(entries: Vec<MetadataEntry>) -> Metadata {
        Metadata { entries }
    }

    fn entry(key: u8, value: MetadataValue) -> MetadataEntry {
        MetadataEntry { key, value }
    }

    fn from_hex(hex: &str) -> Vec<u8> {
        let bytes = hex.as_bytes();
        assert_eq!(bytes.len() % 2, 0, "odd hex length");
        (0..bytes.len() / 2)
            .map(|index| {
                let pair = std::str::from_utf8(&bytes[index * 2..][..2]).unwrap();
                u8::from_str_radix(pair, 16).unwrap()
            })
            .collect()
    }

    fn golden() -> Vec<Golden> {
        vec![
            Golden { hex: "00", packet: Packet::KeepAlive },
            Golden {
                hex: "010000000e0005004e006f0074006300681122334455667788ff",
                packet: Packet::Login {
                    protocol_version: 14,
                    username: "Notch".to_string(),
                    map_seed: 0x1122334455667788,
                    dimension: -1,
                },
            },
            Golden {
                hex: "0200060050006c0061007900650072",
                packet: Packet::Handshake { username: "Player".to_string() },
            },
            Golden {
                hex: "03000d00680065006c006c006f002000e900200077006f0072006c0064",
                packet: Packet::Chat { message: "hello é world".to_string() },
            },
            Golden {
                hex: "040000011f71fb04cb",
                packet: Packet::UpdateTime { time: 1234567890123 },
            },
            Golden {
                hex: "06fffffff0000000400000012c",
                packet: Packet::SpawnPosition { x: -16, y: 64, z: 300 },
            },
            Golden { hex: "080011", packet: Packet::UpdateHealth { health: 17 } },
            Golden { hex: "09ff", packet: Packet::Respawn { dimension: -1 } },
            Golden { hex: "0a01", packet: Packet::Flying { on_ground: true } },
            Golden {
                hex: "0b3ff8000000000000405067ae147ae1484050000000000000c02080000000000000",
                packet: Packet::PlayerPosition {
                    x: 1.5,
                    y: 65.62,
                    stance: 64.0,
                    z: -8.25,
                    on_ground: false,
                },
            },
            Golden {
                hex: "0c41480000c205000001",
                packet: Packet::PlayerLook { yaw: 12.5, pitch: -33.25, on_ground: true },
            },
            Golden {
                hex: "0d3ff8000000000000405067ae147ae1484050000000000000c02080000000000041480000c205000001",
                packet: Packet::PlayerLookMove {
                    x: 1.5,
                    y: 65.62,
                    stance: 64.0,
                    z: -8.25,
                    yaw: 12.5,
                    pitch: -33.25,
                    on_ground: true,
                },
            },
            Golden {
                hex: "0e02ffffffe2c80000002f04",
                packet: Packet::BlockDig {
                    status: Dig::FINISHED,
                    x: -30,
                    y: 200,
                    z: 47,
                    face: 4,
                },
            },
            Golden {
                hex: "0ffffffffbfa0000000903ffff",
                packet: Packet::Place { x: -5, y: 250, z: 9, face: 3, held: None },
            },
            Golden {
                hex: "0ffffffffbfa0000000903002311000b",
                packet: Packet::Place {
                    x: -5,
                    y: 250,
                    z: 9,
                    face: 3,
                    held: Some(Stack { id: 35, count: 17, damage: 11 }),
                },
            },
            Golden {
                hex: "100007",
                packet: Packet::BlockItemSwitch { slot: 7 },
            },
            Golden {
                hex: "120000232901",
                packet: Packet::Animation { entity_id: 9001, animate: Animation::SWING },
            },
            Golden {
                hex: "1400001092000500530074006500760065ffffff9c000008000000004d88280116",
                packet: Packet::NamedEntitySpawn {
                    entity_id: 4242,
                    name: "Steve".to_string(),
                    x: -100,
                    y: 2048,
                    z: 77,
                    rotation: -120,
                    pitch: 40,
                    current_item: 278,
                },
            },
            Golden {
                hex: "18000010925a000003e800000800fffffeb340f0000010017f",
                packet: Packet::MobSpawn {
                    entity_id: 4242,
                    kind: 90,
                    x: 1000,
                    y: 2048,
                    z: -333,
                    yaw: 64,
                    pitch: -16,
                    metadata: metadata(vec![
                        entry(0, MetadataValue::Byte(0)),
                        entry(16, MetadataValue::Byte(1)),
                    ]),
                },
            },
            Golden {
                hex: "18000000075fffffffff0000000000000020000000011003910005004e006f00740063006852000000147f",
                packet: Packet::MobSpawn {
                    entity_id: 7,
                    kind: 95,
                    x: -1,
                    y: 0,
                    z: 32,
                    yaw: 0,
                    pitch: 0,
                    metadata: metadata(vec![
                        entry(0, MetadataValue::Byte(1)),
                        entry(16, MetadataValue::Byte(3)),
                        entry(17, MetadataValue::Text("Notch".to_string())),
                        entry(18, MetadataValue::Int(20)),
                    ]),
                },
            },
            Golden {
                hex: "1d00000037",
                packet: Packet::DestroyEntity { entity_id: 55 },
            },
            Golden { hex: "1e00000038", packet: Packet::Entity { entity_id: 56 } },
            Golden {
                hex: "1f00000039fd0480",
                packet: Packet::RelEntityMove { entity_id: 57, dx: -3, dy: 4, dz: -128 },
            },
            Golden {
                hex: "200000003a7fc0",
                packet: Packet::EntityLook { entity_id: 58, yaw: 127, pitch: -64 },
            },
            Golden {
                hex: "210000003b01fe03fc05",
                packet: Packet::RelEntityMoveLook {
                    entity_id: 59,
                    dx: 1,
                    dy: -2,
                    dz: 3,
                    yaw: -4,
                    pitch: 5,
                },
            },
            Golden {
                hex: "220000003cffffffff00000002fffffffda60c",
                packet: Packet::EntityTeleport {
                    entity_id: 60,
                    x: -1,
                    y: 2,
                    z: -3,
                    yaw: -90,
                    pitch: 12,
                },
            },
            Golden {
                hex: "280000006300fe21012c42fffeee90633f00000084000200680069c600000001fffffffe000000037f",
                packet: Packet::EntityMetadata {
                    entity_id: 99,
                    metadata: metadata(vec![
                        entry(0, MetadataValue::Byte(-2)),
                        entry(1, MetadataValue::Short(300)),
                        entry(2, MetadataValue::Int(-70000)),
                        entry(3, MetadataValue::Float(0.5)),
                        entry(4, MetadataValue::Text("hi".to_string())),
                        entry(6, MetadataValue::Coords([1, -2, 3])),
                    ]),
                },
            },
            Golden {
                hex: "28000000057f",
                packet: Packet::EntityMetadata { entity_id: 5, metadata: Metadata::default() },
            },
            Golden {
                hex: "2800000007100452000000087f",
                packet: Packet::EntityMetadata {
                    entity_id: 7,
                    metadata: metadata(vec![
                        entry(16, MetadataValue::Byte(4)),
                        entry(18, MetadataValue::Int(8)),
                    ]),
                },
            },
            Golden {
                hex: "32fffffffc0000000901",
                packet: Packet::PreChunk { x: -4, z: 9, load: true },
            },
            Golden {
                hex: "33ffffffe00000000000300f7f0f000000050102030405",
                packet: Packet::MapChunk {
                    x: -32,
                    y: 0,
                    z: 48,
                    size_x: 16,
                    size_y: 128,
                    size_z: 16,
                    compressed: vec![1, 2, 3, 4, 5],
                },
            },
            Golden {
                hex: "3400000002fffffffd00030102f0f00004010203040506",
                packet: Packet::MultiBlockChange {
                    chunk_x: 2,
                    chunk_z: -3,
                    coordinates: vec![0x0102, -3856, 4],
                    types: vec![1, 2, 3],
                    metadata: vec![4, 5, 6],
                },
            },
            Golden {
                hex: "35fffffff9780000000d3809",
                packet: Packet::BlockChange { x: -7, y: 120, z: 13, block: 56, metadata: 9 },
            },
            Golden {
                hex: "0500001092000101160007",
                packet: Packet::PlayerInventory {
                    entity_id: 4242,
                    slot: 1,
                    item_id: 278,
                    damage: 7,
                },
            },
            Golden {
                hex: "0700000009fffffffd01",
                packet: Packet::UseEntity { player_id: 9, target_id: -3, action: Use::ATTACK },
            },
            Golden {
                hex: "110000000c00ffffffd8460000012c",
                packet: Packet::Sleep { entity_id: 12, state: 0, x: -40, y: 70, z: 300 },
            },
            Golden {
                hex: "130000005802",
                packet: Packet::EntityAction {
                    entity_id: 88,
                    state: EntityAction::STOP_SNEAKING,
                },
            },
            Golden {
                hex: "150000004d01080c000300000400000008c0fffffe000aec1e",
                packet: Packet::PickupSpawn {
                    entity_id: 77,
                    item_id: 264,
                    count: 12,
                    damage: 3,
                    x: 1024,
                    y: 2240,
                    z: -512,
                    rotation: 10,
                    pitch: -20,
                    roll: 30,
                },
            },
            Golden {
                hex: "160000000500000006",
                packet: Packet::Collect { collected_id: 5, collector_id: 6 },
            },
            Golden {
                hex: "170000001f0a00000064000000c80000012c00000000",
                packet: Packet::vehicle_spawn(31, Vehicle::MINECART, 100, 200, 300),
            },
            Golden {
                hex: "170000001f3c00000064000000c80000012c0000000903e8f8300bb8",
                packet: Packet::VehicleSpawn {
                    entity_id: 31,
                    kind: Vehicle::ARROW,
                    x: 100,
                    y: 200,
                    z: 300,
                    thrower_id: 9,
                    speed_x: 1000,
                    speed_y: -2000,
                    speed_z: 3000,
                },
            },
            Golden {
                hex: "19000000290005004b00650062006100620000000300000041fffffff700000002",
                packet: Packet::EntityPainting {
                    entity_id: 41,
                    title: "Kebab".to_string(),
                    x: 3,
                    y: 65,
                    z: -9,
                    direction: 2,
                },
            },
            Golden {
                hex: "1b3fc00000c0100000407000003f0000000100",
                packet: Packet::StanceUpdate {
                    stride: 1.5,
                    yaw: -2.25,
                    pitch: 3.75,
                    lift: 0.5,
                    on_ground: true,
                    sneaking: false,
                },
            },
            Golden {
                hex: "1c0000000f0320f9c00020",
                packet: Packet::EntityVelocity {
                    entity_id: 15,
                    motion_x: 800,
                    motion_y: -1600,
                    motion_z: 32,
                },
            },
            Golden {
                hex: "260000001502",
                packet: Packet::EntityStatus { entity_id: 21, status: EntityStatus::HURT },
            },
            Golden {
                hex: "2700000003ffffffff",
                packet: Packet::AttachEntity { entity_id: 3, vehicle_id: -1 },
            },
            Golden {
                hex: "36000000080040fffffff8010c",
                packet: Packet::PlayNoteBlock {
                    x: 8,
                    y: 64,
                    z: -8,
                    instrument: 1,
                    pitch: 12,
                },
            },
            Golden {
                hex: "3c40250000000000004050400000000000c00a000000000000408000000000000101fe03",
                packet: Packet::Explosion {
                    x: 10.5,
                    y: 65.0,
                    z: -3.25,
                    radius: 4.0,
                    broken: vec![[1, -2, 3]],
                },
            },
            Golden {
                hex: "3d000000050000004201fffffff900000009",
                packet: Packet::DoorChange { effect: 5, x: 66, y: 1, z: -7, data: 9 },
            },
            Golden { hex: "4602", packet: Packet::Bed { state: BedState::RAIN_STOPS } },
            Golden {
                hex: "47000000630100000140000008c0fffffd80",
                packet: Packet::Weather {
                    entity_id: 99,
                    kind: WeatherKind::LIGHTNING,
                    x: 320,
                    y: 2240,
                    z: -640,
                },
            },
            Golden {
                hex: "640300000543686573741b",
                packet: Packet::OpenWindow {
                    window_id: 3,
                    kind: Window::CHEST,
                    title: "Chest".to_string(),
                    slots: 27,
                },
            },
            Golden { hex: "6503", packet: Packet::CloseWindow { window_id: 3 } },
            Golden {
                hex: "6603001101002a010118050000",
                packet: Packet::WindowClick {
                    window_id: 3,
                    slot: 17,
                    right_click: 1,
                    action: 42,
                    shift: true,
                    held: Some(Stack { id: 280, count: 5, damage: 0 }),
                },
            },
            Golden {
                hex: "6600fc1900000100ffff",
                packet: Packet::WindowClick {
                    window_id: 0,
                    slot: -999,
                    right_click: 0,
                    action: 1,
                    shift: false,
                    held: None,
                },
            },
            Golden {
                hex: "67ff00090001400000",
                packet: Packet::SetSlot {
                    window_id: -1,
                    slot: 9,
                    stack: Some(Stack { id: 1, count: 64, damage: 0 }),
                },
            },
            Golden {
                hex: "680000030003020001ffff0165010000",
                packet: Packet::WindowItems {
                    window_id: 0,
                    stacks: vec![
                        Some(Stack { id: 3, count: 2, damage: 1 }),
                        None,
                        Some(Stack { id: 357, count: 1, damage: 0 }),
                    ],
                },
            },
            Golden {
                hex: "690400020096",
                packet: Packet::UpdateProgressbar { window_id: 4, bar: 2, value: 150 },
            },
            Golden {
                hex: "6a03004d01",
                packet: Packet::Transaction { window_id: 3, action: 77, accepted: true },
            },
            Golden {
                hex: "82fffffffc0046000000100003006f006e0065000000050074006800720065006500040066006f00750072",
                packet: Packet::UpdateSign {
                    x: -4,
                    y: 70,
                    z: 16,
                    lines: [
                        "one".to_string(),
                        String::new(),
                        "three".to_string(),
                        "four".to_string(),
                    ],
                },
            },
            Golden {
                hex: "830166000104000102ff",
                packet: Packet::MapData { kind: 358, map_id: 1, data: vec![0, 1, 2, 0xff] },
            },
            Golden {
                hex: "c8000003e805",
                packet: Packet::Statistic { stat_id: 1000, amount: 5 },
            },
            Golden {
                hex: "ff0010004f007500740064006100740065006400200063006c00690065006e00740021",
                packet: Packet::KickDisconnect { reason: "Outdated client!".to_string() },
            },
        ]
    }

    #[test]
    fn every_packet_encodes_to_the_bytes_vanilla_writes_for_it() {
        for entry in golden() {
            let expected = from_hex(entry.hex);
            let encoded = encode_alloc(&entry.packet).unwrap();
            assert_eq!(
                expected,
                encoded,
                "mismatch encoding {:?}",
                entry.packet.id()
            );
        }
    }

    #[test]
    fn every_packet_decodes_back_out_of_the_bytes_vanilla_wrote() {
        for entry in golden() {
            let bytes = from_hex(entry.hex);

            let from_client = direction(entry.packet.id()).to_server;
            let decoded = decode(&bytes, from_client).unwrap();

            let round_tripped = encode_alloc(&decoded).unwrap();

            assert_eq!(entry.packet.id(), decoded.id());
            assert_eq!(
                bytes,
                round_tripped,
                "mismatch round tripping {:?}",
                entry.packet.id()
            );
        }
    }

    #[test]
    fn every_packet_the_protocol_defines_has_a_byte_vector_taken_from_vanilla() {
        let mut seen = [false; 256];

        for entry in golden() {
            seen[entry.packet.id().as_u8() as usize] = true;
        }

        for id in Id::ALL {
            assert!(seen[*id as u8 as usize], "no golden vector for {id:?}");
        }
    }

    #[test]
    fn each_packet_is_allowed_in_exactly_the_directions_vanilla_registers_it_for() {
        let registered: &[(Id, bool, bool)] = &[
            (Id::KeepAlive, true, true),
            (Id::Login, true, true),
            (Id::Handshake, true, true),
            (Id::Chat, true, true),
            (Id::UpdateTime, true, false),
            (Id::PlayerInventory, true, false),
            (Id::SpawnPosition, true, false),
            (Id::UseEntity, false, true),
            (Id::UpdateHealth, true, false),
            (Id::Respawn, true, true),
            (Id::Flying, true, true),
            (Id::PlayerPosition, true, true),
            (Id::PlayerLook, true, true),
            (Id::PlayerLookMove, true, true),
            (Id::BlockDig, false, true),
            (Id::Place, false, true),
            (Id::BlockItemSwitch, false, true),
            (Id::Sleep, true, false),
            (Id::Animation, true, true),
            (Id::EntityAction, false, true),
            (Id::NamedEntitySpawn, true, false),
            (Id::PickupSpawn, true, false),
            (Id::Collect, true, false),
            (Id::VehicleSpawn, true, false),
            (Id::MobSpawn, true, false),
            (Id::EntityPainting, true, false),
            (Id::StanceUpdate, false, true),
            (Id::EntityVelocity, true, false),
            (Id::DestroyEntity, true, false),
            (Id::Entity, true, false),
            (Id::RelEntityMove, true, false),
            (Id::EntityLook, true, false),
            (Id::RelEntityMoveLook, true, false),
            (Id::EntityTeleport, true, false),
            (Id::EntityStatus, true, false),
            (Id::AttachEntity, true, false),
            (Id::EntityMetadata, true, false),
            (Id::PreChunk, true, false),
            (Id::MapChunk, true, false),
            (Id::MultiBlockChange, true, false),
            (Id::BlockChange, true, false),
            (Id::PlayNoteBlock, true, false),
            (Id::Explosion, true, false),
            (Id::DoorChange, true, false),
            (Id::Bed, true, false),
            (Id::Weather, true, false),
            (Id::OpenWindow, true, false),
            (Id::CloseWindow, true, true),
            (Id::WindowClick, false, true),
            (Id::SetSlot, true, false),
            (Id::WindowItems, true, false),
            (Id::UpdateProgressbar, true, false),
            (Id::Transaction, true, true),
            (Id::UpdateSign, true, true),
            (Id::MapData, true, false),
            (Id::Statistic, true, false),
            (Id::KickDisconnect, true, true),
        ];

        assert_eq!(Id::ALL.len(), registered.len());
        for (id, to_client, to_server) in registered {
            let allowed = direction(*id);
            assert_eq!(*to_client, allowed.to_client);
            assert_eq!(*to_server, allowed.to_server);
        }
    }

    #[test]
    fn an_id_the_protocol_does_not_define_is_refused_rather_than_guessed_at() {
        assert_eq!(
            decode(&[0x77, 0, 0], true).unwrap_err(),
            ReadError::UnknownPacketId
        );
    }

    #[test]
    fn a_packet_arriving_from_the_wrong_side_is_refused() {
        let dig = [0x0e, 2, 0, 0, 0, 30, 200, 0, 0, 0, 47, 4];
        decode(&dig, true).unwrap();
        assert_eq!(decode(&dig, false).unwrap_err(), ReadError::WrongDirection);

        let spawn = [0x06, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3];
        decode(&spawn, false).unwrap();
        assert_eq!(decode(&spawn, true).unwrap_err(), ReadError::WrongDirection);
    }

    #[test]
    fn a_string_longer_than_its_packet_allows_is_refused_both_ways() {
        let long_login = "a".repeat(MAX_USERNAME as usize + 1);
        assert_eq!(
            encode_alloc(&Packet::Login {
                protocol_version: PROTOCOL_VERSION,
                username: long_login,
                map_seed: 0,
                dimension: 0,
            })
            .unwrap_err(),
            WriteError::StringTooLong
        );

        let long_handshake = "a".repeat(MAX_HANDSHAKE_NAME as usize + 1);
        assert_eq!(
            encode_alloc(&Packet::Handshake { username: long_handshake }).unwrap_err(),
            WriteError::StringTooLong
        );

        let mut claimed = [0x02u8, 0x00, (MAX_HANDSHAKE_NAME + 1) as u8, 0];
        assert_eq!(decode(&claimed, true).unwrap_err(), ReadError::StringTooLong);

        claimed[2] = 0xff;
        claimed[1] = 0xff;
        assert_eq!(decode(&claimed, true).unwrap_err(), ReadError::NegativeLength);
    }

    #[test]
    fn a_packet_cut_short_is_refused_rather_than_read_past_its_end() {
        assert_eq!(
            decode(&[0x06, 0, 0, 0], false).unwrap_err(),
            ReadError::EndOfStream
        );
        assert_eq!(decode(&[0x0e], true).unwrap_err(), ReadError::EndOfStream);
    }

    #[test]
    fn a_string_that_fills_its_whole_allowance_still_fits() {
        let full = "b".repeat(MAX_CHAT as usize);
        let encoded = encode_alloc(&Packet::Chat { message: full.clone() }).unwrap();

        assert_eq!(1 + 2 + MAX_CHAT as usize * 2, encoded.len());

        let decoded = decode(&encoded, true).unwrap();
        match decoded {
            Packet::Chat { message } => assert_eq!(full, message),
            other => panic!("unexpected packet {:?}", other.id()),
        }
    }

    #[test]
    fn a_watched_stack_survives_the_trip_the_golden_set_cannot_reach() {
        let encoded = encode_alloc(&Packet::EntityMetadata {
            entity_id: 3,
            metadata: metadata(vec![entry(
                10,
                MetadataValue::Stack(Stack { id: 280, count: 3, damage: 7 }),
            )]),
        })
        .unwrap();

        assert_eq!(
            vec![0x28, 0, 0, 0, 3, 0xaa, 1, 24, 3, 0, 7, METADATA_END],
            encoded
        );

        let decoded = decode(&encoded, false).unwrap();
        let metadata = match &decoded {
            Packet::EntityMetadata { metadata, .. } => metadata,
            other => panic!("unexpected packet {:?}", other.id()),
        };

        let value = metadata.find(10).unwrap();
        match value {
            MetadataValue::Stack(stack) => {
                assert_eq!(280, stack.id);
                assert_eq!(3, stack.count);
                assert_eq!(7, stack.damage);
            }
            other => panic!("unexpected metadata value {other:?}"),
        }
    }

    #[test]
    fn a_watched_value_of_a_type_the_protocol_does_not_define_is_refused() {
        assert_eq!(
            decode(&[0x28, 0, 0, 0, 1, 0xe0, 0], false).unwrap_err(),
            ReadError::UnknownMetadataType
        );
    }

    #[test]
    fn a_mob_spawn_with_nothing_watched_still_carries_the_terminator() {
        let encoded = encode_alloc(&Packet::MobSpawn {
            entity_id: 1,
            kind: 91,
            x: 0,
            y: 0,
            z: 0,
            yaw: 0,
            pitch: 0,
            metadata: Metadata::default(),
        })
        .unwrap();

        assert_eq!(METADATA_END, *encoded.last().unwrap());

        let decoded = decode(&encoded, false).unwrap();
        match decoded {
            Packet::MobSpawn { metadata, .. } => assert_eq!(0, metadata.entries.len()),
            other => panic!("unexpected packet {:?}", other.id()),
        }
    }

    #[test]
    fn a_packet_body_reads_exactly_as_many_bytes_as_vanilla_wrote() {
        for entry in golden() {
            let bytes = from_hex(entry.hex);

            let mut reader = Reader::new(&bytes);
            let packet_id = read_id(&mut reader).unwrap();
            let _decoded = read_body(&mut reader, packet_id).unwrap();

            assert_eq!(0, reader.remaining());
        }
    }

    #[test]
    fn drain_reads_whole_packets_and_leaves_the_partial_tail() {
        let first = encode_alloc(&Packet::Chat { message: "hello".to_string() }).unwrap();
        let second = encode_alloc(&Packet::BlockItemSwitch { slot: 3 }).unwrap();

        let mut stream = Vec::new();
        stream.extend_from_slice(&first);
        stream.extend_from_slice(&second);

        let mut messages = Vec::new();

        let partial = drain(&stream[..stream.len() - 1], true, &mut messages).unwrap();
        assert_eq!(first.len(), partial);
        assert_eq!(1, messages.len());
        match &messages[0] {
            Packet::Chat { message } => assert_eq!("hello", message),
            other => panic!("unexpected packet {:?}", other.id()),
        }

        let rest = drain(&stream[partial..], true, &mut messages).unwrap();
        assert_eq!(second.len(), rest);
        assert_eq!(2, messages.len());
        match &messages[1] {
            Packet::BlockItemSwitch { slot } => assert_eq!(3, *slot),
            other => panic!("unexpected packet {:?}", other.id()),
        }

        assert_eq!(0, drain(&[], true, &mut messages).unwrap());
        assert_eq!(
            drain(&second, false, &mut messages).unwrap_err(),
            ReadError::WrongDirection
        );
    }
}
