#!/usr/bin/env bash

# Take the latest packages of Alpine Linux 3.25 for src/browser/alpine.lock
set -euo pipefail
cd "$(dirname "$0")/../.."
releases=https://dl-cdn.alpinelinux.org/alpine/v3.25/releases/x86_64

# look up the latest version, and its checksum, which comes some lines below the name
mkdir -p build/tmp
curl -sSf "$releases/latest-releases.yaml" -o build/tmp/releases
name=$(grep -o 'alpine-minirootfs-.*-x86_64.tar.gz' build/tmp/releases | head -n 1)
version=$(echo "$name" | cut -d - -f 3)
sha256=$(grep -A 9 "file: $name" build/tmp/releases | grep 'sha256:' | awk '{ print $2 }')
[ -n "$sha256" ] || exit 1
sed -i "s/^version=.*/version=$version/" tools/alpine.sh
sed -i "s/^sha256=.*/sha256=$sha256/" tools/alpine.sh

# install it anew, with only the names of the packages, which gives the latest versions
grep -v '^#' src/browser/alpine >src/browser/alpine.lock
rm -rf build/browser/alpine
tools/alpine.sh
tools/enter-alpine.sh apk upgrade --no-cache

# write down what has been installed: "musl-1.2.6-r7" becomes "musl=1.2.6-r7"
echo "# Made by tools/update/alpine.sh from the names in src/browser/alpine" >src/browser/alpine.lock
tools/enter-alpine.sh apk info -v | sed 's/-\([^-]*-r[0-9]*\)$/=\1/' | sort >>src/browser/alpine.lock
