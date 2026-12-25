//! The look of windows for reading and writing: dark letters on light grey.

use egui::containers::menu::{MenuButton, MenuConfig, menu_style};
use egui::{Color32, CornerRadius, Frame, Margin, Shape, Stroke, Style, Ui, Visuals, vec2};

const PAPER: Color32 = Color32::from_rgb(0xc6, 0xca, 0xd2);
/// Where the text is.
const PAGE: Color32 = Color32::from_rgb(0xe4, 0xe6, 0xea);
const CURRENT_LINE: Color32 = Color32::from_rgb(0xd6, 0xda, 0xe1);
const MENU: Color32 = Color32::from_rgb(0xf0, 0xf1, 0xf4);
const BUTTON: Color32 = Color32::from_rgb(0xd9, 0xdc, 0xe2);
const TOUCHED: Color32 = Color32::from_rgb(0xee, 0xef, 0xf2);
const LINE: Color32 = Color32::from_rgb(0xa4, 0xaa, 0xb6);
const INK: Color32 = Color32::from_rgb(0x1b, 0x20, 0x2b);
const SELECTED: Color32 = Color32::from_rgb(0x9f, 0xc5, 0xff);
const LINK: Color32 = Color32::from_rgb(0x1c, 0x62, 0xcc);
const PROBLEM: Color32 = Color32::from_rgb(0xa8, 0x43, 0x00);

/// Turns the whole window into paper, up to its frame. Call it before drawing anything else.
pub fn paper(ui: &mut Ui) {
    let area = ui.max_rect() + ui.spacing().window_margin;
    let round = ui.visuals().window_corner_radius;
    let corners = CornerRadius { nw: 0, ne: 0, ..round };
    ui.painter().with_clip_rect(area).rect_filled(area, corners, PAPER);
    look(ui.style_mut());
}

fn look(style: &mut Style) {
    let mut visuals = Visuals::light();
    let old = &style.visuals;
    (visuals.window_corner_radius, visuals.menu_corner_radius) =
        (old.window_corner_radius, old.menu_corner_radius);
    (visuals.window_fill, visuals.panel_fill) = (MENU, PAPER);
    visuals.window_stroke = Stroke::new(1.0, LINE);
    visuals.extreme_bg_color = PAGE;
    visuals.faint_bg_color = BUTTON;
    visuals.hyperlink_color = LINK;
    visuals.warn_fg_color = PROBLEM;
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke = Stroke::new(1.0, INK);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    for (widget, fill) in [
        (&mut widgets.noninteractive, PAPER),
        (&mut widgets.inactive, BUTTON),
        (&mut widgets.hovered, TOUCHED),
        (&mut widgets.active, SELECTED),
        (&mut widgets.open, TOUCHED),
    ] {
        (widget.bg_fill, widget.weak_bg_fill) = (fill, fill);
        widget.fg_stroke = Stroke::new(1.0, INK);
    }
    style.visuals = visuals;
}

/// A button that opens a menu, both in the same look.
pub fn paper_menu<'a>(text: impl Into<String>) -> MenuButton<'a> {
    let style = |style: &mut Style| {
        look(style);
        menu_style(style);
        style.spacing.button_padding = vec2(8.0, 4.0);
    };
    MenuButton::new(text.into()).config(MenuConfig::new().style(style))
}

/// Everything in one line, at the same height even if there are only words in it.
pub fn bar<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    let size = vec2(ui.available_width(), bar_height(ui));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, content).inner
}

/// As high as a button.
pub fn bar_height(ui: &Ui) -> f32 {
    ui.text_style_height(&egui::TextStyle::Button) + 2.0 * ui.spacing().button_padding.y
}

/// Between the edge of the page and the text.
const MARGIN: Margin = Margin::symmetric(8, 6);

/// The lighter part with the text, which has this height and the full width.
pub fn page(ui: &mut Ui, height: f32, content: impl FnOnce(&mut Ui)) {
    Frame::new().fill(PAGE).corner_radius(4).inner_margin(MARGIN).show(ui, |ui| {
        let size = vec2(ui.available_width(), (height - MARGIN.sum().y).max(0.0));
        ui.set_min_size(size);
        ui.set_max_size(size);
        content(ui);
    });
}

/// A text field without a frame that marks the line with the cursor. Returns what egui
/// knows about it.
pub fn text(ui: &mut Ui, text: egui::TextEdit<'_>) -> egui::text_edit::TextEditOutput {
    // Has to be below the letters, but its place is only known afterwards.
    let mark = ui.painter().add(Shape::Noop);
    let output = text.frame(Frame::NONE).show(ui);
    if let Some(range) = output.cursor_range {
        let cursor = output.galley.pos_from_cursor(range.primary);
        let line = cursor.translate(output.galley_pos.to_vec2()).y_range();
        let line = egui::Rect::from_x_y_ranges((ui.max_rect() + MARGIN).x_range(), line);
        ui.painter().set(mark, Shape::rect_filled(line, 2.0, CURRENT_LINE));
    }
    output
}
