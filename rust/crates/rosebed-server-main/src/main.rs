//! Rust port of `src/server/main.zig`: the dedicated server entry point.
//!
//! The CLI parsing, defaults, constants, batching logic and tick order follow
//! the Zig original operation for operation. The world layers it drives are
//! the ported crates plus `rosebed_server::shims`. A few structures are adapted:
//!
//! * Zig threads and its single server mutex become `Arc<Mutex<..>>` buffers
//!   plus atomics; the reader/writer loops keep the same blocking order.
//! * Zig's allocator arguments disappear (Rust collections own themselves).
//! * `main(init: std.process.Init)` becomes [`run`] / [`run_with_args`].

use std::collections::HashMap;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rosebed_chunk::chunk_payload;
use rosebed_core::core::timer::Timer;
use rosebed_core::net::websocket;
use rosebed_core::world::region_file;
use rosebed_entities::entities::{Blast, Collected, Struck};
use rosebed_light::light;
use rosebed_net::packet::{self, Packet};
use rosebed_save::save;
use rosebed_server::session::{self, Session, SleepChange};
use rosebed_server::shims::game;
use rosebed_server::shims::world;
use rosebed_server::shims::world::BlockPos;
use rosebed_terrain::generator;
use rosebed_world::world::{Access, AuxSfx, ChunkCoord, Difficulty};

pub const DEFAULT_PORT: u16 = 25565;
pub const TICKS_PER_SECOND: u32 = 20;
pub const READ_BUFFER_LEN: usize = 64 * 1024;
pub const WRITE_BUFFER_LEN: usize = 64 * 1024;
pub const HANDSHAKE_BUFFER_LEN: usize = 256;
pub const OUTGOING_HIGH_WATER: usize = 4 * 1024 * 1024;
pub const AUTOSAVE_INTERVAL_TICKS: u64 = 900;
pub const SAVE_CHUNKS_PER_PASS: usize = 64;

pub const DEFAULT_DIFFICULTY: Difficulty = Difficulty::Easy;

pub const NETHER_ID_BASE: game::EntityId = 1 << 24;

pub const MAX_BATCHED_BLOCKS: usize = 10;

pub const AUX_SFX_RANGE: f64 = 64.0;

/// The Rust stand-in for Zig's inferred error union.
pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

fn log_info(message: &str) {
    eprintln!("info: {message}");
}

fn log_err(message: &str) {
    eprintln!("error: {message}");
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub port: u16,
    pub folder: String,
    pub seed: Option<i64>,
    pub ticks: Option<u64>,
    pub difficulty: Difficulty,
    pub pvp: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            port: DEFAULT_PORT,
            folder: "world".to_string(),
            seed: None,
            ticks: None,
            difficulty: DEFAULT_DIFFICULTY,
            pvp: true,
        }
    }
}

/// The Zig error set of `parseArgs`: `error.UnknownArgument` plus the
/// `std.fmt.parseInt` errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgsError {
    UnknownArgument,
    InvalidCharacter,
    Overflow,
}

impl std::fmt::Display for ArgsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArgsError::UnknownArgument => f.write_str("unknown argument"),
            ArgsError::InvalidCharacter => f.write_str("invalid character"),
            ArgsError::Overflow => f.write_str("overflow"),
        }
    }
}

impl std::error::Error for ArgsError {}

fn parse_u16(text: &str) -> std::result::Result<u16, ArgsError> {
    text.parse::<u16>().map_err(|err| match err.kind() {
        std::num::IntErrorKind::PosOverflow | std::num::IntErrorKind::NegOverflow => {
            ArgsError::Overflow
        }
        _ => ArgsError::InvalidCharacter,
    })
}

fn parse_i64(text: &str) -> std::result::Result<i64, ArgsError> {
    text.parse::<i64>().map_err(|err| match err.kind() {
        std::num::IntErrorKind::PosOverflow | std::num::IntErrorKind::NegOverflow => {
            ArgsError::Overflow
        }
        _ => ArgsError::InvalidCharacter,
    })
}

fn parse_u64(text: &str) -> std::result::Result<u64, ArgsError> {
    text.parse::<u64>().map_err(|err| match err.kind() {
        std::num::IntErrorKind::PosOverflow | std::num::IntErrorKind::NegOverflow => {
            ArgsError::Overflow
        }
        _ => ArgsError::InvalidCharacter,
    })
}

pub fn parse_args(args: &[String]) -> std::result::Result<Options, ArgsError> {
    let mut options = Options::default();
    let mut index: usize = 1;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--port" && index + 1 < args.len() {
            index += 1;
            options.port = parse_u16(&args[index])?;
        } else if arg == "--world" && index + 1 < args.len() {
            index += 1;
            options.folder = args[index].clone();
        } else if arg == "--seed" && index + 1 < args.len() {
            index += 1;
            options.seed = Some(parse_i64(&args[index])?);
        } else if arg == "--ticks" && index + 1 < args.len() {
            index += 1;
            options.ticks = Some(parse_u64(&args[index])?);
        } else if arg == "--difficulty" && index + 1 < args.len() {
            index += 1;
            options.difficulty =
                difficulty_from_name(&args[index]).ok_or(ArgsError::UnknownArgument)?;
        } else if arg == "--pvp" && index + 1 < args.len() {
            index += 1;
            if args[index] == "true" {
                options.pvp = true;
            } else if args[index] == "false" {
                options.pvp = false;
            } else {
                return Err(ArgsError::UnknownArgument);
            }
        } else {
            return Err(ArgsError::UnknownArgument);
        }
        index += 1;
    }
    Ok(options)
}

fn monotonic_ns() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let start = START.get_or_init(Instant::now);
    start.elapsed().as_nanos() as u64
}

/// The name parser next to `Difficulty` in the Zig enum; the real
/// `rosebed_world::world::Difficulty` keeps the labels but not the parser.
fn difficulty_from_name(name: &str) -> Option<Difficulty> {
    match name {
        "peaceful" => Some(Difficulty::Peaceful),
        "easy" => Some(Difficulty::Easy),
        "normal" => Some(Difficulty::Normal),
        "hard" => Some(Difficulty::Hard),
        _ => None,
    }
}

/// The server's `Dimension` is `rosebed-map`'s (backing int and sky); the
/// generator helpers live on `rosebed-terrain`'s enum.
fn generator_dimension(which: world::Dimension) -> generator::Dimension {
    match which {
        world::Dimension::Overworld => generator::Dimension::Overworld,
        world::Dimension::Nether => generator::Dimension::Nether,
    }
}

// ---------------------------------------------------------------------------
// Connections
// ---------------------------------------------------------------------------

