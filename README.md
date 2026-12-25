<p align="center">
  <img src="assets/guios.svg" width="160" alt="GuiOS, a screen with one window and nothing around it">
</p>

<h1 align="center">GuiOS</h1>

<p align="center">
  <a href="https://github.com/xuedi/GuiOS/actions/workflows/ci.yml"><img src="https://github.com/xuedi/GuiOS/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-EUPL_v1.2-3d8bfd.svg" alt="License"></a>
  <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/Rust-1.95+-3d8bfd.svg" alt="Rust"></a>
  <img src="https://img.shields.io/badge/Linux-6.18-232936.svg" alt="Linux 6.18">
</p>

<p align="center"><b>Linux, one Rust program and the graphics driver. Nothing else.</b><br>
A playful anti desktop environment: the program is PID 1, owns the screen, the mouse<br>
and the keyboard, and draws every pixel itself, 60 times a second in 4K.</p>

---

A Linux desktop is a tower of processes: an init system, a display server, a compositor, a panel,
a bus for all of them to talk. GuiOS asks what is left without the tower. The kernel starts one
program, like a console starts a game, and that program is the terminal, the editor, the file list
and the bars around them. Free pixel anarchy :-)

<p align="center"><a href="https://raw.githubusercontent.com/xuedi/GuiOS/main/assets/screenshot.png" target="_blank"><img src="assets/screenshot.png" alt="GuiOS with a terminal, the editor, the web browser and the sidebar"></a></p>

## About

- **One program.** No X, no Wayland, no systemd, no udev, no dbus, no shell. The kernel, the app
  and the driver are one file of about 9 MB.
- **Free pixels.** Nothing decides how a desktop has to look. Anything may move, animate or react,
  such as the drum in the sidebar that turns when something happens.
- **The graphics card draws, or the CPU.** Vulkan through Mesa, and if there is no driver, the same
  picture comes from the CPU. A test compares the two.
- **One exception, kept apart.** The web browser is Servo, a second program in an image of its
  own. Without it everything else works the same.
- **Nothing on your computer changes.** No root and no installs: downloads and builds stay in
  `build/`, the disk of the emulated machine in `disk/`. Only the Rust compiler is where `rustup`
  keeps it.

## Where it is

An experiment that boots, not a system to work with. It only runs in QEMU so far, on an x86-64
Linux computer. There is a terminal with its own commands, an editor, a file list, a web browser,
a log of everything that happens, networking and a disk that remembers. Real hardware comes later.

The browser runs as a user of its own, but that is not a sandbox. Do not log in anywhere with it.

## Build and run

On an x86-64 Linux computer:

```console
$ just dependencies   # check this computer, get the graphics driver, create the disk
$ just run            # build everything and boot it
```

The first `just run` takes about 10 minutes and 10 GB, most of it for the browser. Later ones only
build what changed and start at once.

`just dependencies` checks one thing after the other, and stops with a message at the first that is
missing. It installs nothing itself. On Arch Linux this is all of it:

```bash
sudo pacman -S --needed just rustup base-devel bc cpio python zstd bubblewrap qemu-desktop fuse2fs
```

It also needs a Vulkan driver, such as `vulkan-radeon` or `vulkan-intel`. Without one, GuiOS draws
with the CPU: slower, smaller and without the browser. Other distributions have the same programs,
sometimes in packages with other names.

The window takes all keys until Ctrl-Alt-G. Ctrl-C in the terminal turns GuiOS off. The
Print key saves a picture of the screen in `/data/screenshots`.

The disk of GuiOS opens like a folder while it is turned off:

```console
$ just mount          # now it is in disk/mount, with the screenshots
$ just unmount        # before the next just run
```

All versions are exact, so everybody builds the same. Alpine Linux deletes old packages, though: if a
download fails for that reason, `just dependency-update` takes the newer ones. It updates everything
else too, tests it and commits nothing. `just` alone lists all commands.

## How it works

The folder [docs](docs/README.md) explains the idea, each part and the rules, starting with
[technology.md](docs/technology.md).

## LLM assisted

This project uses Claude Code to research possible solutions and concepts, with questions such as:

> can you research the dependencies of servo and suggest a way to use Zink to replace the openGl
> webrenderer and point me to the documentation

It is only allowed to write the documentation, and review my rust code to help me learn rust by
pointing out issues or how i could have done better.   

## License

GuiOS is licensed under the [European Union Public Licence v1.2](LICENSE). The fonts and a few
lines of code come from others, see [NOTICE](NOTICE).
