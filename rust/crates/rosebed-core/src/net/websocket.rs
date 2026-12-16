//! Port of `src/net/websocket.zig`: the minimal WebSocket server handshake
//! and frame codec used for browser clients.

use std::io::{self, BufRead, Read, Write};

use base64::Engine;
use sha1::{Digest, Sha1};

pub const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
pub const KEY_LENGTH: usize = 24;
pub const ACCEPT_LENGTH: usize = 28;
pub const MAX_REQUEST_BYTES: usize = 8 * 1024;
pub const MAX_PAYLOAD_BYTES: usize = 4 * 1024 * 1024;
pub const NORMAL_CLOSURE: u16 = 1000;

fn proto_error(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

/// Opcodes are not restricted to the known set: the original keeps unknown
/// values as-is (its enum has a `_` arm).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opcode(pub u8);

impl Opcode {
    pub const CONTINUATION: Opcode = Opcode(0);
    pub const TEXT: Opcode = Opcode(1);
    pub const BINARY: Opcode = Opcode(2);
    pub const CLOSE: Opcode = Opcode(8);
    pub const PING: Opcode = Opcode(9);
    pub const PONG: Opcode = Opcode(10);

    pub fn control(self) -> bool {
        self.0 & 0x8 != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub opcode: Opcode,
    pub fin: bool,
}

pub fn accept_key(key: &[u8]) -> [u8; ACCEPT_LENGTH] {
    let mut hash = Sha1::new();
    hash.update(key);
    hash.update(GUID.as_bytes());
    let digest = hash.finalize();

    let encoded = base64::engine::general_purpose::STANDARD.encode(digest);
    let mut accept = [0u8; ACCEPT_LENGTH];
    accept.copy_from_slice(encoded.as_bytes());
    accept
}

pub fn is_upgrade<R: BufRead>(r: &mut R) -> io::Result<bool> {
    let buf = r.fill_buf()?;
    match buf.first() {
        Some(byte) => Ok(*byte == b'G'),
        None => Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
    }
}

fn trim_set<'a>(bytes: &'a [u8], set: &[u8]) -> &'a [u8] {
    let start = bytes
        .iter()
        .position(|b| !set.contains(b))
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !set.contains(b))
        .map(|i| i + 1)
        .unwrap_or(start);
    &bytes[start..end]
}

pub fn read_upgrade<R: BufRead>(r: &mut R) -> io::Result<[u8; ACCEPT_LENGTH]> {
    let mut key: Option<[u8; KEY_LENGTH]> = None;
    let mut read: usize = 0;

    loop {
        let mut raw = Vec::new();
        r.read_until(b'\n', &mut raw)?;
        read += raw.len();
        if read > MAX_REQUEST_BYTES {
            return Err(proto_error("request too long"));
        }

        let line = raw.strip_suffix(b"\n").unwrap_or(&raw);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.is_empty() {
            break;
        }

        let Some(colon) = line.iter().position(|&b| b == b':') else {
            continue;
        };
        let name = trim_set(&line[..colon], b" \t");
        if !name.eq_ignore_ascii_case(b"sec-websocket-key") {
            continue;
        }

        let value = trim_set(&line[colon + 1..], b" \t");
        if value.len() != KEY_LENGTH {
            return Err(proto_error("malformed key"));
        }
        let mut k = [0u8; KEY_LENGTH];
        k.copy_from_slice(value);
        key = Some(k);
    }

    let key = key.ok_or_else(|| proto_error("missing key"))?;
    Ok(accept_key(&key))
}

pub fn write_accept<W: Write>(w: &mut W, accept: &[u8; ACCEPT_LENGTH]) -> io::Result<()> {
    let accept = std::str::from_utf8(accept)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "non-ASCII accept key"))?;
    write!(
        w,
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n\r\n"
    )
}

fn discard_exact<R: Read>(r: &mut R, length: usize) -> io::Result<()> {
    let mut scratch = [0u8; 512];
    let mut left = length;
    while left > 0 {
        let want = left.min(scratch.len());
        r.read_exact(&mut scratch[..want])?;
        left -= want;
    }
    Ok(())
}

pub fn read_frame<R: Read>(r: &mut R, payload: &mut Vec<u8>) -> io::Result<Frame> {
    let mut head = [0u8; 2];
    r.read_exact(&mut head)?;
    let first = head[0];
    let second = head[1];
    if second & 0x80 == 0 {
        return Err(proto_error("unmasked frame"));
    }

    let marker = second & 0x7f;
    let length: usize = match marker {
        126 => {
            let mut b = [0u8; 2];
            r.read_exact(&mut b)?;
            u16::from_be_bytes(b) as usize
        }
        127 => {
            let mut b = [0u8; 8];
            r.read_exact(&mut b)?;
            usize::try_from(u64::from_be_bytes(b)).map_err(|_| proto_error("payload too long"))?
        }
        other => other as usize,
    };
    if length > MAX_PAYLOAD_BYTES {
        return Err(proto_error("payload too long"));
    }

    let mut mask = [0u8; 4];
    r.read_exact(&mut mask)?;
    let frame = Frame {
        opcode: Opcode(first & 0x0f),
        fin: first & 0x80 != 0,
    };

    if frame.opcode.control() {
        discard_exact(r, length)?;
        return Ok(frame);
    }

    let start = payload.len();
    payload.resize(start + length, 0);
    if let Err(err) = r.read_exact(&mut payload[start..]) {
        payload.truncate(start);
        return Err(err);
    }
    for (index, byte) in payload[start..].iter_mut().enumerate() {
        *byte ^= mask[index % mask.len()];
    }

    Ok(frame)
}

