# Technology

> The idea behind GuiOS, the rules it sets itself, and every library in use: what it does here, why
> this one, and where to read more.

```mermaid
flowchart TD
    apps["apps, windows"] --> egui
    egui -->|triangles| canvas["the canvas"]
    bars["bars, wheel, effects"] -->|shapes| canvas
    canvas --> wgpu --> mesa["Mesa"] --> linux[Linux]
    canvas -->|no driver| drm --> linux
    linux --> evdev -->|keys, mouse| apps
```

## The idea: a game, not a desktop

A game takes the whole machine. It reads the input, moves its world a little, draws everything
anew, and does that again 60 times a second. Nobody asks how a game has to look. GuiOS treats the
interface of a computer the same way:

- **One loop.** `src/gui/src/main.rs` handles what was pressed, draws a complete frame and shows it.
  Nothing sends messages to a window server, because there is none.
- **Free pixels.** Desktops have taught everybody panels, icons on a wallpaper and dialogs. Here these are
  one possibility. Anything may move, turn or react, anywhere on the screen.
- **Fun is a reason.** Something may exist because it is a joy to use. The log could have been a
  plain list; it is a drum that turns when something happens.
- **But never at the cost of being useful.** An effect tells something, and never makes anybody
  wait.

## The rules I set myself

Limits are part of the game. They make many usual answers impossible, which is the point.

1. **Linux, one program and the graphics driver.** No other process, no other shared library, no X,
   Wayland, systemd, udev or dbus. The web browser is the only exception, in an image of its own.
2. **The program is PID 1 and never exits.** If it did, the kernel would stop.
3. **Only `src/gui/src/platform/` knows Linux.** The rest is plain Rust that can be tested anywhere.
4. **60 frames per second in 4K.** What takes longer than a frame happens in the background.
5. **It works without a graphics card.** The CPU draws the same picture, only slower.
6. **From the bottom up.** Pixel, line, area, then windows and apps. A library has to save real
   work, and one in pure Rust is preferred.
7. **Small beats complete.** First the smallest version that works, then a look at it.
8. **The computer that builds it stays as it is.** No root, no installs, everything in one folder.
   Only the Rust compiler goes where `rustup` keeps it.
9. **Every version is exact**, so what works for one works for all. One command raises them together.

How this looks in detail is in [design.md](design.md).

## Why a library is hard to get in here

Most libraries for interfaces expect a desktop below them: a window from Wayland, fonts from
fontconfig, a clipboard from dbus. GuiOS has a block of pixels and a list of key presses. So the
question is never which library is the best one, but which one is content with that.

## The app

All in `src/gui/Cargo.toml`, with the features I do not need switched off.

| Library | What it does here | Why this one | Reading |
|---|---|---|---|
| egui | windows, menus, buttons, text fields | It describes the interface anew in each frame, like a game, and returns plain triangles. So it needs no desktop, and the canvas draws them | [docs](https://docs.rs/egui), [source](https://github.com/emilk/egui) |
| wgpu | draws with the graphics card, through Vulkan | Safe Rust instead of Vulkan by hand, and it can show pictures on a monitor without any window system | [site](https://wgpu.rs), [Learn Wgpu](https://sotrh.github.io/learn-wgpu/) |
| fontdue | turns letters into pixels, for the bars | Small, no C code, and takes a font from memory. It does not shape complex scripts, which ASCII does not need | [source](https://github.com/mooman219/fontdue) |
| drm | finds the monitor, and shows what the CPU has drawn | Thin and complete: the interface of the kernel with Rust types | [source](https://github.com/Smithay/drm-rs), [the kernel's side](https://docs.kernel.org/gpu/drm-kms.html) |
| evdev | reads mouse and keyboard | Pure Rust, where the usual libinput needs udev | [source](https://github.com/emberian/evdev), [event codes](https://docs.kernel.org/input/event-codes.html) |
| rustix | mounting, network, clock, power off | System calls with safe types, instead of `unsafe` calls of the C library | [source](https://github.com/bytecodealliance/rustix) |
| miniz_oxide | compresses screenshots | PNG is a few numbers around compressed pixels, so this small part is all I need of a PNG library | [source](https://github.com/Frommi/miniz_oxide), [PNG](https://www.w3.org/TR/png-3/) |
| bytemuck | hands numbers to the graphics card as bytes | Checks what would otherwise be `unsafe` | [docs](https://docs.rs/bytemuck) |
| pollster | waits for the graphics card at the start | wgpu is asynchronous there, and this is the smallest way to wait | [docs](https://docs.rs/pollster) |

Fonts are part of the program: [Noto Sans Mono](https://fonts.google.com/noto/specimen/Noto+Sans+Mono)
for text and [Lucide](https://lucide.dev) for icons, both reduced to what is in use.

## The web browser

A program of its own, because web pages need millions of lines and come from strangers;
[browser.md](browser.md) says how the two work together.

| Library | What it does here | Why this one | Reading |
|---|---|---|---|
| Servo | loads, runs and draws web pages | The only complete engine that is mostly Rust and made to be embedded | [site](https://servo.org), [book](https://book.servo.org) |
| surfman | the interface through which Servo asks for something to draw on | Servo demands it; I implement it for the textures of GuiOS | [source](https://github.com/servo/surfman) |
| gleam, glow | calls OpenGL | Different parts of Servo want different ones | [gleam](https://docs.rs/gleam), [glow](https://docs.rs/glow) |
| khronos-egl | starts OpenGL without a window | Loads the driver at runtime, like GuiOS does for Vulkan | [docs](https://docs.rs/khronos-egl) |
| rustls | encryption for HTTPS | Rust instead of OpenSSL; Servo uses it already | [source](https://github.com/rustls/rustls) |
| rustix | the socket to the app | The same as in the app | [source](https://github.com/bytecodealliance/rustix) |
| euclid, dpi, url | sizes and addresses | The types that Servo expects | [euclid](https://docs.rs/euclid), [url](https://docs.rs/url) |

## Below the app

| Part | What it does here | Why this one | Reading |
|---|---|---|---|
| Linux | drivers, memory, files, network | Runs on everything. I start with an empty configuration and switch on only what is missing | [starting from memory](https://docs.kernel.org/filesystems/ramfs-rootfs-initramfs.html) |
| Mesa Venus | the Vulkan driver | Passes Vulkan from the virtual machine on to the real graphics card | [Venus](https://docs.mesa3d.org/drivers/venus.html) |
| Mesa Zink | OpenGL for the browser | Translates it to Vulkan, so one driver is enough | [Zink](https://docs.mesa3d.org/drivers/zink.html) |
| musl | the C library | Small, and what the driver from Alpine was built with | [site](https://musl.libc.org) |
| Alpine Linux | ready-made driver files | Small packages for musl. Only files are taken, nothing of the system runs | [packages](https://pkgs.alpinelinux.org/packages) |
| dma-buf | gets the browser's pictures on the screen | Two programs share a picture in graphics memory without copying it | [kernel](https://docs.kernel.org/driver-api/dma-buf.html) |
| QEMU | the machine it runs on | Has a virtual graphics card with Vulkan | [virtio-gpu](https://www.qemu.org/docs/master/system/devices/virtio/virtio-gpu.html) |
| just | the commands to build and run | Recipes that can be read, without the traps of make | [manual](https://just.systems/man/en/) |

How they become an image is in [image.md](image.md).
