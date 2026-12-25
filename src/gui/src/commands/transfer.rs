//! What copying and moving have in common.

use std::io::{self, ErrorKind};
use std::path::Path;

use super::{Output, Session, done, failed};
use crate::files::Files;

/// Copy or move something to a new name or into a folder. Never replaces anything, because
/// there is no way to undo it.
pub fn transfer(
    session: &Session,
    from: &str,
    to: &str,
    run: fn(&dyn Files, &Path, &Path) -> io::Result<()>,
) -> Output {
    let (from, mut to) = (session.path(from), session.path(to));
    if let Err(error) = session.files.file(&from) {
        return failed(&from, &error);
    }
    if session.files.folder(&to).is_ok()
        && let Some(name) = from.file_name()
    {
        to.push(name);
    }
    if session.files.file(&to).is_ok() {
        return failed(&to, &ErrorKind::AlreadyExists.into());
    }
    done(&from, run(&*session.files, &from, &to))
}
