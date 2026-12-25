#!/usr/bin/env bash

# Take the latest packages of Alpine Linux 3.25 for src/linux/packages
set -euo pipefail
cd "$(dirname "$0")/../.."
folder=build/browser/work/driver
new=build/tmp/packages

# the program apk is in the folder in which the browser is compiled
tools/alpine.sh

# keep the comment at the top
mkdir -p build/tmp
grep '^#' src/linux/packages >$new

while read -r _ repository name version; do
	# download the latest one into an empty folder, apk checks the signature
	rm -rf $folder
	mkdir $folder
	tools/enter-alpine.sh apk fetch --quiet --no-cache --output /work/driver "$name" </dev/null

	# the only file in there is called like "musl-1.2.6-r7.apk"
	file=$(ls $folder)
	latest=${file#"$name-"}
	latest=${latest%.apk}
	sha256=$(sha256sum "$folder/$file" | cut -d ' ' -f 1)

	[ "$version" = "$latest" ] || echo "$name: $version -> $latest"
	echo "$sha256 $repository $name $latest" >>$new
done < <(grep -v '^#' src/linux/packages)

# only touch the list if something is new, because that builds everything again
cmp -s $new src/linux/packages || cp $new src/linux/packages
rm -r $folder
