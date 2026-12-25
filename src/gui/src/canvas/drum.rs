//! A drum that turns around a horizontal axis, seen from the front, and cards that are
//! glued on it. Each row of pixels sees another part of the surface, so everything only
//! has to be worked out once per row. The graphics card does the same in `painter.wgsl`.

use std::rc::Rc;

use super::{Area, Color, Mask, blend};

/// From the front of the drum to the eye, in multiples of its radius.
const DISTANCE: f32 = 3.0;
/// The part of the radius that is visible above and below the axis from there.
const VISIBLE: f32 = 0.774_596_7;
/// The largest angle that is visible, where the surface disappears behind the edge.
pub const HORIZON: f32 = 1.318;
/// The light comes from here. Negative angles are above the axis.
const LIGHT: f32 = -0.5;
const GLOSS: f32 = 22.0;

/// In screen pixels. The drum is as wide as the area at the front and gets narrower
/// towards the top and the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drum {
    pub area: Area,
}

/// What a row of pixels shows of the surface.
struct Line {
    angle: f32,
    /// How much smaller things look than at the front.
    distance: f32,
}

/// Something flat and glued on the drum. The mask covers its whole width.
#[derive(Clone)]
pub struct Card {
    pub drum: Drum,
    pub mask: Rc<Mask>,
    /// Of its middle, in millionths, as the graphics card gets it.
    pub angle: i32,
}

impl Drum {
    pub fn radius(self) -> f32 {
        self.area.height as f32 / 2.0 / VISIBLE
    }

    /// The row where this angle is.
    fn row(self, angle: f32) -> f32 {
        let (sin, cos) = angle.clamp(-HORIZON, HORIZON).sin_cos();
        let y = sin * DISTANCE / (DISTANCE + 1.0 - cos);
        self.area.y as f32 + self.area.height as f32 / 2.0 + y * self.radius()
    }

    fn line(self, row: f32) -> Option<Line> {
        let y = (row - self.area.y as f32 - self.area.height as f32 / 2.0) / self.radius();
        // Where the line of sight meets a circle with the radius 1.
        let a = y * y + DISTANCE * DISTANCE;
        let b = DISTANCE * (DISTANCE + 1.0);
        let root = b * b - a * (DISTANCE * (DISTANCE + 2.0));
        if root < 0.0 {
            return None;
        }
        let distance = (b - root.sqrt()) / a;
        let angle = (distance * y).atan2(DISTANCE + 1.0 - DISTANCE * distance);
        Some(Line { angle, distance })
    }

    /// Distance from the middle of the drum on its surface, in pixels.
    fn across(self, x: i32, line: &Line) -> f32 {
        (x as f32 + 0.5 - self.area.x as f32 - self.area.width as f32 / 2.0) * line.distance
    }

    /// The part of a row of pixels, which begins at `left`. There is a groove at every
    /// `step` from `turn`, both in millionths.
    pub(super) fn draw(
        self,
        row: &mut [Color],
        (left, y): (i32, i32),
        color: Color,
        grooves: [i32; 2],
    ) {
        let Some(line) = self.line(y as f32 + 0.5) else { return };
        let [turn, step] = grooves.map(|angle| angle as f32 / 1e6);
        let place = (line.angle - turn) / step;
        let groove = (place - place.round()).abs() * step * self.radius();
        let light = light(line.angle);
        let gloss = 0.1 * light.powf(GLOSS);
        let half = self.area.width as f32 / 2.0;
        for (pixel, x) in row.iter_mut().zip(left..) {
            let edge = half - self.across(x, &line).abs();
            let mut bright = 0.25 + 0.75 * light - 0.35 * (1.5 - groove).clamp(0.0, 1.0);
            bright += 0.5 * light * (2.5 - edge).clamp(0.0, 1.0);
            let strength = (edge + 0.5).clamp(0.0, 1.0) * 255.0;
            *pixel = blend(*pixel, shade(color, bright.max(0.0), gloss), strength.round() as u8);
        }
    }
}

impl Card {
    /// Of the height of the mask on the surface.
    fn half(&self) -> f32 {
        let height = (self.mask.strengths.len() / self.mask.width) as f32;
        height * self.drum.area.width as f32 / self.mask.width as f32 / self.drum.radius() / 2.0
    }

