//! Looks at the files that Linux provides, and changes those on the disk.

use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::{fs, fs::File};

use rustix::fs::{OFlags, major, minor};

use crate::files::{Entry, Files, Kind};

/// The largest file that is read as a whole.
const LIMIT: u64 = 1 << 20;

pub struct LinuxFiles {
    /// Only what is in this folder can be changed. Everything else is in memory, where
    /// changes would be lost, or belongs to the kernel.
    pub changeable: PathBuf,
}

impl LinuxFiles {
    /// The real path, if it can be changed. Links to folders cannot lead out of it.
    fn check(&self, path: &Path) -> io::Result<PathBuf> {
        let parent = path.parent().unwrap_or(path);
        let parent = fs::canonicalize(parent).map_err(|error| match error.kind() {
            ErrorKind::NotFound => io::Error::other("the folder for it does not exist"),
            _ => error,
        })?;
        match path.file_name() {
            Some(name) if parent.starts_with(&self.changeable) => Ok(parent.join(name)),
            _ => {
                let folder = self.changeable.display();
                Err(io::Error::other(format!("only what is in {folder} can be changed")))
            }
        }
    }
}

impl Files for LinuxFiles {
    fn folder(&self, path: &Path) -> io::Result<Vec<Entry>> {
        // Something can disappear while this is looking, especially in /proc.
        let entries = fs::read_dir(path)?.filter_map(|entry| self.file(&entry.ok()?.path()).ok());
        Ok(entries.collect())
    }

    fn file(&self, path: &Path) -> io::Result<Entry> {
        let info = fs::symlink_metadata(path)?;
        let kind = match info.file_type() {
            kind if kind.is_dir() => Kind::Folder,
            kind if kind.is_symlink() => Kind::Link,
            kind if kind.is_char_device() => Kind::CharDevice,
            kind if kind.is_block_device() => Kind::BlockDevice,
            kind if kind.is_fifo() => Kind::Pipe,
            kind if kind.is_socket() => Kind::Socket,
            _ => Kind::File,
        };
        let name = path.file_name().unwrap_or(path.as_os_str());
        Ok(Entry {
            name: name.to_string_lossy().into_owned(),
            kind,
            mode: info.mode() & 0o7777,
            size: info.size(),
            device: (major(info.rdev()), minor(info.rdev())),
            modified: info.mtime(),
            target: fs::read_link(path).ok().map(|target| target.to_string_lossy().into_owned()),
        })
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        open(path)?.take(LIMIT + 1).read_to_end(&mut data)?;
        if data.len() as u64 > LIMIT {
            return Err(io::Error::other("is larger than 1 MB"));
        }
        Ok(data)
    }

    fn can_change(&self, path: &Path) -> io::Result<()> {
        self.check(path).map(|_| ())
    }

    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        // Write to where a link leads, instead of replacing the link.
        let path = fs::canonicalize(path).unwrap_or(path.into());
        replace(&self.check(&path)?, data)
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        fs::create_dir(self.check(path)?)
    }

    fn remove(&self, path: &Path, with_content: bool) -> io::Result<()> {
        let path = self.check(path)?;
        if !fs::symlink_metadata(&path)?.is_dir() {
            fs::remove_file(path)
        } else if with_content {
            fs::remove_dir_all(path)
        } else {
            Err(ErrorKind::IsADirectory.into())
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(self.check(from)?, self.check(to)?)
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let to = self.check(to)?;
        let mut source = open(from)?;
        let mut target = File::create_new(&to)?;
        let result = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
        if result.is_err() {
            // For example because the disk is full.
            fs::remove_file(to)?;
        }
        result
    }
}

/// Open a file for reading. Devices can be endless, and some files wait for something to
/// happen; nothing here may do that.
fn open(path: &Path) -> io::Result<File> {
    let flags = OFlags::NONBLOCK.bits() as i32;
    let file = File::options().read(true).custom_flags(flags).open(path)?;
    let kind = file.metadata()?.file_type();
    match kind.is_file() {
        true => Ok(file),
        false if kind.is_dir() => Err(ErrorKind::IsADirectory.into()),
        false => Err(io::Error::other("is not a normal file")),
    }
}

/// Write a whole file. If the power fails meanwhile, either the old or the new version is
/// there afterwards, never half of one.
pub fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let unfinished = path.with_file_name(format!(".{name}.new"));
    let mut file = File::create(&unfinished)?;
    file.write_all(data)?;
    if let Ok(old) = fs::metadata(path) {
        file.set_permissions(old.permissions())?;
    }
    file.sync_all()?;
    fs::rename(unfinished, path)?;
    File::open(path.parent().unwrap_or(path))?.sync_all()
}