pub fn write_frame<W: Write>(w: &mut W, opcode: Opcode, payload: &[u8]) -> io::Result<()> {
    w.write_all(&[0x80 | opcode.0])?;

    if payload.len() < 126 {
        w.write_all(&[payload.len() as u8])?;
    } else if payload.len() <= u16::MAX as usize {
        w.write_all(&[126])?;
        w.write_all(&(payload.len() as u16).to_be_bytes())?;
    } else {
        w.write_all(&[127])?;
        w.write_all(&(payload.len() as u64).to_be_bytes())?;
    }

    w.write_all(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_key_matches_the_rfc_example() {
        assert_eq!(
            std::str::from_utf8(&accept_key(b"dGhlIHNhbXBsZSBub25jZQ==")).unwrap(),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }

    #[test]
    fn is_upgrade_detects_a_http_get() {
        let mut upgrade = io::Cursor::new(b"GET / HTTP/1.1\r\n".to_vec());
        assert!(is_upgrade(&mut upgrade).unwrap());

        let mut handshake = io::Cursor::new(vec![0x02, 0x00, 0x04, 0x00]);
        assert!(!is_upgrade(&mut handshake).unwrap());
    }

    #[test]
    fn read_upgrade_finds_the_key_and_rejects_a_keyless_request() {
        let request = "GET /rosebed HTTP/1.1\r\n\
                       Host: example.org:25565\r\n\
                       Upgrade: websocket\r\n\
                       Connection: Upgrade\r\n\
                       Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
                       Sec-WebSocket-Version: 13\r\n\
                       \r\n";
        let mut reader = io::Cursor::new(request.as_bytes().to_vec());
        assert_eq!(
            std::str::from_utf8(&read_upgrade(&mut reader).unwrap()).unwrap(),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );

        let mut keyless = io::Cursor::new(b"GET / HTTP/1.1\r\nHost: example.org\r\n\r\n".to_vec());
        let err = read_upgrade(&mut keyless).unwrap_err();
        assert!(err.to_string().contains("missing key"), "{err}");
    }

    fn expect_masked_frame(opcode: Opcode, payload: &[u8]) {
        let mut framed = Vec::new();
        write_frame(&mut framed, opcode, payload).unwrap();

        let header = framed.len() - payload.len();
        let mut masked = framed[..header].to_vec();
        masked[1] |= 0x80;

        let mask: [u8; 4] = [0x11, 0x22, 0x33, 0x44];
        masked.extend_from_slice(&mask);
        for (index, byte) in payload.iter().enumerate() {
            masked.push(byte ^ mask[index % mask.len()]);
        }

        let mut reader = io::Cursor::new(masked);
        let mut decoded = Vec::new();
        let frame = read_frame(&mut reader, &mut decoded).unwrap();
        assert_eq!(opcode, frame.opcode);
        assert!(frame.fin);
        assert_eq!(payload, decoded.as_slice());
    }

    #[test]
    fn read_frame_decodes_masked_frames_of_every_length_class() {
        expect_masked_frame(Opcode::BINARY, b"");
        expect_masked_frame(Opcode::BINARY, &[0x02, 0x00, 0x04, 0x00]);

        let medium: Vec<u8> = (0..4096).map(|i| (i & 0xff) as u8).collect();
        expect_masked_frame(Opcode::BINARY, &medium);

        let mut unmasked = io::Cursor::new(vec![0x82, 0x01, 0x00]);
        let mut payload = Vec::new();
        let err = read_frame(&mut unmasked, &mut payload).unwrap_err();
        assert!(err.to_string().contains("unmasked"), "{err}");
    }

    #[test]
    fn control_frames_carry_no_stream_bytes() {
        let bytes = [0x89u8, 0x82, 0x11, 0x22, 0x33, 0x44, 0x10, 0x23];
        let mut reader = io::Cursor::new(bytes.to_vec());

        let mut payload = Vec::new();
        let frame = read_frame(&mut reader, &mut payload).unwrap();
        assert_eq!(Opcode::PING, frame.opcode);
        assert_eq!(0, payload.len());
    }

    #[test]
    fn write_accept_emits_the_switching_protocols_response() {
        let accept = accept_key(b"dGhlIHNhbXBsZSBub25jZQ==");
        let mut out = Vec::new();
        write_accept(&mut out, &accept).unwrap();
        let text = std::str::from_utf8(&out).unwrap();
        assert!(text.starts_with("HTTP/1.1 101 Switching Protocols\r\n"));
        assert!(text.contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"));
        assert!(text.ends_with("\r\n\r\n"));
    }
}
