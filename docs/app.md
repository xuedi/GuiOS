# The app

> `src/gui/` is the one program that runs on GuiOS, as PID 1. It draws every pixel itself and handles
> every key. Only its folder `platform/` knows that there is a Linux below.

```mermaid
flowchart LR
    linux[Linux] -->|keys, mouse| platform
    platform -->|Event| shell["shell: bars, menu, sidebar"]
    shell --> windows --> apps
    apps -->|Action| windows
    apps --> ui["ui: egui"]
    ui -->|triangles| canvas
    shell -->|shapes| canvas
    canvas -->|changed tiles| platform
    platform -->|graphics card or CPU| screen[Screen]
```

## The seams

Keep these seams: interface code must not know about Linux, and only `platform` may use the hardware crates (`drm`, `evdev`, `rustix`, `wgpu`).

Only `platform/` does I/O; everything else is unit tested on the host.

## Adding something means these places

| New | File | List it in |
|---|---|---|
| app | `apps/` | `ALL` in `apps/mod.rs`, with a name and an icon |
| command | `commands/` | `ALL` in `commands/mod.rs`, with what it takes |
| task | `tasks/` | `ALL` in `tasks/mod.rs` |
| setting | `settings.rs` | `Shell::set`, `Shell::settings`, `apps/config.rs`, `commands/config.rs` |
| icon | `icons.rs` | then `just icons` |
| shape | `canvas/command.rs` | `painter.rs` and `painter.wgsl` in `platform/gpu/` |
| kernel message | `platform/known.rs` | with a real example in the test there |

## The modules

All paths are relative to `src/gui/src/`.

- `canvas/`: pixels and drawing primitives, depends on nothing. Everything uses interface pixels; only the canvas converts them to screen pixels, by rounding positions and never sizes. Drawing only records commands (`command.rs`); `render` compares them with the last frame per 64-pixel tile and redraws only changed tiles, so everybody just draws everything. Effects that are too slow for the CPU, such as `nebula`, are a plain area there
- `text.rs`: draws the text of the two bars with a font compiled into the binary (ASCII only, one size, rendered by `fontdue` for the current scale). The font is Noto Sans Mono under the Open Font License, reduced with `pyftsubset --unicodes=U+0020-007E`
- `icons.rs`: the list of all icons. They are letters of a second font, Lucide (ISC license), reduced to this list. `text::draw_icon` draws them in the bars; in windows they are just part of the text
- `ui/`: windows, menus and widgets, drawn by the library `egui`. `mod.rs` runs it, `input.rs` passes the events on, `widgets.rs` has what egui lacks. Runs it only after input or when it animates, and turns its triangles into a `Mesh` for the canvas, so the CPU can draw them too. Uses the font of GuiOS, not the ones of egui. `paper.rs` is the light look of the editor. `ui::window` keeps windows in place when the scale changes, and `title_buttons` adds the buttons that egui lacks
- `event.rs`: input events, independent of the device
- `apps/`: everything that has a window, one file per app, behind the trait `App`: mostly `show` for the content and `key` for keys that are not meant for a text field. Both may return an `Action`, which `windows/` carries out, or `main.rs` if it is about the whole machine. New apps are listed in `ALL`, with a name and an icon
  - `terminal.rs` runs the commands. GuiOS starts with one
  - `editor/` changes a text file; `bars.rs` there has everything around the text, such as the menus. `browser.rs` lists files, both as the app "Files" and inside the editor to open one; it only looks and never changes anything
  - `web/` is the web browser: buttons, address field, and the mouse and keys for the page. Do not confuse it with `browser.rs`, the list of files
  - `logs.rs` shows all activities with their long texts and a filter
  - `config.rs` has all settings. A new one belongs there, in `settings.rs` (`Settings` and `Change`), in `Shell::set` and `Shell::settings`, and in `commands/config.rs`
