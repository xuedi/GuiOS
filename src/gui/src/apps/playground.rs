//! A place to try things out. At the moment it shows a nebula.

use super::{Action, App, Now};
use crate::ui;

pub struct Playground;

impl App for Playground {
    fn title(&self) -> String {
        "Playground".into()
    }

    fn size(&self) -> [f32; 2] {
        [900.0, 560.0]
    }

    fn show(&mut self, ui: &mut egui::Ui, _: &Now) -> Option<Action> {
        ui::nebula(ui);
        None
    }
}
