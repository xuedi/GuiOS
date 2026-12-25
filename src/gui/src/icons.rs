//! All icons. They are letters of a font of their own, so they can be drawn in any size and
//! color, alone or together with text. To add one: look up its number on lucide.dev, write
//! it here and run `just icons`, which puts exactly these into the font.

/// Lucide, reduced to the icons below.
pub const FONT: &[u8] = include_bytes!("../assets/lucide-icons.ttf");

pub type Icon = char;

pub const BACK: Icon = '\u{e048}'; // arrow-left
pub const FORWARD: Icon = '\u{e049}'; // arrow-right
pub const RELOAD: Icon = '\u{e149}'; // rotate-cw
pub const EXIT: Icon = '\u{e140}'; // power

pub const CONFIG: Icon = '\u{e154}'; // settings
pub const EDITOR: Icon = '\u{e1f9}'; // pencil
pub const TERMINAL: Icon = '\u{e20a}'; // square-terminal
pub const WEB: Icon = '\u{e0e8}'; // globe
pub const PLAYGROUND: Icon = '\u{e412}'; // sparkles

pub const FOLDER: Icon = '\u{e0d7}'; // folder
pub const TEXT_FILE: Icon = '\u{e0cc}'; // file-text
pub const FILE: Icon = '\u{e0c0}'; // file

pub const OPEN: Icon = '\u{e247}'; // folder-open
pub const NEW_FILE: Icon = '\u{e0c9}'; // file-plus
pub const MENU: Icon = '\u{e115}'; // menu
pub const DOWN: Icon = '\u{e06d}'; // chevron-down
pub const CLOSE: Icon = '\u{e1b2}'; // x

pub const LOGS: Icon = '\u{e45f}'; // scroll-text
pub const FILTER: Icon = '\u{e460}'; // list-filter
pub const PLUG: Icon = '\u{e37f}'; // plug
pub const CLOCK: Icon = '\u{e087}'; // clock
pub const DISK: Icon = '\u{e0ed}'; // hard-drive
pub const NETWORK: Icon = '\u{e125}'; // network
pub const PROBLEM: Icon = '\u{e193}'; // triangle-alert
pub const CAMERA: Icon = '\u{e064}'; // camera
pub const SAVE: Icon = '\u{e14d}'; // save
pub const COPY: Icon = '\u{e09e}'; // copy
pub const NEW_FOLDER: Icon = '\u{e0d9}'; // folder-plus
pub const REMOVE: Icon = '\u{e18e}'; // trash-2

pub const CPU: Icon = '\u{e0a9}'; // cpu
pub const GPU: Icon = '\u{e66a}'; // gpu
pub const MEMORY: Icon = '\u{e445}'; // memory-stick
pub const RECEIVED: Icon = '\u{e455}'; // arrow-down-to-line
pub const SENT: Icon = '\u{e45a}'; // arrow-up-from-line

/// The range of numbers that belongs to icons instead of letters.
pub fn is_icon(char: char) -> bool {
    ('\u{e000}'..='\u{f8ff}').contains(&char)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fails if somebody added an icon and forgot `just icons`.
    #[test]
    fn every_icon_is_in_the_font() {
        let font = fontdue::Font::from_bytes(FONT, Default::default()).unwrap();
        let source = include_str!("icons.rs");
        let numbers = source.lines().filter(|line| line.starts_with("pub const"));
        let numbers = numbers.filter_map(|line| line.split("\\u{").nth(1)?.split('}').next());
        let icons: Vec<char> = numbers
            .map(|number| char::from_u32(u32::from_str_radix(number, 16).unwrap()).unwrap())
            .collect();
        assert!(icons.len() > 10);
        for icon in icons {
            assert!(is_icon(icon) && font.has_glyph(icon), "{icon:?}");
        }
    }
}
