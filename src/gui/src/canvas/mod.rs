//! Drawing primitives on a plain block of pixels. Knows nothing about the hardware.
//! Anything outside the canvas is clipped.
//!
//! Positions and sizes are in interface pixels. Only the canvas turns them into
//! screen pixels, so nobody else has to care about the scale.
//!
//! Drawing only notes down what to draw. `render` then compares this with the last
//! frame, tile by tile, and only touches the pixels of tiles that changed. So apps
//! can simply redraw everything each frame.

mod command;
mod drum;
mod mesh;

use std::rc::Rc;
use std::time::Duration;

use command::blend;
pub use command::{Command, Mask, Shape};
pub use drum::{Card, Drum};
pub use mesh::{Mesh, Texture, Vertex};

/// Width and height of a tile in screen pixels.
const TILE: i32 = 64;

/// 0xRRGGBB
pub type Color = u32;

#[derive(Clone, Copy, Debug, Hash, PartialEq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn contains(&self, p: Point) -> bool {
        (self.x..self.x + self.width).contains(&p.x)
            && (self.y..self.y + self.height).contains(&p.y)
    }

    /// The part inside both areas; its size is 0 if there is none.
    pub fn overlap(&self, other: Area) -> Area {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let right = (self.x + self.width).min(other.x + other.width);
        let bottom = (self.y + self.height).min(other.y + other.height);
        Area { x, y, width: (right - x).max(0), height: (bottom - y).max(0) }
    }
}

/// Join two results of `render` without counting any pixel twice.
pub fn join(first: &[Area], second: &[Area]) -> Vec<Area> {
    let mut areas = [first, second].concat();
    areas.sort_by_key(|area| (area.y, area.x));
    let mut joined: Vec<Area> = Vec::new();
    for area in areas {
        match joined.last_mut() {
            // Areas are as high as a tile, so in the same row only the width can differ.
            Some(last) if last.y == area.y && last.x + last.width >= area.x => {
                last.width = last.width.max(area.x + area.width - last.x);
            }
            _ => joined.push(area),
        }
    }
    joined
}

pub struct Canvas {
    /// The whole canvas in screen pixels.
    area: Area,
    /// Screen pixels per interface pixel, at least 1.
    scale: f32,
    pixels: Vec<Color>,
    /// Drawn since the last `render`.
    commands: Vec<Command>,
    /// For each tile, row by row, what the last frame drew there.
    tiles: Vec<u64>,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            area: Area { x: 0, y: 0, width, height },
            scale: 1.0,
            pixels: vec![0; width as usize * height as usize],
            commands: Vec::new(),
            tiles: Vec::new(),
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// The screen pixel where an interface pixel begins. Rounding positions, never
    /// sizes, is what keeps neighbours touching at any scale.
    pub fn to_screen(&self, position: i32) -> i32 {
        (position as f32 * self.scale).round() as i32
    }

    /// Part of a row of the last rendered frame, in screen pixels.
    pub fn row(&self, x: i32, y: i32, width: i32) -> &[Color] {
        let start = (y * self.area.width + x) as usize;
        &self.pixels[start..start + width as usize]
    }

    /// The last rendered frame, row by row, in screen pixels.
    pub fn pixels(&self) -> &[Color] {
        &self.pixels
    }

    /// Start over with a single color.
    pub fn clear(&mut self, color: Color) {
        self.commands.clear();
        self.commands.push(Command { bounds: self.area, color, shape: Shape::Rectangle });
    }

    pub fn fill(&mut self, area: Area, color: Color) {
        self.add(self.area_to_screen(area), color, Shape::Rectangle);
    }

    fn area_to_screen(&self, area: Area) -> Area {
        let (x, y) = (self.to_screen(area.x), self.to_screen(area.y));
        let width = self.to_screen(area.x + area.width) - x;
        let height = self.to_screen(area.y + area.height) - y;
        Area { x, y, width, height }
    }

    /// Draw the part of a mesh that is inside `clip`, which is in screen pixels, too.
    pub fn mesh(&mut self, clip: Area, mesh: &Rc<Mesh>) {
        self.add(mesh.bounds.overlap(clip), 0, Shape::Mesh(mesh.clone()));
    }

    pub fn outline(&mut self, area: Area, color: Color) {
        let (right, bottom) = (area.x + area.width - 1, area.y + area.height - 1);
        self.fill(Area { height: 1, ..area }, color);
        self.fill(Area { y: bottom, height: 1, ..area }, color);
        self.fill(Area { width: 1, ..area }, color);
        self.fill(Area { x: right, width: 1, ..area }, color);
    }

