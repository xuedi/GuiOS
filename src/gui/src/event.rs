//! Input events, independent of the device they come from.

use crate::canvas::Point;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Pointer(PointerEvent),
    Key(Key),
    /// Steps of the mouse wheel; up is positive.
    Scroll(i32),
}

impl Event {
    /// Turn pointer positions from screen pixels into interface pixels.
    pub fn unscaled(self, scale: f32) -> Self {
        let convert =
            |p: Point| Point { x: (p.x as f32 / scale) as i32, y: (p.y as f32 / scale) as i32 };
        match self {
            Event::Pointer(PointerEvent::Moved(p)) => {
                Event::Pointer(PointerEvent::Moved(convert(p)))
            }
            Event::Pointer(PointerEvent::Pressed(p)) => {
                Event::Pointer(PointerEvent::Pressed(convert(p)))
            }
            Event::Pointer(PointerEvent::Released(p)) => {
                Event::Pointer(PointerEvent::Released(convert(p)))
            }
            Event::Key(_) | Event::Scroll(_) => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerEvent {
    Moved(Point),
    Pressed(Point),
    Released(Point),
}

/// A key press, already translated by the keyboard layout. Repeats while held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Enter,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Delete,
    Tab,
    /// Alt or Super with a number: go to this window, counted from 0. Apps never receive
    /// this and the next two.
    Window(usize),
    /// Alt or Super with the left arrow key.
    PreviousWindow,
    /// Alt or Super with the right arrow key.
    NextWindow,
    /// The key Print, together with any other. Apps never receive it.
    Screenshot,
}
