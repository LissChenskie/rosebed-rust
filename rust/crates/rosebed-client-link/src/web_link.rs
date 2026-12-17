//! Port of `src/client/WebLink.zig`: the browser client's WebSocket link.
//!
//! The Zig original drives a WebSocket through Emscripten's C API, with the
//! browser calling back into `onOpen`/`onMessage`/`onError`/`onClose`. The same
//! extern declarations, `#[repr(C)]` event structs and callbacks are kept
//! here. On native targets the Emscripten API does not exist, so stand-ins are
//! compiled instead (marked `PORT-STUB`).
//!
//! The connection state machine is `rosebed-remote`'s real port, driven with
//! the workspace `Level` through `Connection::handle_with_level`; the packet
//! codec is `rosebed-net`'s real port and the close code is `rosebed-core`'s.

use std::ffi::{c_char, c_void};
use std::fmt;

use rosebed_core::net::websocket;
use rosebed_level::level::Level;
use rosebed_net::packet::{self, Packet};
use rosebed_remote::connection as remote;

pub const MAX_URL_LEN: usize = 256;

/// The thread the WebSocket callbacks are delivered on.
const CALLING_THREAD: usize = 2;

type Socket = i32;

/// The Rust stand-in for Zig's inferred `!T` error union.
pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The Rust stand-in for a Zig `!T` return.
pub type Result<T> = std::result::Result<T, Error>;

/// The errors the Zig code names explicitly; everything else is an opaque
/// boxed error, mirroring Zig's `anyerror`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebLinkError {
    /// `error.NoSpaceLeft`: the formatted URL did not fit in
    /// [`MAX_URL_LEN`] bytes.
    UrlTooLong,
    /// `error.WebSocketUnavailable`: the browser refused to create a socket.
    WebSocketUnavailable,
}

impl fmt::Display for WebLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WebLinkError::UrlTooLong => f.write_str("NoSpaceLeft"),
            WebLinkError::WebSocketUnavailable => f.write_str("WebSocketUnavailable"),
        }
    }
}

impl std::error::Error for WebLinkError {}

#[repr(C)]
struct CreateAttributes {
    url: *const c_char,
    protocols: *const c_char,
    create_on_main_thread: bool,
}

#[allow(dead_code)]
#[repr(C)]
struct OpenEvent {
    socket: Socket,
}

#[allow(dead_code)]
#[repr(C)]
struct MessageEvent {
    socket: Socket,
    data: *const u8,
    num_bytes: u32,
    is_text: bool,
}

#[allow(dead_code)]
#[repr(C)]
struct ErrorEvent {
    socket: Socket,
}

#[allow(dead_code)]
#[repr(C)]
struct CloseEvent {
    socket: Socket,
    was_clean: bool,
    code: u16,
    reason: [u8; 512],
}

type OpenCallback = extern "C" fn(i32, *const OpenEvent, *mut c_void) -> bool;
type MessageCallback = extern "C" fn(i32, *const MessageEvent, *mut c_void) -> bool;
type ErrorCallback = extern "C" fn(i32, *const ErrorEvent, *mut c_void) -> bool;
type CloseCallback = extern "C" fn(i32, *const CloseEvent, *mut c_void) -> bool;

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn emscripten_websocket_new(attributes: *mut CreateAttributes) -> Socket;
    fn emscripten_websocket_send_binary(socket: Socket, data: *const u8, length: u32) -> i32;
    fn emscripten_websocket_close(socket: Socket, code: u16, reason: *const c_char) -> i32;
    fn emscripten_websocket_delete(socket: Socket) -> i32;
    fn emscripten_websocket_set_onopen_callback_on_thread(
        socket: Socket,
        user_data: *mut c_void,
        callback: OpenCallback,
        thread: usize,
    ) -> i32;
    fn emscripten_websocket_set_onmessage_callback_on_thread(
        socket: Socket,
        user_data: *mut c_void,
        callback: MessageCallback,
        thread: usize,
    ) -> i32;
    fn emscripten_websocket_set_onerror_callback_on_thread(
        socket: Socket,
        user_data: *mut c_void,
        callback: ErrorCallback,
        thread: usize,
    ) -> i32;
    fn emscripten_websocket_set_onclose_callback_on_thread(
        socket: Socket,
        user_data: *mut c_void,
        callback: CloseCallback,
        thread: usize,
    ) -> i32;
    fn rosebed_page_is_secure() -> i32;
}

