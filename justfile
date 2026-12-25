# Keep everything cargo downloads inside the project
export CARGO_HOME := justfile_directory() / "build/cargo"

# List the available commands
default:
    @just --list

# Check this computer, download the graphics driver and create the disk; the first thing to run
dependencies:
    tools/dependencies.sh

# Take the latest version of everything GuiOS is made of, and test it
dependency-update:
    tools/dependency-update.sh

# Compile the app
build:
    tools/build.sh

# Run the unit tests on this computer, with its own graphics driver
test:
    cd src/gui && cargo test --locked --target x86_64-unknown-linux-gnu

# Format the code and apply what clippy can fix
fix:
    cd src/gui && cargo clippy --fix --allow-dirty --target x86_64-unknown-linux-gnu --all-targets && cargo fmt
    cd src/browser && cargo fmt

# Run the unit tests before each commit, once for each copy of the repository
hooks:
    git config core.hooksPath .githooks

# Build the web browser as an image of its own; the first time takes about 10 minutes and 10 GB
browser:
    tools/browser.sh

# Build the Linux kernel with the gui app and the driver inside
image: build
    tools/image.sh

# Build everything and boot it in QEMU; the first time takes about 10 minutes and 10 GB
run: check-computer image browser
    tools/run.sh

[private]
check-computer:
    tools/host.sh

# Open the disk of GuiOS as the folder disk/mount, while GuiOS is off
mount:
    tools/mount.sh

# Close the disk again
unmount:
    tools/unmount.sh

# Make the icon font from the list in src/gui/src/icons.rs, after changing it
icons:
    tools/icons.sh

# Delete everything that was built or downloaded
clean:
    rm -rf build