/// The buffers and flags the reader/writer threads share with the tick loop.
/// In the Zig original these live inline in `Connection` and are guarded by the
/// server mutex; here each shared piece carries its own lock/atomic.
#[derive(Clone)]
pub struct SharedConnection {
    pub pending: Arc<Mutex<Vec<Packet>>>,
    pub outgoing: Arc<Mutex<Vec<u8>>>,
    pub websocket: Arc<AtomicBool>,
    pub greeted: Arc<AtomicBool>,
    pub open: Arc<AtomicBool>,
    pub running: Arc<AtomicBool>,
}

impl SharedConnection {
    fn new(running: Arc<AtomicBool>) -> SharedConnection {
        SharedConnection {
            pending: Arc::new(Mutex::new(Vec::new())),
            outgoing: Arc::new(Mutex::new(Vec::new())),
            websocket: Arc::new(AtomicBool::new(false)),
            greeted: Arc::new(AtomicBool::new(false)),
            open: Arc::new(AtomicBool::new(true)),
            running,
        }
    }
}

/// A freshly accepted connection as handed from the accept thread to the tick
/// thread. `Session` is not `Send`, so it is created on the tick thread when
/// the connection is adopted.
pub struct Accepted {
    pub stream: TcpStream,
    pub shared: SharedConnection,
    pub reader_thread: Option<JoinHandle<()>>,
    pub writer_thread: Option<JoinHandle<()>>,
}

impl Accepted {
    fn into_connection(self) -> Connection {
        Connection {
            stream: self.stream,
            session: Session::default(),
            shared: self.shared,
            reader_thread: self.reader_thread,
            writer_thread: self.writer_thread,
        }
    }
}

pub struct Connection {
    pub stream: TcpStream,
    pub session: Session,
    pub shared: SharedConnection,
    pub reader_thread: Option<JoinHandle<()>>,
    pub writer_thread: Option<JoinHandle<()>>,
}

impl Connection {
    fn deinit(&mut self) {
        session::deinit(&mut self.session);
        self.shared.pending.lock().unwrap().clear();
        self.shared.outgoing.lock().unwrap().clear();
    }

    fn open(&self) -> bool {
        self.shared.open.load(Ordering::Acquire)
    }

    fn set_open(&self, open: bool) {
        self.shared.open.store(open, Ordering::Release);
    }
}

// ---------------------------------------------------------------------------
// World batching
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkUpdates {
    pub coordinates: [i16; MAX_BATCHED_BLOCKS],
    pub count: usize,
    pub min_x: u32,
    pub max_x: u32,
    pub min_y: u32,
    pub max_y: u32,
    pub min_z: u32,
    pub max_z: u32,
}

impl Default for ChunkUpdates {
    fn default() -> ChunkUpdates {
        ChunkUpdates {
            coordinates: [0; MAX_BATCHED_BLOCKS],
            count: 0,
            min_x: 0,
            max_x: 0,
            min_y: 0,
            max_y: 0,
            min_z: 0,
            max_z: 0,
        }
    }
}

impl ChunkUpdates {
    pub fn note(&mut self, x: u32, y: u32, z: u32) {
        if self.count == 0 {
            self.min_x = x;
            self.max_x = x;
            self.min_y = y;
            self.max_y = y;
            self.min_z = z;
            self.max_z = z;
        }
        self.min_x = self.min_x.min(x);
        self.max_x = self.max_x.max(x);
        self.min_y = self.min_y.min(y);
        self.max_y = self.max_y.max(y);
        self.min_z = self.min_z.min(z);
        self.max_z = self.max_z.max(z);

        if self.count >= MAX_BATCHED_BLOCKS {
            return;
        }
        let packed_xz: i16 = (x << 12 | z << 8 | y) as u16 as i16;
        for seen in &self.coordinates[..self.count] {
            if *seen == packed_xz {
                return;
            }
        }
        self.coordinates[self.count] = packed_xz;
        self.count += 1;
    }
}

// ---------------------------------------------------------------------------
// Server and dimensions
// ---------------------------------------------------------------------------

/// A note the real world's `NoteSink` recorded while a dimension ticked.
///
/// The sink callback only receives a `*mut ()` context and a `rosebed-world`
/// tile-shim `Instrument`, while [`Session::send_note`] needs the server's
/// connections and the `rosebed-tiles` `Instrument`; `Dim` has no back-pointer
/// to the `Server`. The callback therefore queues the note on its `Dim`, and
/// the tick loop drains the queue once the world borrow is released.
#[derive(Clone, Copy)]
pub struct NoteEvent {
    pub pos: BlockPos,
    pub instrument: world::note::Instrument,
    pub pitch: u8,
}

/// An auxiliary sound effect recorded by the real world's `AuxSfxSink`, for
/// the same reason as [`NoteEvent`].
#[derive(Clone, Copy)]
pub struct AuxSfxEvent {
    pub effect: AuxSfx,
    pub pos: BlockPos,
    pub data: i32,
}

pub struct Dim {
    pub dimension: world::Dimension,
    pub level: game::Level,
    pub handle: save::Save,
    /// `world.World.ChunkCoord`: `rosebed-world`'s real coordinate. The
    /// session still speaks `rosebed-server`'s copy, converted when a batch is
    /// sent to the watchers.
    pub pending: HashMap<ChunkCoord, ChunkUpdates>,

    /// Notes and aux effects the real world's sinks recorded during the last
    /// tick. The callbacks cannot borrow the `Server`, so the tick loop sends
    /// them after the world is done.
    pub note_events: Vec<NoteEvent>,
    pub aux_sfx_events: Vec<AuxSfxEvent>,

    // PORT-STUB: the server's `game.Entities` shim has no blast, lightning or
    // pickup lists; the real manager in `rosebed-entities` owns them but is
    // typed over that crate's own shim family, so the shim entities the level
    // ticks cannot feed it. The lists the tick loop drains stay here.
    pub blasts: Vec<Blast>,
    pub blast_blocks: Vec<[i8; 3]>,
    pub struck: Vec<Struck>,
    pub collected: Vec<Collected>,
}

impl Dim {
    fn new(dimension: world::Dimension, level: game::Level, handle: save::Save) -> Dim {
        Dim {
            dimension,
            level,
            handle,
            pending: HashMap::new(),
            note_events: Vec::new(),
            aux_sfx_events: Vec::new(),
            blasts: Vec::new(),
            blast_blocks: Vec::new(),
            struck: Vec::new(),
            collected: Vec::new(),
        }
    }
}

