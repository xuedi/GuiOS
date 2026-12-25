//! What GuiOS remembers when it is turned off. A text with one setting per line, such as
//! `scale 1.5`.

use std::ops::RangeInclusive;

/// The sizes that the interface can have.
pub const SCALES: RangeInclusive<f32> = 1.0..=4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The size of the interface; without one it depends on the screen.
    pub scale: Option<f32>,
    /// Whether to show the sidebar with the resources.
    pub resources: bool,
    /// Whether to show the bar at the bottom.
    pub status: bool,
}

/// A new value for one setting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Scale(f32),
    Resources(bool),
    Status(bool),
}

impl Default for Settings {
    fn default() -> Self {
        Self { scale: None, resources: true, status: true }
    }
}

impl Settings {
    /// Skips what it does not understand, so a damaged file never keeps GuiOS from starting.
    pub fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for line in text.lines() {
            if let Some((name, value)) = line.split_once(' ')
                && let Some(change) = Change::parse(name, value)
            {
                settings.apply(change);
            }
        }
        settings
    }

    pub fn apply(&mut self, change: Change) {
        match change {
            Change::Scale(scale) => self.scale = Some(scale),
            Change::Resources(on) => self.resources = on,
            Change::Status(on) => self.status = on,
        }
    }

    /// The name and value of each one that is set.
    pub fn list(&self) -> impl Iterator<Item = (&'static str, String)> {
        let switch = |on| String::from(if on { "on" } else { "off" });
        let scale = self.scale.map(|scale| ("scale", scale.to_string()));
        scale
            .into_iter()
            .chain([("resources", switch(self.resources)), ("status", switch(self.status))])
    }

    pub fn to_text(&self) -> String {
        self.list().map(|(name, value)| format!("{name} {value}\n")).collect()
    }
}

impl Change {
    /// Understands what `Settings::list` returns.
    pub fn parse(name: &str, value: &str) -> Option<Self> {
        let switch = || match value {
            "on" => Some(true),
            "off" => Some(false),
            _ => None,
        };
        match name {
            "scale" => value.parse().ok().filter(|scale| SCALES.contains(scale)).map(Self::Scale),
            "resources" => switch().map(Self::Resources),
            "status" => switch().map(Self::Status),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_being_saved() {
        for scale in [None, Some(1.0), Some(1.67)] {
            for (resources, status) in [(true, true), (true, false), (false, true)] {
                let settings = Settings { scale, resources, status };
                assert_eq!(Settings::parse(&settings.to_text()), settings);
            }
        }
    }

    #[test]
    fn nonsense_is_skipped() {
        for text in ["", "scale", "scale 9", "scale NaN", "\0\0\0", "color red", "resources maybe"]
        {
            assert_eq!(Settings::parse(text), Settings::default());
        }
        assert_eq!(Settings::parse("color red\nscale 2\n").scale, Some(2.0));
    }
}
