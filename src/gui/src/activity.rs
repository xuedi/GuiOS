//! What happens in GuiOS. Most of it was started by the user, who sees it at once, such as
//! moving a window. The sidebar shows the rest, which would go unnoticed, such as setting
//! the clock, with its short text; the app "Logs" shows everything. Only the last ones are kept, and only in memory.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::rc::Rc;

use crate::files::{Entry, Files};
use crate::icons::{self, Icon};
use crate::status::time_of_day;

const KEPT: usize = 200;

/// The longest short text, so that it fits into the sidebar.
const SHORT: usize = 19;

/// What an activity is about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Topic {
    System,
    /// What the kernel does by itself.
    Linux,
    Network,
    Files,
    Web,
    /// The interface itself: windows and so on.
    Ux,
}

impl Topic {
    pub const ALL: [(Self, &str); 6] = [
        (Self::System, "System"),
        (Self::Linux, "Linux"),
        (Self::Network, "Network"),
        (Self::Files, "Files"),
        (Self::Web, "Web"),
        (Self::Ux, "UX"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(topic, _)| *topic == self).map_or("", |(_, name)| name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    pub topic: Topic,
    pub icon: Icon,
    /// For the sidebar, such as "NTP update".
    pub short: String,
    /// For the app "Logs": a sentence with all details.
    pub long: String,
    /// The user has seen it happen anyway.
    pub visible: bool,
    /// Something did not work.
    pub problem: bool,
    /// Such as "03:15:30".
    pub time: String,
}

/// All copies share the same list.
#[derive(Clone, Default)]
pub struct Activities(Rc<RefCell<Recent>>);

#[derive(Default)]
struct Recent {
    /// How many there have been.
    count: usize,
    /// The newest is the last one.
    list: VecDeque<Activity>,
}

impl Activities {
    /// Something that nobody would notice otherwise.
    pub fn add(&self, topic: Topic, icon: Icon, short: impl Into<String>, long: impl Into<String>) {
        self.push((topic, icon), short.into(), long.into(), (false, false));
    }

    /// Something that the user did or can see.
    pub fn add_visible(
        &self,
        topic: Topic,
        icon: Icon,
        short: impl Into<String>,
        long: impl Into<String>,
    ) {
        self.push((topic, icon), short.into(), long.into(), (true, false));
    }

    pub fn add_problem(
        &self,
        topic: Topic,
        icon: Icon,
        short: impl Into<String>,
        long: impl Into<String>,
    ) {
        self.push((topic, icon), short.into(), long.into(), (false, true));
    }

    fn push(
        &self,
        (topic, icon): (Topic, Icon),
        short: String,
        long: String,
        (visible, problem): (bool, bool),
    ) {
        debug_assert!(visible || short.chars().count() <= SHORT, "too long: {short}");
        let activity = Activity { topic, icon, short, long, visible, problem, time: time_of_day() };
        let mut recent = self.0.borrow_mut();
        // For example while a slider is moved.
        if recent.list.back() == Some(&activity) {
            return;
        }
        recent.count += 1;
        recent.list.push_back(activity);
        if recent.list.len() > KEPT {
            recent.list.pop_front();
        }
    }

    /// How many there have been.
    pub fn count(&self) -> usize {
        self.0.borrow().count
    }

    /// Those that came after the first `seen` ones, and how many there have been now.
    pub fn since(&self, seen: usize) -> (Vec<Activity>, usize) {
        let recent = self.0.borrow();
        let new = (recent.count - seen).min(recent.list.len());
        (recent.list.iter().skip(recent.list.len() - new).cloned().collect(), recent.count)
    }
}

/// Files, but every change is a visible activity.
pub struct Watched {
    pub files: Rc<dyn Files>,
    pub activities: Activities,
}

impl Watched {
    fn note(
        &self,
        result: io::Result<()>,
        icon: Icon,
        short: &str,
        long: String,
    ) -> io::Result<()> {
        if result.is_ok() {
            self.activities.add_visible(Topic::Files, icon, short, long);
        }
        result
    }
}

impl Files for Watched {
    fn folder(&self, path: &Path) -> io::Result<Vec<Entry>> {
        self.files.folder(path)
    }

    fn file(&self, path: &Path) -> io::Result<Entry> {
        self.files.file(path)
    }

    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.files.read(path)
    }

    fn can_change(&self, path: &Path) -> io::Result<()> {
        self.files.can_change(path)
    }

    fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        let long = format!("Files: saved {} with {} bytes", path.display(), data.len());
        self.note(self.files.write(path, data), icons::SAVE, "File saved", long)
    }

    fn create_folder(&self, path: &Path) -> io::Result<()> {
        let long = format!("Files: created the folder {}", path.display());
        self.note(self.files.create_folder(path), icons::NEW_FOLDER, "Folder created", long)
    }

    fn remove(&self, path: &Path, with_content: bool) -> io::Result<()> {
        let long = format!("Files: removed {}", path.display());
        self.note(self.files.remove(path, with_content), icons::REMOVE, "Removed", long)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let long = format!("Files: moved {} to {}", from.display(), to.display());
        self.note(self.files.rename(from, to), icons::FORWARD, "Moved", long)
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let long = format!("Files: copied {} to {}", from.display(), to.display());
        self.note(self.files.copy(from, to), icons::COPY, "Copied", long)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::Example;

    #[test]
    fn only_the_last_ones_are_kept_and_nothing_twice_in_a_row() {
        let activities = Activities::default();
        for n in 0..240 {
            activities.add(Topic::System, icons::CPU, format!("number {n}"), "");
            // Unless a new second begins just now.
            activities.add(Topic::System, icons::CPU, format!("number {n}"), "");
        }
        let (all, count) = activities.since(0);
        assert!((240..=480).contains(&count));
        assert_eq!((all.len(), all[KEPT - 1].short.as_str()), (KEPT, "number 239"));
        assert_eq!(activities.since(count), (vec![], count));
    }

    #[test]
    fn changed_files_are_activities_but_reading_is_not() {
        let activities = Activities::default();
        let files = Watched { files: Rc::new(Example), activities: activities.clone() };
        files.read(Path::new("/data/settings")).unwrap();
        assert_eq!(activities.since(0).1, 0);
        files.write(Path::new("/data/ideas"), b"").unwrap();
        let (new, _) = activities.since(0);
        assert_eq!(new[0].short, "File saved");
        assert_eq!(new[0].long, "Files: saved /data/ideas with 0 bytes");
        assert!(new[0].visible);
    }
}
