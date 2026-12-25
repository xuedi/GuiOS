#!/usr/bin/env bash

# Check if this computer has everything to build and run GuiOS. Installs nothing.
# The names of the packages are those of Arch Linux.
set -euo pipefail
cd "$(dirname "$0")/.."

stop() {
	echo "$1" >&2
	exit 1
}

# check if this is Linux on a normal PC
[ "$(uname -s)" = Linux ] || stop "GuiOS can only be built on Linux"
[ "$(uname -m)" = x86_64 ] || stop "GuiOS needs a computer with x86-64"

# check if the tools to compile Linux are available
command -v cc >/dev/null || stop "cc is missing, install: gcc"
command -v make >/dev/null || stop "make is missing, install: make"
command -v bc >/dev/null || stop "bc is missing, install: bc"
command -v bison >/dev/null || stop "bison is missing, install: bison"
command -v flex >/dev/null || stop "flex is missing, install: flex"
command -v perl >/dev/null || stop "perl is missing, install: perl"
command -v python3 >/dev/null || stop "python3 is missing, install: python"
command -v awk >/dev/null || stop "awk is missing, install: gawk"
[ -f /usr/include/gelf.h ] || stop "the file /usr/include/gelf.h is missing, install: libelf"

# check if the tools to download and unpack are available
command -v curl >/dev/null || stop "curl is missing, install: curl"
command -v tar >/dev/null || stop "tar is missing, install: tar"
command -v xz >/dev/null || stop "xz is missing, install: xz"
command -v zstd >/dev/null || stop "zstd is missing, install: zstd"
command -v cpio >/dev/null || stop "cpio is missing, install: cpio"

# check if the tools for the libraries and the disk are available
command -v readelf >/dev/null || stop "readelf is missing, install: binutils"
command -v cmp >/dev/null || stop "cmp is missing, install: diffutils"
command -v mkfs.ext4 >/dev/null || stop "mkfs.ext4 is missing, install: e2fsprogs"
command -v flock >/dev/null || stop "flock is missing, install: util-linux"

# check if Rust is available
command -v cargo >/dev/null || stop "cargo is missing, install: rustup"

# check if Rust can compile for GuiOS; rustup downloads what it needs by itself
if ! command -v rustup >/dev/null; then
	folder=$(rustc --print target-libdir --target x86_64-unknown-linux-musl)
	[ -d "$folder" ] || stop "Rust for musl is missing, install: rust-musl"
fi

# check if the browser can be compiled in a folder of its own
command -v bwrap >/dev/null || stop "bwrap is missing, install: bubblewrap"
bwrap --unshare-all --ro-bind / / true || stop "bwrap is not allowed to work, this system forbids user namespaces"

# check if QEMU is available, and can open a window
command -v qemu-system-x86_64 >/dev/null || stop "qemu-system-x86_64 is missing, install: qemu-desktop"
displays=$(qemu-system-x86_64 -display help)
echo "$displays" | grep -q gtk || stop "QEMU cannot open a window, install: qemu-ui-gtk"

# check if QEMU can run at full speed
[ -e /dev/kvm ] || stop "/dev/kvm is missing, switch on virtualization in the BIOS"
[ -w /dev/kvm ] || stop "you may not use /dev/kvm, add yourself to the group kvm"

# check if there is enough space for the first build
if [ ! -f build/browser.img ]; then
	free=$(df --output=avail --block-size=1G . | tail -n 1)
	[ "$free" -ge 12 ] || stop "the first build needs 12 GB of free space, there are only $free"
fi

echo "This computer has everything that GuiOS needs."

# these two are only nice to have
graphics=$(tools/graphics.sh)
[ "$graphics" = venus ] || echo "But the CPU has to draw, slowly and without the browser: $graphics"
command -v fuse2fs >/dev/null || echo "But 'just mount' will not work, for that install: fuse2fs"
