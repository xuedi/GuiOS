use super::{capture, painter::Painter};
use crate::activity::Topic;
use crate::apps::tests::world;
use crate::canvas::{Canvas, Command, Point, Shape};
use crate::icons;
use crate::shell::Shell;
use crate::{event::*, resources::*, settings::Settings, status::Status};
use std::time::{Duration, Instant};

const WIDTH: i32 = 1280;
const HEIGHT: i32 = 800;

/// The pixels the graphics card produces.
fn paint(painter: &mut Painter, commands: &[Command]) -> Vec<u32> {
    painter.prepare(commands);
    let format = wgpu::TextureFormat::Bgra8Unorm;
    capture::start(painter, (WIDTH as u32, HEIGHT as u32), format).unwrap().read().unwrap()
}

#[test]
fn looks_the_same_as_on_the_cpu() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        println!("skipped: this computer has no Vulkan driver");
        return;
    };
    let mut painter = Painter::new(&adapter, wgpu::TextureFormat::Bgra8Unorm).unwrap();

    let start = Instant::now();
    let world = world();
    for n in 0..5 {
        world.activities.add(Topic::System, icons::CLOCK, format!("Card number {n}"), "");
    }
    world.activities.add_problem(Topic::System, icons::PROBLEM, "A problem", "");
    let mut shell = Shell::new(WIDTH, HEIGHT, world);
    let mut resources = Resources::new(start);
    for n in 0..20 {
        let share = n as f32 / 20.0;
        let network = Some(Traffic { received: share * 1e6, sent: 0.0 });
        let memory = Memory { used: 1, total: 2 };
        resources.add(start, &Usage { cpu: share, gpu: Some(1.0 - share), memory, network });
    }
    for char in "help".chars() {
        shell.handle(Event::Key(Key::Char(char)));
    }
    shell.handle(Event::Key(Key::Enter));
    let status = Status { left: "left".into(), middle: "12:00:00".into(), right: "right".into() };

    // The very first frame has no windows yet.
    let mut first = Canvas::new(WIDTH, HEIGHT);
    first.clear(0x123456);
    assert!(paint(&mut painter, &first.take_commands()).iter().all(|&p| p == 0x123456));

    // Open the config window from the menu, then the files and the playground.
    let mut now = start;
    for y in [10, 48, 10, 76, 10, 162] {
        let at = Point { x: 30, y };
        for event in
            [PointerEvent::Moved(at), PointerEvent::Pressed(at), PointerEvent::Released(at)]
        {
            shell.handle(Event::Pointer(event));
            for _ in 0..20 {
                now += Duration::from_millis(20);
                shell.draw(&mut Canvas::new(WIDTH, HEIGHT), &status, &resources, now);
            }
        }
    }

    for (n, scale) in [1.0, 1.5, 1.67, 2.0, 1.0, 1.5].into_iter().enumerate() {
        if n == 4 {
            shell.handle(Event::Key(Key::Window(0)));
        }
        shell.set(&Settings { scale: Some(scale), ..Settings::default() });
        // Until the windows have faded in.
        for _ in 0..20 {
            now += Duration::from_millis(20);
            shell.draw(&mut Canvas::new(WIDTH, HEIGHT), &status, &resources, now);
        }
        let mut on_cpu = Canvas::new(WIDTH, HEIGHT);
        shell.draw(&mut on_cpu, &status, &resources, now);
        on_cpu.render();
        let mut on_gpu = Canvas::new(WIDTH, HEIGHT);
        shell.draw(&mut on_gpu, &status, &resources, now);
        let mut commands = on_gpu.take_commands();
        // The CPU does not draw the nebula, only a plain area.
        for command in &mut commands {
            if let Shape::Nebula(_) = command.shape {
                command.shape = Shape::Rectangle;
            }
        }
        let pixels = paint(&mut painter, &commands);
        for (y, row) in (0..).zip(pixels.as_chunks::<{ WIDTH as usize }>().0) {
            for ((x, gpu), cpu) in (0..).zip(row).zip(on_cpu.row(0, y, WIDTH)) {
                let close = gpu
                    .to_be_bytes()
                    .iter()
                    .zip(cpu.to_be_bytes())
                    .all(|(a, b)| a.abs_diff(b) <= 2);
                assert!(close, "scale {scale}, {x},{y}: {gpu:06x} instead of {cpu:06x}");
            }
        }
    }

    let usage = painter.timer.as_mut().map(|timer| timer.usage());
    assert!(usage.is_none_or(|usage| usage > 0.0), "{usage:?}");
}
