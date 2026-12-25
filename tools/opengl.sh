#!/usr/bin/env bash

# Compile OpenGL for the browser: the part of Mesa that translates it to Vulkan (Zink)
# -> build/browser/work/opengl. The one of Alpine Linux needs the compiler LLVM, which is huge.
set -euo pipefail
cd "$(dirname "$0")/.."

version=26.3.3
sha256=36d5dd6f96244ceb3ab27e93cd20da63c8c57800151d032955d4d7adc81df025
file=build/browser/downloads/mesa-$version.tar.xz
work=build/browser/work

# check if it is there already
[ ! $work/opengl/.ready -nt tools/opengl.sh ] || exit 0

# download the source and unpack it
[ -f "$file" ] || curl -f -o "$file" "https://archive.mesa3d.org/mesa-$version.tar.xz"
if ! echo "$sha256  $file" | sha256sum --check --quiet; then
	echo "$file is broken, delete it and try again" >&2
	exit 1
fi
rm -rf $work/mesa
mkdir -p $work/mesa
tar -xf "$file" -C $work/mesa --strip-components=1

# compile it, without everything that needs a window system
tools/enter-alpine.sh meson setup mesa/out mesa --prefix=/work/opengl --libdir=lib \
	--buildtype=release --strip \
	-Dgallium-drivers=zink -Dvulkan-drivers= -Dllvm=disabled \
	-Dplatforms= -Dglx=disabled -Degl=enabled -Dgbm=enabled \
	-Dopengl=true -Dgles1=disabled -Dgles2=enabled \
	-Dvideo-codecs= -Dvalgrind=disabled -Dlibunwind=disabled -Dbuild-tests=false
tools/enter-alpine.sh ninja -C mesa/out install
touch $work/opengl/.ready