    /// Nothing if it is on the back of the drum.
    pub(super) fn bounds(&self) -> Option<Area> {
        let (angle, half) = (self.angle as f32 / 1e6, self.half());
        if angle + half <= -HORIZON || angle - half >= HORIZON {
            return None;
        }
        let top = self.drum.row(angle - half).floor() as i32;
        let bottom = self.drum.row(angle + half).ceil() as i32;
        Some(Area { y: top, height: bottom - top, ..self.drum.area })
    }

    pub(super) fn draw(&self, row: &mut [Color], (left, y): (i32, i32), color: Color) {
        let height = self.mask.strengths.len() / self.mask.width;
        let scale = self.mask.width as f32 / self.drum.area.width as f32;
        // The mask is finer than the screen, so look at four places for each pixel.
        let lines = [0.25, 0.75].map(|part| self.drum.line(y as f32 + part));
        let [Some(upper), Some(lower)] = lines else { return };
        let color = shade(color, 0.25 + 0.8 * light((upper.angle + lower.angle) / 2.0), 0.0);
        for (pixel, x) in row.iter_mut().zip(left..) {
            let mut sum = 0.0;
            for line in [&upper, &lower] {
                let v = (line.angle - self.angle as f32 / 1e6) * self.drum.radius() * scale;
                for part in [-0.25, 0.25] {
                    let u = (self.drum.across(x, line) + part * line.distance) * scale;
                    let at = (u + self.mask.width as f32 / 2.0, v + height as f32 / 2.0);
                    sum += self.strength(at, height);
                }
            }
            *pixel = blend(*pixel, color, (sum / 4.0).round() as u8);
        }
    }

    /// Between the four nearest pixels of the mask.
    fn strength(&self, (u, v): (f32, f32), height: usize) -> f32 {
        let (u, v) = (u - 0.5, v - 0.5);
        let get = |x: f32, y: f32| {
            let inside = x >= 0.0 && y >= 0.0 && x < self.mask.width as f32 && y < height as f32;
            if !inside {
                return 0.0;
            }
            f32::from(self.mask.strengths[y as usize * self.mask.width + x as usize])
        };
        let (x, y) = (u.floor(), v.floor());
        let mix = |a: f32, b: f32, part: f32| a + (b - a) * part;
        let top = mix(get(x, y), get(x + 1.0, y), u - x);
        let bottom = mix(get(x, y + 1.0), get(x + 1.0, y + 1.0), u - x);
        mix(top, bottom, v - y)
    }
}

fn light(angle: f32) -> f32 {
    (angle - LIGHT).cos().max(0.0)
}

fn shade(color: Color, bright: f32, gloss: f32) -> Color {
    [16, 8, 0].into_iter().fold(0, |shaded, shift| {
        let part = ((color >> shift) & 0xff) as f32 * bright + gloss * 255.0;
        shaded | ((part.clamp(0.0, 255.0).round() as u32) << shift)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRUM: Drum = Drum { area: Area { x: 10, y: 20, width: 100, height: 300 } };

    #[test]
    fn rows_and_angles_belong_together() {
        for angle in [-1.2, -0.6, 0.0, 0.3, 1.0] {
            let line = DRUM.line(DRUM.row(angle)).unwrap();
            assert!((line.angle - angle).abs() < 1e-3, "{} instead of {angle}", line.angle);
        }
        let front = DRUM.line(170.0).unwrap();
        assert!((front.distance - 1.0).abs() < 1e-5);
        assert!((DRUM.row(-HORIZON) - 20.0).abs() < 0.1 && (DRUM.row(HORIZON) - 320.0).abs() < 0.1);
        assert!(DRUM.line(19.0).is_none() && DRUM.line(321.0).is_none());
    }

    #[test]
    fn cards_get_flatter_until_they_disappear_behind_the_edge() {
        let mask = Rc::new(Mask::new(200, vec![255; 200 * 80]));
        let height = |angle: f32| {
            let card = Card { drum: DRUM, mask: mask.clone(), angle: (angle * 1e6) as i32 };
            card.bounds().map_or(0, |bounds| bounds.height)
        };
        // The mask has twice the resolution of the screen.
        assert!((40..=43).contains(&height(0.0)), "{}", height(0.0));
        assert!(height(-0.9) < 30 && height(-0.9) > 5);
        assert_eq!((height(-1.5), height(1.5)), (0, 0));
    }
}
