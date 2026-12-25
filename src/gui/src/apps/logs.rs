//! Everything that happened in GuiOS lately, with all details. The sidebar only shows the
//! short form of what nobody would notice otherwise.

use egui::containers::menu::{MenuButton, MenuConfig};
use egui::{Color32, Label, PopupCloseBehavior, RichText, ScrollArea, Ui};

use super::{Action, App, Now};
use crate::activity::{Activities, Activity, Topic};
use crate::icons;

const PROBLEM: Color32 = Color32::from_rgb(0xff, 0xa6, 0x57);
/// Width of the column with the topics.
const TOPIC: f32 = 70.0;

pub struct Logs {
    activities: Activities,
    /// How many activities there were when it was drawn last.
    seen: usize,
    filter: Filter,
}

/// What to show.
struct Filter {
    /// One for each of `Topic::ALL`.
    topics: [bool; Topic::ALL.len()],
    /// What the user did or saw.
    visible: bool,
    /// What GuiOS did by itself.
    hidden: bool,
    only_problems: bool,
}

impl Default for Filter {
    fn default() -> Self {
        let topics = [true; Topic::ALL.len()];
        Self { topics, visible: true, hidden: true, only_problems: false }
    }
}

impl Filter {
    fn shows(&self, activity: &Activity) -> bool {
        let mut topics = Topic::ALL.iter().zip(self.topics);
        topics.any(|((topic, _), on)| on && *topic == activity.topic)
            && if activity.visible { self.visible } else { self.hidden }
            && (activity.problem || !self.only_problems)
    }

    /// It stays open while several things are switched on or off.
    fn menu(&mut self, ui: &mut Ui) {
        let stay = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        MenuButton::new(format!("{} Filter", icons::FILTER)).config(stay).ui(ui, |ui| {
            for ((_, name), on) in Topic::ALL.iter().zip(&mut self.topics) {
                ui.checkbox(on, *name);
            }
            ui.separator();
            ui.checkbox(&mut self.visible, "Visible");
            ui.checkbox(&mut self.hidden, "Hidden");
            ui.separator();
            ui.checkbox(&mut self.only_problems, "Only problems");
        });
    }
}

impl Logs {
    pub fn new(activities: Activities) -> Self {
        Self { activities, seen: 0, filter: Filter::default() }
    }
}

impl App for Logs {
    fn title(&self) -> String {
        "Logs".into()
    }

    fn size(&self) -> [f32; 2] {
        [860.0, 420.0]
    }

    fn show(&mut self, ui: &mut Ui, _now: &Now) -> Option<Action> {
        let (all, _) = self.activities.since(0);
        let shown: Vec<&Activity> = all.iter().filter(|one| self.filter.shows(one)).collect();
        ui.horizontal(|ui| {
            self.filter.menu(ui);
            ui.weak(format!("{} of {}", shown.len(), all.len()));
        });
        ui.separator();
        // Like in a terminal, the newest is at the bottom.
        ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
            for activity in shown {
                row(ui, activity);
            }
        });
        None
    }

    fn update(&mut self, visible: bool) -> bool {
        let count = self.activities.count();
        let new = std::mem::replace(&mut self.seen, count) != count;
        new && visible
    }
}

fn row(ui: &mut Ui, activity: &Activity) {
    ui.horizontal_top(|ui| {
        ui.weak(&activity.time);
        ui.label(activity.icon.to_string());
        let topic = ui.weak(activity.topic.name()).rect.width();
        ui.add_space((TOPIC - topic).max(0.0));
        let mut text = RichText::new(&activity.long);
        if activity.problem {
            text = text.color(PROBLEM);
        }
        ui.add(Label::new(text).wrap());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_combines_topics_and_flags() {
        let activities = Activities::default();
        activities.add(Topic::System, icons::CLOCK, "clock", "");
        activities.add_problem(Topic::Web, icons::WEB, "crash", "");
        activities.add_visible(Topic::Ux, icons::TERMINAL, "moved", "");
        let shown = |filter: Filter| {
            let (all, _) = activities.since(0);
            let shown = all.into_iter().filter(|one| filter.shows(one));
            shown.map(|one| one.short).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(shown(Filter::default()), "clock crash moved");
        assert_eq!(shown(Filter { visible: false, ..Filter::default() }), "clock crash");
        assert_eq!(shown(Filter { hidden: false, ..Filter::default() }), "moved");
        assert_eq!(shown(Filter { only_problems: true, ..Filter::default() }), "crash");
        let topics = Topic::ALL.map(|(topic, _)| topic != Topic::Web);
        assert_eq!(shown(Filter { topics, ..Filter::default() }), "clock moved");
    }

    #[test]
    fn it_is_only_drawn_again_for_something_new() {
        let activities = Activities::default();
        let mut logs = Logs::new(activities.clone());
        assert!(!logs.update(true));
        activities.add(Topic::System, icons::CLOCK, "clock", "");
        assert!(logs.update(true) && !logs.update(true));
    }
}
