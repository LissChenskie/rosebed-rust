//! Port of `src/render/texture_pack.zig`: reading texture-pack zips, their
//! `pack.txt` description lines and `pack.png` thumbnails, and scanning the
//! `texturepacks` folder.
//!
//! Zig's allocator parameters disappear: `Pack` owns its buffers and Rust
//! frees them on drop, so `Pack.deinit`/`deinitAll` have no Rust body (the
//! same convention other crates in this port use).

use std::io::{self, Read};
use std::path::{Path, PathBuf};

use rosebed_core::world::deflate::{self, Container};

pub const FOLDER_NAME: &str = "texturepacks";
pub const DEFAULT_NAME: &str = "Default";
pub const DEFAULT_LINE: &str = "The default look of Minecraft";
pub const MAX_LINE_LEN: usize = 34;
pub const MAX_RESOURCE_BYTES: usize = 16 * 1024 * 1024;

const END_RECORD_SIG: [u8; 4] = *b"PK\x05\x06";
const CENTRAL_HEADER_SIG: [u8; 4] = *b"PK\x01\x02";
const LOCAL_HEADER_SIG: [u8; 4] = *b"PK\x03\x04";
const END_RECORD_LEN: usize = 22;
const CENTRAL_HEADER_LEN: usize = 46;
const LOCAL_HEADER_LEN: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pack {
    pub name: Vec<u8>,
    pub lines: [Vec<u8>; 2],
    pub thumbnail: Option<Vec<u8>>,
}

#[derive(Debug)]
pub enum ArchiveError {
    NotAnArchive,
    CorruptArchive,
    StreamTooLong,
    UnsupportedCompression,
    Io(io::Error),
}

impl From<io::Error> for ArchiveError {
    fn from(err: io::Error) -> Self {
        ArchiveError::Io(err)
    }
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ArchiveError::NotAnArchive => f.write_str("not an archive"),
            ArchiveError::CorruptArchive => f.write_str("corrupt archive"),
            ArchiveError::StreamTooLong => f.write_str("stream too long"),
            ArchiveError::UnsupportedCompression => f.write_str("unsupported compression"),
            ArchiveError::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for ArchiveError {}

fn read_int_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn read_int_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn find_end_record(archive: &[u8]) -> Option<usize> {
    if archive.len() < END_RECORD_LEN {
        return None;
    }
    let mut start = archive.len() - END_RECORD_LEN;
    loop {
        if &archive[start..start + 4] == &END_RECORD_SIG {
            let comment_len = read_int_u16(archive, start + 20) as usize;
            if start + END_RECORD_LEN + comment_len == archive.len() {
                return Some(start);
            }
        }
        if start == 0 {
            return None;
        }
        start -= 1;
    }
}

pub fn read_archive_entry(
    archive: &[u8],
    path: &[u8],
    limit: usize,
) -> Result<Option<Vec<u8>>, ArchiveError> {
    let end = find_end_record(archive).ok_or(ArchiveError::NotAnArchive)?;
    let count = read_int_u16(archive, end + 10);
    let mut offset: usize = read_int_u32(archive, end + 16) as usize;

    for _ in 0..count {
        if offset + CENTRAL_HEADER_LEN > archive.len() {
            return Err(ArchiveError::CorruptArchive);
        }
        if &archive[offset..offset + 4] != &CENTRAL_HEADER_SIG {
            return Err(ArchiveError::CorruptArchive);
        }

        let method = read_int_u16(archive, offset + 10);
        let compressed_len: usize = read_int_u32(archive, offset + 20) as usize;
        let plain_len: usize = read_int_u32(archive, offset + 24) as usize;
        let name_len: usize = read_int_u16(archive, offset + 28) as usize;
        let extra_len: usize = read_int_u16(archive, offset + 30) as usize;
        let comment_len: usize = read_int_u16(archive, offset + 32) as usize;
        let local_offset: usize = read_int_u32(archive, offset + 42) as usize;

        let name_start = offset + CENTRAL_HEADER_LEN;
        if name_start + name_len > archive.len() {
            return Err(ArchiveError::CorruptArchive);
        }

        if &archive[name_start..name_start + name_len] == path {
            if plain_len > limit {
                return Err(ArchiveError::StreamTooLong);
            }
            if local_offset + LOCAL_HEADER_LEN > archive.len() {
                return Err(ArchiveError::CorruptArchive);
            }
            if &archive[local_offset..local_offset + 4] != &LOCAL_HEADER_SIG {
                return Err(ArchiveError::CorruptArchive);
            }

            let local_name_len: usize = read_int_u16(archive, local_offset + 26) as usize;
            let local_extra_len: usize = read_int_u16(archive, local_offset + 28) as usize;
            let data = local_offset + LOCAL_HEADER_LEN + local_name_len + local_extra_len;
            if data + compressed_len > archive.len() {
                return Err(ArchiveError::CorruptArchive);
            }

            return match method {
                0 => Ok(Some(archive[data..data + compressed_len].to_vec())),
                8 => Ok(Some(deflate::decompress(
                    Container::Raw,
                    &archive[data..data + compressed_len],
                    limit,
                )?)),
                _ => Err(ArchiveError::UnsupportedCompression),
            };
        }

        offset = name_start + name_len + extra_len + comment_len;
    }

    Ok(None)
}

pub fn read_archive(dir: &Path, name: &str) -> io::Result<Vec<u8>> {
    let mut file = std::fs::File::open(dir.join(name))?;

    let size = file.metadata()?.len();
    if size > MAX_RESOURCE_BYTES as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "stream too long",
        ));
    }

    let mut bytes = vec![0u8; size as usize];
    file.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn truncated(line: &[u8]) -> Vec<u8> {
    line[..line.len().min(MAX_LINE_LEN)].to_vec()
}

