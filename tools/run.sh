#!/usr/bin/env bash

# Boot GuiOS in QEMU. The window takes all keys until Ctrl-Alt-G, and Ctrl-Alt-F leaves full
# screen. Arguments replace the window and the serial port, which tests use.
# The disk is disk/guios.ext4, or the file in GUIOS_DISK.
set -euo pipefail
cd "$(dirname "$0")/.."
disk=${GUIOS_DISK:-disk/guios.ext4}

stop() {
	echo "$1" >&2
	exit 1
}

# check if there is something to boot
[ -f build/guios.img ] || stop "there is no image yet, build it with: just image"

# create the disk, if there is none
tools/disk.sh

# check if something else uses the disk, two systems would destroy it
# QEMU inherits file 9, so it keeps this lock for as long as it runs
exec 9<"$disk"
flock --nonblock 9 || stop "the disk is in use, close it with 'just unmount' or turn off the other GuiOS"

# choose the virtual graphics card: one that uses the real one, or a plain one
# the size is also given to Linux, because QEMU only tells it the size of its window
graphics=$(tools/graphics.sh)
window="gtk,full-screen=on,zoom-to-fit=on,grab-on-hover=on"
if [ "$graphics" = venus ]; then
	card="virtio-gpu-gl-pci,venus=on,blob=on,hostmem=4G,xres=3840,yres=2160"
	size="video=3840x2160"
	window="$window,gl=on"
else
	echo "The CPU draws: $graphics"
	card="VGA"
	size=""
fi

# with several graphics cards, use the one that shows the desktop
for device in /sys/bus/pci/devices/*; do
	[ -f "$device/boot_vga" ] || continue
	[ "$(cat "$device/boot_vga")" = 1 ] || continue
	VK_LOADER_DEVICE_ID_FILTER=$(cat "$device/device")
	export VK_LOADER_DEVICE_ID_FILTER
done

# without arguments, open a window and show the messages here
[ $# -gt 0 ] || set -- -display "$window" -serial stdio

# the browser is a second image, GuiOS also works without it
[ ! -f build/browser.img ] || set -- -initrd build/browser.img "$@"

# the network is QEMU's own: GuiOS reaches the outside, but nothing reaches GuiOS
exec qemu-system-x86_64 \
	-accel kvm -cpu host -smp 2 -no-reboot \
	-machine q35,memory-backend=memory \
	-object memory-backend-memfd,id=memory,size=2G,share=on \
	-vga none -device "$card" \
	-device virtio-tablet-pci -device virtio-keyboard-pci \
	-netdev user,id=network,ipv6=off -device virtio-net-pci,netdev=network,romfile= \
	-drive "file=$disk,format=raw,if=none,id=disk" -device virtio-blk-pci,drive=disk \
	-kernel build/guios.img -append "$size" "$@"
