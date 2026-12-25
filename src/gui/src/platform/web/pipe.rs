//! Carries messages between GuiOS and the browser program, which uses this file too. Each
//! is a text, and can come with a file, which is how pictures are handed over.

use std::io::{self, IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::cmsg_space;
use rustix::io::Errno;
use rustix::net::{
    RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
};

/// Longer texts, such as some addresses, are cut off.
const LONGEST: usize = 32 * 1024;

/// One end of a connection that keeps messages apart (`SEQPACKET`).
pub struct Pipe(pub OwnedFd);

pub enum Received {
    Message(String, Option<OwnedFd>),
    /// Nothing at the moment.
    Nothing,
    /// The other side is gone.
    Closed,
}

impl Pipe {
    /// Never waits. Fails if the other side is gone, or does not listen.
    pub fn send(&self, text: &str, file: Option<BorrowedFd<'_>>) -> io::Result<()> {
        let bytes = &text.as_bytes()[..text.floor_char_boundary(LONGEST)];
        let mut space = [MaybeUninit::uninit(); cmsg_space!(ScmRights(1))];
        let mut extra = SendAncillaryBuffer::new(&mut space);
        let files = file.as_slice();
        if file.is_some() {
            extra.push(SendAncillaryMessage::ScmRights(files));
        }
        let flags = SendFlags::DONTWAIT | SendFlags::NOSIGNAL;
        sendmsg(&self.0, &[IoSlice::new(bytes)], &mut extra, flags)?;
        Ok(())
    }

    /// Never waits.
    pub fn receive(&self) -> Received {
        let mut bytes = vec![0; LONGEST];
        let mut space = [MaybeUninit::uninit(); cmsg_space!(ScmRights(1))];
        let mut extra = RecvAncillaryBuffer::new(&mut space);
        let flags = RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC;
        let length = loop {
            match recvmsg(&self.0, &mut [IoSliceMut::new(&mut bytes)], &mut extra, flags) {
                Ok(message) => break message.bytes,
                Err(Errno::INTR) => {}
                Err(Errno::AGAIN) => return Received::Nothing,
                Err(_) => return Received::Closed,
            }
        };
        if length == 0 {
            return Received::Closed;
        }
        let mut file = None;
        for message in extra.drain() {
            if let RecvAncillaryMessage::ScmRights(files) = message {
                file = files.last();
            }
        }
        Received::Message(String::from_utf8_lossy(&bytes[..length]).into_owned(), file)
    }
}

impl AsFd for Pipe {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}
