//! All settings.

use super::{Action, App, Now};
use crate::settings::{Change, SCALES};

#[derive(Default)]
pub struct Config {
    /// What the slider shows. While it is being changed, this is ahead of the real scale:
    /// everything would jump around under the mouse otherwise.
    scale: f32,
    changing: bool,
}

impl App for Config {
    fn title(&self) -> String {
        "Config".into()
    }

    fn size(&self) -> [f32; 2] {
        [280.0, 140.0]
    }

    fn resizable(&self) -> bool {
        false
    }

    fn show(&mut self, ui: &mut egui::Ui, now: &Now) -> Option<Action> {
        let scale = now.settings.scale.unwrap_or(1.0);
        if !self.changing {
            self.scale = scale;
        }
        ui.horizontal(|ui| {
            ui.label("Scale");
            let slider = egui::Slider::new(&mut self.scale, SCALES).step_by(0.05);
            let slider = ui.add(slider.max_decimals(2));
            self.changing = slider.dragged() || (now.active && ui.ctx().text_edit_focused());
        });
        let scaled = !self.changing && self.scale != scale;
        let mut change = scaled.then_some(Change::Scale(self.scale));

        let (mut resources, mut status) = (now.settings.resources, now.settings.status);
        if ui.checkbox(&mut resources, "Resources").changed() {
            change = Some(Change::Resources(resources));
        }
        if ui.checkbox(&mut status, "Status bar").changed() {
            change = Some(Change::Status(status));
        }
        change.map(Action::Set)
    }
}
