#!/usr/bin/env bash

# Alpine Linux deletes a package when there is a newer one. Check if it still has all packages
# that GuiOS uses: those in src/linux/packages and in src/browser/alpine.lock.
set -euo pipefail
cd "$(dirname "$0")/.."
mirror=https://dl-cdn.alpinelinux.org/alpine/v3.25
gone=no

# download the two lists of all packages, as lines like "P:musl V:1.2.6-r7"
mkdir -p build/tmp
curl -sSf "$mirror/main/x86_64/APKINDEX.tar.gz" -o build/tmp/main.tar.gz
curl -sSf "$mirror/community/x86_64/APKINDEX.tar.gz" -o build/tmp/community.tar.gz
tar -xzOf build/tmp/main.tar.gz APKINDEX | grep '^[PV]:' | paste -d ' ' - - >build/tmp/alpine
tar -xzOf build/tmp/community.tar.gz APKINDEX | grep '^[PV]:' | paste -d ' ' - - >>build/tmp/alpine

# check the packages of the graphics driver
while read -r _ _ name version; do
	grep -qxF "P:$name V:$version" build/tmp/alpine && continue
	echo "Alpine Linux has deleted $name $version"
	gone=yes
done < <(grep -v '^#' src/linux/packages)

# check the packages to compile the browser
while IFS='=' read -r name version; do
	grep -qxF "P:$name V:$version" build/tmp/alpine && continue
	echo "Alpine Linux has deleted $name $version"
	gone=yes
done < <(grep -v '^#' src/browser/alpine.lock)

if [ "$gone" = yes ]; then
	echo "Take the newer ones with: just dependency-update"
	exit 1
fi
echo "Alpine Linux still has all packages."
