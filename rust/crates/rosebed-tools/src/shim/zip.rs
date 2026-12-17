//! ZIP reading for the tools, backed by the `zip` crate (the Rust counterpart
//! of Zig's `std.zip`; Rust's std has no zip support).
//!
//! `Archive` wraps `zip::ZipArchive` and keeps the operations the tools used
//! from `std.zip.Iterator` / `std.zip.Entry.extract`: walk the central
//! directory, read an entry's name, and extract an entry under a destination
//! directory. Unlike the old hand-written reader, ZIP64 archives and CRCs are
//! handled by the crate.

use std::fs;
use std::io::{Read, Seek};
use std::path::Path;

pub use zip::read::ZipArchive;
pub use zip::result::ZipError as Error;

/// Mirrors `std.zip.Iterator` over one archive: `init` parses the central
/// directory once and entries are addressed by index.
pub struct Archive<'a, R: Read + Seek> {
    inner: ZipArchive<&'a mut R>,
}

impl<'a, R: Read + Seek> Archive<'a, R> {
    pub fn init(reader: &'a mut R) -> Result<Archive<'a, R>, Error> {
        Ok(Archive {
            inner: ZipArchive::new(reader)?,
        })
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Name of entry `index`, decoded from the central directory.
    pub fn name(&self, index: usize) -> Result<String, Error> {
        match self.inner.name_for_index(index) {
            Some(name) => Ok(name?.into_owned()),
            None => Err(Error::FileNotFound),
        }
    }

    /// Mirrors `std.zip.Entry.extract`: write entry `index` under `dest`,
    /// creating parent directories as needed. Entries whose name ends in `/`
    /// are treated as directories, and paths are sanitized with
    /// `ZipFile::enclosed_name`.
    pub fn extract(&mut self, index: usize, dest: &Path) -> Result<(), Error> {
        let mut file = self.inner.by_index(index)?;
        let Some(relative) = file.enclosed_name() else {
            return Err(Error::InvalidArchive(
                "entry path escapes the destination".into(),
            ));
        };
        let path = dest.join(relative);

        if file.is_dir() {
            fs::create_dir_all(&path)?;
            return Ok(());
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out = fs::File::create(&path)?;
        std::io::copy(&mut file, &mut out)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    /// Builds a minimal single-entry zip with the given compression method.
    fn sample_zip(name: &str, contents: &[u8], method: CompressionMethod) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file(name, SimpleFileOptions::default().compression_method(method))
            .unwrap();
        writer.write_all(contents).unwrap();
        writer.finish().unwrap().into_inner()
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

    fn extract_all(archive_bytes: &[u8]) -> (String, Vec<u8>) {
        let mut reader = Cursor::new(archive_bytes.to_vec());
        let mut archive = Archive::init(&mut reader).unwrap();
        assert_eq!(archive.len(), 1);
        let name = archive.name(0).unwrap();
        let temp = tempfile_dir();
        archive.extract(0, &temp).unwrap();
        let written = fs::read(temp.join("dir/name.bin")).unwrap();
        fs::remove_dir_all(&temp).unwrap();
        (name, written)
    }

    #[test]
    fn iterates_and_extracts_a_stored_entry() {
        let archive = sample_zip("dir/name.bin", b"hello zip", CompressionMethod::Stored);
        let (name, written) = extract_all(&archive);
        assert_eq!(name, "dir/name.bin");
        assert_eq!(written, b"hello zip");
    }

    #[test]
    fn iterates_and_extracts_a_deflated_entry() {
        let contents = b"the quick brown fox jumps over the lazy dog".repeat(8);
        let archive = sample_zip("dir/name.bin", &contents, CompressionMethod::Deflated);
        let (_, written) = extract_all(&archive);
        assert_eq!(written, contents);
    }

    #[test]
    fn rejects_garbage() {
        let mut reader = Cursor::new(b"not a zip at all, definitely not".to_vec());
        assert!(matches!(
            Archive::init(&mut reader),
            Err(Error::InvalidArchive(_))
        ));
    }

    #[test]
    fn missing_entries_are_file_not_found() {
        let archive = sample_zip("dir/name.bin", b"x", CompressionMethod::Stored);
        let mut reader = Cursor::new(archive);
        let archive = Archive::init(&mut reader).unwrap();
        assert!(matches!(archive.name(1), Err(Error::FileNotFound)));
    }
}
