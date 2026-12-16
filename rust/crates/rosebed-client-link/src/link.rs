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
//! memory, and `std::net`/`std::thread` are the IO layer. The packet codec is
//! `rosebed-net`'s real port. Modules whose real ports cannot be driven from
//! here keep a thin adapter in [`shims`], each marked `PORT-STUB`.

use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rosebed_net::packet;

use self::shims::{game, remote};

pub const READ_BUFFER_LEN: usize = 64 * 1024;
pub const WRITE_BUFFER_LEN: usize = 32 * 1024;

/// The Rust stand-in for Zig's inferred `!T` error union.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The Rust stand-in for a Zig `!T` return.
pub type Result<T> = std::result::Result<T, Error>;

/// A fixed-size, truncated view of a username, mirroring `Link.NameBuffer`.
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

/// The mutex-guarded part of a link: the inbox, the outgoing queue and the
/// `open` flag (all under one mutex in the Zig original).
struct LinkState {
    inbox: Vec<packet::Packet>,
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
        link.connection.begin(username)?;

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
        let bytes = self.connection.take_outbox();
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
        open && self.connection.state() != remote::State::Closed
    }

    /// `Link.disconnectReason`: the kick reason, if the server sent one.
    pub fn disconnect_reason(&self) -> Option<&str> {
        self.connection.disconnect().map(|reason| reason.reason.as_str())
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
///
/// `rosebed-net`'s reader decodes from a byte slice rather than a stream, so
/// the loop buffers whatever the socket delivers and decodes every complete
/// packet, keeping a partial tail for the next read.
fn read_loop(stream: TcpStream, shared: Arc<Shared>) {
    let mut reader = BufReader::with_capacity(READ_BUFFER_LEN, stream);
    let mut pending: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];

    'outer: while shared.running.load(Ordering::Acquire) {
        let read = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => read,
            Err(_) => break,
        };
        pending.extend_from_slice(&chunk[..read]);

        let mut cursor = packet::Reader::new(&pending);
        let mut consumed = 0;
        loop {
            match packet::read(&mut cursor, false) {
                Ok(message) => {
                    consumed = cursor.position();
                    shared.lock().inbox.push(message);
                }
                Err(packet::ReadError::EndOfStream) => break,
                Err(_) => break 'outer,
            }
        }
        pending.drain(..consumed);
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

/// Thin adapters for the rosebed modules `Link.zig` and `WebLink.zig` import
/// whose real ports cannot be driven directly from this crate. Every item
/// here is a `PORT-STUB`.
pub mod shims {
    /// PORT-STUB: `remote` from `src/remote/root.zig`. `rosebed-remote` is the
    /// real port, but its `Connection::handle` takes `&mut game::Level` from
    /// its own `shims::game` module, which is `pub(crate)`: outside the crate
    /// that type can be neither named nor constructed, and the crate
    /// re-exports neither it nor the module. This adapter therefore drives the
    /// real connection for everything that does not need a level (`begin`,
    /// the outbox, `state`, `disconnect`) and keeps only the kick handling the
    /// link layer observes.
    pub mod remote {
        use rosebed_net::packet::Packet;
        use rosebed_remote::connection::Connection as Inner;

        pub use rosebed_remote::connection::{Disconnect, State};

        use super::game::Level;
        use crate::link::Result;

        #[derive(Default)]
        pub struct Connection {
            inner: Inner,
        }

        impl Connection {
            pub fn deinit(&mut self) {
                self.inner.deinit();
            }

            pub fn begin(&mut self, username: &str) -> Result<()> {
                self.inner.begin(username)?;
                Ok(())
            }

            pub fn take_outbox(&mut self) -> Vec<u8> {
                self.inner.take_outbox()
            }

            pub fn state(&self) -> State {
                self.inner.state
            }

            pub fn disconnect(&self) -> Option<&Disconnect> {
                self.inner.disconnect.as_ref()
            }

            pub fn handle(
                &mut self,
                _level: &mut Level,
                _username: &[u8],
                message: Packet,
            ) -> Result<()> {
                // `Inner::handle` is unreachable from here (see above); the
                // link only needs a kick to close the connection, keeping the
                // first reason like `Inner`'s `fail`.
                if let Packet::KickDisconnect { reason } = message {
                    if self.inner.disconnect.is_none() {
                        self.inner.disconnect = Some(Disconnect { reason, owned: true });
                    }
                    self.inner.state = State::Closed;
                }
                Ok(())
            }
        }
    }

    /// PORT-STUB: `game` from `src/game/root.zig`. The real port
    /// (`rosebed-level`) is shaped around `Rc<RefCell<Player>>` with its own
    /// entity and inventory types, and `rosebed-remote`'s `Connection` drives a
    /// different private `Level` of its own; the link only needs the `Level`
    /// type its `pump` passes through.
    pub mod game {
        #[derive(Default)]
        pub struct Level;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::net::TcpListener;
    use std::time::Instant;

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
            let mut writer = packet::Writer::new();
            packet::write(&mut writer, &packet::Packet::KeepAlive).unwrap();
            packet::write(&mut writer, &packet::Packet::KickDisconnect { reason: "bye".into() })
                .unwrap();
            socket.write_all(writer.as_bytes()).unwrap();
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
