//! Completes commands and paths while typing.

use super::{ALL, Session, Takes};
use crate::files::is_folder;

impl Session {
    /// Complete the last word of what was typed, as far as there is only one way to go on.
    /// If that adds nothing, also returns what is possible.
    pub fn complete(&self, input: &str) -> (String, Vec<String>) {
        let start = input.rfind(' ').map_or(0, |space| space + 1);
        let (before, word) = input.split_at(start);
        // With what follows when it is the only one.
        let mut choices: Vec<(String, &str)> = match before.split_whitespace().next() {
            None => ALL.iter().map(|command| (command.name.into(), " ")).collect(),
            Some(name) => match ALL.iter().find(|c| c.name == name).map(|c| &c.takes) {
                Some(Takes::Path) => self.paths(word, false),
                Some(Takes::Folder) => self.paths(word, true),
                Some(Takes::OneOf(words)) => {
                    words.iter().map(|word| ((*word).into(), " ")).collect()
                }
                Some(Takes::Nothing) | None => Vec::new(),
            },
        };
        choices.retain(|(choice, _)| choice.starts_with(word));
        choices.sort();
        let common = match &choices[..] {
            [] => return (input.into(), Vec::new()),
            [(only, end)] => return (format!("{before}{only}{end}"), Vec::new()),
            [(first, _), .., (last, _)] => {
                // They are sorted, so all others share this too.
                let same = first.chars().zip(last.chars()).take_while(|(a, b)| a == b);
                same.map(|(char, _)| char).collect::<String>()
            }
        };
        if common != word {
            return (format!("{before}{common}"), Vec::new());
        }
        // Without the folder, which is the same for all.
        let folder = word.rfind('/').map_or(0, |slash| slash + 1);
        let names =
            choices.iter().map(|(choice, end)| format!("{}{}", &choice[folder..], end.trim()));
        (input.into(), names.collect())
    }

    /// Everything in the folder that the word begins with. Hidden files only if asked for,
    /// and nothing with a space, because commands cannot take that.
    fn paths(&self, word: &str, only_folders: bool) -> Vec<(String, &'static str)> {
        let (folder, name) = word.split_at(word.rfind('/').map_or(0, |slash| slash + 1));
        let place = self.path(folder);
        let mut paths = Vec::new();
        for entry in self.files.folder(&place).unwrap_or_default() {
            let hidden = entry.name.starts_with('.') && !name.starts_with('.');
            if hidden || !entry.name.starts_with(name) || entry.name.contains(char::is_whitespace) {
                continue;
            }
            let is_folder = is_folder(&*self.files, &place, &entry);
            if is_folder || !only_folders {
                let end = if is_folder { "/" } else { " " };
                paths.push((format!("{folder}{}", entry.name), end));
            }
        }
        paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::session;

    #[test]
    fn completes_commands_and_paths() {
        let complete = |input| session().complete(input);
        let done = |text: &str| (text.to_string(), Vec::new());
        assert_eq!(complete("he"), done("help "));
        assert_eq!(complete("con"), done("config "));
        assert_eq!(complete("config sc"), done("config scale "));
        assert_eq!(complete("cat s"), done("cat settings "));
        assert_eq!(complete("ll N"), done("ll Notes/"));
        assert_eq!(complete("ll /d"), done("ll /data/"));
        assert_eq!(complete("cp settings /data/N"), done("cp settings /data/Notes/"));
        assert_eq!(complete("cat .h"), done("cat .hidden "));
        // Only folders.
        assert_eq!(complete("cd "), done("cd Notes/"));
        for nothing in ["nope", "nope s", "df s", "cat /nope/x", "cat x"] {
            assert_eq!(complete(nothing), done(nothing));
        }
    }

    #[test]
    fn shows_what_is_possible() {
        let choices = |input| session().complete(input).1;
        assert_eq!(choices("c"), ["cat", "cd", "clear", "config", "cp"]);
        assert_eq!(choices("").len(), ALL.len());
        assert_eq!(choices("ll "), ["Notes/", "settings"]);
        assert_eq!(choices("ll /data/"), ["Notes/", "settings"]);
    }
}