fn trim_end_cr(raw: &[u8]) -> &[u8] {
    let mut end = raw.len();
    while end > 0 && raw[end - 1] == b'\r' {
        end -= 1;
    }
    &raw[..end]
}

pub fn description_lines(pack_txt: &[u8]) -> [Vec<u8>; 2] {
    let mut lines: [Vec<u8>; 2] = [Vec::new(), Vec::new()];

    let mut iterator = pack_txt.split(|&byte| byte == b'\n');
    for line in &mut lines {
        let Some(raw) = iterator.next() else {
            break;
        };
        *line = truncated(trim_end_cr(raw));
    }
    lines
}

fn default_pack() -> Pack {
    Pack {
        name: DEFAULT_NAME.as_bytes().to_vec(),
        lines: [DEFAULT_LINE.as_bytes().to_vec(), Vec::new()],
        thumbnail: None,
    }
}

fn custom_pack(dir: &Path, name: &str) -> io::Result<Pack> {
    let archive = read_archive(dir, name)?;

    let mut lines: [Vec<u8>; 2] = [Vec::new(), Vec::new()];

    if let Some(text) =
        read_archive_entry(&archive, b"pack.txt", MAX_RESOURCE_BYTES).unwrap_or(None)
    {
        lines = description_lines(&text);
    }

    let thumbnail = read_archive_entry(&archive, b"pack.png", MAX_RESOURCE_BYTES).unwrap_or(None);

    Ok(Pack {
        name: name.as_bytes().to_vec(),
        lines,
        thumbnail,
    })
}

