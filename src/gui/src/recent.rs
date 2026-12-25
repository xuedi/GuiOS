//! The files that were opened last. `main.rs` remembers them, one path per line.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const KEPT: usize = 10;

/// All copies share the same list.
#[derive(Clone, Default)]
pub struct Recent(Rc<RefCell<List>>);

#[derive(Default)]
struct List {
    /// The last one is on top.
    paths: Vec<PathBuf>,
    changed: bool,
}

impl Recent {
    /// Understands what `take_change` returns, and skips everything else.
    pub fn parse(text: &str) -> Self {
        let paths = text.lines().filter(|line| line.starts_with('/')).take(KEPT);
        let paths = paths.map(PathBuf::from).collect();
        Self(Rc::new(RefCell::new(List { paths, changed: false })))
    }

    /// Puts it on top.
    pub fn add(&self, path: &Path) {
        // Would not survive being saved.
        if path.to_str().is_none_or(|path| path.contains('\n')) {
            return;
        }
        let mut list = self.0.borrow_mut();
        if list.paths.first().is_some_and(|first| first == path) {
            return;
        }
        list.paths.retain(|other| other != path);
        list.paths.insert(0, path.into());
        list.paths.truncate(KEPT);
        list.changed = true;
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.0.borrow().paths.clone()
    }

    /// What to save, if something changed since the last call.
    pub fn take_change(&self) -> Option<String> {
        let mut list = self.0.borrow_mut();
        std::mem::take(&mut list.changed)
            .then(|| list.paths.iter().map(|path| format!("{}\n", path.display())).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_file_is_on_top_and_none_is_there_twice() {
        let recent = Recent::parse("/data/a\nnonsense\n/data/b\n");
        assert_eq!(recent.take_change(), None);
        recent.add(Path::new("/data/b"));
        assert_eq!(recent.take_change().as_deref(), Some("/data/b\n/data/a\n"));
        recent.add(Path::new("/data/b"));
        assert_eq!(recent.take_change(), None);
        for n in 0..20 {
            recent.add(Path::new(&format!("/data/{n}")));
        }
        let paths = recent.paths();
        assert_eq!((paths.len(), paths[0].as_path()), (KEPT, Path::new("/data/19")));
    }
}
