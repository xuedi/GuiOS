#!/usr/bin/env bash

# Close the disk of GuiOS again, after tools/mount.sh
set -euo pipefail
cd "$(dirname "$0")/.."
disk=${GUIOS_DISK:-disk/guios.ext4}

# check if it is open
if ! mountpoint -q disk/mount; then
	echo "The disk is not open."
	exit 0
fi

# close it, and wait until everything is written
fusermount3 -u disk/mount
flock "$disk" true

# git may look at .gitkeep again
git update-index --no-skip-worktree disk/mount/.gitkeep 2>/dev/null || true

echo "The disk is closed."
