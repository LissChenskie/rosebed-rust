//! Port of `src/world/RegionFile.zig`: the `r.x.z.mcr` region container that
//! stores compressed chunks in 4 KiB sectors.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::world::deflate::{self, Container};

pub const SECTOR_BYTES: usize = 4096;
pub const REGION_CHUNKS: u32 = 32;
const ENTRY_COUNT: usize = (REGION_CHUNKS * REGION_CHUNKS) as usize;
const HEADER_BYTES: u64 = (SECTOR_BYTES * 2) as u64;
const MAX_CHUNK_BYTES: usize = 1024 * 1024;

const COMPRESSION_GZIP: u8 = 1;
const COMPRESSION_ZLIB: u8 = 2;

#[cfg(windows)]
fn read_at(file: &File, buf: &mut [u8], pos: u64) -> io::Result<usize> {
    use std::os::windows::fs::FileExt;
    file.seek_read(buf, pos)
}

#[cfg(unix)]
fn read_at(file: &File, buf: &mut [u8], pos: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.read_at(buf, pos)
}

#[cfg(windows)]
fn write_at(file: &File, buf: &[u8], pos: u64) -> io::Result<usize> {
    use std::os::windows::fs::FileExt;
    file.seek_write(buf, pos)
}

#[cfg(unix)]
fn write_at(file: &File, buf: &[u8], pos: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    file.write_at(buf, pos)
}

fn read_exact_at(file: &File, mut buf: &mut [u8], mut pos: u64) -> io::Result<usize> {
    let mut total = 0;
    while !buf.is_empty() {
        let n = read_at(file, buf, pos)?;
        if n == 0 {
            break;
        }
        total += n;
        pos += n as u64;
        buf = &mut buf[n..];
    }
    Ok(total)
}

