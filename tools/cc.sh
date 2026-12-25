#!/usr/bin/env bash

# The linker for the app. The app has to load the graphics driver, so it uses the C library that
# belongs to it, in build/driver/root, and not the one of this computer.
# Rust recognizes by the name "cc" which options it can use.
root=$(realpath "$(dirname "$0")/../build/driver/root")

exec cc -nostdlib -nostartfiles \
	-L"$root/link" -L"$root/usr/lib" \
	-Wl,--dynamic-linker=/lib/ld-musl-x86_64.so.1 \
	"$root/usr/lib/Scrt1.o" "$root/usr/lib/crti.o" "$@" "$root/usr/lib/crtn.o"
