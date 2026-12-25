//! Turns key codes into characters, using the US layout.

use evdev::KeyCode;

use crate::event::Key;

/// First key code of a row of neighbouring keys, their characters, and with shift.
const ROWS: [(u16, &str, &str); 5] = [
    (KeyCode::KEY_1.0, "1234567890-=", "!@#$%^&*()_+"),
    (KeyCode::KEY_Q.0, "qwertyuiop[]", "QWERTYUIOP{}"),
    (KeyCode::KEY_A.0, "asdfghjkl;'`", "ASDFGHJKL:\"~"),
    (KeyCode::KEY_BACKSLASH.0, "\\zxcvbnm,./", "|ZXCVBNM<>?"),
    (KeyCode::KEY_SPACE.0, " ", " "),
];

#[derive(Default)]
pub struct Keyboard {
    left_shift: bool,
    right_shift: bool,
    /// Alt and Super, on both sides. They do the same.
    modifiers: [bool; 4],
}

impl Keyboard {
    /// `down` is also true for the repeats the kernel sends while a key is held.
    pub fn translate(&mut self, code: KeyCode, down: bool) -> Option<Key> {
        match code {
            KeyCode::KEY_LEFTSHIFT => self.left_shift = down,
            KeyCode::KEY_RIGHTSHIFT => self.right_shift = down,
            KeyCode::KEY_LEFTALT => self.modifiers[0] = down,
            KeyCode::KEY_RIGHTALT => self.modifiers[1] = down,
            KeyCode::KEY_LEFTMETA => self.modifiers[2] = down,
            KeyCode::KEY_RIGHTMETA => self.modifiers[3] = down,
            _ if !down => {}
            KeyCode::KEY_SYSRQ => return Some(Key::Screenshot),
            // Like the workspaces of i3. Nothing else is typed while one is held.
            _ if self.modifiers.contains(&true) => {
                if self.left_shift || self.right_shift {
                    return None;
                }
                match code {
                    KeyCode::KEY_LEFT => return Some(Key::PreviousWindow),
                    KeyCode::KEY_RIGHT => return Some(Key::NextWindow),
                    _ => {}
                }
                let number = (KeyCode::KEY_1.0..=KeyCode::KEY_0.0).position(|n| n == code.0);
                return number.map(Key::Window);
            }
            KeyCode::KEY_ENTER | KeyCode::KEY_KPENTER => return Some(Key::Enter),
            KeyCode::KEY_BACKSPACE => return Some(Key::Backspace),
            KeyCode::KEY_ESC => return Some(Key::Escape),
            KeyCode::KEY_UP => return Some(Key::Up),
            KeyCode::KEY_DOWN => return Some(Key::Down),
            KeyCode::KEY_LEFT => return Some(Key::Left),
            KeyCode::KEY_RIGHT => return Some(Key::Right),
            KeyCode::KEY_HOME => return Some(Key::Home),
            KeyCode::KEY_END => return Some(Key::End),
            KeyCode::KEY_PAGEUP => return Some(Key::PageUp),
            KeyCode::KEY_PAGEDOWN => return Some(Key::PageDown),
            KeyCode::KEY_DELETE => return Some(Key::Delete),
            KeyCode::KEY_TAB => return Some(Key::Tab),
            _ => return self.char(code).map(Key::Char),
        }
        None
    }

    fn char(&self, code: KeyCode) -> Option<char> {
        ROWS.iter().find_map(|(first, plain, shifted)| {
            let row = if self.left_shift || self.right_shift { shifted } else { plain };
            row.chars().nth(code.0.checked_sub(*first)?.into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alt_and_super_switch_windows() {
        for modifier in [KeyCode::KEY_LEFTALT, KeyCode::KEY_LEFTMETA] {
            let mut keyboard = Keyboard::default();
            assert_eq!(keyboard.translate(modifier, true), None);
            assert_eq!(keyboard.translate(KeyCode::KEY_1, true), Some(Key::Window(0)));
            assert_eq!(keyboard.translate(KeyCode::KEY_0, true), Some(Key::Window(9)));
            assert_eq!(keyboard.translate(KeyCode::KEY_A, true), None);
            assert_eq!(keyboard.translate(KeyCode::KEY_LEFT, true), Some(Key::PreviousWindow));
            assert_eq!(keyboard.translate(KeyCode::KEY_RIGHT, true), Some(Key::NextWindow));
            assert_eq!(keyboard.translate(KeyCode::KEY_SYSRQ, true), Some(Key::Screenshot));
            keyboard.translate(modifier, false);
            assert_eq!(keyboard.translate(KeyCode::KEY_1, true), Some(Key::Char('1')));
        }
    }

    #[test]
    fn translates_with_and_without_shift() {
        let mut keyboard = Keyboard::default();
        let mut press = |code| keyboard.translate(code, true);
        assert_eq!(press(KeyCode::KEY_A), Some(Key::Char('a')));
        assert_eq!(press(KeyCode::KEY_SLASH), Some(Key::Char('/')));
        assert_eq!(press(KeyCode::KEY_GRAVE), Some(Key::Char('`')));
        assert_eq!(press(KeyCode::KEY_EQUAL), Some(Key::Char('=')));
        assert_eq!(press(KeyCode::KEY_RIGHTBRACE), Some(Key::Char(']')));
        assert_eq!(press(KeyCode::KEY_F1), None);
        assert_eq!(press(KeyCode::KEY_LEFTSHIFT), None);
        assert_eq!(press(KeyCode::KEY_1), Some(Key::Char('!')));
        assert_eq!(keyboard.translate(KeyCode::KEY_1, false), None);
        keyboard.translate(KeyCode::KEY_LEFTSHIFT, false);
        assert_eq!(keyboard.translate(KeyCode::KEY_M, true), Some(Key::Char('m')));
    }
}
