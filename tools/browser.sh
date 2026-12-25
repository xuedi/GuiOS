#!/usr/bin/env bash

# Build the web browser as an image of its own -> build/browser.img
# The first time takes about 10 minutes and 10 GB.
set -euo pipefail
cd "$(dirname "$0")/.."
program=build/browser/work/target/release/browser

# prepare the folder in which everything is compiled
tools/alpine.sh

# compile OpenGL
tools/opengl.sh

# compile the browser, and its JavaScript engine from source, because there is no ready-made one
# for this C library
tools/enter-alpine.sh env \
	CARGO_HOME=/work/cargo CARGO_TARGET_DIR=/work/target \
	MOZJS_FROM_SOURCE=1 CC=clang-23 CXX=clang++-23 AR=llvm23-ar \
	LIBCLANG_PATH=/usr/lib/llvm23/lib CLANG_PATH=/usr/bin/clang-23 \
	nice cargo build --release --locked --manifest-path /source/browser/Cargo.toml

# check if the image is newer than all of that
if [ build/browser.img -nt $program ] && [ build/browser.img -nt tools/browser-image.sh ] &&
	[ build/browser.img -nt build/browser/work/opengl/.ready ]; then
	exit 0
fi

# put the image together
tools/browser-image.sh
