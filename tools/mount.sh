#!/usr/bin/env bash

# Open the disk of GuiOS as the folder disk/mount. Needs no root.
# The disk is disk/guios.ext4, or the file in GUIOS_DISK.
set -euo pipefail
cd "$(dirname "$0")/.."
disk=${GUIOS_DISK:-disk/guios.ext4}

stop() {
	echo "$1" >&2
	exit 1
}

# check if the tool for it is available
command -v fuse2fs >/dev/null || stop "fuse2fs is missing, install: fuse2fs"

# check if there is a disk
[ -f "$disk" ] || stop "there is no disk yet, create it with: just dependencies"

# check if it is open already
! mountpoint -q disk/mount || stop "the disk is already open in disk/mount"

# check if GuiOS uses the disk, two systems would destroy it
# fuse2fs inherits file 9, so it keeps this lock until the disk is closed
exec 9<"$disk"
flock --nonblock 9 || stop "GuiOS is running, turn it off first"

# open it; "fakeroot" gives access to the files, which belong to root
mkdir -p disk/mount build
fuse2fs "$disk" disk/mount -o fakeroot >build/mount.log 2>&1 || stop "$(cat build/mount.log)"

# the disk hides the file .gitkeep now, tell git that this is no change
git update-index --skip-worktree disk/mount/.gitkeep 2>/dev/null || true

echo "The disk is open in disk/mount."
echo "Close it with 'just unmount' before you start GuiOS or turn off this computer."
