#!/usr/bin/env bash

# Compile the app -> build/gui
# It has to load the graphics driver when it runs, which a program that contains its C library
# cannot do. So it uses the one that belongs to the driver, through the linker tools/cc.sh.
set -euo pipefail
cd "$(dirname "$0")/.."

# download the graphics driver, if it is not there
tools/driver.sh

export RUSTFLAGS="-C target-feature=-crt-static -C link-self-contained=no"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=$PWD/tools/cc.sh
cd src/gui
cargo build --release --locked