/// PORT-STUB: the Emscripten WebSocket API only exists in the browser build.
/// `rosebed-core::net::websocket` is the server-side HTTP/frame codec, not the
/// browser's WebSocket object, and no workspace crate ports the browser API
/// (`rosebed_page_is_secure` is JS glue emitted by `build.zig`), so nothing
/// real can stand in here. These stand-ins keep the module compiling natively:
/// `connect` still fails with [`WebLinkError::WebSocketUnavailable`], and the
/// page reports itself insecure so `url` builds a `ws://` address.
#[cfg(not(target_os = "emscripten"))]
mod native {
    use super::{
        c_char, c_void, CloseCallback, CreateAttributes, ErrorCallback, MessageCallback,
        OpenCallback, Socket,
    };

    pub unsafe fn emscripten_websocket_new(_attributes: *mut CreateAttributes) -> Socket {
        -1
    }

    pub unsafe fn emscripten_websocket_send_binary(
        _socket: Socket,
        _data: *const u8,
        _length: u32,
    ) -> i32 {
        -1
    }

    pub unsafe fn emscripten_websocket_close(
        _socket: Socket,
        _code: u16,
        _reason: *const c_char,
    ) -> i32 {
        -1
    }

    pub unsafe fn emscripten_websocket_delete(_socket: Socket) -> i32 {
        -1
    }

    pub unsafe fn emscripten_websocket_set_onopen_callback_on_thread(
        _socket: Socket,
        _user_data: *mut c_void,
        _callback: OpenCallback,
        _thread: usize,
    ) -> i32 {
        -1
    }

    pub unsafe fn emscripten_websocket_set_onmessage_callback_on_thread(
        _socket: Socket,
        _user_data: *mut c_void,
        _callback: MessageCallback,
        _thread: usize,
    ) -> i32 {
        -1
    }

    pub unsafe fn emscripten_websocket_set_onerror_callback_on_thread(
        _socket: Socket,
        _user_data: *mut c_void,
        _callback: ErrorCallback,
        _thread: usize,
    ) -> i32 {
        -1
    }

    pub unsafe fn emscripten_websocket_set_onclose_callback_on_thread(
        _socket: Socket,
        _user_data: *mut c_void,
        _callback: CloseCallback,
        _thread: usize,
    ) -> i32 {
        -1
    }

    pub unsafe fn rosebed_page_is_secure() -> i32 {
        0
    }
}

#[cfg(not(target_os = "emscripten"))]
use native::*;

/// A fixed-size, truncated view of a username, mirroring `WebLink.NameBuffer`.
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

/// The browser client's WebSocket link, mirroring `WebLink.zig`.
///
/// The Zig constructor returns `*WebLink`; the Rust port returns an owned
/// [`Box`] so the address handed to the callbacks stays stable, and
/// [`WebLink::deinit`] consumes it.
pub struct WebLink {
    socket: Socket,
    pub connection: remote::Connection,
    username: NameBuffer,
    inbound: Vec<u8>,
    outgoing: Vec<u8>,
    ready: bool,
    failed: bool,
}

impl Default for WebLink {
    fn default() -> WebLink {
        WebLink {
            socket: 0,
            connection: remote::Connection::default(),
            username: NameBuffer::default(),
            inbound: Vec::new(),
            outgoing: Vec::new(),
            ready: false,
            failed: false,
        }
    }
}

fn loopback(host: &str) -> bool {
    host == "localhost" || host == "127.0.0.1" || host == "::1"
}

/// `WebLink.url`: format the WebSocket address into `buffer`, returning the
/// bytes including the trailing NUL the C API needs.
fn url<'a>(buffer: &'a mut [u8], host: &str, port: u16) -> Result<&'a [u8]> {
    let scheme = if !loopback(host) && unsafe { rosebed_page_is_secure() } != 0 {
        "wss"
    } else {
        "ws"
    };
    let text = if host.contains(':') {
        format!("{scheme}://[{host}]:{port}")
    } else {
        format!("{scheme}://{host}:{port}")
    };

    let bytes = text.as_bytes();
    if bytes.len() >= buffer.len() {
        return Err(WebLinkError::UrlTooLong.into());
    }

    buffer[..bytes.len()].copy_from_slice(bytes);
    buffer[bytes.len()] = 0;
    Ok(&buffer[..=bytes.len()])
}

