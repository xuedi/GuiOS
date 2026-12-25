//! The mouse and the keys of a page.

use egui::{PointerButton, Pos2, Rect, Response, Ui};

use crate::event::Key;
use crate::web::protocol::Order;

/// What the page knows about the mouse.
#[derive(Default)]
pub struct Mouse {
    is_over: bool,
    is_down: bool,
}

impl Mouse {
    /// What happened to a page in this place of the window since the last time.
    pub fn orders(&mut self, ui: &Ui, page: &Response, rect: Rect, scale: f32) -> Vec<Order> {
        let is_over = page.contains_pointer();
        // Windows are on top of each other, and their edges are for resizing.
        let is_pressed = page.is_pointer_button_down_on() || page.clicked() || page.drag_stopped();
        let corner = (rect.min.to_vec2() * scale).round();
        let place = |at: Pos2| {
            let at = at.to_vec2() * scale - corner;
            (at.x.round() as i32, at.y.round() as i32)
        };

        let mut orders = Vec::new();
        for event in ui.input(|input| input.events.clone()) {
            match event {
                egui::Event::PointerMoved(at) if is_over || self.is_down => {
                    let (x, y) = place(at);
                    orders.push(Order::Move(x, y));
                }
                egui::Event::PointerButton {
                    pos, button: PointerButton::Primary, pressed, ..
                } => {
                    let (x, y) = place(pos);
                    if pressed && is_pressed {
                        self.is_down = true;
                        orders.push(Order::Press(x, y));
                    } else if !pressed && std::mem::take(&mut self.is_down) {
                        orders.push(Order::Release(x, y));
                    }
                }
                egui::Event::MouseWheel { delta, .. } if is_over => {
                    if let Some(at) = ui.input(|input| input.pointer.latest_pos()) {
                        let (x, y) = place(at);
                        orders.push(Order::Scroll(x, y, delta.y));
                    }
                }
                _ => {}
            }
        }
        if self.is_over && !is_over && !self.is_down {
            orders.push(Order::Leave);
        }
        self.is_over = is_over;
        orders
    }
}

/// What web pages call a key. Nothing for those that are not for them.
pub fn name(key: Key) -> Option<String> {
    let name = match key {
        Key::Char(char) => return Some(char.into()),
        Key::Enter => "Enter",
        Key::Backspace => "Backspace",
        Key::Tab => "Tab",
        Key::Escape => "Escape",
        Key::Up => "ArrowUp",
        Key::Down => "ArrowDown",
        Key::Left => "ArrowLeft",
        Key::Right => "ArrowRight",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::Delete => "Delete",
        Key::Window(_) | Key::PreviousWindow | Key::NextWindow | Key::Screenshot => return None,
    };
    Some(name.into())
}
