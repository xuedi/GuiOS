//! What a canvas notes down until it is drawn.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use super::drum::{Card, Drum};
use super::mesh::{Mesh, bounds, draw_triangle};
use super::{Area, Color, Point};

/// How strongly each pixel of a shape, such as a letter, is colored.
pub struct Mask {
    pub width: usize,
    pub strengths: Vec<u8>,
    /// Stands for the content, so that comparing frames does not have to read it.
    pub hash: u64,
}

impl Mask {
    /// 0 is invisible, 255 is solid; each row is `width` long.
    pub fn new(width: usize, strengths: Vec<u8>) -> Self {
        let hash = hash(&(width, &strengths));
        Self { width, strengths, hash }
    }
}

/// Something to draw, in screen pixels.
pub struct Command {
    /// Nothing outside of it is touched.
    pub bounds: Area,
    pub color: Color,
    pub shape: Shape,
}

pub enum Shape {
    Rectangle,
    Triangle([Point; 3]),
    Mask(Rc<Mask>),
    /// Has colors of its own.
    Mesh(Rc<Mesh>),
    /// Animated, at this time in milliseconds. Far too slow for the CPU, which only
    /// fills the area with the color.
    Nebula(i32),
    /// Drawn by another program with the graphics card: which program, and which of its
    /// pictures. The color is for everything that it does not cover.
    Picture((u32, u32)),
    /// The surface of a drum, with where one of its grooves is and the distance to the next,
    /// as angles in millionths.
    Drum(Drum, [i32; 2]),
    Card(Card),
}

impl Command {
    fn hash(&self) -> u64 {
        let shape = match &self.shape {
            Shape::Rectangle => 0,
            Shape::Triangle(corners) => hash(corners),
            Shape::Mask(mask) => mask.hash,
            Shape::Mesh(mesh) => mesh.hash,
            Shape::Nebula(_) => 0,
            Shape::Picture(id) => hash(id),
            Shape::Drum(_, grooves) => hash(grooves),
            Shape::Card(card) => hash(&(card.mask.hash, card.angle)),
        };
        hash(&(self.bounds, self.color, shape))
    }

    /// Call `mark` with each area that this draws on, and a hash of what it draws there.
    pub(super) fn mark(&self, screen: Area, mut mark: impl FnMut(Area, u64)) {
        let visible = self.bounds.overlap(screen);
        let Shape::Mesh(mesh) = &self.shape else { return mark(visible, self.hash()) };
        // A mesh can be the whole interface, of which usually only a little changes.
        for triangle in mesh.triangles() {
            let area = bounds(triangle).overlap(visible);
            if area.width > 0 && area.height > 0 {
                mark(area, hash(&(triangle, area, mesh.texture.generation)));
            }
        }
    }

    /// Draw the part that is inside `clip`, on pixels with `width` per row.
    pub(super) fn draw(&self, pixels: &mut [Color], width: usize, clip: Area) {
        let area = self.bounds.overlap(clip);
        if area.width == 0 || area.height == 0 {
            return;
        }
        if let Shape::Mesh(mesh) = &self.shape {
            for triangle in mesh.triangles() {
                draw_triangle(triangle, &mesh.texture, pixels, width, area);
            }
            return;
        }
        let skipped = (area.x - self.bounds.x) as usize;
        for y in area.y..area.y + area.height {
            let start = y as usize * width + area.x as usize;
            let row = &mut pixels[start..start + area.width as usize];
            let line = (y - self.bounds.y) as usize;
            match &self.shape {
                Shape::Rectangle | Shape::Nebula(_) | Shape::Picture(_) => row.fill(self.color),
                Shape::Drum(drum, grooves) => drum.draw(row, (area.x, y), self.color, *grooves),
                Shape::Card(card) => card.draw(row, (area.x, y), self.color),
                Shape::Triangle(corners) => {
                    for (pixel, x) in row.iter_mut().zip(area.x..) {
                        if is_inside(corners, x, y) {
                            *pixel = self.color;
                        }
                    }
                }
                Shape::Mask(mask) => {
                    let strengths = &mask.strengths[line * mask.width + skipped..];
                    for (pixel, &strength) in row.iter_mut().zip(strengths) {
                        *pixel = blend(*pixel, self.color, strength);
                    }
                }
                Shape::Mesh(_) => unreachable!("drawn above"),
            }
        }
    }
}

pub(super) fn hash(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Whether the center of a pixel is in the triangle.
fn is_inside(&[a, b, c]: &[Point; 3], x: i32, y: i32) -> bool {
    // Tells on which side of the line from p to q the center is; doubled to avoid halves.
    let side =
        |p: Point, q: Point| (q.x - p.x) * (2 * (y - p.y) + 1) - (q.y - p.y) * (2 * (x - p.x) + 1);
    let sides = [side(a, b), side(b, c), side(c, a)];
    sides.iter().all(|&s| s >= 0) || sides.iter().all(|&s| s <= 0)
}

/// Mix `new` into `old`; strength 0 is invisible, 255 is solid.
pub(super) fn blend(old: Color, new: Color, strength: u8) -> Color {
    let strength = u32::from(strength);
    [16, 8, 0].into_iter().fold(0, |mixed, shift| {
        let (new, old) = ((new >> shift) & 0xff, (old >> shift) & 0xff);
        mixed | (((new * strength + old * (255 - strength)) / 255) << shift)
    })
}
