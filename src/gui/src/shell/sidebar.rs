//! The resources on the right: for each a label, its current value and a graph.

use std::time::Instant;

use super::{BAR, ICON_GAP, PADDING, TEXT, TEXT_ACTIVE};
use crate::canvas::{Area, Canvas, Color, Point};
use crate::resources::Resources;
use crate::text::{self, CHAR_HEIGHT, CHAR_WIDTH, ICON_SIZE};

/// Enough for an icon and the longest label with the longest value: "Network out 1023KiB/s".
pub const WIDTH: i32 = ICON_SIZE + ICON_GAP + 21 * CHAR_WIDTH + 2 * PADDING;
const BORDER: Color = 0x3a4358;
const GRAPH_HEIGHT: i32 = 60;
/// Between a label and its graph.
const GAP: i32 = 4;

/// Returns the area below, which is still empty.
pub fn draw(canvas: &mut Canvas, area: Area, resources: &Resources, now: Instant) -> Area {
    canvas.fill(area, BAR);
    canvas.fill(Area { width: 1, ..area }, BORDER);
    let (x, width) = (area.x + PADDING, area.width - 2 * PADDING);
    let mut y = area.y + PADDING;
    for section in resources.sections() {
        let middle = y + (CHAR_HEIGHT - ICON_SIZE) / 2;
        text::draw_icon(canvas, Point { x, y: middle }, section.icon, TEXT);
        text::draw(canvas, Point { x: x + ICON_SIZE + ICON_GAP, y }, section.label, TEXT);
        let right = x + width - section.value.chars().count() as i32 * CHAR_WIDTH;
        text::draw(canvas, Point { x: right, y }, &section.value, TEXT_ACTIVE);
        y += CHAR_HEIGHT + GAP;
        section.graph.draw(canvas, Area { x, y, width, height: GRAPH_HEIGHT }, section.full, now);
        y += GRAPH_HEIGHT + PADDING;
    }
    Area { x, y, width, height: area.y + area.height - PADDING - y }
}
