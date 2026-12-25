#!/usr/bin/env bash

# Install a small Alpine Linux into the folder build/browser/alpine, with exactly the packages in
# alpine.lock. The browser is compiled in there.
set -euo pipefail
cd "$(dirname "$0")/.."

version=3.25.1
sha256=b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53
name=alpine-minirootfs-$version-x86_64.tar.gz
file=build/browser/downloads/$name
alpine=build/browser/alpine

stop() {
	echo "$1" >&2
	exit 1
}

# check if it is there already
[ ! $alpine/.ready -nt src/browser/alpine.lock ] || exit 0

# download the smallest Alpine Linux and unpack it
mkdir -p build/browser/downloads build/browser/work
if [ ! -d $alpine ]; then
	[ -f "$file" ] || curl -f -o "$file" "https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64/$name"
	echo "$sha256  $file" | sha256sum --check --quiet || stop "$file is broken, delete it and try again"
	mkdir $alpine
	tar -xzf "$file" -C $alpine --no-same-owner
fi

# the file "world" says what has to be installed, and apk makes it so
grep -v '^#' src/browser/alpine.lock >$alpine/etc/apk/world
tools/enter-alpine.sh apk add --no-cache || stop "cannot install the packages, see: tools/alpine-gone.sh"
touch $alpine/.ready
