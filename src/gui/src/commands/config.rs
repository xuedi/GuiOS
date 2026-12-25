//! Shows and changes the settings.

use super::{Command, Output, Session, Takes};
use crate::apps::Action;
use crate::settings::Change;
use crate::text::plain;

pub const COMMAND: Command = Command {
    name: "config",
    description: "show all settings, change one: config scale 2, or open the window: config gui",
    takes: Takes::OneOf(&["gui", "resources", "scale", "status"]),
    run,
};

const USAGE: &[&str] = &[
    "usage: config                        show all settings",
    "       config gui                    open the window with all settings",
    "       config scale <1 to 4>         size of the interface",
    "       config resources <on or off>  sidebar on the right",
    "       config status <on or off>     bar at the bottom",
];

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let changed = match arguments {
        [] => {
            let line = |(name, value)| plain(format!("{name}: {value}"));
            return Output {
                lines: session.settings.list().map(line).collect(),
                ..Output::default()
            };
        }
        ["gui"] => {
            return Output { action: Some(Action::OpenConfig), ..Output::default() };
        }
        [name, value] => Change::parse(name, value).map(Action::Set),
        _ => None,
    };
    match (changed, arguments) {
        (Some(action), [name, value]) => {
            Output { action: Some(action), ..Output::line(format!("{name}: {value}")) }
        }
        _ => Output { lines: USAGE.iter().map(|line| plain(*line)).collect(), ..Output::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{session, text};

    #[test]
    fn config_shows_and_changes_settings() {
        let mut session = session();
        session.settings.scale = Some(1.5);
        let output = session.run("config");
        assert_eq!(
            (text(&output), output.action),
            (["scale: 1.5", "resources: on", "status: on"].map(String::from).to_vec(), None)
        );

        let output = session.run("config  scale 2");
        assert_eq!(
            (text(&output), output.action),
            (vec!["scale: 2".into()], Some(Action::Set(Change::Scale(2.0))))
        );
        assert_eq!(
            session.run("config resources off").action,
            Some(Action::Set(Change::Resources(false)))
        );
        assert_eq!(session.run("config gui").action, Some(Action::OpenConfig));

        for input in [
            "scale",
            "scale 0.5",
            "scale 4.1",
            "scale NaN",
            "scale 1 2",
            "color 2",
            "gui 1",
            "resources 1",
        ] {
            let output = session.run(&format!("config {input}"));
            assert_eq!(output.action, None);
            assert!(text(&output)[0].starts_with("usage"), "{input}");
        }
    }
}
