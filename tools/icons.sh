#!/usr/bin/env bash

# Make the font with the icons that src/gui/src/icons.rs lists -> src/gui/assets/lucide-icons.ttf
set -euo pipefail
cd "$(dirname "$0")/.."

version=1.96.0
sha256=55faf332b704730797ac13af8158324f35ac6e700076f9850c537d342a21ee58
file=build/lucide/lucide-static-$version.tgz

stop() {
	echo "$1" >&2
	exit 1
}

# check if the Python library for fonts is available
python3 -c 'import fontTools' || stop "fontTools is missing, install: python-fonttools"

# download all icons, unless they are there already
mkdir -p build/lucide/unpacked
[ -f "$file" ] || curl -f -o "$file" "https://registry.npmjs.org/lucide-static/-/lucide-static-$version.tgz"
echo "$sha256  $file" | sha256sum --check --quiet || stop "$file is broken, delete it and try again"
tar -xzf "$file" -C build/lucide/unpacked

# take the icons from the list
python3 -I tools/icons.py
cp build/lucide/unpacked/package/LICENSE src/gui/assets/lucide-LICENSE
echo "The icons are in src/gui/assets/lucide-icons.ttf"
