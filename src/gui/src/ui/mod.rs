//! Windows, menus and everything in them. The library egui does the work; this connects
//! it to the events and the canvas of GuiOS.
//!
//! egui is asked what to draw only if there was input or if it wants to animate
//! something. In between, the canvas gets the triangles of the last time again.

mod input;
mod paper;
mod widgets;

use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, FontData, FontFamily, FontId, Pos2, TextStyle, TextureId, ViewportId, vec2};

use crate::canvas::{Area, Canvas, Color, Mesh, Texture, Vertex};
use crate::icons;
use crate::text::FONT;
pub use paper::*;
pub use widgets::*;

const TEXT_SIZE: f32 = 15.0;
/// Letters are collected in a texture; it can have this many pixels in each direction.
const MAX_TEXTURE: usize = 2048;

const WINDOW: Color32 = Color32::from_rgb(0x1b, 0x20, 0x2b);
const ACCENT: Color32 = Color32::from_rgb(0x3d, 0x8b, 0xfd);

/// Shown where the nebula is if there is no graphics card.
const SPACE: Color = 0x07090f;
/// Shown where a picture does not reach yet.
const EMPTY: Color = 0xffffff;

/// Something to draw, in the order from back to front.
enum Picture {
    /// The area is the part of the screen it may touch, in screen pixels.
    Mesh(Area, Rc<Mesh>),
    /// In interface pixels.
    Special(Special, Area),
}

pub struct Ui {
    context: egui::Context,
    started: Instant,
    /// Input that egui has not seen yet.
    events: Vec<egui::Event>,
    /// When egui has to run again, if nothing happens before.
    due: Option<Instant>,
    /// Size of the screen and the scale during the last run.
    screen: ((i32, i32), f32),
    texture: Rc<Texture>,
    pictures: Vec<Picture>,
}

