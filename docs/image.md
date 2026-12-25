# The image

> `src/linux/` makes one file, `build/guios.img`: a Linux kernel that contains the app and the graphics
> driver. `tools/` boots it in QEMU.

```mermaid
flowchart LR
    gui["src/gui/"] -->|just build| app["/init"]
    alpine[Alpine packages] -->|tools/driver.sh| driver["Mesa, musl"]
    app --> image["build/guios.img"]
    driver --> image
    kernel["Linux source"] -->|tools/image.sh| image
    browser["src/browser/"] -->|just browser| second["build/browser.img"]
    image --> qemu[QEMU]
    second --> qemu
```

- `src/gui/.cargo/config.toml` sets the musl target and puts output in `build/gui`. `tools/build.sh` makes the binary dynamic, because a static one cannot load the driver; `tools/cc.sh` links it against Alpine's musl. `src/linux/initramfs.list` embeds that binary as `/init`, so renaming the crate or changing the target means updating that path.
- `src/linux/config` is added to `tinyconfig`, where everything is off. If a syscall or device is missing at runtime, an option probably has to be added there. `tools/image.sh` stops if the kernel drops an option because something else is missing.
- Versions and checksums stand at the top of the scripts that download. `tools/dependency-update.sh` changes them, one part after the other, and stops at the first that fails its test.
- `src/linux/packages` pins the Alpine packages of the driver, and `src/linux/initramfs.list` names each library that goes into the image; `tools/driver.sh` stops if one of them needs another that is not listed. Alpine deletes old versions, so a failed download means `just dependency-update`. `tools/alpine-gone.sh` names what is gone; GitHub asks it once a week.
- `tools/disk.sh` creates the disk (1 GB, sparse) with the host's `mkfs.ext4`, if there is none.
- **Only one system may use the disk at a time**, two would destroy it. Whoever does holds a lock on the file (`flock`): QEMU inherits it from `tools/run.sh`, and `fuse2fs` from `tools/mount.sh`, which opens the disk in `disk/mount/` without root. `fuse2fs` does not use the journal, so the folder has to be closed properly, with `tools/unmount.sh`.
- `disk/mount/.gitkeep` keeps the folder in git. The open disk hides it, so `tools/mount.sh` tells git to look away meanwhile (`skip-worktree`).
- `tools/host.sh` knows what a computer needs. `just dependencies` and `just run` both ask it. What a script newly uses belongs there, too.
- `tools/graphics.sh` checks whether GuiOS can use the graphics card. If not, QEMU gets a plain one, on which the CPU draws. `GUIOS_GRAPHICS=cpu` forces that, for tests.
- The kernel gets its network address itself, before it starts the app (`ip=dhcp` in `src/linux/config`). It never renews it, and without an answer the start is delayed; QEMU always answers. The name server is in `/proc/net/pnp`, where the link `/etc/resolv.conf` in the initramfs leads musl to. Only IPv4
- The app must never exit, because the kernel panics when PID 1 does.
- The initramfs contains `/init`, `/dev/console`, `/etc/resolv.conf`, the driver in `/lib` and `/usr`, and an empty `/dev`, `/proc`, `/sys`, `/tmp` and `/data`, which the app mounts itself.
- The app prints `gui: ready` on serial once the screen is drawn. Tests wait for this line, so it has to stay. For a picture from outside use VNC, because QEMU's `screendump` cannot see what the graphics card draws.
- The only input drivers enabled are virtio (QEMU's tablet and keyboard). The keyboard layout is US, in `platform/keyboard.rs`. `platform/input.rs` also handles relative mice, but that is untested.
- The display drivers enabled are virtio (QEMU's `virtio-gpu-gl-pci`, at 3840x2160) and `DRM_BOCHS` (QEMU's `VGA`, for testing the CPU fallback). Real hardware needs another driver in `src/linux/config`, and Mesa's driver for it in `src/linux/packages`.