pub struct Server {
    pub dims: [Dim; 2],
    pub connections: Vec<Connection>,
    pub retired: Vec<Connection>,
    /// Connections handed over by the accept thread (the Zig `server.adopt`).
    pub accepted: Arc<Mutex<Vec<Accepted>>>,
    pub running: Arc<AtomicBool>,
    pub tick_count: u64,
    pub ticks_since_save: u64,
}

pub fn dim_of(dims: &[Dim; 2], which: world::Dimension) -> &Dim {
    for dim in dims {
        if dim.dimension == which {
            return dim;
        }
    }
    &dims[0]
}

pub fn dim_of_mut(dims: &mut [Dim; 2], which: world::Dimension) -> &mut Dim {
    let found = dims.iter().position(|dim| dim.dimension == which);
    &mut dims[found.unwrap_or(0)]
}

fn level_for<'a>(dims: &'a mut [Dim; 2], connection: &Connection) -> &'a mut game::Level {
    &mut dim_of_mut(dims, connection.session.dimension).level
}

impl Server {
    /// PORT-STUB adaptation: the Zig accept thread appends under the server
    /// mutex; here it hands connections over and the tick loop adopts them at
    /// its start, which is when the Zig tick would first see them. `Session`
    /// holds `Rc` player refs and is not `Send`, so it can only be built on the
    /// tick thread (see [`Accepted`]).
    pub fn adopt(&mut self) {
        let adopted: Vec<Accepted> = std::mem::take(&mut *self.accepted.lock().unwrap());
        for accepted in adopted {
            self.connections.push(accepted.into_connection());
        }
    }

    pub fn overworld(&mut self) -> &mut game::Level {
        &mut dim_of_mut(&mut self.dims, world::Dimension::Overworld).level
    }
}

// ---------------------------------------------------------------------------
// World access callbacks
// ---------------------------------------------------------------------------

pub fn world_access(dim: &mut Dim) -> Access {
    Access {
        context: dim as *mut Dim as *mut (),
        mark_block_needs_update: mark_block_needs_update_context,
        update_all_renderers: update_all_renderers_context,
    }
}

fn mark_block_needs_update_context(context: *mut (), pos: BlockPos) {
    // SAFETY: `world_access` stores the address of a `Dim` owned by the
    // server's fixed `[Dim; 2]`; the array is never moved while the server
    // runs, and the callback can only be invoked by that server.
    let dim = unsafe { &mut *(context as *mut Dim) };
    mark_block_needs_update(dim, pos);
}

fn update_all_renderers_context(context: *mut ()) {
    // SAFETY: as in `mark_block_needs_update_context`.
    let dim = unsafe { &mut *(context as *mut Dim) };
    update_all_renderers(dim);
}

/// The real `rosebed-world` note sink callback. It records the note on the
/// dimension; [`tick`] forwards the queue to the connections.
fn note_sink_play(
    context: *mut (),
    pos: BlockPos,
    instrument: rosebed_world::tile_shims::note::Instrument,
    pitch: u8,
) {
    // SAFETY: `run_with_args` stores the address of a `Dim` owned by the
    // server's fixed `[Dim; 2]` in the sink; the array is never moved while
    // the server runs, and the callback can only be invoked by that server.
    let dim = unsafe { &mut *(context as *mut Dim) };
    dim.note_events.push(NoteEvent {
        pos,
        instrument: session_instrument(instrument),
        pitch,
    });
}

/// Maps the world's tile-shim instrument onto the one the session packet uses.
fn session_instrument(
    instrument: rosebed_world::tile_shims::note::Instrument,
) -> world::note::Instrument {
    use rosebed_world::tile_shims::note::Instrument as WorldInstrument;
    match instrument {
        WorldInstrument::Harp => world::note::Instrument::Harp,
        WorldInstrument::BassDrum => world::note::Instrument::BassDrum,
        WorldInstrument::Snare => world::note::Instrument::Snare,
        WorldInstrument::Click => world::note::Instrument::Click,
        WorldInstrument::Bass => world::note::Instrument::Bass,
    }
}

/// The real `rosebed-world` aux-sfx sink callback; see [`note_sink_play`].
fn aux_sfx_sink_play(context: *mut (), effect: AuxSfx, pos: BlockPos, data: i32) {
    // SAFETY: as in `note_sink_play`.
    let dim = unsafe { &mut *(context as *mut Dim) };
    dim.aux_sfx_events.push(AuxSfxEvent { effect, pos, data });
}

/// The Zig signature is `!void` because of the allocator; a Rust `HashMap`
/// allocation cannot fail.
pub fn mark_block_needs_update(dim: &mut Dim, pos: BlockPos) {
    if pos.y < 0 || pos.y >= rosebed_chunk::chunk::HEIGHT as i32 {
        return;
    }

    let width = rosebed_chunk::chunk::WIDTH as i32;
    let coord = ChunkCoord::new(pos.x.div_euclid(width), pos.z.div_euclid(width));
    let entry = dim.pending.entry(coord).or_default();
    entry.note(
        pos.x.rem_euclid(width) as u32,
        pos.y as u32,
        pos.z.rem_euclid(width) as u32,
    );
}

pub fn update_all_renderers(_dim: &mut Dim) {}

fn flush_block_changes(
    dims: &mut [Dim; 2],
    connections: &mut [Connection],
    index: usize,
) -> Result<()> {
    let width = rosebed_chunk::chunk::WIDTH as i32;

    let pending = std::mem::take(&mut dims[index].pending);
    for (coord, updates) in &pending {
        let coord = *coord;
        if updates.count == 0 {
            continue;
        }

        if updates.count == 1 {
            let pos = BlockPos::new(
                coord.x * width + updates.min_x as i32,
                updates.min_y as i32,
                coord.z * width + updates.min_z as i32,
            );
            let block = dims[index].level.world_map.get_block(pos);
            let metadata = dims[index].level.world_map.get_block_metadata(pos);
            send_to_watchers(
                connections,
                dims[index].dimension,
                coord,
                Packet::BlockChange {
                    x: pos.x,
                    y: pos.y as u8,
                    z: pos.z,
                    block: block.id(),
                    metadata,
                },
            );
            continue;
        }

        if updates.count == MAX_BATCHED_BLOCKS {
            send_chunk_box(dims, connections, index, coord, *updates)?;
            continue;
        }

        let mut types = [0u8; MAX_BATCHED_BLOCKS];
        let mut metadata = [0u8; MAX_BATCHED_BLOCKS];
        for (slot, packed_xz) in updates.coordinates[..updates.count].iter().enumerate() {
            let raw = *packed_xz as u16;
            let pos = BlockPos::new(
                coord.x * width + ((raw >> 12) & 15) as i32,
                (raw & 255) as i32,
                coord.z * width + ((raw >> 8) & 15) as i32,
            );
            types[slot] = dims[index].level.world_map.get_block(pos).id();
            metadata[slot] = dims[index].level.world_map.get_block_metadata(pos);
        }

        send_to_watchers(
            connections,
            dims[index].dimension,
            coord,
            Packet::MultiBlockChange {
                chunk_x: coord.x,
                chunk_z: coord.z,
                coordinates: updates.coordinates[..updates.count].to_vec(),
                types: types[..updates.count].to_vec(),
                metadata: metadata[..updates.count].to_vec(),
            },
        );
    }

    dims[index].pending = pending;
    dims[index].pending.clear();
    Ok(())
}