    /// A filled triangle. The corners can be in any order.
    pub fn triangle(&mut self, corners: [Point; 3], color: Color) {
        let corners = corners.map(|p| Point { x: self.to_screen(p.x), y: self.to_screen(p.y) });
        let [a, b, c] = corners;
        let (x, y) = (a.x.min(b.x).min(c.x), a.y.min(b.y).min(c.y));
        let (right, bottom) = (a.x.max(b.x).max(c.x), a.y.max(b.y).max(c.y));
        let bounds = Area { x, y, width: right - x, height: bottom - y };
        self.add(bounds, color, Shape::Triangle(corners));
    }

    /// Blend a color through a mask. The position is in screen pixels, because the
    /// mask is already scaled.
    pub fn stamp(&mut self, at: Point, mask: &Rc<Mask>, color: Color) {
        let height = mask.strengths.len() / mask.width.max(1);
        let bounds = Area { x: at.x, y: at.y, width: mask.width as i32, height: height as i32 };
        self.add(bounds, color, Shape::Mask(mask.clone()));
    }

    /// An animated background, or a single color without a graphics card.
    pub fn nebula(&mut self, area: Area, time: Duration, color: Color) {
        let shape = Shape::Nebula(time.as_millis() as i32);
        self.add(self.area_to_screen(area), color, shape);
    }

    /// A picture that another program draws, see `Shape::Picture`. Its size does not depend
    /// on where it is, so that it can be moved without drawing it again.
    pub fn picture(&mut self, area: Area, id: (u32, u32), color: Color) {
        let bounds = Area {
            x: self.to_screen(area.x),
            y: self.to_screen(area.y),
            width: self.to_screen(area.width),
            height: self.to_screen(area.height),
        };
        self.add(bounds, color, Shape::Picture(id));
    }

    /// The place for a drum: `drum_surface` draws it and `card` glues something on it.
    pub fn drum(&self, area: Area) -> Drum {
        Drum { area: self.area_to_screen(area) }
    }

    /// With a groove at an angle, and more at this distance from each other.
    pub fn drum_surface(&mut self, drum: Drum, grooves: [f32; 2], color: Color) {
        self.add(drum.area, color, Shape::Drum(drum, grooves.map(|angle| (angle * 1e6) as i32)));
    }

    /// The mask covers the whole width of the drum; its middle is at the angle.
    pub fn card(&mut self, drum: Drum, mask: &Rc<Mask>, angle: f32, color: Color) {
        let card = Card { drum, mask: mask.clone(), angle: (angle * 1e6) as i32 };
        if let Some(bounds) = card.bounds() {
            self.add(bounds, color, Shape::Card(card));
        }
    }

    /// Everything drawn since the last frame, for somebody else to put on the screen.
    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    fn add(&mut self, bounds: Area, color: Color, shape: Shape) {
        let visible = bounds.overlap(self.area);
        if visible.width > 0 && visible.height > 0 {
            self.commands.push(Command { bounds, color, shape });
        }
    }

    /// Bring the pixels up to date. Returns the areas that changed since the last
    /// frame, in screen pixels; they do not overlap.
    pub fn render(&mut self) -> Vec<Area> {
        let commands = std::mem::take(&mut self.commands);
        let columns = (self.area.width + TILE - 1) / TILE;
        let rows = (self.area.height + TILE - 1) / TILE;

        let mut tiles = vec![0; (columns * rows) as usize];
        for command in &commands {
            command.mark(self.area, |visible, hash| {
                for row in visible.y / TILE..=(visible.y + visible.height - 1) / TILE {
                    for column in visible.x / TILE..=(visible.x + visible.width - 1) / TILE {
                        let tile: &mut u64 = &mut tiles[(row * columns + column) as usize];
                        // Depends on the order, because later commands cover earlier ones.
                        *tile = (tile.rotate_left(5) ^ hash).wrapping_mul(0x517c_c1b7_2722_0a95);
                    }
                }
            });
        }

        let mut changed: Vec<Area> = Vec::new();
        for (n, hash) in (0..).zip(&tiles) {
            if self.tiles.get(n as usize) == Some(hash) {
                continue;
            }
            let (x, y) = (n % columns * TILE, n / columns * TILE);
            match changed.last_mut() {
                Some(last) if last.y == y && last.x + last.width == x => last.width += TILE,
                _ => changed.push(Area { x, y, width: TILE, height: TILE }),
            }
        }
        if !changed.is_empty() {
            for area in &mut changed {
                *area = area.overlap(self.area);
                for command in &commands {
                    command.draw(&mut self.pixels, self.area.width as usize, *area);
                }
            }
        }
        self.tiles = tiles;
        changed
    }
}

#[cfg(test)]
mod tests;
