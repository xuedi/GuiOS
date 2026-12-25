#!/usr/bin/env bash

# Prepare everything for the first `just run`. Can be repeated at any time.
set -euo pipefail
cd "$(dirname "$0")/.."

# check this computer
tools/host.sh

# download the graphics driver
tools/driver.sh
echo "The graphics driver for GuiOS is there."

# create the disk
tools/disk.sh
echo "The disk is there."

echo "Start GuiOS with: just run"
