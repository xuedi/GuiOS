#!/usr/bin/env bash

# Take the latest Rust for rust-toolchain.toml
set -euo pipefail
cd "$(dirname "$0")/../.."

old=$(grep '^channel' rust-toolchain.toml | cut -d '"' -f 2)

# the line below [pkg.rust] looks like: version = "1.97.1 (8bab26f4f 2026-07-14)"
curl -sSf https://static.rust-lang.org/dist/channel-rust-stable.toml -o build/tmp/rust
new=$(grep -A 1 '^\[pkg.rust\]' build/tmp/rust | grep '^version' | cut -d '"' -f 2 | cut -d ' ' -f 1)
[ -n "$new" ] || exit 1

if [ "$old" = "$new" ]; then
	echo "Rust $old is the latest"
	exit 0
fi

sed -i "s/^channel = .*/channel = \"$new\"/" rust-toolchain.toml
echo "Rust: $old -> $new"

# download it
if command -v rustup >/dev/null; then
	rustup toolchain install --no-self-update
fi
