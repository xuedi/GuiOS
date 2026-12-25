//! Parts of the interface that egui does not have.

use std::sync::Arc;

use egui::{Pos2, TextStyle, pos2, vec2};

use super::WINDOW;

pub fn window_id(id: &str) -> egui::Id {
    egui::Id::unique(id)
}

/// A window that stays where it is on the screen when the scale changes. The id has to be
/// unique. Its content has to begin with the `title_buttons`.
pub fn window<'a>(context: &egui::Context, id: &str, title: &str) -> egui::Window<'a> {
    let id = window_id(id);
    let button = title_button_size(context);
    // Keeps a long title away from the buttons.
    let space = vec2(2.0 * button + context.global_style().spacing.item_spacing.x, button);
    let space = egui::Atom::custom(egui::IdSalt::new("buttons"), space);
    let window = egui::Window::new((title.to_owned(), space)).id(id).collapsible(false);
    match context.data_mut(|data| data.remove_temp::<Pos2>(id)) {
        Some(at) => window.current_pos(at),
        None => window,
    }
}

/// Puts the window with this id on top of the others.
pub fn raise(context: &egui::Context, id: &str) {
    context.move_to_top(egui::LayerId::new(egui::Order::Middle, window_id(id)));
}

/// The window in which the mouse button was just pressed.
pub fn pressed_window(context: &egui::Context) -> Option<egui::Id> {
    let pointer = |input: &egui::InputState| {
        input.pointer.any_pressed().then(|| input.pointer.interact_pos()).flatten()
    };
    let layer = context.layer_id_at(context.input(pointer)?)?;
    (layer.order == egui::Order::Middle).then_some(layer.id)
}

/// How much room egui gives the buttons in a title bar.
fn title_button_size(context: &egui::Context) -> f32 {
    let style = context.global_style();
    let font = TextStyle::Heading.resolve(&style);
    context.fonts_mut(|fonts| fonts.row_height(&font)).max(style.spacing.icon_width)
}

/// What the buttons that egui does not have can do.
#[derive(Clone, Copy, PartialEq)]
pub enum TitleButton {
    Minimize,
    Maximize,
}

/// Draws buttons into the title bar, left of the one that closes the window. The last one is
/// next to it. Returns the one that was clicked.
pub fn title_buttons(ui: &mut egui::Ui, buttons: &[TitleButton]) -> Option<TitleButton> {
    let size = title_button_size(ui.ctx());
    let margin = ui.spacing().window_margin;
    // The title bar ends where the margin above the content begins.
    let bottom = ui.max_rect().top() - f32::from(margin.top) - f32::from(margin.bottom);
    let step = size + ui.spacing().item_spacing.x;
    let mut right = ui.max_rect().right();
    let mut clicked = None;
    for kind in buttons.iter().rev() {
        right -= step;
        let rect = egui::Rect::from_min_max(pos2(right - size, bottom - size), pos2(right, bottom));
        // The content is clipped, but this is outside of it.
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        ui.set_clip_rect(rect.expand(2.0));
        let id = ui.scope_id().with(*kind as u8);
        let button = ui.interact(rect, id, egui::Sense::click());
        let stroke = ui.style().interact(&button).fg_stroke;
        let icon = rect.shrink((size - ui.spacing().icon_width) * 0.5 + 2.0);
        match kind {
            TitleButton::Minimize => {
                ui.painter().hline(icon.x_range(), icon.center().y, stroke);
            }
            TitleButton::Maximize => {
                ui.painter().rect_stroke(icon, 1.0, stroke, egui::StrokeKind::Middle);
            }
        }
        if button.clicked() {
            clicked = Some(*kind);
        }
    }
    clicked
}

/// Shows something on the whole area, without a frame or a title bar.
pub fn maximized(
    context: &egui::Context,
    id: &str,
    area: egui::Rect,
    content: impl FnOnce(&mut egui::Ui),
) {
    let place = egui::Area::new(window_id(id)).order(egui::Order::Middle).fixed_pos(area.min);
    place.constrain(false).fade_in(false).show(context, |ui| {
        ui.painter().rect_filled(area, 0.0, WINDOW);
        ui.allocate_rect(area, egui::Sense::hover());
        let inside = area - ui.spacing().window_margin;
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside));
        ui.visuals_mut().window_corner_radius = egui::CornerRadius::ZERO;
        content(&mut ui);
    });
}

/// Things that egui cannot draw. It only knows where they are.
#[derive(Clone, Copy)]
pub enum Special {
    /// Animated.
    Nebula,
    /// Drawn by another program, see `Canvas::picture`.
    Picture((u32, u32)),
}

/// Puts it on an area of a window.
pub fn special(ui: &egui::Ui, rect: egui::Rect, special: Special) {
    ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(special) });
}

/// Fills the rest of a window with an animated nebula.
pub fn nebula(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    special(ui, rect, Special::Nebula);
}
