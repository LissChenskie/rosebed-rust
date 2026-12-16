//! Port of `src/client/Link.zig`: the native client's threaded TCP link.
//!
//! A [`Link`] owns the stream to the server, the [`remote::Connection`] state
//! machine and two worker threads. The reader thread decodes packets from the
//! stream onto an inbox; the writer thread drains an outgoing byte queue onto
//! the stream. The inbox, the outgoing queue and the `open` flag share one
//! mutex, exactly like the Zig original, and `running` is the atomic the owner
//! clears to stop both threads.
//!
//! Zig's allocator and `std.Io` parameters disappear: Rust values own their
//! memory, and `std::net`/`std::thread` are the IO layer. Rosebed modules this
//! file imports that are not ported in this crate live in [`shims`], each
//! marked `PORT-STUB`.

use std::io::{self, BufReader, BufWriter, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use self::shims::{game, net, remote};

pub const READ_BUFFER_LEN: usize = 64 * 1024;
pub const WRITE_BUFFER_LEN: usize = 32 * 1024;

/// The Rust stand-in for Zig's inferred `!T` error union.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The Rust stand-in for a Zig `!T` return.
pub type Result<T> = std::result::Result<T, Error>;

/// A fixed-size, truncated view of a username, mirroring `Link.NameBuffer`.
#[derive(Clone)]
pub struct NameBuffer {
    pub bytes: [u8; net::packet::MAX_USERNAME as usize],
    pub len: usize,
}

impl Default for NameBuffer {
    fn default() -> NameBuffer {
        NameBuffer { bytes: [0; net::packet::MAX_USERNAME as usize], len: 0 }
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

/// The mutex-guarded part of a link: the inbox, the outgoing queue and the
/// `open` flag (all under one mutex in the Zig original).
struct LinkState {
    inbox: Vec<net::packet::Packet>,
    outgoing: Vec<u8>,
    open: bool,
}

/// The part of a [`Link`] its two worker threads touch.
struct Shared {
    running: AtomicBool,
    state: Mutex<LinkState>,
}

impl Shared {
    fn new() -> Shared {
        Shared {
            running: AtomicBool::new(true),
            state: Mutex::new(LinkState { inbox: Vec::new(), outgoing: Vec::new(), open: true }),
        }
    }

    /// The Zig mutex cannot poison; recover the guarded state if a worker
    /// panicked instead of propagating the poison.
    fn lock(&self) -> MutexGuard<'_, LinkState> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The native client's link to a server, mirroring `Link.zig`.
///
/// The Zig constructor returns `*Link`; the Rust port returns an owned value
/// and [`Link::deinit`] consumes it.
pub struct Link {
    stream: TcpStream,
    pub connection: remote::Connection,
    username: NameBuffer,
    shared: Arc<Shared>,
    reader_thread: Option<JoinHandle<()>>,
    writer_thread: Option<JoinHandle<()>>,
}

impl Link {
    /// `Link.connect`: resolve the address, open the stream, start the
    /// connection and spawn the reader and writer threads.
    pub fn connect(host: &str, port: u16, username: &str) -> Result<Link> {
        let address = resolve(host, port)?;
        let stream = TcpStream::connect(address)?;

        let mut link = Link {
            stream,
            connection: remote::Connection::default(),
            username: NameBuffer::default(),
            shared: Arc::new(Shared::new()),
            reader_thread: None,
            writer_thread: None,
        };
        link.username.set(username);

        let name = link.username.text().to_vec();
        link.connection.begin(&name)?;

        let reader_stream = link.stream.try_clone()?;
        let reader_shared = Arc::clone(&link.shared);
        link.reader_thread = Some(thread::spawn(move || read_loop(reader_stream, reader_shared)));

        let writer_stream = link.stream.try_clone()?;
        let writer_shared = Arc::clone(&link.shared);
        link.writer_thread = Some(thread::spawn(move || write_loop(writer_stream, writer_shared)));

        Ok(link)
    }

    /// `Link.deinit`: stop and join both threads, then release everything.
    pub fn deinit(mut self) {
        self.stop();
        self.connection.deinit();
    }

    /// Stop both workers and join them; idempotent so [`Drop`] can reuse it.
    fn stop(&mut self) {
        self.shared.running.store(false, Ordering::Release);
        let _ = self.stream.shutdown(Shutdown::Both);

        if let Some(thread) = self.reader_thread.take() {
            let _ = thread.join();
        }
        if let Some(thread) = self.writer_thread.take() {
            let _ = thread.join();
        }
    }

    /// `Link.pump`: hand every received packet to the connection.
    pub fn pump(&mut self, level: &mut game::Level) -> Result<()> {
        let messages = {
            let mut state = self.shared.lock();
            std::mem::take(&mut state.inbox)
        };

        for message in messages {
            self.connection.handle(level, self.username.text(), message)?;
        }
        Ok(())
    }

    /// `Link.flush`: move the connection's outbox into the writer queue.
    pub fn flush(&mut self) -> Result<()> {
        let bytes = self.connection.take_outbox()?;
        if bytes.is_empty() {
            return Ok(());
        }

        let mut state = self.shared.lock();
        state.outgoing.extend_from_slice(&bytes);
        Ok(())
    }

    /// `Link.isOpen`: the stream is still open and the connection is not
    /// closed.
    pub fn is_open(&self) -> bool {
        let open = self.shared.lock().open;
        open && self.connection.state != remote::State::Closed
    }

    /// `Link.disconnectReason`: the kick reason, if the server sent one.
    pub fn disconnect_reason(&self) -> Option<&str> {
        self.connection.disconnect.as_ref().map(|reason| reason.reason.as_str())
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        // The Zig type has to be deinitialised by hand; Rust cleanup is
        // automatic, so stopping the workers here keeps a forgotten `Link`
        // from leaking two threads.
        self.stop();
    }
}

/// `Link.resolve`: numeric hosts parse directly, anything else is looked up.
/// `ToSocketAddrs` already tries the numeric parse first, like the original.
fn resolve(host: &str, port: u16) -> io::Result<SocketAddr> {
    (host, port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no address resolved"))
}

/// `Link.readLoop`: decode packets off the stream onto the inbox until the
/// stream ends, a packet is malformed or the link is stopped.
fn read_loop(stream: TcpStream, shared: Arc<Shared>) {
    let mut reader = BufReader::with_capacity(READ_BUFFER_LEN, stream);

    while shared.running.load(Ordering::Acquire) {
        let packet_id = match net::packet::read_id(&mut reader) {
            Ok(id) => id,
            Err(_) => break,
        };
        if !net::packet::direction(packet_id).to_client {
            break;
        }

        let message = match net::packet::read_body(&mut reader, packet_id) {
            Ok(message) => message,
            Err(_) => break,
        };

        shared.lock().inbox.push(message);
    }

    shared.lock().open = false;
}

/// `Link.writeLoop`: drain the outgoing queue onto the stream, sleeping for a
/// millisecond while it is empty, until the link is closed or stopped.
fn write_loop(stream: TcpStream, shared: Arc<Shared>) {
    let mut writer = BufWriter::with_capacity(WRITE_BUFFER_LEN, stream);

    loop {
        let (open, bytes) = {
            let mut state = shared.lock();
            (state.open, std::mem::take(&mut state.outgoing))
        };

        if !bytes.is_empty() {
            if writer.write_all(&bytes).is_err() {
                break;
            }
            if writer.flush().is_err() {
                break;
            }
            continue;
        }

        if !open || !shared.running.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }

    shared.lock().open = false;
}

/// Minimal stand-ins for the rosebed modules `Link.zig` and `WebLink.zig`
/// import that are not ported in this crate. Every item here is a
/// `PORT-STUB`; swap them for the real crates as those land.
pub mod shims {
    /// PORT-STUB: `net` from `src/net/root.zig`. The full protocol codec is
    /// the `rosebed-net` port; only the pieces the two client link files call
    /// are declared here.
    pub mod net {
        /// PORT-STUB: `net.websocket` from `src/net/websocket.zig` - only the
        /// close code `WebLink.zig` sends.
        pub mod websocket {
            pub const NORMAL_CLOSURE: u16 = 1000;
        }

        /// PORT-STUB: `net.packet` from `src/net/packet.zig`. Only the packets
        /// these two client files actually move are encoded: the opening
        /// handshake, the keep-alive and a kick. Unknown ids are rejected,
        /// exactly like `readId` rejects ids the protocol does not define.
        pub mod packet {
            use std::io::{Cursor, Read};

            pub const MAX_USERNAME: u16 = 16;
            pub const MAX_KICK_REASON: u16 = 100;

            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub struct Direction {
                pub to_client: bool,
                pub to_server: bool,
            }

            /// The packet ids this shim knows.
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            #[repr(u8)]
            pub enum Id {
                KeepAlive = 0,
                Handshake = 2,
                KickDisconnect = 255,
            }

            impl Id {
                pub fn from_u8(raw: u8) -> Option<Id> {
                    Some(match raw {
                        0 => Id::KeepAlive,
                        2 => Id::Handshake,
                        255 => Id::KickDisconnect,
                        _ => return None,
                    })
                }

                pub fn as_u8(self) -> u8 {
                    self as u8
                }
            }

            /// Only the three known ids; all three may travel both ways in
            /// the real table.
            pub fn direction(id: Id) -> Direction {
                match id {
                    Id::KeepAlive | Id::Handshake | Id::KickDisconnect => {
                        Direction { to_client: true, to_server: true }
                    }
                }
            }

            #[derive(Clone, Debug, PartialEq)]
            pub enum Packet {
                KeepAlive,
                Handshake { username: String },
                KickDisconnect { reason: String },
            }

            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum ReadError {
                UnknownPacketId,
                WrongDirection,
                StringTooLong,
                NegativeLength,
                InvalidUtf16,
                EndOfStream,
            }

            impl std::fmt::Display for ReadError {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    let message = match self {
                        ReadError::UnknownPacketId => "unknown packet id",
                        ReadError::WrongDirection => "packet sent in the wrong direction",
                        ReadError::StringTooLong => "string too long",
                        ReadError::NegativeLength => "negative length",
                        ReadError::InvalidUtf16 => "invalid UTF-16 text",
                        ReadError::EndOfStream => "end of stream",
                    };
                    f.write_str(message)
                }
            }

            impl std::error::Error for ReadError {}

            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum WriteError {
                StringTooLong,
            }

            impl std::fmt::Display for WriteError {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    match self {
                        WriteError::StringTooLong => f.write_str("string too long"),
                    }
                }
            }

            impl std::error::Error for WriteError {}

            fn read_u8<R: Read>(r: &mut R) -> Result<u8, ReadError> {
                let mut byte = [0u8; 1];
                r.read_exact(&mut byte).map_err(|_| ReadError::EndOfStream)?;
                Ok(byte[0])
            }

            fn read_i16<R: Read>(r: &mut R) -> Result<i16, ReadError> {
                let mut bytes = [0u8; 2];
                r.read_exact(&mut bytes).map_err(|_| ReadError::EndOfStream)?;
                Ok(i16::from_be_bytes(bytes))
            }

            fn read_u16<R: Read>(r: &mut R) -> Result<u16, ReadError> {
                let mut bytes = [0u8; 2];
                r.read_exact(&mut bytes).map_err(|_| ReadError::EndOfStream)?;
                Ok(u16::from_be_bytes(bytes))
            }

            fn read_string<R: Read>(r: &mut R, limit: u16) -> Result<String, ReadError> {
                let length = read_i16(r)?;
                if length < 0 {
                    return Err(ReadError::NegativeLength);
                }
                let length = length as u16;
                if length > limit {
                    return Err(ReadError::StringTooLong);
                }

                let mut units = Vec::with_capacity(length as usize);
                for _ in 0..length {
                    units.push(read_u16(r)?);
                }
                String::from_utf16(&units).map_err(|_| ReadError::InvalidUtf16)
            }

            fn write_string(w: &mut Vec<u8>, text: &str, limit: u16) -> Result<(), WriteError> {
                let length = text.encode_utf16().count();
                if length > limit as usize {
                    return Err(WriteError::StringTooLong);
                }

                w.extend_from_slice(&(length as i16).to_be_bytes());
                for unit in text.encode_utf16() {
                    w.extend_from_slice(&unit.to_be_bytes());
                }
                Ok(())
            }

            pub fn read_id<R: Read>(r: &mut R) -> Result<Id, ReadError> {
                Id::from_u8(read_u8(r)?).ok_or(ReadError::UnknownPacketId)
            }

            pub fn read_body<R: Read>(r: &mut R, packet_id: Id) -> Result<Packet, ReadError> {
                match packet_id {
                    Id::KeepAlive => Ok(Packet::KeepAlive),
                    Id::Handshake => {
                        Ok(Packet::Handshake { username: read_string(r, MAX_USERNAME)? })
                    }
                    Id::KickDisconnect => {
                        Ok(Packet::KickDisconnect { reason: read_string(r, MAX_KICK_REASON)? })
                    }
                }
            }

            pub fn read<R: Read>(r: &mut R, from_client: bool) -> Result<Packet, ReadError> {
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

            /// Reads as many whole packets as `bytes` holds into `out`,
            /// returning how many bytes were consumed; a trailing partial
            /// packet is left unconsumed.
            pub fn drain(
                bytes: &[u8],
                from_client: bool,
                out: &mut Vec<Packet>,
            ) -> Result<usize, ReadError> {
                let mut reader = Cursor::new(bytes);
                let mut consumed = 0;

                loop {
                    match read(&mut reader, from_client) {
                        Ok(message) => {
                            out.push(message);
                            consumed = reader.position() as usize;
                        }
                        Err(ReadError::EndOfStream) => return Ok(consumed),
                        Err(other) => return Err(other),
                    }
                }
            }

            pub fn write(w: &mut Vec<u8>, packet: &Packet) -> Result<(), WriteError> {
                match packet {
                    Packet::KeepAlive => w.push(Id::KeepAlive.as_u8()),
                    Packet::Handshake { username } => {
                        w.push(Id::Handshake.as_u8());
                        write_string(w, username, MAX_USERNAME)?;
                    }
                    Packet::KickDisconnect { reason } => {
                        w.push(Id::KickDisconnect.as_u8());
                        write_string(w, reason, MAX_KICK_REASON)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// PORT-STUB: `remote` from `src/remote/root.zig`. The real port is the
    /// `rosebed-remote` crate; only the `Connection` members `Link.zig` and
    /// `WebLink.zig` use are modelled.
    pub mod remote {
        use super::game::Level;
        use super::net::packet::{self, Packet};
        use crate::link::Result;

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

        /// The greeting/login state machine is not reproduced here: the
        /// connection queues the opening handshake and records a kick, which
        /// is all the link layer observes.
        #[derive(Default)]
        pub struct Connection {
            pub state: State,
            pub disconnect: Option<Disconnect>,
            outbox: Vec<u8>,
        }

        impl Connection {
            pub fn deinit(&mut self) {
                self.outbox.clear();
                self.disconnect = None;
            }

            pub fn begin(&mut self, username: &[u8]) -> Result<()> {
                self.state = State::Greeting;
                let username = String::from_utf8_lossy(username).into_owned();
                self.send(&Packet::Handshake { username })
            }

            fn send(&mut self, message: &Packet) -> Result<()> {
                packet::write(&mut self.outbox, message)?;
                Ok(())
            }

            pub fn take_outbox(&mut self) -> Result<Vec<u8>> {
                Ok(std::mem::take(&mut self.outbox))
            }

            pub fn handle(
                &mut self,
                _level: &mut Level,
                _username: &[u8],
                message: Packet,
            ) -> Result<()> {
                if let Packet::KickDisconnect { reason } = message {
                    self.disconnect = Some(Disconnect { reason, owned: true });
                    self.state = State::Closed;
                }
                Ok(())
            }
        }
    }

    /// PORT-STUB: `game` from `src/game/root.zig`. That port does not exist
    /// yet; the link only needs the `Level` type its `pump` feeds packets into.
    pub mod game {
        #[derive(Default)]
        pub struct Level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::Read as _;
    use std::net::TcpListener;
    use std::time::Instant;

    use self::shims::net::packet::{self as wire, Packet};

    #[test]
    fn name_buffer_truncates_to_the_protocol_limit() {
        let mut name = NameBuffer::default();
        name.set("abcdefghijklmnopqrstuvwxyz");
        assert_eq!(name.text(), b"abcdefghijklmnop");

        name.set("Bob");
        assert_eq!(name.text(), b"Bob");
    }

    #[test]
    fn reads_packets_off_the_stream() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut bytes = Vec::new();
            wire::write(&mut bytes, &Packet::KeepAlive).unwrap();
            wire::write(&mut bytes, &Packet::KickDisconnect { reason: "bye".into() }).unwrap();
            socket.write_all(&bytes).unwrap();
            // Dropping the socket closes it, which ends the reader thread.
        });

        let mut link = Link::connect("127.0.0.1", port, "Tester").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while link.is_open() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(2));
        }

        let mut level = game::Level;
        link.pump(&mut level).unwrap();
        assert_eq!(link.disconnect_reason(), Some("bye"));
        assert!(!link.is_open());

        link.deinit();
        server.join().unwrap();
    }

    #[test]
    fn flush_sends_queued_bytes_to_the_stream() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

            // `connect` queued the opening handshake in the connection's
            // outbox; `flush` moves it to the writer thread, which sends it.
            let mut header = [0u8; 3];
            socket.read_exact(&mut header).unwrap();
            assert_eq!(header[0], 2);
            let length = u16::from_be_bytes([header[1], header[2]]);
            let mut body = vec![0u8; length as usize * 2];
            socket.read_exact(&mut body).unwrap();
            let units: Vec<u16> = body
                .chunks_exact(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect();
            assert_eq!(String::from_utf16(&units).unwrap(), "Tester");
        });

        let mut link = Link::connect("127.0.0.1", port, "Tester").unwrap();
        link.flush().unwrap();

        server.join().unwrap();
        link.deinit();
    }
}
