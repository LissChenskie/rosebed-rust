//! PORT-STUB: Zig's `std.zip` has no Rust std equivalent, so this is the
//! minimal reader the tools use: iterate a zip's central directory and extract
//! entries (stored or deflated) into a directory. The API keeps the shape of
//! Zig's `std.zip.Iterator` / `std.zip.Entry.extract` so the call sites read
//! like the originals. ZIP64 archives are not supported (the tools never fetch
//! one), and CRCs are not verified.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use rosebed_core::world::deflate::{Container, decompress};

pub const CENTRAL_DIRECTORY_FILE_HEADER_SIZE: u64 = 46;

/// Mirrors `std.Io.Dir.max_path_bytes` for the platform buffer the tools use to
/// hold zip entry names (entries are far shorter than this in practice).
pub const MAX_PATH_BYTES: usize = 4096;

const EOCD_MIN_SIZE: u64 = 22;
const LOCAL_FILE_HEADER_SIZE: u64 = 30;
const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_DIRECTORY_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_FILE_SIGNATURE: u32 = 0x0403_4b50;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    InvalidZip,
    UnsupportedCompressionMethod(u16),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Error {
        Error::Io(error)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(error) => write!(f, "{error}"),
            Error::InvalidZip => write!(f, "invalid zip archive"),
            Error::UnsupportedCompressionMethod(method) => {
                write!(f, "unsupported zip compression method {method}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// One central-directory record, mirroring the fields of `std.zip.Entry` the
/// tools touch.
#[derive(Clone, Debug)]
pub struct Entry {
    pub filename_len: usize,
    /// Offset of this entry's central-directory header (the tools re-read the
    /// filename from `header_zip_offset + CENTRAL_DIRECTORY_FILE_HEADER_SIZE`).
    pub header_zip_offset: u64,
    pub local_header_offset: u64,
    pub compression_method: u16,
    pub compressed_size: u64,
    pub uncompressed_size: u64,
}

/// Mirrors `std.zip.Iterator`: `init` walks the central directory once, and
/// `next` hands out one record at a time.
pub struct Iterator {
    entries: Vec<Entry>,
    index: usize,
}

impl Iterator {
    pub fn init<R: Read + Seek>(reader: &mut R) -> Result<Iterator, Error> {
        let file_len = reader.seek(SeekFrom::End(0))?;
        if file_len < EOCD_MIN_SIZE {
            return Err(Error::InvalidZip);
        }

        // The end-of-central-directory record sits in the last 22 bytes plus
        // any archive comment (at most 0xFFFF bytes).
        let tail_len = file_len.min(EOCD_MIN_SIZE + u16::MAX as u64);
        reader.seek(SeekFrom::Start(file_len - tail_len))?;
        let mut tail = vec![0u8; tail_len as usize];
        reader.read_exact(&mut tail)?;
        let eocd = find_eocd(&tail).ok_or(Error::InvalidZip)?;

        let entry_count = read_u16(&tail, eocd + 10)? as usize;
        let central_directory_offset = read_u32(&tail, eocd + 16)? as u64;

        reader.seek(SeekFrom::Start(central_directory_offset))?;
        let mut entries = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let header_zip_offset = reader.stream_position()?;
            let mut header = [0u8; CENTRAL_DIRECTORY_FILE_HEADER_SIZE as usize];
            reader.read_exact(&mut header)?;
            if read_u32(&header, 0)? != CENTRAL_DIRECTORY_SIGNATURE {
                return Err(Error::InvalidZip);
            }
            let filename_len = read_u16(&header, 28)? as usize;
            let extra_len = read_u16(&header, 30)? as usize;
            let comment_len = read_u16(&header, 32)? as usize;
            entries.push(Entry {
                filename_len,
                header_zip_offset,
                compression_method: read_u16(&header, 10)?,
                compressed_size: read_u32(&header, 20)? as u64,
                uncompressed_size: read_u32(&header, 24)? as u64,
                local_header_offset: read_u32(&header, 42)? as u64,
            });
            reader.seek(SeekFrom::Current(
                (filename_len + extra_len + comment_len) as i64,
            ))?;
        }
        Ok(Iterator { entries, index: 0 })
    }

    pub fn next(&mut self) -> Option<&Entry> {
        let entry = self.entries.get(self.index);
        if entry.is_some() {
            self.index += 1;
        }
        entry
    }
}

/// Mirrors `std.zip.ExtractOptions`; the tools only ever pass the defaults.
#[derive(Clone, Copy, Debug, Default)]
pub struct ExtractOptions {}

impl Entry {
    /// Mirrors `std.zip.Entry.extract`: the entry's filename is read from its
    /// local header into `filename_buffer`, then the data is written under
    /// `dest`. Parent directories are created as needed and entries whose name
    /// ends in `/` are treated as directories.
    pub fn extract<R: Read + Seek>(
        &self,
        reader: &mut R,
        _options: ExtractOptions,
        filename_buffer: &mut [u8],
        dest: &Path,
    ) -> Result<(), Error> {
        reader.seek(SeekFrom::Start(self.local_header_offset))?;
        let mut header = [0u8; LOCAL_FILE_HEADER_SIZE as usize];
        reader.read_exact(&mut header)?;
        if read_u32(&header, 0)? != LOCAL_FILE_SIGNATURE {
            return Err(Error::InvalidZip);
        }
        let filename_len = read_u16(&header, 26)? as usize;
        let extra_len = read_u16(&header, 28)? as usize;
        if filename_len > filename_buffer.len() {
            return Err(Error::InvalidZip);
        }
        reader.read_exact(&mut filename_buffer[..filename_len])?;
        let filename = String::from_utf8_lossy(&filename_buffer[..filename_len]).into_owned();

        reader.seek(SeekFrom::Start(
            self.local_header_offset + LOCAL_FILE_HEADER_SIZE + filename_len as u64 + extra_len as u64,
        ))?;
        let mut compressed = vec![0u8; self.compressed_size as usize];
        reader.read_exact(&mut compressed)?;

        let path = dest.join(&filename);
        if filename.ends_with('/') {
            fs::create_dir_all(&path)?;
            return Ok(());
        }

        let data = match self.compression_method {
            0 => compressed,
            8 => decompress(Container::Raw, &compressed, self.uncompressed_size as usize)?,
            method => return Err(Error::UnsupportedCompressionMethod(method)),
        };

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, &data)?;
        Ok(())
    }
}

fn find_eocd(tail: &[u8]) -> Option<usize> {
    let mut at = tail.len().checked_sub(EOCD_MIN_SIZE as usize)?;
    loop {
        if read_u32(tail, at).ok() == Some(EOCD_SIGNATURE) {
            return Some(at);
        }
        if at == 0 {
            return None;
        }
        at -= 1;
    }
}

fn read_u16(bytes: &[u8], at: usize) -> Result<u16, Error> {
    let slice = bytes.get(at..at + 2).ok_or(Error::InvalidZip)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, Error> {
    let slice = bytes.get(at..at + 4).ok_or(Error::InvalidZip)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Builds a minimal single-entry zip. `method` is 0 (stored) or 8 (deflate).
    fn sample_zip(name: &str, contents: &[u8], method: u16) -> Vec<u8> {
        let payload = match method {
            0 => contents.to_vec(),
            8 => rosebed_core::world::deflate::compress(
                rosebed_core::world::deflate::Container::Raw,
                contents,
            )
            .unwrap(),
            _ => unreachable!(),
        };

        let mut zip = Vec::new();
        // Local file header.
        zip.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes()); // version needed
        zip.extend_from_slice(&0u16.to_le_bytes()); // flags
        zip.extend_from_slice(&method.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // time
        zip.extend_from_slice(&0u16.to_le_bytes()); // date
        zip.extend_from_slice(&0u32.to_le_bytes()); // crc (not checked)
        zip.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(contents.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // extra
        zip.extend_from_slice(name.as_bytes());
        zip.extend_from_slice(&payload);
        let central_offset = zip.len() as u32;
        // Central directory header.
        zip.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        zip.extend_from_slice(&20u16.to_le_bytes()); // version made by
        zip.extend_from_slice(&20u16.to_le_bytes()); // version needed
        zip.extend_from_slice(&0u16.to_le_bytes()); // flags
        zip.extend_from_slice(&method.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // time
        zip.extend_from_slice(&0u16.to_le_bytes()); // date
        zip.extend_from_slice(&0u32.to_le_bytes()); // crc
        zip.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(contents.len() as u32).to_le_bytes());
        zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes()); // extra
        zip.extend_from_slice(&0u16.to_le_bytes()); // comment
        zip.extend_from_slice(&0u16.to_le_bytes()); // disk
        zip.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        zip.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        zip.extend_from_slice(&0u32.to_le_bytes()); // local header offset
        zip.extend_from_slice(name.as_bytes());
        let central_size = zip.len() as u32 - central_offset;
        // End of central directory.
        zip.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&1u16.to_le_bytes());
        zip.extend_from_slice(&central_size.to_le_bytes());
        zip.extend_from_slice(&central_offset.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip
    }

    fn extract_all(zip: &[u8]) -> (Entry, Vec<u8>) {
        let mut reader = Cursor::new(zip.to_vec());
        let mut iter = Iterator::init(&mut reader).unwrap();
        let entry = iter.next().unwrap().clone();
        assert!(iter.next().is_none());
        let mut filename_buffer = [0u8; 256];
        let temp = tempfile_dir();
        entry
            .extract(&mut reader, ExtractOptions {}, &mut filename_buffer, &temp)
            .unwrap();
        let written = fs::read(temp.join("dir/name.bin")).unwrap();
        fs::remove_dir_all(&temp).unwrap();
        (entry, written)
    }

    fn tempfile_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rosebed-tools-zip-test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn iterates_and_extracts_a_stored_entry() {
        let zip = sample_zip("dir/name.bin", b"hello zip", 0);
        let (entry, written) = extract_all(&zip);
        assert_eq!(entry.filename_len, "dir/name.bin".len());
        assert_eq!(entry.uncompressed_size, 9);
        assert_eq!(written, b"hello zip");
    }

    #[test]
    fn iterates_and_extracts_a_deflated_entry() {
        let contents = b"the quick brown fox jumps over the lazy dog".repeat(8);
        let zip = sample_zip("dir/name.bin", &contents, 8);
        let (entry, written) = extract_all(&zip);
        assert_eq!(entry.compression_method, 8);
        assert_eq!(written, contents);
    }

    #[test]
    fn the_cd_header_offset_points_at_the_filename() {
        let zip = sample_zip("dir/name.bin", b"x", 0);
        let mut reader = Cursor::new(zip);
        let mut iter = Iterator::init(&mut reader).unwrap();
        let entry = iter.next().unwrap();
        reader
            .seek(SeekFrom::Start(
                entry.header_zip_offset + CENTRAL_DIRECTORY_FILE_HEADER_SIZE,
            ))
            .unwrap();
        let mut name = vec![0u8; entry.filename_len];
        reader.read_exact(&mut name).unwrap();
        assert_eq!(name, b"dir/name.bin");
    }

    #[test]
    fn rejects_garbage() {
        let mut reader = Cursor::new(b"not a zip at all, definitely not".to_vec());
        assert!(matches!(
            Iterator::init(&mut reader),
            Err(Error::InvalidZip)
        ));
    }
}