/// These run on a normal computer. So they never try to change anything outside of their
/// own new folder, not even to see whether that is refused; `can_change` only answers.
#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::rc::Rc;

    use super::*;
    use crate::commands::Session;
    use crate::machine::tests::Example;

    type Run<'a> = &'a mut dyn FnMut(&str) -> String;

    /// A session in an empty folder. `run` leaves out the path of the folder.
    fn in_folder(name: &str, test: impl FnOnce(&Path, Run)) {
        let folder = std::env::temp_dir().join(format!("guios-{name}-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let folder = fs::canonicalize(folder).unwrap();
        let files = Rc::new(LinuxFiles { changeable: folder.clone() });
        let mut session = Session::new(files, Rc::new(Example));
        session.folder = folder.clone();
        test(&folder, &mut |input| {
            let text = |line: &crate::text::Line| -> String {
                line.iter().map(|(text, _)| text.as_str()).collect()
            };
            let lines: Vec<String> = session.run(input).lines.iter().map(text).collect();
            lines.join("\n").replace(&format!("{}/", folder.display()), "")
        });
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn files_can_be_copied_moved_and_removed() {
        in_folder("change", |folder, run| {
            fs::write(folder.join("a"), "one\n\ttwo").unwrap();
            assert_eq!(run("cat a"), "one\n    two");
            assert_eq!(run("mkdir b"), "");
            assert_eq!(run("mkdir b"), "b: already exists");
            assert_eq!(run("cp a b"), "");
            assert_eq!(run("cp a b"), "b/a: already exists");
            assert_eq!(run("mv a b/c"), "");
            assert_eq!(run("cat a"), "a: does not exist");
            assert_eq!(run("mv b/a b/c"), "b/c: already exists");
            assert_eq!(run("cat b/c"), "one\n    two");
            assert_eq!(run("cp b d"), "b: is a folder");
            assert_eq!(run("rm b"), "b: is a folder, remove it with everything in it: rm -r");
            assert_eq!(run("rm b/a"), "");
            assert_eq!(run("rm -r b"), "");
            assert_eq!(run("rm b"), "b: does not exist");
            assert_eq!(fs::read_dir(folder).unwrap().count(), 0);
        });
    }

    #[test]
    fn nothing_outside_of_the_folder_can_be_changed() {
        in_folder("outside", |folder, _| {
            fs::create_dir(folder.join("inside")).unwrap();
            symlink("/usr", folder.join("link")).unwrap();
            let files = LinuxFiles { changeable: folder.join("inside") };
            let allowed = |path: &str| files.can_change(&folder.join(path)).is_ok();
            assert!(allowed("inside/file"));
            for path in ["inside", "file", "link/file", "/", "/usr", "/usr/bin/env"] {
                assert!(!allowed(path), "{path}");
            }
            // The link itself belongs to GuiOS, but not what is behind it.
            let files = LinuxFiles { changeable: folder.into() };
            assert!(files.can_change(&folder.join("link")).is_ok());
            assert!(files.can_change(&folder.join("link/bin")).is_err());
            assert!(files.can_change(folder).is_err());
        });
    }

    #[test]
    fn reading_never_waits_and_shows_only_texts() {
        in_folder("read", |folder, run| {
            assert_eq!(run("cat /dev/zero"), "/dev/zero: is not a normal file");
            assert_eq!(run("cat /dev"), "/dev: is a folder");
            fs::write(folder.join("big"), vec![b'a'; LIMIT as usize + 1]).unwrap();
            assert_eq!(run("cat big"), "big: is larger than 1 MB");
            fs::write(folder.join("program"), [0x7f, b'E', 0, 1]).unwrap();
            assert_eq!(run("cat program"), "program: is not a text");
            assert_eq!(run("edit program"), "program: is not a text");
        });
    }

    #[test]
    fn writing_keeps_permissions_and_links() {
        in_folder("write", |folder, _| {
            let files = LinuxFiles { changeable: folder.into() };
            let (path, link) = (folder.join("file"), folder.join("link"));
            files.write(&path, b"old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            symlink("file", &link).unwrap();
            files.write(&link, b"new").unwrap();
            assert_eq!(files.read(&path).unwrap(), b"new");
            assert_eq!(files.file(&path).unwrap().mode, 0o600);
            assert_eq!(files.file(&link).unwrap().kind, Kind::Link);
        });
    }
}
