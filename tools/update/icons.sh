#!/usr/bin/env bash

# Take the latest Lucide for tools/icons.sh, and make the font with the icons again
set -euo pipefail
cd "$(dirname "$0")/../.."

# this is only needed for the icons, so go on without them
if ! python3 -c 'import fontTools' 2>/dev/null; then
	echo "The icons stay as they are, because fontTools is missing, install: python-fonttools"
	exit 0
fi

old=$(grep '^version=' tools/icons.sh | cut -d = -f 2)
curl -sSf https://registry.npmjs.org/lucide-static/latest -o build/tmp/lucide.json
new=$(python3 -c 'import json; print(json.load(open("build/tmp/lucide.json"))["version"])')

if [ "$old" = "$new" ]; then
	echo "Lucide $old is the latest"
	exit 0
fi

# there is no SHA256 for it, so take that of the download
file=build/lucide/lucide-static-$new.tgz
mkdir -p build/lucide
curl -sSf "https://registry.npmjs.org/lucide-static/-/lucide-static-$new.tgz" -o "$file"
sha256=$(sha256sum "$file" | cut -d ' ' -f 1)

sed -i "s/^version=.*/version=$new/" tools/icons.sh
sed -i "s/^sha256=.*/sha256=$sha256/" tools/icons.sh
echo "Lucide: $old -> $new"

tools/icons.sh