impl Ui {
    pub fn new() -> Self {
        let context = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("mono".into(), Arc::new(FontData::from_static(FONT)));
        // A bit larger than letters, and moved down to their middle.
        let tweak = egui::FontTweak { scale: 1.15, y_offset_factor: 0.19, ..Default::default() };
        let icons = FontData::from_static(icons::FONT).tweak(tweak);
        fonts.font_data.insert("icons".into(), Arc::new(icons));
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.insert(family, vec!["mono".into(), "icons".into()]);
        }
        context.set_fonts(fonts);
        context.set_theme(egui::Theme::Dark);
        context.options_mut(|options| options.zoom_with_keyboard = false);
        // These would need blending between pixels of the texture.
        context.tessellation_options_mut(|options| options.prerasterized_discs = false);
        context.all_styles_mut(|style| {
            for size in style.text_styles.values_mut() {
                *size = FontId::proportional(TEXT_SIZE);
            }
            style.text_styles.insert(TextStyle::Small, FontId::proportional(TEXT_SIZE * 0.8));
            style.spacing.button_padding = vec2(8.0, 4.0);
            style.spacing.item_spacing = vec2(8.0, 8.0);
            style.interaction.selectable_labels = false;
            style.visuals.window_fill = WINDOW;
            style.visuals.panel_fill = WINDOW;
            style.visuals.selection.bg_fill = ACCENT;
            style.visuals.selection.stroke.color = Color32::WHITE;
            style.visuals.slider_trailing_fill = true;
        });
        let now = Instant::now();
        Self {
            context,
            started: now,
            events: Vec::new(),
            due: Some(now),
            screen: ((0, 0), 1.0),
            texture: Rc::new(Texture::default()),
            pictures: Vec::new(),
        }
    }

    /// Look again what has to be drawn, because something changed without any input.
    pub fn refresh(&mut self) {
        self.due = Some(self.started);
    }

    /// Call `show` to find out what is there, unless it cannot have changed. egui may call
    /// it twice to find the right sizes.
    pub fn run(
        &mut self,
        now: Instant,
        size: (i32, i32),
        scale: f32,
        mut show: impl FnMut(&egui::Context),
    ) {
        let screen = (size, scale);
        if self.screen == screen && self.due.is_none_or(|due| due > now) {
            return;
        }
        if self.screen.1 != scale {
            self.keep_windows_in_place(self.screen.1 / scale);
        }
        self.screen = screen;

        let size = vec2(size.0 as f32, size.1 as f32) / scale;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size)),
            max_texture_side: Some(MAX_TEXTURE),
            time: Some(now.saturating_duration_since(self.started).as_secs_f64()),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let output = self.context.run_ui(input, |ui| show(ui.ctx()));

        self.due = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .and_then(|viewport| now.checked_add(viewport.repaint_delay));
        self.pictures.clear();
        self.update_texture(output.textures_delta);
        self.pictures = self
            .context
            .tessellate(output.shapes, output.pixels_per_point)
            .into_iter()
            .filter_map(|primitive| self.picture(primitive, output.pixels_per_point))
            .collect();
    }

    /// egui counts in interface pixels, so with another scale its windows would move.
    fn keep_windows_in_place(&self, factor: f32) {
        let ids: Vec<egui::Id> =
            self.context.memory(|memory| memory.layer_ids().map(|layer| layer.id).collect());
        for id in ids {
            // A window that was not shown since the last change is still waiting to be moved.
            let waiting = self.context.data(|data| data.get_temp::<Pos2>(id));
            let area = self.context.memory(|memory| memory.area_rect(id));
            if let Some(at) = waiting.or(area.map(|area| area.min)) {
                self.context.data_mut(|data| data.insert_temp(id, at * factor));
            }
        }
    }

    /// The only texture in use is the one with the letters.
    fn update_texture(&mut self, mut delta: egui::TexturesDelta) {
        for change in delta.set.remove(&TextureId::default()).unwrap_or_default() {
            let egui::ImageData::Color(image) = &change.image;
            let pixels = image.pixels().iter().map(|color| color.to_array());
            let texture = Rc::make_mut(&mut self.texture);
            match change.pos {
                None => texture.replace(image.width(), pixels.collect()),
                Some([x, y]) => texture.update(x, y, image.width(), pixels),
            }
        }
    }

    fn picture(&self, primitive: egui::ClippedPrimitive, scale: f32) -> Option<Picture> {
        let mesh = match primitive.primitive {
            egui::epaint::Primitive::Mesh(mesh) => mesh,
            egui::epaint::Primitive::Callback(callback) => {
                let special = callback.callback.downcast_ref::<Special>()?;
                let rect = callback.rect.round();
                let (x, y) = (rect.min.x as i32, rect.min.y as i32);
                let (width, height) = (rect.width() as i32, rect.height() as i32);
                return Some(Picture::Special(*special, Area { x, y, width, height }));
            }
            // Only for windows that show the real desktop behind them.
            egui::epaint::Primitive::Clear(_) => return None,
        };
        let round = |position: f32| (position * scale).round() as i32;
        let (from, to) = (primitive.clip_rect.min, primitive.clip_rect.max);
        let (x, y) = (round(from.x), round(from.y));
        let clip = Area { x, y, width: round(to.x) - x, height: round(to.y) - y };
        let vertex = |&index: &u32| {
            let vertex = &mesh.vertices[index as usize];
            Vertex {
                at: [vertex.pos.x * scale, vertex.pos.y * scale],
                from: [vertex.uv.x, vertex.uv.y],
                color: vertex.color.to_array(),
            }
        };
        let vertices = mesh.indices.iter().map(vertex).collect();
        Some(Picture::Mesh(clip, Rc::new(Mesh::new(vertices, self.texture.clone()))))
    }

    pub fn draw(&self, canvas: &mut Canvas, now: Instant) {
        for picture in &self.pictures {
            match picture {
                Picture::Mesh(clip, mesh) => canvas.mesh(*clip, mesh),
                Picture::Special(Special::Picture(id), area) => canvas.picture(*area, *id, EMPTY),
                Picture::Special(Special::Nebula, area) => {
                    let time = now.saturating_duration_since(self.started);
                    canvas.nebula(*area, time, SPACE);
                }
            }
        }
    }

    /// In interface pixels.
    #[cfg(test)]
    pub fn window_size(&self, id: &str) -> (f32, f32) {
        let area = self.context.memory(|memory| memory.area_rect(window_id(id)));
        area.expect("the window was shown").size().into()
    }

    /// The top left corner of a window in screen pixels.
    #[cfg(test)]
    pub fn window_corner(&self, id: &str) -> (f32, f32) {
        let area = self.context.memory(|memory| memory.area_rect(window_id(id)));
        let corner = area.expect("the window was shown").min * self.screen.1;
        (corner.x, corner.y)
    }
}
