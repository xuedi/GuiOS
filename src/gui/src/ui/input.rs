//! Tells egui about the events of GuiOS.

use egui::{pos2, vec2};

use super::Ui;
use crate::canvas::Point;
use crate::event::{Event, Key, PointerEvent};

impl Ui {
    /// Takes positions in screen pixels. Returns whether the event was meant for a window
    /// or menu, so that nothing below should react to it.
    pub fn handle(&mut self, event: Event, scale: f32) -> bool {
        self.refresh();
        let position = |p: Point| pos2(p.x as f32 / scale, p.y as f32 / scale);
        let button = |p, pressed| egui::Event::PointerButton {
            pos: position(p),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        match event {
            Event::Pointer(PointerEvent::Moved(p)) => {
                self.events.push(egui::Event::PointerMoved(position(p)));
                false
            }
            Event::Pointer(PointerEvent::Pressed(p)) => {
                self.events.push(button(p, true));
                let layer = self.context.layer_id_at(position(p));
                layer.is_some_and(|layer| layer.order != egui::Order::Background)
            }
            Event::Pointer(PointerEvent::Released(p)) => {
                self.events.push(button(p, false));
                false
            }
            Event::Scroll(steps) => {
                self.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: vec2(0.0, steps as f32),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Default::default(),
                });
                self.context.is_pointer_over_egui()
            }
            Event::Key(key) => {
                let writing = self.context.text_edit_focused();
                // Escape also closes menus.
                if writing || key == Key::Escape {
                    self.press(key);
                }
                writing
            }
        }
    }

    fn press(&mut self, key: Key) {
        let key = match key {
            Key::Char(char) => return self.events.push(egui::Event::Text(char.into())),
            Key::Enter => egui::Key::Enter,
            Key::Backspace => egui::Key::Backspace,
            Key::Tab => egui::Key::Tab,
            Key::Window(_) | Key::PreviousWindow | Key::NextWindow | Key::Screenshot => return,
            Key::Escape => egui::Key::Escape,
            Key::Up => egui::Key::ArrowUp,
            Key::Down => egui::Key::ArrowDown,
            Key::Left => egui::Key::ArrowLeft,
            Key::Right => egui::Key::ArrowRight,
            Key::Home => egui::Key::Home,
            Key::End => egui::Key::End,
            Key::PageUp => egui::Key::PageUp,
            Key::PageDown => egui::Key::PageDown,
            Key::Delete => egui::Key::Delete,
        };
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            });
        }
    }
}
