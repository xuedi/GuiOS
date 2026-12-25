#!/usr/bin/env bash

# Build a Linux kernel that contains the app and the graphics driver -> build/guios.img
set -euo pipefail
cd "$(dirname "$0")/.."

version=6.18.71
sha256=d11c81147c62c5e79497a5b21c53e157cc76ffca768b677f52d8433664896536
file=build/linux-$version.tar.xz
tree=build/linux-$version

stop() {
	echo "$1" >&2
	exit 1
}

# the tools of the kernel use these
mkdir -p build/tmp
export TMPDIR=$PWD/build/tmp
export ARCH=x86_64

# download the source, unless it is there already
if [ ! -f "$tree/.unpacked" ]; then
	[ -f "$file" ] || curl -f -o "$file" "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$version.tar.xz"
	echo "$sha256  $file" | sha256sum --check --quiet || stop "$file is broken, delete it and try again"
	mkdir -p "$tree"
	tar -xf "$file" -C "$tree" --strip-components=1
	touch "$tree/.unpacked"
fi

# configure it again if something about that has changed
if [ src/linux/config -nt "$tree/.config" ] || [ tools/image.sh -nt "$tree/.config" ]; then
	# start with nothing, then switch on what src/linux/config lists
	make -s -C "$tree" tinyconfig
	cat src/linux/config >>"$tree/.config"
	echo 'CONFIG_INITRAMFS_SOURCE="../../src/linux/initramfs.list"' >>"$tree/.config"
	make -s -C "$tree" olddefconfig 2>build/tmp/config.log

	# check if the kernel accepted all of it, because it drops what misses something else
	for option in $(grep '^CONFIG_' src/linux/config | cut -d = -f 1); do
		grep -q "^$option=" "$tree/.config" && continue
		rm "$tree/.config"
		stop "src/linux/config: the kernel did not accept $option"
	done
fi

# compile it
make -s -C "$tree" -j "$(nproc)" bzImage
cp "$tree/arch/x86/boot/bzImage" build/guios.img
