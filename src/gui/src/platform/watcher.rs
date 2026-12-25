//! Watches what Linux does by itself, and turns it into activities.

use std::path::Path;
use std::{fs, io};

use super::{known, messages::Messages, network::CARDS};
use crate::activity::{Activities, Topic};
use crate::icons;

pub struct Watcher {
    /// Nothing if they cannot be read.
    messages: Option<Messages>,
    /// Until the messages from the start of the machine are read.
    at_start: bool,
    /// Whether there is a cable in the network card.
    linked: Option<bool>,
}

impl Watcher {
    pub fn new() -> Self {
        let messages = Messages::open()
            .inspect_err(|error| println!("gui: cannot read the messages of Linux: {error}"));
        Self { messages: messages.ok(), at_start: true, linked: None }
    }

    /// Notes what happened since the last call. Never waits.
    pub fn update(&mut self, activities: &Activities) -> io::Result<()> {
        if let Some(messages) = &mut self.messages {
            for message in messages.read()? {
                known::note(&message.text, self.at_start, activities);
            }
            self.at_start = false;
        }
        let linked = is_linked(Path::new(CARDS));
        let before = std::mem::replace(&mut self.linked, linked);
        note_link(before, linked, activities);
        Ok(())
    }
}

/// Whether one of the network cards is connected to something, or nothing without a card.
fn is_linked(cards: &Path) -> Option<bool> {
    let cards = fs::read_dir(cards).ok()?.flatten().filter(|card| card.file_name() != "lo");
    cards
        .filter_map(|card| fs::read_to_string(card.path().join("operstate")).ok())
        .map(|state| state.trim() != "down")
        .reduce(|one, other| one || other)
}

fn note_link(before: Option<bool>, now: Option<bool>, activities: &Activities) {
    match (before, now) {
        (Some(true), Some(false)) => {
            let long = "Network: the card lost its connection, maybe the cable is unplugged";
            activities.add_problem(Topic::Network, icons::NETWORK, "Network lost", long);
        }
        (Some(false), Some(true)) => {
            let long = "Network: the card is connected again";
            activities.add(Topic::Network, icons::NETWORK, "Network is back", long);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_connection_is_a_problem_until_it_is_back() {
        let activities = Activities::default();
        let steps = [None, Some(true), Some(true), Some(false), Some(false), Some(true), None];
        for step in steps.windows(2) {
            note_link(step[0], step[1], &activities);
        }
        let (all, _) = activities.since(0);
        let texts: Vec<_> = all.iter().map(|one| (one.short.as_str(), one.problem)).collect();
        assert_eq!(texts, [("Network lost", true), ("Network is back", false)]);
    }

    #[test]
    fn the_card_is_connected_unless_linux_says_it_is_not() {
        let cards = std::env::temp_dir().join(format!("guios-link-{}", std::process::id()));
        let state = |card: &str, state: &str| {
            fs::create_dir_all(cards.join(card)).unwrap();
            fs::write(cards.join(card).join("operstate"), state).unwrap();
            is_linked(&cards)
        };
        let seen = [state("lo", "unknown\n"), state("eth0", "down\n"), state("eth0", "up\n")];
        fs::remove_dir_all(&cards).unwrap();
        assert_eq!(seen, [None, Some(false), Some(true)]);
        assert_eq!(is_linked(&cards), None);
    }
}