fn write_exact_at(file: &File, mut buf: &[u8], mut pos: u64) -> io::Result<()> {
    while !buf.is_empty() {
        match write_at(file, buf, pos) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "failed to write whole buffer",
                ));
            }
            Ok(n) => {
                buf = &buf[n..];
                pos += n as u64;
            }
            Err(ref e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub struct RegionFile {
    file: File,
    offsets: [u32; ENTRY_COUNT],
    timestamps: [u32; ENTRY_COUNT],
    sector_free: Vec<bool>,
}

pub fn region_coord(chunk_coord: i32) -> i32 {
    chunk_coord >> 5
}

pub fn local_coord(chunk_coord: i32) -> u32 {
    (chunk_coord & 31) as u32
}

pub fn file_name(region_x: i32, region_z: i32) -> String {
    format!("r.{region_x}.{region_z}.mcr")
}

impl RegionFile {
    pub fn open(dir: &Path, region_x: i32, region_z: i32) -> io::Result<RegionFile> {
        let name = file_name(region_x, region_z);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(name))?;

        let mut length = file.metadata()?.len();
        if length % SECTOR_BYTES as u64 != 0 {
            length += SECTOR_BYTES as u64 - length % SECTOR_BYTES as u64;
        }
        if length < HEADER_BYTES {
            length = HEADER_BYTES;
        }
        file.set_len(length)?;

        let sectors = (length / SECTOR_BYTES as u64) as usize;
        let mut sector_free = vec![true; sectors];
        sector_free[0] = false;
        sector_free[1] = false;

        let mut header = [0u8; ENTRY_COUNT * 2 * 4];
        if read_exact_at(&file, &mut header, 0)? != header.len() {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        }

        let mut offsets = [0u32; ENTRY_COUNT];
        let mut timestamps = [0u32; ENTRY_COUNT];
        for i in 0..ENTRY_COUNT {
            let entry = u32::from_be_bytes([
                header[i * 4],
                header[i * 4 + 1],
                header[i * 4 + 2],
                header[i * 4 + 3],
            ]);
            offsets[i] = entry;
            if entry == 0 {
                continue;
            }

            let start = (entry >> 8) as usize;
            let count = (entry & 255) as usize;
            if start + count > sectors {
                continue;
            }
            for n in 0..count {
                sector_free[start + n] = false;
            }
        }
        for i in 0..ENTRY_COUNT {
            let at = ENTRY_COUNT * 4 + i * 4;
            timestamps[i] = u32::from_be_bytes([
                header[at],
                header[at + 1],
                header[at + 2],
                header[at + 3],
            ]);
        }

        Ok(RegionFile {
            file,
            offsets,
            timestamps,
            sector_free,
        })
    }

    fn entry_index(local_x: u32, local_z: u32) -> usize {
        (local_x + local_z * REGION_CHUNKS) as usize
    }

    pub fn has_chunk(&self, local_x: u32, local_z: u32) -> bool {
        if local_x >= REGION_CHUNKS || local_z >= REGION_CHUNKS {
            return false;
        }
        self.offsets[Self::entry_index(local_x, local_z)] != 0
    }

    pub fn read_chunk(&mut self, local_x: u32, local_z: u32) -> io::Result<Option<Vec<u8>>> {
        if local_x >= REGION_CHUNKS || local_z >= REGION_CHUNKS {
            return Ok(None);
        }

        let entry = self.offsets[Self::entry_index(local_x, local_z)];
        if entry == 0 {
            return Ok(None);
        }

        let start = entry >> 8;
        let count = entry & 255;
        if start as usize + count as usize > self.sector_free.len() {
            return Ok(None);
        }

        let position = start as u64 * SECTOR_BYTES as u64;
        let mut header = [0u8; 5];
        if read_exact_at(&self.file, &mut header, position)? != header.len() {
            return Ok(None);
        }

        let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        if length == 0 || length as usize > SECTOR_BYTES * count as usize {
            return Ok(None);
        }

        let mut payload = vec![0u8; length as usize - 1];
        if read_exact_at(&self.file, &mut payload, position + 5)? != payload.len() {
            return Ok(None);
        }

        Ok(match header[4] {
            COMPRESSION_GZIP => Some(deflate::decompress(Container::Gzip, &payload, MAX_CHUNK_BYTES)?),
            COMPRESSION_ZLIB => Some(deflate::decompress(Container::Zlib, &payload, MAX_CHUNK_BYTES)?),
            _ => None,
        })
    }

    pub fn write_chunk(&mut self, local_x: u32, local_z: u32, data: &[u8]) -> io::Result<()> {
        if local_x >= REGION_CHUNKS || local_z >= REGION_CHUNKS {
            return Ok(());
        }

        let compressed = deflate::compress(Container::Zlib, data)?;

        let needed_sectors = (compressed.len() + 5) / SECTOR_BYTES + 1;
        if needed_sectors >= 256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "chunk too large",
            ));
        }

        let index = Self::entry_index(local_x, local_z);
        let entry = self.offsets[index];
        let current_start = entry >> 8;
        let current_count = entry & 255;

        if current_start != 0 && current_count as usize == needed_sectors {
            self.write_sectors(current_start, &compressed)?;
            self.stamp_timestamp(index)?;
            return Ok(());
        }

        for n in 0..current_count as usize {
            self.sector_free[current_start as usize + n] = true;
        }

        let start = match self.find_free_run(needed_sectors) {
            Some(start) => start,
            None => {
                let first_new = self.sector_free.len();
                self.sector_free.resize(first_new + needed_sectors, true);
                self.file
                    .set_len(self.sector_free.len() as u64 * SECTOR_BYTES as u64)?;
                first_new
            }
        };

        for n in 0..needed_sectors {
            self.sector_free[start + n] = false;
        }
        self.write_sectors(start as u32, &compressed)?;
        self.set_offset(index, ((start as u32) << 8) | needed_sectors as u32)?;
        self.stamp_timestamp(index)?;
        Ok(())
    }

    fn find_free_run(&self, needed: usize) -> Option<usize> {
        let mut run_start: usize = 0;
        let mut run_length: usize = 0;
        for (i, free) in self.sector_free.iter().enumerate() {
            if !free {
                run_length = 0;
                continue;
            }
            if run_length == 0 {
                run_start = i;
            }
            run_length += 1;
            if run_length >= needed {
                return Some(run_start);
            }
        }
        None
    }

    fn write_sectors(&mut self, start: u32, compressed: &[u8]) -> io::Result<()> {
        let mut header = [0u8; 5];
        header[0..4].copy_from_slice(&((compressed.len() + 1) as u32).to_be_bytes());
        header[4] = COMPRESSION_ZLIB;

        let position = start as u64 * SECTOR_BYTES as u64;
        write_exact_at(&self.file, &header, position)?;
        write_exact_at(&self.file, compressed, position + 5)
    }

    fn write_entry(&mut self, position: u64, value: u32) -> io::Result<()> {
        write_exact_at(&self.file, &value.to_be_bytes(), position)
    }

    fn set_offset(&mut self, index: usize, entry: u32) -> io::Result<()> {
        self.offsets[index] = entry;
        self.write_entry(index as u64 * 4, entry)
    }

    pub fn unix_seconds() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    pub fn unix_milliseconds() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn stamp_timestamp(&mut self, index: usize) -> io::Result<()> {
        let now = Self::unix_seconds() as u32;
        self.timestamps[index] = now;
        self.write_entry(SECTOR_BYTES as u64 + index as u64 * 4, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> TempDir {
            let mut path = std::env::temp_dir();
            path.push(format!(
                "rosebed-region-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::SeqCst)
            ));
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_chunk_written_to_a_region_file_reads_back_byte_for_byte() {
        let tmp = TempDir::new();
        let payload = "chunk payload".repeat(100).into_bytes();

        let mut region = RegionFile::open(tmp.path(), 0, 0).unwrap();
        assert!(!region.has_chunk(3, 7));
        region.write_chunk(3, 7, &payload).unwrap();
        assert!(region.has_chunk(3, 7));

        let read_back = region.read_chunk(3, 7).unwrap().unwrap();
        assert_eq!(payload, read_back);
    }

    #[test]
    fn an_absent_chunk_reads_as_none() {
        let tmp = TempDir::new();
        let mut region = RegionFile::open(tmp.path(), 0, 0).unwrap();

        assert_eq!(None, region.read_chunk(0, 0).unwrap());
        assert_eq!(None, region.read_chunk(31, 31).unwrap());
    }

    #[test]
    fn many_chunks_coexist_in_one_region_file_and_survive_reopening() {
        let tmp = TempDir::new();
        {
            let mut region = RegionFile::open(tmp.path(), -1, 2).unwrap();
            for i in 0..16u32 {
                let payload = format!("chunk number {i}");
                region.write_chunk(i, i * 2, payload.as_bytes()).unwrap();
            }
        }

        let mut region = RegionFile::open(tmp.path(), -1, 2).unwrap();
        for i in 0..16u32 {
            let expected = format!("chunk number {i}");
            let read_back = region.read_chunk(i, i * 2).unwrap().unwrap();
            assert_eq!(expected.as_bytes(), read_back.as_slice());
        }
    }

    #[test]
    fn rewriting_a_chunk_that_outgrows_its_sectors_relocates_it_without_clobbering_its_neighbour() {
        let tmp = TempDir::new();
        let mut region = RegionFile::open(tmp.path(), 0, 0).unwrap();

        region.write_chunk(1, 1, b"small").unwrap();
        region
            .write_chunk(2, 2, b"neighbour that must not be clobbered")
            .unwrap();

        // Deterministic pseudo-random payload; the exact bytes do not matter,
        // only that the same buffer round-trips.
        let mut state: u32 = 9;
        let grown: Vec<u8> = (0..40000)
            .map(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                (state >> 24) as u8
            })
            .collect();
        region.write_chunk(1, 1, &grown).unwrap();

        let read_grown = region.read_chunk(1, 1).unwrap().unwrap();
        assert_eq!(grown, read_grown);

        let read_neighbour = region.read_chunk(2, 2).unwrap().unwrap();
        assert_eq!(b"neighbour that must not be clobbered".as_slice(), read_neighbour.as_slice());
    }

    #[test]
    fn region_coordinates_split_chunk_coordinates_into_a_file_and_a_local_part() {
        assert_eq!(0, region_coord(0));
        assert_eq!(0, region_coord(31));
        assert_eq!(1, region_coord(32));
        assert_eq!(-1, region_coord(-1));
        assert_eq!(-1, region_coord(-32));
        assert_eq!(-2, region_coord(-33));

        assert_eq!(31, local_coord(-1));
        assert_eq!(0, local_coord(-32));
        assert_eq!(5, local_coord(37));

        assert_eq!("r.-1.2.mcr", file_name(-1, 2));
    }
}
