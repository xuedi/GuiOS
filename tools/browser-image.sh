#!/usr/bin/env bash

# Put the browser, the libraries it needs, fonts and certificates into build/browser.img
set -euo pipefail
cd "$(dirname "$0")/.."
work=build/browser/work
alpine=build/browser/alpine
root=build/browser/root
to=$root/usr/lib/browser

# start with an empty folder
rm -rf $root
mkdir -p $to $root/etc/ssl/certs $root/usr/share/fonts

# the program, and OpenGL, which it only loads when it runs
cp $work/target/release/browser $to/
cp -L $work/opengl/lib/libEGL.so.1 $to/

# copy the libraries that these need, then those that the new ones need, until none is missing
missing=yes
while [ $missing = yes ]; do
	missing=no
	for name in $(readelf -d $to/* | grep NEEDED | grep -o '\[.*\]' | tr -d '[]' | sort -u); do
		# check if it is there already
		[ ! -e "$to/$name" ] || continue

		# GuiOS itself has the C library and Vulkan
		[ "$name" != libc.musl-x86_64.so.1 ] || continue
		[ "$name" != libvulkan.so.1 ] || continue

		# the OpenGL built for GuiOS counts before the one of Alpine Linux
		if [ -e "$work/opengl/lib/$name" ]; then
			cp -L "$work/opengl/lib/$name" $to/
		elif [ -e "$alpine/usr/lib/$name" ]; then
			cp -L "$alpine/usr/lib/$name" $to/
		elif [ -e "$alpine/lib/$name" ]; then
			cp -L "$alpine/lib/$name" $to/
		else
			echo "there is no library $name" >&2
			exit 1
		fi
		missing=yes
	done
done

# fonts
for font in NotoSans NotoSerif NotoSansMono; do
	cp $alpine/usr/share/fonts/noto/$font-Regular.ttf $root/usr/share/fonts/
	cp $alpine/usr/share/fonts/noto/$font-Bold.ttf $root/usr/share/fonts/
done

# settings for the fonts, and certificates for HTTPS; links are replaced by the files, which
# only works from the inside, because some lead to /usr
tools/enter-alpine.sh tar -chf /work/etc.tar -C / etc/fonts etc/ssl/cert.pem etc/ssl/certs/ca-certificates.crt
tar -xf $work/etc.tar -C $root
rm $work/etc.tar

# pack it like the kernel wants it
(cd $root && find . | cpio -o -H newc -R 0:0 --quiet) >build/browser/image.cpio
zstd -19 -T0 -q -f build/browser/image.cpio -o build/browser.img
rm build/browser/image.cpio
