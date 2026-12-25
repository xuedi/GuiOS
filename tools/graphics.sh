#!/usr/bin/env bash

# Check if GuiOS can use the graphics card. Prints "venus" if it can, or the reason why not.
# Venus is the part of QEMU that passes Vulkan on to the real graphics card.
set -euo pipefail

cpu() {
	echo "$1"
	exit 0
}

# for tests: GUIOS_GRAPHICS=cpu just run
[ "${GUIOS_GRAPHICS:-}" != cpu ] || cpu "GUIOS_GRAPHICS is set to cpu"

# check if there is a graphics card
ls /dev/dri/renderD* >/dev/null 2>&1 || cpu "there is no graphics card in /dev/dri"

# check if there is a Vulkan driver for it
drivers=$(find /usr/share/vulkan/icd.d /etc/vulkan/icd.d -name '*.json' 2>/dev/null || true)
[ -n "$drivers" ] || cpu "there is no Vulkan driver, install: vulkan-radeon, vulkan-intel or nvidia-utils"

# check if QEMU has the virtual graphics card
options=$(qemu-system-x86_64 -device virtio-gpu-gl-pci,help 2>/dev/null) ||
	cpu "QEMU has no virtual graphics card, install: qemu-hw-display-virtio-gpu-pci-gl"
echo "$options" | grep -q venus || cpu "this QEMU is too old for Venus"

echo venus
