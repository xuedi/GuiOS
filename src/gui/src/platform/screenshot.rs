//! Saves what is on the screen as a picture. Only starting it happens in the main loop, the
//! rest takes too long for that and runs in the background.

use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

use super::files::replace;
use crate::activity::{Activities, Topic};
use crate::icons;
use crate::listing;

/// In the folder of the disk.
const FOLDER: &str = "screenshots";

/// Gets the pixels as 0xRRGGBB, which may take a while.
pub type Pixels = Box<dyn FnOnce() -> io::Result<Vec<u32>> + Send>;

#[derive(Default)]
pub struct Screenshots {
    /// The one that is being saved.
    running: Option<JoinHandle<io::Result<String>>>,
}

impl Screenshots {
    pub fn is_busy(&self) -> bool {
        self.running.is_some()
    }

    /// Save a picture of this width. `disk` is nothing if there is none.
    pub fn start(&mut self, disk: Option<&Path>, width: usize, pixels: io::Result<Pixels>) {
        let folder = disk.map(|disk| disk.join(FOLDER));
        self.running = Some(thread::spawn(move || {
            let folder = folder.ok_or_else(|| io::Error::other("there is no disk"))?;
            save(&folder, width, &pixels?()?)
        }));
    }

    /// Notes when one is done. Never waits.
    pub fn update(&mut self, activities: &Activities) {
        let Some(running) = self.running.take_if(|running| running.is_finished()) else { return };
        let result = running.join().unwrap_or_else(|_| Err(io::Error::other("something broke")));
        match result {
            Ok(text) => {
                let long = format!("Screenshot: saved as {text}");
                activities.add(Topic::Files, icons::CAMERA, "Screenshot saved", long);
            }
            Err(error) => {
                let long = format!("Screenshot: not saved, {error}");
                activities.add_problem(Topic::Files, icons::CAMERA, "No screenshot", long);
            }
        }
    }

    /// Wait until the last one is on the disk.
    pub fn finish(&mut self) {
        if let Some(running) = self.running.take() {
            // The machine is about to be turned off, so nobody could read about a problem.
            let _ = running.join();
        }
    }
}

/// Returns the name of the new file and what is in it.
fn save(folder: &Path, width: usize, pixels: &[u32]) -> io::Result<String> {
    let data = png(width, pixels);
    fs::create_dir_all(folder)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?;
    let path = free_name(folder, now.as_secs() as i64);
    replace(&path, &data)?;
    let (height, size) = (pixels.len() / width, listing::short(data.len() as u64));
    Ok(format!("{}, {width}x{height}, {size}", path.display()))
}

/// Such as "2026-12-25_15-04-05.png", with a number if that exists already.
fn free_name(folder: &Path, seconds: i64) -> PathBuf {
    let time = listing::time(seconds).replace(' ', "_").replace(':', "-");
    let name = format!("{time}-{:02}", seconds.rem_euclid(60));
    let numbers = (2..).map(|n| format!("{name}_{n}.png"));
    let mut paths = [format!("{name}.png")].into_iter().chain(numbers).map(|n| folder.join(n));
    paths.find(|path| !path.exists()).unwrap_or_default()
}

/// The pixels as a PNG file: a few numbers, then the compressed rows.
fn png(width: usize, pixels: &[u32]) -> Vec<u8> {
    let mut rows = Vec::with_capacity(pixels.len() * 3 + pixels.len() / width);
    for row in pixels.chunks_exact(width) {
        // The colors follow as they are, not as a difference to their neighbours.
        rows.push(0);
        rows.extend(row.iter().flat_map(|color| color.to_be_bytes().into_iter().skip(1)));
    }
    let mut head = Vec::new();
    head.extend((width as u32).to_be_bytes());
    head.extend(((pixels.len() / width) as u32).to_be_bytes());
    // 8 bits for each of red, green and blue.
    head.extend([8, 2, 0, 0, 0]);

    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    add_chunk(&mut file, b"IHDR", &head);
    add_chunk(&mut file, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&rows, 6));
    add_chunk(&mut file, b"IEND", &[]);
    file
}

fn add_chunk(file: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    file.extend((data.len() as u32).to_be_bytes());
    let start = file.len();
    file.extend(kind);
    file.extend(data);
    file.extend(checksum(&file[start..]).to_be_bytes());
}

/// CRC-32, which PNG wants at the end of each chunk.
fn checksum(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |sum, &byte| {
        (0..8).fold(sum ^ u32::from(byte), |sum, _| (sum >> 1) ^ (0xedb8_8320 * (sum & 1)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_has_all_parts_of_a_png() {
        assert_eq!(checksum(b"123456789"), 0xcbf4_3926);
        let file = png(2, &[0xff0000, 0x00ff00, 0x0000ff, 0x123456]);
        assert_eq!(file[..8], *b"\x89PNG\r\n\x1a\n");
        // Every PNG ends with exactly these.
        assert!(file.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"));
        assert_eq!(file[16..29], [0, 0, 0, 2, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        let length = u32::from_be_bytes(file[33..37].try_into().unwrap()) as usize;
        let rows = miniz_oxide::inflate::decompress_to_vec_zlib(&file[41..41 + length]).unwrap();
        assert_eq!(rows, [0, 255, 0, 0, 0, 255, 0, 0, 0, 0, 255, 0x12, 0x34, 0x56]);
    }

    #[test]
    fn screenshots_never_replace_each_other() {
        let folder = std::env::temp_dir().join(format!("guios-shots-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let mut names = Vec::new();
        for _ in 0..3 {
            let path = free_name(&folder, 1_735_689_599);
            fs::write(&path, "").unwrap();
            names.push(path.file_name().unwrap().to_str().unwrap().to_owned());
        }
        fs::remove_dir_all(&folder).unwrap();
        let name = "2024-12-31_23-59-59";
        assert_eq!(names, ["", "_2", "_3"].map(|end| format!("{name}{end}.png")));
    }

    #[test]
    fn without_a_disk_the_user_is_told() {
        let activities = Activities::default();
        let mut screenshots = Screenshots::default();
        screenshots.start(None, 1, Ok(Box::new(|| Ok(vec![0]))));
        while screenshots.is_busy() {
            screenshots.update(&activities);
            thread::yield_now();
        }
        let (all, _) = activities.since(0);
        assert_eq!(all[0].long, "Screenshot: not saved, there is no disk");
        assert!(all[0].problem);
    }
}