fn send_chunk_box(
    dims: &mut [Dim; 2],
    connections: &mut [Connection],
    index: usize,
    coord: ChunkCoord,
    updates: ChunkUpdates,
) -> Result<()> {
    let width = rosebed_chunk::chunk::WIDTH as i32;
    let dimension = dims[index].dimension;

    let min_y = updates.min_y / 2 * 2;
    let max_y = (updates.max_y / 2 + 1) * 2;
    let box_ = chunk_payload::Box {
        x: updates.min_x,
        y: min_y,
        z: updates.min_z,
        size_x: updates.max_x - updates.min_x + 1,
        size_y: std::cmp::min(
            max_y - min_y + 2,
            rosebed_chunk::chunk::HEIGHT as u32 - min_y,
        ),
        size_z: updates.max_z - updates.min_z + 1,
    };

    let Some(chunk) = dims[index].level.world_map.get_chunk(coord.x, coord.z) else {
        return Ok(());
    };
    let compressed = chunk_payload::compress_box(chunk, box_)?;

    send_to_watchers(
        connections,
        dimension,
        coord,
        Packet::MapChunk {
            x: coord.x * width + box_.x as i32,
            y: box_.y as i16,
            z: coord.z * width + box_.z as i32,
            size_x: box_.size_x as u8,
            size_y: box_.size_y as u8,
            size_z: box_.size_z as u8,
            compressed,
        },
    );
    Ok(())
}

fn send_to_watchers(
    connections: &mut [Connection],
    dimension: world::Dimension,
    coord: ChunkCoord,
    message: Packet,
) {
    // Thin adapter: the session still tracks its watched chunks by
    // `rosebed-server`'s coordinate copy.
    let watched = world::ChunkCoord { x: coord.x, z: coord.z };
    for connection in connections {
        if connection.session.dimension != dimension {
            continue;
        }
        if !connection.session.watches_chunk(watched) {
            continue;
        }
        let _ = connection.session.send(message.clone());
    }
}

fn play_note(
    server: &mut Server,
    dimension: world::Dimension,
    pos: BlockPos,
    instrument: world::note::Instrument,
    pitch: u8,
) {
    for connection in &mut server.connections {
        if connection.session.dimension != dimension {
            continue;
        }
        let _ = connection.session.send_note(pos, instrument, pitch);
    }
}

fn play_aux_sfx(
    server: &mut Server,
    dimension: world::Dimension,
    effect: AuxSfx,
    pos: BlockPos,
    data: i32,
) {
    broadcast_aux_sfx(server, dimension, effect, pos, data, None);
}

fn broadcast_aux_sfx(
    server: &mut Server,
    dimension: world::Dimension,
    effect: AuxSfx,
    pos: BlockPos,
    data: i32,
    except: Option<usize>,
) {
    let message = Packet::DoorChange {
        effect: effect as i32,
        x: pos.x,
        y: pos.y as i8,
        z: pos.z,
        data,
    };

    for (index, connection) in server.connections.iter_mut().enumerate() {
        if Some(index) == except {
            continue;
        }
        if connection.session.dimension != dimension {
            continue;
        }
        let Some(player) = connection.session.player.clone() else {
            continue;
        };
        if player.borrow().base.position.distance_squared_to(pos.center())
            >= AUX_SFX_RANGE * AUX_SFX_RANGE
        {
            continue;
        }
        let _ = connection.session.send(message.clone());
    }
}

// ---------------------------------------------------------------------------
// Stream handling
// ---------------------------------------------------------------------------

fn greet<R: BufRead, W: Write>(
    r: &mut R,
    w: &mut W,
    shared: &SharedConnection,
) -> bool {
    let result = greet_inner(r, w, shared);
    shared.greeted.store(true, Ordering::Release);
    result
}

fn greet_inner<R: BufRead, W: Write>(
    r: &mut R,
    w: &mut W,
    shared: &SharedConnection,
) -> bool {
    let upgrade = match websocket::is_upgrade(r) {
        Ok(upgrade) => upgrade,
        Err(_) => return false,
    };
    if !upgrade {
        return true;
    }

    let accept = match websocket::read_upgrade(r) {
        Ok(accept) => accept,
        Err(_) => return false,
    };

    if websocket::write_accept(w, &accept).is_err() {
        return false;
    }
    if w.flush().is_err() {
        return false;
    }

    shared.websocket.store(true, Ordering::Release);
    true
}

/// PORT-STUB: `rosebed-net`'s codec reads from a byte slice (`packet::Reader`
/// borrows `&[u8]`), while Zig reads straight off the stream. The loop buffers
/// whatever the `BufRead` has available and lets `packet::drain` parse every
/// whole packet, keeping a trailing partial one for the next read.
fn stream_loop<R: BufRead>(r: &mut R, shared: &SharedConnection) {
    let mut buffer: Vec<u8> = Vec::new();
    while shared.running.load(Ordering::Acquire) {
        let available = match r.fill_buf() {
            Ok(available) => available,
            Err(_) => break,
        };
        if available.is_empty() {
            break;
        }
        buffer.extend_from_slice(available);
        let filled = available.len();
        r.consume(filled);

        let consumed = {
            let mut pending = shared.pending.lock().unwrap();
            match packet::drain(&buffer, true, &mut pending) {
                Ok(consumed) => consumed,
                Err(_) => break,
            }
        };

        let rest = buffer.len() - consumed;
        buffer.copy_within(consumed.., 0);
        buffer.truncate(rest);
    }
}

fn framed_loop<R: Read>(r: &mut R, shared: &SharedConnection) {
    let mut inbound: Vec<u8> = Vec::new();
    while shared.running.load(Ordering::Acquire) {
        let frame = match websocket::read_frame(r, &mut inbound) {
            Ok(frame) => frame,
            Err(_) => break,
        };
        if frame.opcode == websocket::Opcode::CLOSE {
            break;
        }
        if frame.opcode.control() || !frame.fin {
            continue;
        }

        let consumed = {
            let mut pending = shared.pending.lock().unwrap();
            match packet::drain(&inbound, true, &mut pending) {
                Ok(consumed) => consumed,
                Err(_) => break,
            }
        };

        let rest = inbound.len() - consumed;
        inbound.copy_within(consumed.., 0);
        inbound.truncate(rest);
    }
}

