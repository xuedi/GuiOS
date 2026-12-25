#!/usr/bin/env bash

# Create the disk of GuiOS, if there is none yet. An existing one is never touched.
# The disk is disk/guios.ext4, or the file in GUIOS_DISK.
set -euo pipefail
cd "$(dirname "$0")/.."
disk=${GUIOS_DISK:-disk/guios.ext4}

# check if there is one already
[ ! -e "$disk" ] || exit 0

# 1 GB, but it only takes up what is really used
mkdir -p "$(dirname "$disk")"
truncate -s 1G "$disk.new"
mkfs.ext4 -q -F -L guios -E root_owner=0:0 "$disk.new"
mv -n "$disk.new" "$disk"
echo "created the disk $disk"
