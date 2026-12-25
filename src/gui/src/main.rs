//! The only userspace program in GuiOS. Linux starts it as PID 1.

mod activity;
mod apps;
mod canvas;
mod commands;
mod event;
mod files;
mod frame_stats;
mod graph;
mod icons;
mod listing;
mod machine;
mod platform;
mod recent;
mod resources;
mod settings;
mod shell;
mod status;
mod tasks;
mod text;
mod ui;
mod web;
mod windows;

use std::{
    io,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use activity::{Activities, Topic, Watched};
use apps::{Action, World};
use canvas::Canvas;
use frame_stats::FrameStats;
use platform::Platform;
use recent::Recent;
use resources::Resources;
use settings::Settings;
use shell::Shell;
use status::Status;
use tasks::Scheduler;

/// At most 60 frames per second.
const FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// The file with the settings.
const SETTINGS: &str = "settings";
/// And this one the files that were opened last.
const RECENT: &str = "recent";

fn main() {
    if let Err(error) = run() {
        println!("gui: {error}");
    }

    // PID 1 must never exit, otherwise the kernel panics.
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}

/// Without usable settings, start with the defaults.
fn load_settings(platform: &Platform) -> Settings {
    match platform.load(SETTINGS) {
        Ok(data) => Settings::parse(&String::from_utf8_lossy(&data.unwrap_or_default())),
        Err(error) => {
            println!("gui: cannot read the settings: {error}");
            Settings::default()
        }
    }
}

/// Only returns if something fails.
fn run() -> io::Result<()> {
    let mut platform = Platform::open()?;
    let (width, height) = platform.size();
    println!("gui: screen is {width}x{height}");

    let mut canvas = Canvas::new(width, height);
    let activities = Activities::default();
    let long = format!("GuiOS: started with Linux {}", platform.linux_version());
    activities.add(Topic::System, icons::EXIT, "GuiOS started", long);
    let machine = platform.machine();
    match machine.network() {
        Ok(Some(network)) => {
            let long = format!(
                "Network: {} got the address {}, everything goes through {}",
                network.card, network.address, network.gateway
            );
            activities.add(Topic::Network, icons::NETWORK, "Network connected", long);
        }
        Ok(None) => {
            let long = "Network: no card, or nobody gave it an address";
            activities.add_problem(Topic::Network, icons::NETWORK, "No network", long);
        }
        Err(error) => {
            let long = format!("Network: {error}");
            activities.add_problem(Topic::Network, icons::NETWORK, "No network", long);
        }
    }
    let files = Rc::new(Watched { files: platform.files(), activities: activities.clone() });
    let recent = platform.load(RECENT).ok().flatten().unwrap_or_default();
    let recent = Recent::parse(&String::from_utf8_lossy(&recent));
    let world = World {
        recent: recent.clone(),
        files,
        machine: machine.clone(),
        web: platform.web(),
        activities: activities.clone(),
    };
    let mut shell = Shell::new(width, height, world);
    let mut settings = load_settings(&platform);
    shell.set(&settings);
    let mut next_frame = Instant::now();
    let mut stats = FrameStats::new(next_frame);
    let mut resources = Resources::new(next_frame);
    let mut scheduler = Scheduler::new(tasks::ALL, machine, activities.clone(), next_frame);
    let mut ready = false;
    // Changed in the config window during the last frame.
    let mut changed = None;

    loop {
        thread::sleep(next_frame.saturating_duration_since(Instant::now()));
        let start = Instant::now();
        // After a slow frame carry on from now, instead of rushing to catch up.
        next_frame = (next_frame + FRAME).max(start);

        let mut actions = Vec::from_iter(changed.take());
        for event in platform.events()? {
            actions.extend(shell.handle(event));
        }
        let mut screenshot = false;
        for action in actions {
            match action {
                Action::Screenshot => screenshot = true,
                Action::PowerOff => {
                    println!("gui: powering off");
                    platform.power_off()?;
                }
                // Already done by the shell.
                Action::OpenConfig | Action::NewFile | Action::Edit(..) | Action::Close => {}
                Action::Set(change) => {
                    settings.apply(change);
                    shell.set(&settings);
                    match platform.save(SETTINGS, settings.to_text().as_bytes()) {
                        Ok(()) => {
                            let long = format!("Settings: saved in {SETTINGS}");
                            activities.add(Topic::System, icons::SAVE, "Settings saved", long);
                        }
                        Err(error) => {
                            println!("gui: cannot save the settings: {error}");
                            let long = format!("Settings: not saved, {error}");
                            activities.add_problem(
                                Topic::System,
                                icons::CONFIG,
                                "Settings not saved",
                                long,
                            );
                        }
                    }
                }
            }
        }
        if let Some(paths) = recent.take_change()
            && let Err(error) = platform.save(RECENT, paths.as_bytes())
        {
            println!("gui: cannot save the list of the last files: {error}");
        }
        platform.watch(&activities)?;
        scheduler.update(start);
        if resources.is_due(start) {
            resources.add(start, &platform.usage()?);
        }
        changed = shell.draw(&mut canvas, &Status::new(&platform, &stats), &resources, start);
        platform.show(&mut canvas)?;
        if screenshot {
            platform.take_screenshot(&canvas);
        }
        stats.frame_drawn(Instant::now(), start.elapsed());

        if !ready {
            println!("gui: ready");
            ready = true;
        }
    }
}
