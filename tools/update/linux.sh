#!/usr/bin/env bash

# Take the latest Linux of the same series, such as 6.18, for tools/image.sh
set -euo pipefail
cd "$(dirname "$0")/../.."

old=$(grep '^version=' tools/image.sh | cut -d = -f 2)
series=${old%.*}

# a line looks like "d11c81...  linux-6.18.71.tar.xz"
curl -sSf https://cdn.kernel.org/pub/linux/kernel/v6.x/sha256sums.asc -o build/tmp/linux
line=$(grep " linux-$series\.[0-9]*\.tar\.xz$" build/tmp/linux | sort -V -k 2 | tail -n 1)
sha256=$(echo "$line" | awk '{ print $1 }')
new=$(echo "$line" | grep -o "$series\.[0-9]*")

if [ "$old" = "$new" ]; then
	echo "Linux $old is the latest"
	exit 0
fi

sed -i "s/^version=.*/version=$new/" tools/image.sh
sed -i "s/^sha256=.*/sha256=$sha256/" tools/image.sh
echo "Linux: $old -> $new"
