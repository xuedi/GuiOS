//! What can be done with files. `platform` gets it from Linux.

use std::io::{self, ErrorKind};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    File,
    Folder,
    Link,
    /// Hardware that looks like a file: the first one is read byte by byte, the second in
    /// blocks.
    CharDevice,
    BlockDevice,
    Pipe,
    Socket,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub kind: Kind,
    /// The permission bits, such as 0o755.
    pub mode: u32,
    /// In bytes.
    pub size: u64,
    /// Two numbers that tell Linux which driver to use; only for devices.
    pub device: (u32, u32),
    /// Seconds since 1970, UTC.
    pub modified: i64,
    /// Where a link leads.
    pub target: Option<String>,
}

pub trait Files {
    /// Everything in a folder, in no particular order.
    fn folder(&self, path: &Path) -> io::Result<Vec<Entry>>;
    /// A single file, or the link itself if it is one.
    fn file(&self, path: &Path) -> io::Result<Entry>;
    /// The content of a normal file, unless it is very large.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    // Everything below works only for files on the disk.

    /// Whether this path is on the disk; it does not have to exist.
    fn can_change(&self, path: &Path) -> io::Result<()>;
    /// Replaces what is there. Returns once it is safely on the disk.
    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    fn create_folder(&self, path: &Path) -> io::Result<()>;
    fn remove(&self, path: &Path, with_content: bool) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Only the target has to be on the disk.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
}

pub fn read_text(files: &dyn Files, path: &Path) -> io::Result<String> {
    let text = String::from_utf8(files.read(path)?).ok();
    text.filter(|text| !text.contains('\0')).ok_or_else(|| io::Error::other("is not a text"))
}

/// Whether this entry of a folder is a folder itself, or leads to one.
pub fn is_folder(files: &dyn Files, folder: &Path, entry: &Entry) -> bool {
    match entry.kind {
        Kind::Folder => true,
        Kind::Link => files.folder(&folder.join(&entry.name)).is_ok(),
        _ => false,
    }
}

/// What went wrong, to be shown after a path.
pub fn reason(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::NotFound => "does not exist".into(),
        ErrorKind::NotADirectory => "is not a folder".into(),
        ErrorKind::IsADirectory => "is a folder".into(),
        ErrorKind::AlreadyExists => "already exists".into(),
        // Without the number that Rust adds.
        _ => error.to_string().split(" (os error").next().unwrap_or_default().into(),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn entry(name: &str, kind: Kind, mode: u32, size: u64) -> Entry {
        let name = name.into();
        // 2026-12-25 01:04
        let modified = 1_798_160_640;
        Entry { name, kind, mode, size, device: (0, 0), modified, target: None }
    }

    /// `/data` with a file and a folder in it.
    pub struct Example;

    impl Files for Example {
        fn folder(&self, path: &Path) -> io::Result<Vec<Entry>> {
            match path.to_str() {
                Some("/") => Ok(vec![entry("data", Kind::Folder, 0o755, 4096)]),
                Some("/data") => Ok(vec![
                    entry("settings", Kind::File, 0o644, 10),
                    entry(".hidden", Kind::File, 0o644, 10),
                    entry("Notes", Kind::Folder, 0o755, 4096),
                ]),
                Some("/data/Notes") => Ok(Vec::new()),
                Some("/data/settings") => Err(io::ErrorKind::NotADirectory.into()),
                _ => Err(io::ErrorKind::NotFound.into()),
            }
        }

        fn file(&self, path: &Path) -> io::Result<Entry> {
            match path.to_str() {
                Some("/data/settings") => Ok(entry("settings", Kind::File, 0o644, 10)),
                _ => Err(io::ErrorKind::NotFound.into()),
            }
        }

        fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
            self.file(path).map(|_| b"scale 2".to_vec())
        }

        fn can_change(&self, _: &Path) -> io::Result<()> {
            Ok(())
        }

        fn write(&self, _: &Path, _: &[u8]) -> io::Result<()> {
            Ok(())
        }

        // `platform/files.rs` tests the commands that need these with real files.

        fn create_folder(&self, _: &Path) -> io::Result<()> {
            unimplemented!()
        }

        fn remove(&self, _: &Path, _: bool) -> io::Result<()> {
            unimplemented!()
        }

        fn rename(&self, _: &Path, _: &Path) -> io::Result<()> {
            unimplemented!()
        }

        fn copy(&self, _: &Path, _: &Path) -> io::Result<()> {
            unimplemented!()
        }
    }
}