fn ends_with_ignore_case(name: &[u8], suffix: &[u8]) -> bool {
    name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// `texture_pack.open`: makes sure the folder exists and hands back its path
/// (Zig returns an iterable `std.Io.Dir`; a `Path` is the Rust equivalent).
pub fn open(base: &Path) -> io::Result<PathBuf> {
    let path = base.join(FOLDER_NAME);
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

pub fn scan(dir: &Path) -> io::Result<Vec<Pack>> {
    let mut found: Vec<Pack> = Vec::new();

    found.push(default_pack());

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        // Zig iterates raw name bytes; `OsStr` has no portable byte view, so
        // non-UTF-8 names are lossily converted here.
        let name = entry.file_name().to_string_lossy().into_owned();
        if !ends_with_ignore_case(name.as_bytes(), b".zip") {
            continue;
        }
        match custom_pack(dir, &name) {
            Ok(pack) => found.push(pack),
            Err(_) => continue,
        }
    }

    found[1..].sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

pub fn is_default(pack: &Pack) -> bool {
    pack.name == DEFAULT_NAME.as_bytes()
}

pub fn index_of(packs: &[Pack], name: &[u8]) -> Option<usize> {
    packs.iter().position(|pack| pack.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestingArchive;

    impl TestingArchive {
        fn append_int<T: Into<u64>>(out: &mut Vec<u8>, value: T, size: usize) {
            let value: u64 = value.into();
            out.extend_from_slice(&value.to_le_bytes()[..size]);
        }

        fn build(names: &[&[u8]], bodies: &[&[u8]]) -> Vec<u8> {
            let mut out: Vec<u8> = Vec::new();

            let mut offsets = [0u32; 8];
            for (index, (name, body)) in names.iter().zip(bodies).enumerate() {
                offsets[index] = out.len() as u32;
                out.extend_from_slice(&LOCAL_HEADER_SIG);
                Self::append_int(&mut out, 20u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u32, 4);
                Self::append_int(&mut out, body.len() as u32, 4);
                Self::append_int(&mut out, body.len() as u32, 4);
                Self::append_int(&mut out, name.len() as u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                out.extend_from_slice(name);
                out.extend_from_slice(body);
            }

            let central_start: u32 = out.len() as u32;
            for (index, (name, body)) in names.iter().zip(bodies).enumerate() {
                out.extend_from_slice(&CENTRAL_HEADER_SIG);
                Self::append_int(&mut out, 20u16, 2);
                Self::append_int(&mut out, 20u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u32, 4);
                Self::append_int(&mut out, body.len() as u32, 4);
                Self::append_int(&mut out, body.len() as u32, 4);
                Self::append_int(&mut out, name.len() as u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u16, 2);
                Self::append_int(&mut out, 0u32, 4);
                Self::append_int(&mut out, offsets[index], 4);
                out.extend_from_slice(name);
            }
            let central_size: u32 = out.len() as u32 - central_start;

            out.extend_from_slice(&END_RECORD_SIG);
            Self::append_int(&mut out, 0u16, 2);
            Self::append_int(&mut out, 0u16, 2);
            Self::append_int(&mut out, names.len() as u16, 2);
            Self::append_int(&mut out, names.len() as u16, 2);
            Self::append_int(&mut out, central_size, 4);
            Self::append_int(&mut out, central_start, 4);
            Self::append_int(&mut out, 0u16, 2);

            out
        }
    }

    /// Zig used `zig-out/test-*` directories under the cwd; a unique folder in
    /// the system temp dir keeps the tests parallel-safe and cleans itself up.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path = std::env::temp_dir().join(format!(
                "rosebed-textures-{}-{}",
                name,
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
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

    fn empty_pack(name: &[u8]) -> Pack {
        Pack {
            name: name.to_vec(),
            lines: [Vec::new(), Vec::new()],
            thumbnail: None,
        }
    }

    #[test]
    fn a_stored_entry_comes_back_byte_for_byte_and_a_missing_one_comes_back_null() {
        let archive = TestingArchive::build(
            &[b"pack.txt", b"terrain.png"],
            &[b"A pack\nby someone", b"not really a png"],
        );

        let text = read_archive_entry(&archive, b"pack.txt", MAX_RESOURCE_BYTES)
            .unwrap()
            .unwrap();
        assert_eq!(b"A pack\nby someone", &text[..]);

        let png = read_archive_entry(&archive, b"terrain.png", MAX_RESOURCE_BYTES)
            .unwrap()
            .unwrap();
        assert_eq!(b"not really a png", &png[..]);

        assert!(
            read_archive_entry(&archive, b"gui/gui.png", MAX_RESOURCE_BYTES)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_deflated_entry_is_inflated_on_the_way_out() {
        let plain = b"the same line over and over, the same line over and over, again";
        let packed_bytes = deflate::compress(Container::Raw, plain).unwrap();

        let mut archive = TestingArchive::build(&[b"pack.txt"], &[&packed_bytes]);

        archive[8..10].copy_from_slice(&8u16.to_le_bytes());
        let central = archive
            .windows(4)
            .position(|window| window == CENTRAL_HEADER_SIG.as_slice())
            .unwrap();
        archive[central + 10..central + 12].copy_from_slice(&8u16.to_le_bytes());
        archive[central + 24..central + 28].copy_from_slice(&(plain.len() as u32).to_le_bytes());

        let text = read_archive_entry(&archive, b"pack.txt", MAX_RESOURCE_BYTES)
            .unwrap()
            .unwrap();
        assert_eq!(plain, &text[..]);
    }

    #[test]
    fn pack_txt_gives_up_to_two_lines_each_cut_to_the_width_the_slot_has() {
        let two = description_lines(b"first\nsecond\nthird");
        assert_eq!(b"first", &two[0][..]);
        assert_eq!(b"second", &two[1][..]);

        let one = description_lines(b"only one");
        assert_eq!(b"only one", &one[0][..]);
        assert_eq!(b"", &one[1][..]);

        let long = [b'a'; 40];
        let cut = description_lines(&long);
        assert_eq!(MAX_LINE_LEN, cut[0].len());
    }

    #[test]
    fn a_pack_is_found_by_name_and_default_is_always_the_one_at_the_front() {
        let packs = [
            empty_pack(DEFAULT_NAME.as_bytes()),
            empty_pack(b"sphax.zip"),
        ];

        assert_eq!(Some(0), index_of(&packs, DEFAULT_NAME.as_bytes()));
        assert_eq!(Some(1), index_of(&packs, b"sphax.zip"));
        assert_eq!(None, index_of(&packs, b"missing.zip"));
    }

    #[test]
    fn the_built_in_pack_is_the_one_that_is_not_a_file_on_disk() {
        let packs = [
            empty_pack(DEFAULT_NAME.as_bytes()),
            empty_pack(b"sphax.zip"),
        ];

        assert!(is_default(&packs[0]));
        assert!(!is_default(&packs[1]));
    }

    #[test]
    fn scanning_a_folder_lists_default_first_then_the_archives_in_name_order() {
        let tmp = TempDir::new("texturepacks");

        for name in ["zebra.zip", "alpha.zip"] {
            let archive = TestingArchive::build(&[b"pack.txt"], &[b"a line\nand another"]);
            std::fs::write(tmp.path().join(name), archive).unwrap();
        }

        std::fs::write(tmp.path().join("notes.txt"), b"").unwrap();

        let packs = scan(tmp.path()).unwrap();

        assert_eq!(3, packs.len());
        assert_eq!(DEFAULT_NAME.as_bytes(), &packs[0].name[..]);
        assert_eq!(DEFAULT_LINE.as_bytes(), &packs[0].lines[0][..]);
        assert_eq!(b"alpha.zip", &packs[1].name[..]);
        assert_eq!(b"zebra.zip", &packs[2].name[..]);
        assert_eq!(b"a line", &packs[1].lines[0][..]);
        assert_eq!(b"and another", &packs[1].lines[1][..]);
        assert!(packs[1].thumbnail.is_none());
    }

    #[test]
    fn a_zip_that_is_not_really_a_zip_is_still_listed_with_an_empty_description() {
        let tmp = TempDir::new("badpacks");

        std::fs::write(tmp.path().join("broken.zip"), b"this is not an archive").unwrap();

        let packs = scan(tmp.path()).unwrap();

        assert_eq!(2, packs.len());
        assert_eq!(DEFAULT_NAME.as_bytes(), &packs[0].name[..]);
        assert_eq!(b"broken.zip", &packs[1].name[..]);
        assert_eq!(b"", &packs[1].lines[0][..]);
        assert_eq!(b"", &packs[1].lines[1][..]);
        assert!(packs[1].thumbnail.is_none());
    }
}