- `commands/`: the commands of the terminal, one file each with a `COMMAND`. New ones are listed in `ALL`, which `help` prints and the Tab key completes, together with what the command `takes` (`complete.rs`). They get a `Session` with the current folder and access to files and the machine. A command that has to wait, such as `ping`, works in the background and sends its lines to `Session::running`; the terminal prints them when they come
- `web/`: the traits `Web` and `Page` for web pages, which `platform/web/` implements, and `protocol.rs`, the messages to and from the browser program
- `windows/`: the open windows. The active one, which gets the keys, is the last one used that is not minimized. A file is only open once, and GuiOS is not turned off while something is not saved
- `files.rs` and `machine.rs`: the traits `Files` and `Machine`, which the files of the same name in `platform/` implement; tests use `Example`. Only files in `/data` can be changed, which `platform/files.rs` enforces, and `mv` and `cp` never replace anything, because there is no undo. Tests on the host must never try to change anything outside of their own new folder. Reading must never wait, since that would stop the whole interface. `listing.rs`: the output of `ll`, which imitates `eza -bl --no-user --time-style=long-iso` (there are no users, everything is root). Times are in UTC
- `shell/`: both bars, the menu, the numbered entry of each window (a click goes to it; if it is already active, a maximized one becomes normal and a normal one minimized; Alt or Super with a number or the left and right arrow keys also switch, like in i3), the arrow at the right end of the top bar that shows or hides the sidebar, which has the full height of the screen, and the mouse cursor. `sidebar.rs` draws the resources: a label, the value and a graph for each. `wheel.rs` below it shows the activities on a turning drum (`canvas/drum.rs`; the mouse wheel turns it back), if there is enough room. Picks the initial scale (1.5 on 4K)
- `activity.rs`: the list of what happens in GuiOS, only in memory. Each activity has a topic, a short and a long text. `add_visible` is for what the user did or sees anyway, `add` and `add_problem` for the rest, and only those appear on the wheel. `Watched` notes every change of a file, `windows/` what is done with windows
- `tasks/`: the scheduler and what GuiOS does regularly, one file per task with a `TASK`, listed in `ALL`: set the clock with NTP (each hour), look at the disk (every 30 minutes). After a problem it tries again within 10 minutes. A task must not wait; `platform` does slow things in the background
- `recent.rs`: the files that were opened last, for the menu "Open" of the editor. `main.rs` saves them in `/data/recent`
- `settings.rs`: what is remembered, as a text with one setting per line; `main.rs` loads it at the start and saves it on every change
- `frame_stats.rs`: FPS and slowest frame; `status.rs`: the text of the bottom bar (FPS, time of the slowest frame, memory in use, the clock in UTC)
- `resources.rs`: what the sidebar shows (CPU, GPU, memory, network in and out), `graph.rs`: the moving bars. The GPU load is only what the frames of GuiOS take (`platform/gpu/timer.rs`). Without a graphics or network card it shows "none"
- `platform/`: the only part that talks to Linux; the rest sees just `Platform` (`size`, `show`, `events`, `load`, `save`, `power_off` and a few system facts)
  - `card.rs` finds the graphics card and monitor. `screen.rs` picks `gpu_screen.rs`, or `cpu_screen.rs` if that fails
  - `gpu/` runs the canvas commands on the graphics card with `wgpu`. `canvas/drum.rs` and `painter.wgsl` do the same calculation, so change both. A new `Shape` needs an implementation in `painter.rs` and `painter.wgsl`, and in `canvas/command.rs`
  - `screenshot.rs` saves the screen as a PNG when Print was pressed. `gpu/capture.rs` paints the last frame once more where it can be read, so web pages are on it, too; reading, compressing and saving happen in the background
  - `web/` starts the browser program, one per window, as user 1000, and talks to it through a socket. `pipe.rs` there and `web/protocol.rs` are also compiled into `src/browser/`, so changing them means `just browser`
  - `watcher.rs` turns what Linux does by itself into activities: a lost network connection, and the kernel messages on the list in `known.rs`, which are patterns with texts of their own. A new one needs a real example in the test there
  - `disk.rs` mounts the ext4 filesystem on `/dev/vda` at `/data` and replaces files as a whole, so a crash never leaves half a file. Without a usable disk everything works but is not remembered; the app never formats one
- `main.rs`: the loop: 60 times a second, handle all waiting events, draw everything and show what changed

## Traps

- When the CPU draws and a QEMU window is open, writing video memory is expensive (the whole 4K screen at once does not reach 60 fps), so only changed areas may be copied. `cpu_screen.rs` passes them to the kernel as `FB_DAMAGE_CLIPS`; without that the kernel copies the whole screen.
- Dropping `Screen` closes the graphics card and blanks the display, so it has to live as long as the app.
