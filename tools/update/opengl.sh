#!/usr/bin/env bash

# Take the latest Mesa for tools/opengl.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

old=$(grep '^version=' tools/opengl.sh | cut -d = -f 2)
curl -sSf https://archive.mesa3d.org/ -o build/tmp/mesa
new=$(grep -o 'mesa-[0-9]*\.[0-9]*\.[0-9]*\.tar\.xz' build/tmp/mesa | grep -o '[0-9]*\.[0-9]*\.[0-9]*' | sort -V | tail -n 1)

if [ "$old" = "$new" ]; then
	echo "Mesa $old is the latest"
	exit 0
fi

# there is no SHA256 for it, so take that of the download
file=build/browser/downloads/mesa-$new.tar.xz
curl -sSf "https://archive.mesa3d.org/mesa-$new.tar.xz" -o "$file"
sha256=$(sha256sum "$file" | cut -d ' ' -f 1)

sed -i "s/^version=.*/version=$new/" tools/opengl.sh
sed -i "s/^sha256=.*/sha256=$sha256/" tools/opengl.sh
echo "Mesa: $old -> $new"
