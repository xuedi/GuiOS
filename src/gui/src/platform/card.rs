//! Finds a graphics card with a connected monitor through the kernel's DRM interface.

use std::{fs::File, io, os::fd::AsFd, os::fd::BorrowedFd, thread, time::Duration};

use drm::control::{Device as ControlDevice, Mode, ModeTypeFlags, connector, crtc};

pub struct Card(File);

impl AsFd for Card {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl drm::Device for Card {}
impl ControlDevice for Card {}

/// A connected monitor, the mode to use and the CRTC (scanout engine) driving it.
pub struct Output {
    pub connector: connector::Handle,
    pub crtc: crtc::Handle,
    pub mode: Mode,
}

/// Devices can appear shortly after boot, so retry for a few seconds.
pub fn find_card() -> io::Result<(Card, Output)> {
    for _ in 0..50 {
        for n in 0..8 {
            let path = format!("/dev/dri/card{n}");
            let Ok(file) = File::options().read(true).write(true).open(path) else {
                continue;
            };
            let card = Card(file);
            if let Some(output) = find_output(&card)? {
                return Ok((card, output));
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "no display found"))
}

fn find_output(card: &Card) -> io::Result<Option<Output>> {
    let resources = card.resource_handles()?;
    for &handle in resources.connectors() {
        let info = card.get_connector(handle, true)?;
        if info.state() != connector::State::Connected {
            continue;
        }
        let modes = info.modes();
        let find = |kind| modes.iter().find(|mode| mode.mode_type().contains(kind));
        // What the kernel was told to use (`video=`) comes before what the monitor wants.
        let wanted = find(ModeTypeFlags::USERDEF).or(find(ModeTypeFlags::PREFERRED));
        let Some(&mode) = wanted.or(modes.first()) else {
            continue;
        };
        for &encoder in info.encoders() {
            let possible = card.get_encoder(encoder)?.possible_crtcs();
            if let Some(&crtc) = resources.filter_crtcs(possible).first() {
                return Ok(Some(Output { connector: handle, crtc, mode }));
            }
        }
    }
    Ok(None)
}
