#!/usr/bin/env bash

# Take the latest version of everything GuiOS is made of. One part after the other is updated and
# then tested. Stops at the first problem. Only files in git change, and nothing is committed.
set -euo pipefail
cd "$(dirname "$0")/.."

failed() {
	echo "This did not work with the new version. Go back to the old one with:" >&2
	echo "    git checkout $1" >&2
	exit 1
}

# Alpine Linux comes first, because nothing can be built without a package that it has deleted
echo "== Alpine Linux, to compile the browser"
tools/update/alpine.sh || failed "tools/alpine.sh src/browser/alpine.lock"
just browser || failed "tools/alpine.sh src/browser/alpine.lock"

echo "== the graphics driver"
tools/update/driver.sh || failed "src/linux/packages"
just image || failed "src/linux/packages"

echo "== Linux"
tools/update/linux.sh || failed "tools/image.sh"
just image || failed "tools/image.sh"

echo "== Rust"
tools/update/rust.sh || failed "rust-toolchain.toml"
just test image || failed "rust-toolchain.toml"

echo "== the libraries of the app"
(cd src/gui && cargo update --verbose) || failed "src/gui/Cargo.lock"
just test image || failed "src/gui/Cargo.lock"

echo "== the icons"
tools/update/icons.sh || failed "tools/icons.sh src/gui/assets"
just test || failed "tools/icons.sh src/gui/assets"

echo "== OpenGL for the browser"
tools/update/opengl.sh || failed "tools/opengl.sh"
just browser || failed "tools/opengl.sh"

echo "== the libraries of the browser"
(cd src/browser && cargo update) || failed "src/browser/Cargo.lock"
just browser || failed "src/browser/Cargo.lock"

echo
echo "Everything is up to date. See what has changed with: git diff"
echo "Then look at GuiOS with: just run"
