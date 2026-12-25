//! What GuiOS does regularly by itself, one task per file. To add one: write a file with a
//! `TASK` and list it in `ALL`. The result of each run becomes an activity.

mod clock;
mod disk;

use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use crate::activity::{Activities, Topic};
use crate::icons::Icon;
use crate::machine::Machine;

const MINUTE: Duration = Duration::from_secs(60);
/// After something did not work.
const RETRY: Duration = Duration::from_secs(10 * 60);

pub struct Task {
    topic: Topic,
    pub icon: Icon,
    /// After the start of GuiOS.
    first: Duration,
    /// From the end of a run to the next one.
    every: Duration,
    /// Must not wait: what takes long has to happen in the background.
    start: fn(&dyn Machine, Done),
}

/// The short and the long text of the activity, about the success or the problem.
type Outcome = Result<(String, String), (String, String)>;
/// Called once at the end of a run.
type Done = Box<dyn FnOnce(Outcome) + Send>;

pub const ALL: &[Task] = &[clock::TASK, disk::TASK];

pub struct Scheduler {
    machine: Rc<dyn Machine>,
    activities: Activities,
    tasks: Vec<(&'static Task, State)>,
}

enum State {
    Waiting(Instant),
    Running(Receiver<Outcome>),
}

impl Scheduler {
    pub fn new(
        tasks: &'static [Task],
        machine: Rc<dyn Machine>,
        activities: Activities,
        now: Instant,
    ) -> Self {
        let tasks = tasks.iter().map(|task| (task, State::Waiting(now + task.first))).collect();
        Self { machine, activities, tasks }
    }

    /// Starts what is due and collects what is done. Never waits.
    pub fn update(&mut self, now: Instant) {
        for (task, state) in &mut self.tasks {
            if let State::Waiting(due) = state
                && *due <= now
            {
                let (sender, receiver) = channel();
                let done = move |outcome| {
                    let _ = sender.send(outcome);
                };
                (task.start)(&*self.machine, Box::new(done));
                *state = State::Running(receiver);
            }
            let State::Running(receiver) = state else { continue };
            let outcome = match receiver.try_recv() {
                Ok(outcome) => outcome,
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => {
                    Err(("Task failed".into(), "Scheduler: a task ended without a result".into()))
                }
            };
            let pause = match outcome {
                Ok((short, long)) => {
                    self.activities.add(task.topic, task.icon, short, long);
                    task.every
                }
                Err((short, long)) => {
                    self.activities.add_problem(task.topic, task.icon, short, long);
                    task.every.min(RETRY)
                }
            };
            *state = State::Waiting(now + pause);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons;
    use crate::machine::tests::Example;

    #[test]
    fn tasks_run_when_they_are_due_and_sooner_after_a_problem() {
        const TASKS: &[Task] = &[
            Task {
                topic: Topic::System,
                icon: icons::CPU,
                first: MINUTE,
                every: Duration::from_secs(3600),
                start: |_, done| done(Ok(("good".into(), String::new()))),
            },
            Task {
                topic: Topic::System,
                icon: icons::GPU,
                first: MINUTE,
                every: Duration::from_secs(3600),
                start: |_, done| done(Err(("bad".into(), String::new()))),
            },
        ];
        let activities = Activities::default();
        let start = Instant::now();
        let mut scheduler = Scheduler::new(TASKS, Rc::new(Example), activities.clone(), start);
        let mut seen = 0;
        let mut at = |minutes: u32| {
            scheduler.update(start + minutes * MINUTE);
            let (new, count) = activities.since(seen);
            seen = count;
            new.into_iter().map(|activity| activity.short).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(at(0), "");
        assert_eq!(at(1), "good bad");
        assert_eq!(at(10), "");
        let _ = (at(61), at(62));
    }

    #[test]
    fn all_tasks_report_something() {
        let activities = Activities::default();
        let start = Instant::now();
        let mut scheduler = Scheduler::new(ALL, Rc::new(Example), activities.clone(), start);
        scheduler.update(start + MINUTE);
        let texts: Vec<String> =
            activities.since(0).0.into_iter().map(|activity| activity.short).collect();
        assert_eq!(texts, ["NTP update", "Disk check"]);
    }
}