/// `WebLink.connect`: begin the connection and open the browser WebSocket.
pub fn connect(host: &str, port: u16, username: &str) -> Result<Box<WebLink>> {
    let mut buffer = [0u8; MAX_URL_LEN];
    let target = url(&mut buffer, host, port)?;

    let mut link = Box::new(WebLink::default());
    link.username.set(username);
    link.connection.begin(username)?;

    let mut attributes = CreateAttributes {
        url: target.as_ptr() as *const c_char,
        protocols: std::ptr::null(),
        create_on_main_thread: false,
    };
    let socket = unsafe { emscripten_websocket_new(&mut attributes) };
    if socket <= 0 {
        return Err(WebLinkError::WebSocketUnavailable.into());
    }

    link.socket = socket;
    let user_data = &mut *link as *mut WebLink as *mut c_void;
    unsafe {
        emscripten_websocket_set_onopen_callback_on_thread(
            socket,
            user_data,
            on_open,
            CALLING_THREAD,
        );
        emscripten_websocket_set_onmessage_callback_on_thread(
            socket,
            user_data,
            on_message,
            CALLING_THREAD,
        );
        emscripten_websocket_set_onerror_callback_on_thread(
            socket,
            user_data,
            on_error,
            CALLING_THREAD,
        );
        emscripten_websocket_set_onclose_callback_on_thread(
            socket,
            user_data,
            on_close,
            CALLING_THREAD,
        );
    }

    Ok(link)
}

impl WebLink {
    /// `WebLink.deinit`: close and delete the socket, then release the
    /// buffers.
    pub fn deinit(mut self: Box<WebLink>) {
        if self.socket > 0 {
            unsafe {
                emscripten_websocket_close(
                    self.socket,
                    websocket::NORMAL_CLOSURE,
                    std::ptr::null(),
                );
                emscripten_websocket_delete(self.socket);
            }
        }

        self.inbound.clear();
        self.outgoing.clear();
        self.connection.deinit();
    }

    fn send(&mut self) {
        if !self.ready || self.outgoing.is_empty() {
            return;
        }
        let length = u32::try_from(self.outgoing.len())
            .expect("the outgoing buffer does not fit in a u32");
        let result = unsafe {
            emscripten_websocket_send_binary(self.socket, self.outgoing.as_ptr(), length)
        };
        if result != 0 {
            self.failed = true;
            return;
        }
        self.outgoing.clear();
    }

    /// `WebLink.pump`: decode complete packets from the inbound bytes, keep
    /// the partial tail and hand each packet to the connection.
    pub fn pump(&mut self, level: &mut Level) -> Result<()> {
        let mut messages: Vec<Packet> = Vec::new();

        // The Zig switch also re-raises `error.OutOfMemory`; the shim codec
        // allocates through Rust, which aborts instead of returning it.
        let consumed = match packet::drain(&self.inbound, false, &mut messages) {
            Ok(consumed) => consumed,
            Err(_) => {
                self.failed = true;
                return Ok(());
            }
        };

        let rest = self.inbound.len() - consumed;
        self.inbound.copy_within(consumed.., 0);
        self.inbound.truncate(rest);

        for message in messages {
            let username = String::from_utf8_lossy(self.username.text());
            self.connection
                .handle_with_level(level, &username, message)
                .map_err(|error| -> Error { error.to_string().into() })?;
        }
        Ok(())
    }

    /// `WebLink.flush`: move the connection's outbox into the outgoing buffer
    /// and try to send it.
    pub fn flush(&mut self) -> Result<()> {
        let bytes = self.connection.take_outbox();

        if !bytes.is_empty() {
            self.outgoing.extend_from_slice(&bytes);
        }
        self.send();
        Ok(())
    }

    /// `WebLink.isOpen`: not failed and the connection is not closed.
    pub fn is_open(&self) -> bool {
        !self.failed && self.connection.state != remote::State::Closed
    }

    /// `WebLink.disconnectReason`: the kick reason, if the server sent one.
    pub fn disconnect_reason(&self) -> Option<&str> {
        self.connection
            .disconnect
            .as_ref()
            .map(|reason| reason.reason.as_str())
    }
}

extern "C" fn on_open(_event_type: i32, _event: *const OpenEvent, user_data: *mut c_void) -> bool {
    // Emscripten always passes the pointer registered in `connect`.
    let link = unsafe { &mut *(user_data as *mut WebLink) };
    link.ready = true;
    link.send();
    true
}