fn read_loop(stream: TcpStream, shared: SharedConnection) {
    let Ok(read_stream) = stream.try_clone() else {
        shared.open.store(false, Ordering::Release);
        return;
    };
    let mut writer = BufWriter::with_capacity(HANDSHAKE_BUFFER_LEN, stream);
    let mut reader = BufReader::with_capacity(READ_BUFFER_LEN, read_stream);

    if greet(&mut reader, &mut writer, &shared) {
        if shared.websocket.load(Ordering::Acquire) {
            framed_loop(&mut reader, &shared);
        } else {
            stream_loop(&mut reader, &shared);
        }
    }

    shared.open.store(false, Ordering::Release);
}

fn write_loop(stream: TcpStream, shared: SharedConnection) {
    let mut writer = BufWriter::with_capacity(WRITE_BUFFER_LEN, stream);

    while !shared.greeted.load(Ordering::Acquire) && shared.running.load(Ordering::Acquire) {
        thread::sleep(Duration::from_millis(1));
    }

    loop {
        let open = shared.open.load(Ordering::Acquire);
        let bytes: Vec<u8> = std::mem::take(&mut *shared.outgoing.lock().unwrap());

        if !bytes.is_empty() {
            let result = if shared.websocket.load(Ordering::Acquire) {
                websocket::write_frame(&mut writer, websocket::Opcode::BINARY, &bytes)
                    .and_then(|()| writer.flush())
            } else {
                writer.write_all(&bytes).and_then(|()| writer.flush())
            };
            if result.is_err() {
                break;
            }
            continue;
        }

        if !open || !shared.running.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }

    shared.open.store(false, Ordering::Release);
}

fn accept_loop(
    running: Arc<AtomicBool>,
    accepted: Arc<Mutex<Vec<Accepted>>>,
    listener: TcpListener,
) {
    while running.load(Ordering::Acquire) {
        let stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(_) => break,
        };

        let shared = SharedConnection::new(running.clone());

        let Ok(read_stream) = stream.try_clone() else {
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        };
        let Ok(write_stream) = stream.try_clone() else {
            let _ = stream.shutdown(Shutdown::Both);
            continue;
        };

        let reader_shared = shared.clone();
        let reader_thread = thread::Builder::new()
            .spawn(move || read_loop(read_stream, reader_shared))
            .ok();
        let writer_shared = shared.clone();
        let writer_thread = thread::Builder::new()
            .spawn(move || write_loop(write_stream, writer_shared))
            .ok();
        if reader_thread.is_none() || writer_thread.is_none() {
            shared.open.store(false, Ordering::Release);
        }

        accepted.lock().unwrap().push(Accepted {
            stream,
            shared,
            reader_thread,
            writer_thread,
        });
    }
}

// ---------------------------------------------------------------------------
// Tick helpers
// ---------------------------------------------------------------------------

fn drain_pending(dims: &mut [Dim; 2], connection: &mut Connection) -> session::SessionResult {
    let pending: Vec<Packet> =
        std::mem::take(&mut *connection.shared.pending.lock().unwrap());
    let level = level_for(dims, connection);
    for message in pending {
        connection.session.handle(level, message)?;
    }
    Ok(())
}

fn queue_outbox(connection: &mut Connection) {
    let bytes = connection.session.take_outbox();
    if bytes.is_empty() {
        return;
    }
    connection
        .shared
        .outgoing
        .lock()
        .unwrap()
        .extend_from_slice(&bytes);
}

fn find_spawn(level: &mut game::Level) -> Result<[i32; 3]> {
    level
        .world_map
        .ensure_decorated(&mut level.generator, 0, 0);

    let mut y: i32 = rosebed_chunk::chunk::HEIGHT as i32 - 2;
    while y > 0 {
        if level
            .world_map
            .get_block(BlockPos::new(8, y, 8))
            .material()
            .is_solid()
        {
            return Ok([8, y + 1, 8]);
        }
        y -= 1;
    }
    Ok([8, 64, 8])
}

fn save_world(server: &mut Server, name: &str) -> Result<()> {
    let info = {
        let home = dim_of(&server.dims, world::Dimension::Overworld);
        save::LevelInfo {
            seed: home.level.generator.world_seed(),
            spawn: home.level.spawn,
            time: home.level.world_map.time,
            raining: home.level.world_map.weather.raining,
            rain_time: home.level.world_map.weather.rain_time,
            thundering: home.level.world_map.weather.thundering,
            thunder_time: home.level.world_map.weather.thunder_time,
            last_played: region_file::RegionFile::unix_milliseconds(),
            size_on_disk: home.handle.disk_size() as i64,
            name: name.as_bytes().to_vec(),
            player: None,
        }
    };
    dim_of_mut(&mut server.dims, world::Dimension::Overworld)
        .handle
        .write_level(&info)?;

    for dim in &mut server.dims {
        dim.level.world_map.save_dirty_maps()?;
        dim.level.world_map.begin_save_round();
        while dim
            .level
            .world_map
            .save_queued_chunks(SAVE_CHUNKS_PER_PASS)?
            > 0
        {}
    }
    Ok(())
}

fn broadcast_chat(server: &mut Server, line: &str) {
    log_info(line);
    for connection in &mut server.connections {
        let _ = connection.session.send_chat(line);
    }
}

fn broadcast_swing(server: &mut Server, from_index: usize) {
    let Some(player) = server.connections[from_index].session.player.clone() else {
        return;
    };
    let from_dimension = server.connections[from_index].session.dimension;
    let id = player.borrow().base.id;
    for (index, connection) in server.connections.iter_mut().enumerate() {
        if index == from_index {
            continue;
        }
        if connection.session.dimension != from_dimension {
            continue;
        }
        let _ = connection.session.send_swing(id);
    }
}

fn broadcast_sleep(server: &mut Server, from_index: usize, change: SleepChange) {
    let Some(player) = server.connections[from_index].session.player.clone() else {
        return;
    };
    let from_dimension = server.connections[from_index].session.dimension;
    let id = player.borrow().base.id;
    for connection in &mut server.connections {
        if connection.session.dimension != from_dimension {
            continue;
        }
        match change {
            SleepChange::LayDown(bed) => {
                let _ = connection.session.send_sleep(id, bed);
            }
            SleepChange::WakeUp => {
                let _ = connection.session.send_wake_up(id);
            }
        }
    }
    if change == SleepChange::WakeUp {
        let _ = server.connections[from_index].session.send_position();
    }
}

