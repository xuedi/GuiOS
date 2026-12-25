use super::*;

fn count(canvas: &mut Canvas, color: Color) -> usize {
    canvas.render();
    canvas.pixels.iter().filter(|&&c| c == color).count()
}

fn canvas(width: i32, height: i32, draw: impl Fn(&mut Canvas)) -> Canvas {
    let mut canvas = Canvas::new(width, height);
    draw(&mut canvas);
    canvas
}

#[test]
fn fill_is_clipped_at_every_edge() {
    let filled = |x, y, width, height| {
        count(&mut canvas(10, 10, |c| c.fill(Area { x, y, width, height }, 1)), 1)
    };
    assert_eq!(filled(-2, -2, 5, 5), 9);
    assert_eq!(filled(8, 7, 50, 50), 6);
    assert_eq!(filled(20, 20, 5, 5), 0);
    assert_eq!(filled(-20, 0, 5, 5), 0);
}

#[test]
fn neighbours_touch_without_overlap_at_any_scale() {
    for scale in [1.0, 1.1, 1.25, 1.5, 1.67, 2.0, 3.3, 4.0] {
        for n in 1..100 {
            let mut canvas = canvas(100, 1, |canvas| {
                canvas.set_scale(scale);
                for x in 0..n {
                    canvas.fill(Area { x, y: 0, width: 1, height: 1 }, 1);
                }
            });
            let end = canvas.to_screen(n).min(100);
            assert_eq!(count(&mut canvas, 1), end as usize);
        }
    }
}

#[test]
fn triangle_fills_half_of_its_square_in_any_corner_order() {
    let [a, b, c] = [(0, 0), (0, 5), (5, 5)].map(|(x, y)| Point { x, y });
    for corners in [[a, b, c], [c, b, a]] {
        let mut canvas = canvas(20, 20, |canvas| {
            canvas.set_scale(2.0);
            canvas.triangle(corners, 1);
        });
        assert_eq!(count(&mut canvas, 1), 55); // 1 + 2 + ... + 10
    }
}

#[test]
fn stamp_mixes_each_color_channel_and_is_clipped() {
    let mask = Rc::new(Mask::new(4, vec![255, 0, 51, 255]));
    let mut canvas = canvas(3, 1, |canvas| {
        canvas.clear(0x0000ff);
        canvas.stamp(Point { x: -1, y: 0 }, &mask, 0xff0000);
    });
    canvas.render();
    assert_eq!(canvas.pixels, [0x0000ff, 0x3300cc, 0xff0000]);
}

#[test]
fn outline_stays_inside_its_area() {
    let area = Area { x: 2, y: 2, width: 4, height: 3 };
    assert_eq!(count(&mut canvas(10, 10, |c| c.outline(area, 1)), 1), 10);
}

/// Two triangles that form a rectangle.
fn mesh([x, y, right, bottom]: [f32; 4], color: [u8; 4]) -> Rc<Mesh> {
    let mut texture = Texture::default();
    texture.replace(1, vec![[255; 4]]);
    let corner = |x, y| Vertex { at: [x, y], from: [0.0; 2], color };
    let [a, b, c, d] = [corner(x, y), corner(right, y), corner(x, bottom), corner(right, bottom)];
    Rc::new(Mesh::new(vec![a, b, c, c, b, d], Rc::new(texture)))
}

#[test]
fn triangles_of_a_mesh_share_no_pixel_and_leave_no_gap() {
    let everything = Area { x: 0, y: 0, width: 20, height: 20 };
    for (right, columns) in [(10.0, 8), (10.3, 8), (12.5, 10), (12.6, 11), (17.9, 16)] {
        // Half transparent, so a pixel drawn twice would have another color.
        let mesh = mesh([2.0, 3.0, right, 13.0], [64, 0, 0, 128]);
        let mut canvas = canvas(20, 20, |canvas| canvas.mesh(everything, &mesh));
        assert_eq!(count(&mut canvas, 0x400000), columns * 10, "{right}");
        assert_eq!(count(&mut canvas, 0), 400 - columns * 10);
    }
}

#[test]
fn a_mesh_is_clipped_and_mixed_with_what_is_below() {
    let mesh = mesh([-5.0, 0.0, 50.0, 1.0], [100, 0, 0, 128]);
    let mut canvas = canvas(4, 1, |canvas| {
        canvas.clear(0x0000ff);
        canvas.mesh(Area { x: 1, y: 0, width: 2, height: 1 }, &mesh);
    });
    canvas.render();
    assert_eq!(canvas.pixels, [0x0000ff, 0x64007f, 0x64007f, 0x0000ff]);
}

#[test]
fn only_changed_tiles_are_reported() {
    let mut canvas = Canvas::new(200, 100);
    let mut frame = |x| {
        canvas.clear(1);
        canvas.fill(Area { x, y: 70, width: 10, height: 10 }, 2);
        canvas.render()
    };
    // The first frame is all new: two rows of tiles, cut off at the edges.
    assert_eq!(
        frame(0),
        [Area { x: 0, y: 0, width: 200, height: 64 }, Area { x: 0, y: 64, width: 200, height: 36 }]
    );
    assert_eq!(frame(0), []);
    // Both the old and the new place.
    let tile = |x, width| Area { x, y: 64, width, height: 36 };
    assert_eq!(frame(190), [tile(0, 64), tile(192 - 64, 72)]);
}

#[test]
fn joined_areas_do_not_overlap() {
    let tile = |x, y, width| Area { x, y, width, height: 64 };
    let joined = join(&[tile(0, 0, 128), tile(0, 64, 64)], &[tile(64, 0, 128), tile(128, 64, 64)]);
    assert_eq!(joined, [tile(0, 0, 192), tile(0, 64, 64), tile(128, 64, 64)]);
}

/// The point of it all: skipping tiles must never be visible.
#[test]
fn partial_updates_look_the_same_as_drawing_everything() {
    let mask = Rc::new(Mask::new(30, (0..900).map(|n| (n % 256) as u8).collect()));
    let draw = |canvas: &mut Canvas, n: i32| {
        canvas.set_scale(if n < 20 { 1.0 } else { 1.5 });
        canvas.clear(0x101010);
        canvas.fill(Area { x: n * 7, y: 30, width: 50, height: 50 }, 0x3366cc);
        canvas.stamp(Point { x: 200 - n * 9, y: 50 }, &mask, 0xffffff);
        let tip = Point { x: 100, y: n * 5 };
        let corners = [tip, Point { y: tip.y + 18, ..tip }, Point { x: 112, y: tip.y + 18 }];
        canvas.triangle(corners, 0xff0000);
        let left = n as f32 * 4.3;
        let clip = Area { x: 20, y: 0, width: 120, height: 150 };
        canvas.mesh(clip, &mesh([left, 100.0, left + 60.5, 180.0], [90, 90, 0, 200]));
    };
    let mut partial = Canvas::new(300, 200);
    for n in 0..40 {
        let mut full = Canvas::new(300, 200);
        draw(&mut full, n);
        draw(&mut partial, n);
        full.render();
        partial.render();
        assert!(partial.pixels == full.pixels, "frame {n} differs");
    }
}
