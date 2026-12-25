#!/usr/bin/env bash

# Run a command in a small Alpine Linux, which is only the folder build/browser/alpine.
# The command sees nothing else of this computer, except for the source code (only to read) and
# the folder /work, which is build/browser/work.
set -euo pipefail
cd "$(dirname "$0")/.."

exec bwrap \
	--unshare-all --share-net --die-with-parent --uid 0 --gid 0 \
	--bind build/browser/alpine / \
	--bind build/browser/work /work \
	--ro-bind src/browser /source/browser \
	--ro-bind src/gui/src /source/gui/src \
	--ro-bind /etc/resolv.conf /etc/resolv.conf \
	--proc /proc --dev /dev --tmpfs /tmp \
	--clearenv \
	--setenv HOME /work \
	--setenv SHELL /bin/bash \
	--setenv PATH /usr/lib/llvm23/bin:/usr/lib/ninja-build/bin:/usr/bin:/bin:/usr/sbin:/sbin \
	--chdir /work \
	"$@"