extern "C" fn on_message(
    _event_type: i32,
    event: *const MessageEvent,
    user_data: *mut c_void,
) -> bool {
    let link = unsafe { &mut *(user_data as *mut WebLink) };
    let event = unsafe { &*event };
    if event.is_text || event.num_bytes == 0 {
        return true;
    }

    let data = unsafe { std::slice::from_raw_parts(event.data, event.num_bytes as usize) };
    match link.inbound.try_reserve(data.len()) {
        Ok(()) => link.inbound.extend_from_slice(data),
        Err(_) => link.failed = true,
    }
    true
}

extern "C" fn on_error(_event_type: i32, _event: *const ErrorEvent, user_data: *mut c_void) -> bool {
    let link = unsafe { &mut *(user_data as *mut WebLink) };
    link.failed = true;
    true
}

extern "C" fn on_close(_event_type: i32, _event: *const CloseEvent, user_data: *mut c_void) -> bool {
    let link = unsafe { &mut *(user_data as *mut WebLink) };
    link.failed = true;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_level() -> Level {
        use rosebed_level::level::world::{Dimension, Generator};
        Level::init(Generator::init(Dimension::Overworld, 1))
    }

    #[test]
    fn name_buffer_truncates_to_the_protocol_limit() {
        let mut name = NameBuffer::default();
        name.set("abcdefghijklmnopqrstuvwxyz");
        assert_eq!(name.text(), b"abcdefghijklmnop");

        name.set("Bob");
        assert_eq!(name.text(), b"Bob");
    }

    #[test]
    fn loopback_hosts_are_recognised() {
        assert!(loopback("localhost"));
        assert!(loopback("127.0.0.1"));
        assert!(loopback("::1"));
        assert!(!loopback("example.org"));
    }

    #[test]
    fn urls_use_ws_for_loopback_and_bracket_ipv6_hosts() {
        let mut buffer = [0u8; MAX_URL_LEN];
        assert_eq!(
            url(&mut buffer, "localhost", 25565).unwrap(),
            b"ws://localhost:25565\0"
        );
        assert_eq!(url(&mut buffer, "::1", 25565).unwrap(), b"ws://[::1]:25565\0");
    }

    #[test]
    fn urls_that_do_not_fit_are_rejected() {
        let mut buffer = [0u8; 8];
        assert!(url(&mut buffer, "localhost", 25565).is_err());
    }

    #[test]
    fn binary_messages_are_buffered_and_text_messages_ignored() {
        let mut link = WebLink::default();
        let data = [1u8, 2, 3];
        let user_data = &mut link as *mut WebLink as *mut c_void;

        let binary =
            MessageEvent { socket: 0, data: data.as_ptr(), num_bytes: 3, is_text: false };
        assert!(on_message(0, &binary, user_data));
        assert_eq!(link.inbound, vec![1, 2, 3]);

        let text = MessageEvent { socket: 0, data: data.as_ptr(), num_bytes: 3, is_text: true };
        assert!(on_message(0, &text, user_data));
        assert_eq!(link.inbound, vec![1, 2, 3]);
    }

    #[test]
    fn pump_drains_packets_and_keeps_the_partial_tail() {
        let mut link = WebLink::default();
        // A keep-alive is only a no-op once the connection is playing.
        link.connection.state = remote::State::Playing;
        let mut writer = packet::Writer::new();
        packet::write(&mut writer, &Packet::KeepAlive).unwrap();
        packet::write(&mut writer, &Packet::KickDisconnect { reason: "bye".into() }).unwrap();
        link.inbound.extend_from_slice(writer.as_bytes());
        // The id of a kick whose body has not arrived yet.
        link.inbound.push(255);

        let mut level = test_level();
        link.pump(&mut level).unwrap();

        assert_eq!(link.inbound, vec![255]);
        assert_eq!(link.disconnect_reason(), Some("bye"));
        assert!(!link.is_open());
    }

    #[test]
    fn flush_queues_the_connection_outbox() {
        let mut link = WebLink::default();
        link.connection.begin("Tester").unwrap();
        link.flush().unwrap();

        assert!(!link.outgoing.is_empty());
        // Not ready yet, so `send` left the bytes queued.
        assert!(!link.failed);
    }

    #[cfg(not(target_os = "emscripten"))]
    #[test]
    fn connect_reports_unavailable_without_a_browser() {
        assert!(connect("localhost", 25565, "Tester").is_err());
    }
}
