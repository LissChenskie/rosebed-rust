//! Port of `src/world/deflate.zig` on top of `flate2`.

use std::io::{self, Read, Write};

use flate2::Compression;
use flate2::read::{DeflateDecoder, GzDecoder, ZlibDecoder};
use flate2::write::{DeflateEncoder, GzEncoder, ZlibEncoder};

/// Mirrors `std.compress.flate.Container`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Raw,
    Zlib,
    Gzip,
}

pub fn compress(container: Container, data: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() / 2 + 64);
    match container {
        Container::Raw => {
            let mut enc = DeflateEncoder::new(&mut out, Compression::default());
            enc.write_all(data)?;
            enc.finish()?;
        }
        Container::Zlib => {
            let mut enc = ZlibEncoder::new(&mut out, Compression::default());
            enc.write_all(data)?;
            enc.finish()?;
        }
        Container::Gzip => {
            let mut enc = GzEncoder::new(&mut out, Compression::default());
            enc.write_all(data)?;
            enc.finish()?;
        }
    }
    Ok(out)
}

pub fn decompress(container: Container, data: &[u8], limit: usize) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    match container {
        Container::Raw => DeflateDecoder::new(data).read_to_end(&mut out)?,
        Container::Zlib => ZlibDecoder::new(data).read_to_end(&mut out)?,
        Container::Gzip => GzDecoder::new(data).read_to_end(&mut out)?,
    };
    if out.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "stream too long",
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zlib_gzip_and_raw_round_trip() {
        let payload: Vec<u8> = "Rosebed".repeat(400).into_bytes();

        for container in [Container::Zlib, Container::Gzip, Container::Raw] {
            let packed = compress(container, &payload).unwrap();
            let unpacked = decompress(container, &packed, payload.len() * 2).unwrap();
            assert_eq!(payload, unpacked);
        }
    }

    #[test]
    fn a_zlib_stream_starts_with_the_expected_header_bytes() {
        let packed = compress(Container::Zlib, b"hello").unwrap();
        assert!(packed.len() > 2);
        assert_eq!(packed[0], 0x78);
    }

    #[test]
    fn decompression_rejects_output_over_the_limit() {
        let packed = compress(Container::Zlib, &[7u8; 1024]).unwrap();
        assert!(decompress(Container::Zlib, &packed, 100).is_err());
        assert!(decompress(Container::Zlib, &packed, 1024).is_ok());
    }
}