fn broadcast_sign(server: &mut Server, which: world::Dimension, at: BlockPos) {
    let dim_index = dims_index(&server.dims, which);
    let Some(post) = server.dims[dim_index].level.world_map.sign_at(at) else {
        return;
    };
    for connection in &mut server.connections {
        if connection.session.dimension != which {
            continue;
        }
        if !connection.session.sees_chunk_at(at.x, at.z) {
            continue;
        }
        let _ = connection.session.send_sign(at, post);
    }
}

fn broadcast_equipment(server: &mut Server, from_index: usize) {
    let Some(player) = server.connections[from_index].session.player.clone() else {
        return;
    };

    let mut changed = [false; session::EQUIPMENT_SLOTS];
    if !server.connections[from_index]
        .session
        .refresh_equipment(&mut changed)
    {
        return;
    }

    let from_dimension = server.connections[from_index].session.dimension;
    let id = player.borrow().base.id;
    for (slot, dirty) in changed.iter().enumerate() {
        if !dirty {
            continue;
        }
        let worn = session::equipment_at(&player.borrow(), slot);
        for (index, connection) in server.connections.iter_mut().enumerate() {
            if index == from_index {
                continue;
            }
            if connection.session.dimension != from_dimension {
                continue;
            }
            let _ = connection.session.send_equipment(id, slot, worn);
        }
    }
}

fn announce_all(server: &mut Server, who: &str, joined: bool) {
    for connection in &mut server.connections {
        let _ = connection.session.announce(who, joined);
    }
}

fn collect_peers(
    server: &Server,
    dim_index: usize,
    out: &mut Vec<session::Peer>,
) -> Result<()> {
    out.clear();
    let dimension = server.dims[dim_index].dimension;
    for connection in &server.connections {
        if connection.session.state != session::State::Playing {
            continue;
        }
        if connection.session.dimension != dimension {
            continue;
        }
        let Some(player) = connection.session.player.clone() else {
            continue;
        };
        let id = player.borrow().base.id;
        let name = player.borrow().name.clone();
        out.push(session::Peer {
            id,
            body: session::PeerBody::Player { name, player },
        });
    }

    session::collect_world_peers(&server.dims[dim_index].level, out);
    Ok(())
}

fn dims_index(dims: &[Dim; 2], which: world::Dimension) -> usize {
    dims.iter()
        .position(|dim| dim.dimension == which)
        .unwrap_or(0)
}

fn two_dim_levels(
    dims: &mut [Dim; 2],
    first: usize,
    second: usize,
) -> (&mut game::Level, &mut game::Level) {
    assert_ne!(first, second, "dimensions are distinct");
    if first < second {
        let (left, right) = dims.split_at_mut(second);
        (&mut left[first].level, &mut right[0].level)
    } else {
        let (left, right) = dims.split_at_mut(first);
        (&mut right[0].level, &mut left[second].level)
    }
}

fn send_through_portal(dims: &mut [Dim; 2], connection: &mut Connection) -> Result<()> {
    let from = connection.session.dimension;
    let target = match from {
        world::Dimension::Overworld => world::Dimension::Nether,
        world::Dimension::Nether => world::Dimension::Overworld,
    };
    let scale = generator_dimension(world::Dimension::Nether).coordinate_scale();

    let Some(player) = connection.session.player.clone() else {
        return Ok(());
    };
    let at = player.borrow().base.position;
    let x = if target == world::Dimension::Nether {
        at.x / scale
    } else {
        at.x * scale
    };
    let z = if target == world::Dimension::Nether {
        at.z / scale
    } else {
        at.z * scale
    };

    let from_index = dims_index(dims, from);
    let target_index = dims_index(dims, target);
    let (from_level, to_level) = two_dim_levels(dims, from_index, target_index);
    connection
        .session
        .travel(from_level, to_level, target, x, at.y, z)?;
    Ok(())
}

