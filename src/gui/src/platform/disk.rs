//! Files that are still there after turning the machine off.

use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rustix::mount::{MountFlags, UnmountFlags, mount, unmount};

use super::files::replace;

/// QEMU's virtual disk. The filesystem is directly on it, without partitions.
const DEVICE: &str = "/dev/vda";
pub const FOLDER: &str = "/data";

pub struct Disk {
    /// Nothing if there is no usable disk. Then everything works, but is not remembered.
    folder: Option<PathBuf>,
}

impl Disk {
    /// Never formats anything: a disk that cannot be read may still hold something.
    pub fn open() -> Self {
        let flags = MountFlags::NOSUID | MountFlags::NODEV | MountFlags::NOEXEC;
        // After a crash, this also completes or drops what was being written.
        let folder = match mount(DEVICE, FOLDER, "ext4", flags, c"errors=remount-ro") {
            Ok(()) => {
                // The browser has other rights and must not see any of it.
                let private = fs::Permissions::from_mode(0o700);
                if let Err(error) = fs::set_permissions(FOLDER, private) {
                    println!("gui: the browser can read {FOLDER}: {error}");
                }
                Some(FOLDER.into())
            }
            Err(error) => {
                println!("gui: nothing will be remembered, cannot use the disk: {error}");
                None
            }
        };
        Self { folder }
    }

    /// Where it is, or nothing without a disk.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Nothing if the file does not exist yet.
    pub fn read(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        let Some(folder) = &self.folder else { return Ok(None) };
        match fs::read(folder.join(name)) {
            Ok(data) => Ok(Some(data)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Replaces the whole file. Does nothing without a disk.
    pub fn write(&self, name: &str, data: &[u8]) -> io::Result<()> {
        let Some(folder) = &self.folder else { return Ok(()) };
        replace(&folder.join(name), data)
    }

    /// Has to happen before the machine is turned off.
    pub fn close(&mut self) -> io::Result<()> {
        if let Some(folder) = self.folder.take() {
            unmount(folder, UnmountFlags::empty())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_replaced_as_a_whole() {
        let folder = std::env::temp_dir().join(format!("guios-test-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let disk = Disk { folder: Some(folder.clone()) };
        assert_eq!(disk.read("settings").unwrap(), None);
        for data in ["a long first version", "short"] {
            disk.write("settings", data.as_bytes()).unwrap();
            assert_eq!(disk.read("settings").unwrap().unwrap(), data.as_bytes());
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn without_a_disk_nothing_is_remembered() {
        let disk = Disk { folder: None };
        disk.write("settings", b"scale 2").unwrap();
        assert_eq!(disk.read("settings").unwrap(), None);
    }
}
