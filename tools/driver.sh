#!/usr/bin/env bash

# Download the graphics driver, which are packages of Alpine Linux -> build/driver/root
set -euo pipefail
cd "$(dirname "$0")/.."
mirror=https://dl-cdn.alpinelinux.org/alpine/v3.25

stop() {
	echo "$1" >&2
	exit 1
}

# check if it is there already
[ ! build/driver/root/.done -nt src/linux/packages ] || exit 0

# start with an empty folder
rm -rf build/driver/root
mkdir -p build/driver/root build/driver/packages

# download, check and unpack each package
while read -r sha256 repository name version; do
	file=build/driver/packages/$name-$version.apk
	if [ ! -f "$file" ]; then
		curl -sSf -o "$file" "$mirror/$repository/x86_64/$name-$version.apk" || stop "cannot download $name $version, see: tools/alpine-gone.sh"
	fi
	echo "$sha256  $file" | sha256sum --check --quiet || stop "$file is broken, delete it and try again"
	# with the time of now, so that the kernel notices new files
	tar -xzf "$file" -C build/driver/root --touch --exclude='.*' --warning=no-unknown-keyword
done < <(grep -v '^#' src/linux/packages)

# check if the image gets every library that another one in it needs
grep -o ' /usr/lib/lib[^ ]*' src/linux/initramfs.list | while read -r library; do
	for needed in $(readelf -d "build/driver/root$library" | grep NEEDED | grep -o '\[.*\]' | tr -d '[]'); do
		[ "$needed" != libc.musl-x86_64.so.1 ] || continue
		grep -q " /usr/lib/$needed " src/linux/initramfs.list || stop "$library needs $needed, add it to src/linux/initramfs.list"
	done
done

# names under which the linker looks for the two libraries that the app itself uses
mkdir build/driver/root/link
ln -s ../lib/ld-musl-x86_64.so.1 build/driver/root/link/libc.so
ln -s ../usr/lib/libgcc_s.so.1 build/driver/root/link/libgcc_s.so

touch build/driver/root/.done