fn tick(server: &mut Server) -> Result<()> {
    server.adopt();
    server.tick_count += 1;

    let mut index: usize = 0;
    while index < server.connections.len() {
        let was_playing = server.connections[index].session.state == session::State::Playing;
        let _ = drain_pending(&mut server.dims, &mut server.connections[index]);
        if !was_playing && server.connections[index].session.state == session::State::Playing {
            let who =
                String::from_utf8_lossy(server.connections[index].session.name.text()).into_owned();
            announce_all(server, &who, true);
        }
        if let Some(line) = server.connections[index].session.take_chat() {
            let text = String::from_utf8_lossy(line.text()).into_owned();
            broadcast_chat(server, &text);
        }
        if server.connections[index].session.take_swing() {
            broadcast_swing(server, index);
        }
        if let Some(at) = server.connections[index].session.take_sign() {
            let which = server.connections[index].session.dimension;
            broadcast_sign(server, which, at);
        }
        if let Some(broke) = server.connections[index].session.take_break() {
            let which = server.connections[index].session.dimension;
            broadcast_aux_sfx(server, which, AuxSfx::BlockBreak, broke.pos, broke.data, Some(index));
        }
        if server.connections[index]
            .shared
            .outgoing
            .lock()
            .unwrap()
            .len()
            < OUTGOING_HIGH_WATER
        {
            let dimension = server.connections[index].session.dimension;
            let level = &mut dim_of_mut(&mut server.dims, dimension).level;
            let _ = server.connections[index]
                .session
                .stream_chunks(level, session::CHUNKS_PER_TICK);
        }

        if !server.connections[index].open()
            || server.connections[index].session.state == session::State::Closed
        {
            if server.connections[index].session.player.is_some() {
                let who =
                    String::from_utf8_lossy(server.connections[index].session.name.text())
                        .into_owned();
                announce_all(server, &who, false);
            }
            queue_outbox(&mut server.connections[index]);
            server.connections[index].set_open(false);
            let dimension = server.connections[index].session.dimension;
            let level = &mut dim_of_mut(&mut server.dims, dimension).level;
            server.connections[index].session.leave(level);
            let _ = server.connections[index].stream.shutdown(Shutdown::Both);
            let connection = server.connections.remove(index);
            server.retired.push(connection);
            continue;
        }
        index += 1;
    }

    for dim in &mut server.dims {
        dim.level.tick();
    }
    // The world's sinks queued notes and effects during the tick; send them
    // now that the world borrow is released.
    for index in 0..server.dims.len() {
        let dimension = server.dims[index].dimension;
        let notes = std::mem::take(&mut server.dims[index].note_events);
        let effects = std::mem::take(&mut server.dims[index].aux_sfx_events);
        for note in notes {
            play_note(server, dimension, note.pos, note.instrument, note.pitch);
        }
        for effect in effects {
            play_aux_sfx(server, dimension, effect.effect, effect.pos, effect.data);
        }
    }
    for index in 0..server.dims.len() {
        flush_block_changes(&mut server.dims, &mut server.connections, index)?;
    }

    for index in 0..server.connections.len() {
        let dimension = server.connections[index].session.dimension;
        let level = &mut dim_of_mut(&mut server.dims, dimension).level;
        let travelling = server.connections[index]
            .session
            .tick_player(level)
            .unwrap_or(false);
        if travelling {
            let _ = send_through_portal(&mut server.dims, &mut server.connections[index]);
        }
    }

    let mut peers: Vec<session::Peer> = Vec::new();
    for index in 0..server.dims.len() {
        collect_peers(server, index, &mut peers)?;
        let dimension = server.dims[index].dimension;

        for connection in &mut server.connections {
            if connection.session.dimension != dimension {
                continue;
            }
            let _ = connection.session.track_peers(&peers);
        }

        for blast_index in 0..server.dims[index].blasts.len() {
            let at = server.dims[index].blasts[blast_index].at;
            let size = server.dims[index].blasts[blast_index].size;
            let first = server.dims[index].blasts[blast_index].first;
            let count = server.dims[index].blasts[blast_index].count;
            let broken = &server.dims[index].blast_blocks[first..][..count];
            for connection in &mut server.connections {
                if connection.session.dimension != dimension {
                    continue;
                }
                let _ = connection
                    .session
                    .send_blast(game::Blast { at, size }, broken);
            }
        }
        server.dims[index].blasts.clear();
        server.dims[index].blast_blocks.clear();

        for bolt_index in 0..server.dims[index].struck.len() {
            let id = server.dims[index].struck[bolt_index].id;
            let at = server.dims[index].struck[bolt_index].at;
            for connection in &mut server.connections {
                if connection.session.dimension != dimension {
                    continue;
                }
                let _ = connection.session.send_lightning(id, at);
            }
        }
        server.dims[index].struck.clear();

        for taken_index in 0..server.dims[index].collected.len() {
            let item = server.dims[index].collected[taken_index].item;
            let by = server.dims[index].collected[taken_index].by;
            for connection in &mut server.connections {
                if connection.session.dimension != dimension {
                    continue;
                }
                let _ = connection.session.send_collect(item, by);
            }
        }
        server.dims[index].collected.clear();
    }

    for index in 0..server.connections.len() {
        if let Some(change) = server.connections[index].session.take_sleep_change() {
            broadcast_sleep(server, index, change);
        }
    }

    for index in 0..server.connections.len() {
        let dimension = server.connections[index].session.dimension;
        let sky = dim_of(&server.dims, dimension)
            .level
            .world_map
            .weather
            .clone();
        let _ = server.connections[index]
            .session
            .send_rain_state(sky.raining);
        let _ = server.connections[index].session.report_health();
        broadcast_equipment(server, index);
        let _ = server.connections[index].session.send_riding();
        let dimension = server.connections[index].session.dimension;
        let level = &mut dim_of_mut(&mut server.dims, dimension).level;
        let _ = server.connections[index].session.sync_window(level);
        let _ = server.connections[index].session.ping_if_quiet();
        queue_outbox(&mut server.connections[index]);
    }

    server.ticks_since_save += 1;
    Ok(())
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    run_with_args(&args)
}

