//! Monospaced text. The font is compiled into the binary.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use fontdue::{Font, FontSettings};

use crate::canvas::{Canvas, Color, Mask, Point};
use crate::icons::{self, Icon, is_icon};

/// Noto Sans Mono, reduced to ASCII.
pub const FONT: &[u8] = include_bytes!("../assets/NotoSansMono-ascii.ttf");

/// In interface pixels, like everything else.
pub const CHAR_WIDTH: i32 = 10;
pub const CHAR_HEIGHT: i32 = 20;
/// In this font a letter is 0.6 times as wide as the font size.
const FONT_SIZE: f32 = CHAR_WIDTH as f32 / 0.6;
/// From the top of a line to the bottom of letters like "a".
const BASELINE: i32 = 15;

/// Width and height of an icon.
pub const ICON_SIZE: i32 = 18;

/// What text looks like if there is no reason for another color.
pub const PLAIN: Color = 0xd5dae3;

/// A line in several colors.
pub type Line = Vec<(String, Color)>;

pub fn plain(text: impl Into<String>) -> Line {
    vec![(text.into(), PLAIN)]
}

struct Glyph {
    /// Top left corner, relative to the start of the baseline.
    offset: Point,
    mask: Rc<Mask>,
}

/// Rendering a letter is slow, so each is kept until the scale changes.
struct Glyphs {
    font: Font,
    icons: Font,
    scale: f32,
    ready: HashMap<char, Glyph>,
}

impl Glyphs {
    fn new() -> Self {
        let load = |font| Font::from_bytes(font, FontSettings::default()).expect("a valid font");
        Self { font: load(FONT), icons: load(icons::FONT), scale: 1.0, ready: HashMap::new() }
    }

    fn get(&mut self, char: char, scale: f32) -> &Glyph {
        if self.scale != scale {
            self.scale = scale;
            self.ready.clear();
        }
        self.ready.entry(char).or_insert_with(|| {
            let (metrics, mask) = if is_icon(char) {
                self.icons.rasterize(char, ICON_SIZE as f32 * scale)
            } else {
                let known = if self.font.has_glyph(char) { char } else { '?' };
                self.font.rasterize(known, FONT_SIZE * scale)
            };
            let offset = Point { x: metrics.xmin, y: -metrics.ymin - metrics.height as i32 };
            Glyph { offset, mask: Rc::new(Mask::new(metrics.width, mask)) }
        })
    }
}

thread_local! {
    static GLYPHS: RefCell<Glyphs> = RefCell::new(Glyphs::new());
}

/// Draw an icon with its top left corner at `at`.
pub fn draw_icon(canvas: &mut Canvas, at: Point, icon: Icon, color: Color) {
    GLYPHS.with_borrow_mut(|glyphs| {
        let glyph = glyphs.get(icon, canvas.scale());
        let x = canvas.to_screen(at.x) + glyph.offset.x;
        let y = canvas.to_screen(at.y + ICON_SIZE) + glyph.offset.y;
        canvas.stamp(Point { x, y }, &glyph.mask, color);
    });
}

/// Draw one line of text with its top left corner at `at`.
pub fn draw(canvas: &mut Canvas, at: Point, text: &str, color: Color) {
    let baseline = canvas.to_screen(at.y + BASELINE);
    GLYPHS.with_borrow_mut(|glyphs| {
        for (char, x) in text.chars().zip((at.x..).step_by(CHAR_WIDTH as usize)) {
            let glyph = glyphs.get(char, canvas.scale());
            let corner =
                Point { x: canvas.to_screen(x) + glyph.offset.x, y: baseline + glyph.offset.y };
            canvas.stamp(corner, &glyph.mask, color);
        }
    });
}

/// Text and icons in a single mask, for places where they are more than flat letters.
pub struct Label {
    scale: f32,
    size: (i32, i32),
    strengths: Vec<u8>,
}

impl Label {
    /// Size and positions are in interface pixels; the scale can be any.
    pub fn new(width: i32, height: i32, scale: f32) -> Self {
        let size = [width, height].map(|length| (length as f32 * scale).round() as i32);
        let strengths = vec![0; (size[0] * size[1]) as usize];
        Self { scale, size: (size[0], size[1]), strengths }
    }

    /// With its top left corner at `at`. Strength 1 is solid.
    pub fn icon(&mut self, at: Point, icon: Icon, strength: f32) {
        self.stamp(at.x, at.y + ICON_SIZE, icon, strength);
    }

    pub fn text(&mut self, at: Point, text: &str, strength: f32) {
        for (char, x) in text.chars().zip((at.x..).step_by(CHAR_WIDTH as usize)) {
            self.stamp(x, at.y + BASELINE, char, strength);
        }
    }

    fn stamp(&mut self, x: i32, baseline: i32, char: char, strength: f32) {
        let screen = |position: i32| (position as f32 * self.scale).round() as i32;
        GLYPHS.with_borrow_mut(|glyphs| {
            let glyph = glyphs.get(char, self.scale);
            for (n, &pixel) in (0..).zip(&glyph.mask.strengths) {
                let x = screen(x) + glyph.offset.x + n % glyph.mask.width as i32;
                let y = screen(baseline) + glyph.offset.y + n / glyph.mask.width as i32;
                if (0..self.size.0).contains(&x) && (0..self.size.1).contains(&y) {
                    let old = &mut self.strengths[(y * self.size.0 + x) as usize];
                    *old = (*old).max((f32::from(pixel) * strength) as u8);
                }
            }
        });
    }

    pub fn finish(self) -> Rc<Mask> {
        Rc::new(Mask::new(self.size.0 as usize, self.strengths))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters that reach the furthest in each direction must stay inside their line.
    #[test]
    fn letters_fit_in_their_cell_at_any_scale() {
        for scale in [1.0, 1.5, 1.67, 2.0, 4.0] {
            let mut canvas = Canvas::new(200, 200);
            canvas.set_scale(scale);
            for text in ["@W", "|j", "gQ", "{}", "_$"] {
                draw(&mut canvas, Point { x: 10, y: 10 }, text, 1);
            }
            let columns = canvas.to_screen(10) - 1..=canvas.to_screen(10 + 2 * CHAR_WIDTH);
            let lines = canvas.to_screen(10)..canvas.to_screen(10 + CHAR_HEIGHT);
            canvas.render();
            let mut drawn = 0;
            for y in 0..200 {
                for (_, x) in
                    canvas.row(0, y, 200).iter().zip(0..).filter(|(pixel, _)| **pixel != 0)
                {
                    assert!(columns.contains(&x) && lines.contains(&y), "{x},{y} at {scale}");
                    drawn += 1;
                }
            }
            assert!(drawn > 0);
        }
    }
}
