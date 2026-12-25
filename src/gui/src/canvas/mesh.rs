//! Triangles in many colors, as a graphics card draws them, but with the CPU.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::command::hash;
use super::{Area, Color};

/// Colors to put on triangles, with premultiplied alpha: red, green, blue, alpha.
#[derive(Clone, Default)]
pub struct Texture {
    pub width: usize,
    pub pixels: Vec<[u8; 4]>,
    /// Changes with every pixel.
    pub version: u64,
    /// Changes only when what was there before is gone.
    pub(super) generation: u64,
}

impl Texture {
    pub fn replace(&mut self, width: usize, pixels: Vec<[u8; 4]>) {
        (self.width, self.pixels) = (width, pixels);
        self.version += 1;
        self.generation += 1;
    }

    /// Fill in a part that was not used before, row by row.
    pub fn update(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        pixels: impl Iterator<Item = [u8; 4]>,
    ) {
        for (n, pixel) in pixels.enumerate() {
            self.pixels[(y + n / width) * self.width + x + n % width] = pixel;
        }
        self.version += 1;
    }

    pub fn height(&self) -> usize {
        self.pixels.len() / self.width.max(1)
    }

    /// The pixel at a position from 0 to 1 in each direction.
    fn get(&self, [x, y]: [f32; 2]) -> [u8; 4] {
        let pixel = |position: f32, size: usize| ((position * size as f32) as usize).min(size - 1);
        self.pixels[pixel(y, self.height()) * self.width + pixel(x, self.width)]
    }
}

/// The corner of a triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Vertex {
    /// In screen pixels.
    pub at: [f32; 2],
    /// Position in the texture, from 0 to 1.
    pub from: [f32; 2],
    /// Multiplied with the texture; premultiplied alpha, like there.
    pub color: [u8; 4],
}

impl Hash for Vertex {
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        let [x, y] = self.at.map(f32::to_bits);
        let [u, v] = self.from.map(f32::to_bits);
        (x, y, u, v, self.color).hash(hasher);
    }
}

/// Triangles whose colors change smoothly from corner to corner. Drawn in this order.
pub struct Mesh {
    /// Three for each triangle.
    pub vertices: Vec<Vertex>,
    /// All meshes of a frame have to use the same one.
    pub texture: Rc<Texture>,
    /// The smallest area with all triangles.
    pub(super) bounds: Area,
    /// Stands for the content, as in `Mask`.
    pub hash: u64,
}

impl Mesh {
    pub fn new(vertices: Vec<Vertex>, texture: Rc<Texture>) -> Self {
        let bounds = bounds(&vertices);
        let hash = hash(&(&vertices, texture.generation));
        Self { vertices, texture, bounds, hash }
    }

    pub(super) fn triangles(&self) -> impl Iterator<Item = &[Vertex; 3]> {
        self.vertices.as_chunks().0.iter()
    }
}

/// The smallest area with all vertices.
pub(super) fn bounds(vertices: &[Vertex]) -> Area {
    let mut from = [f32::INFINITY; 2];
    let mut to = [f32::NEG_INFINITY; 2];
    for vertex in vertices {
        for n in 0..2 {
            from[n] = from[n].min(vertex.at[n]);
            to[n] = to[n].max(vertex.at[n]);
        }
    }
    if from[0] > to[0] {
        return Area { x: 0, y: 0, width: 0, height: 0 };
    }
    let (x, y) = (from[0].floor() as i32, from[1].floor() as i32);
    Area { x, y, width: to[0].ceil() as i32 - x, height: to[1].ceil() as i32 - y }
}

/// Draw the part of a triangle that is inside `clip`. Follows the same rules as graphics
/// cards: positions are rounded to 1/256 pixel, and a pixel whose center is exactly on the
/// border between two triangles belongs to only one of them.
pub(super) fn draw_triangle(
    triangle: &[Vertex; 3],
    texture: &Texture,
    pixels: &mut [Color],
    width: usize,
    clip: Area,
) {
    let area = bounds(triangle).overlap(clip);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let point = |v: Vertex| v.at.map(|position| (position * 256.0).round() as i64);
    let side = |p: [i64; 2], q: [i64; 2], at: [i64; 2]| {
        (q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0])
    };
    let [a, mut b, mut c] = *triangle;
    let mut size = side(point(a), point(b), point(c));
    if size < 0 {
        std::mem::swap(&mut b, &mut c);
        size = -size;
    }
    if size == 0 {
        return;
    }
    // For each side: how far away the pixel is, and how that changes with x.
    let start = [i64::from(area.x) * 256 + 128, i64::from(area.y) * 256 + 128];
    let sides = [(b, c), (c, a), (a, b)].map(|(p, q)| {
        let (p, q) = (point(p), point(q));
        let owns_border = q[1] < p[1] || (q[1] == p[1] && q[0] > p[0]);
        (side(p, q, start), (p[1] - q[1]) * 256, (q[0] - p[0]) * 256, i64::from(!owns_border))
    });

    let color = |shares: [f32; 3]| {
        let mix = |get: &dyn Fn(&Vertex) -> f32| {
            get(&a) * shares[0] + get(&b) * shares[1] + get(&c) * shares[2]
        };
        let texel = texture.get([mix(&|v| v.from[0]), mix(&|v| v.from[1])]);
        let channel = |n: usize| mix(&|v| f32::from(v.color[n])) * f32::from(texel[n]) / 255.0;
        [channel(0), channel(1), channel(2), channel(3)]
    };
    // Most triangles have a single color.
    let plain = [b, c].iter().all(|v| (v.color, v.from) == (a.color, a.from));
    let plain = plain.then(|| color([1.0, 0.0, 0.0]));

    for row in 0..area.height {
        let first = (area.y + row) as usize * width + area.x as usize;
        let mut distances = sides.map(|(start, _, down, _)| start + down * i64::from(row));
        for pixel in &mut pixels[first..first + area.width as usize] {
            if distances.iter().zip(&sides).all(|(distance, side)| *distance >= side.3) {
                let new = plain.unwrap_or_else(|| color(distances.map(|d| d as f32 / size as f32)));
                *pixel = cover(*pixel, new);
            }
            for (distance, side) in distances.iter_mut().zip(&sides) {
                *distance += side.1;
            }
        }
    }
}

/// Put a color with premultiplied alpha, each part from 0 to 255, over `old`.
fn cover(old: Color, [red, green, blue, alpha]: [f32; 4]) -> Color {
    let rest = 1.0 - alpha / 255.0;
    [(red, 16), (green, 8), (blue, 0)].into_iter().fold(0, |mixed, (new, shift)| {
        let old = ((old >> shift) & 0xff) as f32;
        mixed | (((new + old * rest).round().min(255.0) as u32) << shift)
    })
}