pub fn run_with_args(args: &[String]) -> Result<()> {
    let options = parse_args(args)?;

    let saves_dir = save::open_saves_dir(Path::new("."))?;

    let mut overworld_handle = save::open(&saves_dir, &options.folder)?;
    let mut nether_handle = save::open(&saves_dir, &options.folder)?;
    nether_handle.use_dimension(generator_dimension(world::Dimension::Nether))?;
    // Both handles share one world folder and one session lock; the second
    // `open` rewrites the lock stamp, so keep the first handle's copy in step.
    overworld_handle.lock_stamp = nether_handle.lock_stamp;

    let stored: Option<save::LevelInfo> = overworld_handle.read_level().ok();

    let mut seed_source = world::JavaRandom::new(region_file::RegionFile::unix_milliseconds());
    let seed = match &stored {
        Some(info) => info.seed,
        None => options.seed.unwrap_or_else(|| seed_source.next_long()),
    };

    let mut server = Server {
        dims: [
            Dim::new(
                world::Dimension::Overworld,
                game::Level::init(world::Generator::init(world::Dimension::Overworld, seed)),
                overworld_handle,
            ),
            Dim::new(
                world::Dimension::Nether,
                game::Level::init(world::Generator::init(world::Dimension::Nether, seed)),
                nether_handle,
            ),
        ],
        connections: Vec::new(),
        retired: Vec::new(),
        accepted: Arc::new(Mutex::new(Vec::new())),
        running: Arc::new(AtomicBool::new(true)),
        tick_count: 0,
        ticks_since_save: 0,
    };

    for dim in &mut server.dims {
        dim.level.attach();
        // PORT-STUB: the world's persistence hook stays unwired. It holds a
        // `*mut rosebed_world::save_adapter::Save`, while the server owns
        // `rosebed_save::save::Save` handles (`Dim::handle`). The adapter's
        // only constructor is `Save::open`, which calls `save::open` and
        // rewrites the session lock that `write_level`/`write_chunk` check,
        // and the adapter exposes neither the server's level.dat methods nor
        // `use_dimension` for the Nether region directory. `save_world` still
        // writes level.dat through `Dim::handle`, but chunk data is only
        // saved once the hook can be wired.
        dim.level.world_map.access = Some(world_access(dim));
        let context = dim as *mut Dim as *mut ();
        dim.level.world_map.note_sink = Some(rosebed_world::world::NoteSink {
            context,
            play_note: note_sink_play,
        });
        dim.level.world_map.aux_sfx_sink = Some(rosebed_world::world::AuxSfxSink {
            context,
            play: aux_sfx_sink_play,
        });
        dim.level.world_map.brightness =
            light::brightness_table(generator_dimension(dim.dimension).ambient_light());
        dim.level.world_map.has_sky = dim.dimension.has_sky();
        dim.level.world_map.difficulty = options.difficulty;
        dim.level.world_map.pvp = options.pvp;
    }
    dim_of_mut(&mut server.dims, world::Dimension::Nether)
        .level
        .entities
        .next_entity_id = NETHER_ID_BASE;

    match &stored {
        Some(info) => {
            let home = server.overworld();
            home.spawn = info.spawn;
            home.world_map.time = info.time;
            home.world_map.weather = rosebed_core::world::weather::Weather {
                raining: info.raining,
                rain_time: info.rain_time,
                thundering: info.thundering,
                thunder_time: info.thunder_time,
                ..Default::default()
            };
            home.world_map.weather.settle();
        }
        None => {
            let spawn = find_spawn(&mut server.dims[0].level)?;
            server.dims[0].level.spawn = spawn;
        }
    }
    let spawn = server.dims[0].level.spawn;
    dim_of_mut(&mut server.dims, world::Dimension::Nether)
        .level
        .spawn = spawn;

    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, options.port));
    let listener = TcpListener::bind(address)?;

    log_info(&format!(
        "rosebed server listening on port {}: world \"{}\", seed {}, spawn {},{},{}{}",
        options.port,
        options.folder,
        seed,
        spawn[0],
        spawn[1],
        spawn[2],
        if stored.is_none() { " (new)" } else { "" },
    ));

    let accept_thread = {
        let running = server.running.clone();
        let accepted = server.accepted.clone();
        thread::spawn(move || accept_loop(running, accepted, listener))
    };

    let mut timer = Timer::new(TICKS_PER_SECOND as f32, monotonic_ns());
    while server.running.load(Ordering::Acquire) {
        timer.advance(monotonic_ns());
        for _ in 0..timer.elapsed_ticks.max(0) as usize {
            tick(&mut server)?;
        }

        if server.ticks_since_save >= AUTOSAVE_INTERVAL_TICKS {
            server.ticks_since_save = 0;
            if let Err(err) = save_world(&mut server, &options.folder) {
                log_err(&format!("autosave failed: {err}"));
            }
        }

        if let Some(limit) = options.ticks {
            if server.tick_count >= limit {
                server.running.store(false, Ordering::Release);
            }
        }
        thread::sleep(Duration::from_millis(1));
    }

    if let Ok(stream) = TcpStream::connect(SocketAddr::from((Ipv4Addr::LOCALHOST, options.port)))
    {
        drop(stream);
    }
    let _ = accept_thread.join();
    // The accept thread may have handed over the knock connection just before
    // exiting; the Zig server already had it adopted under the mutex.
    server.adopt();

    for index in 0..server.connections.len() {
        server.connections[index].set_open(false);
        let dimension = server.connections[index].session.dimension;
        let level = &mut dim_of_mut(&mut server.dims, dimension).level;
        server.connections[index].session.leave(level);
        let _ = server.connections[index].stream.shutdown(Shutdown::Both);
    }
    server.retired.append(&mut server.connections);

    for connection in &mut server.retired {
        if let Some(thread) = connection.reader_thread.take() {
            let _ = thread.join();
        }
        if let Some(thread) = connection.writer_thread.take() {
            let _ = thread.join();
        }
        connection.deinit();
    }

    if let Err(err) = save_world(&mut server, &options.folder) {
        log_err(&format!("could not save the world: {err}"));
    }

    log_info(&format!(
        "rosebed server stopped after {} ticks",
        server.tick_count
    ));

    for dim in &mut server.dims {
        dim.pending.clear();
        dim.level.deinit();
        dim.handle.close();
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_batches_distinct_blocks_ignores_repeats_and_stops_storing_past_ten() {
        let mut updates = ChunkUpdates::default();

        updates.note(3, 40, 5);
        assert_eq!(1, updates.count);

        updates.note(3, 40, 5);
        assert_eq!(1, updates.count);

        let mut y: u32 = 41;
        while updates.count < MAX_BATCHED_BLOCKS {
            updates.note(3, y, 5);
            y += 1;
        }
        assert_eq!(MAX_BATCHED_BLOCKS, updates.count);

        updates.note(9, 60, 12);
        assert_eq!(MAX_BATCHED_BLOCKS, updates.count);
        assert_eq!(9, updates.max_x);
        assert_eq!(60, updates.max_y);
        assert_eq!(12, updates.max_z);
    }

    #[test]
    fn the_box_a_full_batch_resends_covers_every_change_snapped_to_whole_nibbles() {
        let mut updates = ChunkUpdates::default();
        updates.note(4, 41, 7);
        updates.note(6, 44, 9);

        let min_y = updates.min_y / 2 * 2;
        let max_y = (updates.max_y / 2 + 1) * 2;

        assert_eq!(40, min_y);
        assert_eq!(0, min_y % 2);
        assert_eq!(0, (max_y - min_y + 2) % 2);
        assert!(min_y <= updates.min_y);
        assert!(min_y + (max_y - min_y + 2) > updates.max_y);
    }

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn defaults_match_the_zig_options() {
        let options = parse_args(&args(&["rosebed-server"])).unwrap();
        assert_eq!(DEFAULT_PORT, options.port);
        assert_eq!("world", options.folder);
        assert_eq!(None, options.seed);
        assert_eq!(None, options.ticks);
        assert_eq!(DEFAULT_DIFFICULTY, options.difficulty);
        assert!(options.pvp);
    }

    #[test]
    fn every_flag_parses_like_parse_args() {
        let options = parse_args(&args(&[
            "rosebed-server",
            "--port",
            "25566",
            "--world",
            "other",
            "--seed",
            "-42",
            "--ticks",
            "1200",
            "--difficulty",
            "hard",
            "--pvp",
            "false",
        ]))
        .unwrap();
        assert_eq!(25566, options.port);
        assert_eq!("other", options.folder);
        assert_eq!(Some(-42), options.seed);
        assert_eq!(Some(1200), options.ticks);
        assert_eq!(Difficulty::Hard, options.difficulty);
        assert!(!options.pvp);
    }

    #[test]
    fn unknown_or_malformed_flags_are_rejected() {
        assert_eq!(
            Err(ArgsError::UnknownArgument),
            parse_args(&args(&["rosebed-server", "--nope"]))
        );
        assert_eq!(
            Err(ArgsError::UnknownArgument),
            parse_args(&args(&["rosebed-server", "--port"]))
        );
        assert_eq!(
            Err(ArgsError::UnknownArgument),
            parse_args(&args(&["rosebed-server", "--difficulty", "insane"]))
        );
        assert_eq!(
            Err(ArgsError::UnknownArgument),
            parse_args(&args(&["rosebed-server", "--pvp", "maybe"]))
        );
        assert_eq!(
            Err(ArgsError::InvalidCharacter),
            parse_args(&args(&["rosebed-server", "--port", "25565x"]))
        );
        assert_eq!(
            Err(ArgsError::Overflow),
            parse_args(&args(&["rosebed-server", "--port", "70000"]))
        );
    }
}
