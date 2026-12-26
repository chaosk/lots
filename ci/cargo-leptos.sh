#!/bin/bash
# Installs the cargo-leptos release that the Dockerfile builds with, checked
# against a pinned hash. Building it from source takes minutes.
set -euo pipefail
version=0.3.14
sha256=469f02126c31c48d281d65bd095d518e8e99ac424685a170f1b9b551e36e764c
name=cargo-leptos-x86_64-unknown-linux-gnu
curl -fsSL -o "$RUNNER_TEMP/$name.tar.gz" \
  "https://github.com/leptos-rs/cargo-leptos/releases/download/v$version/$name.tar.gz"
echo "$sha256  $RUNNER_TEMP/$name.tar.gz" | sha256sum -c -
tar -xzf "$RUNNER_TEMP/$name.tar.gz" -C "$RUNNER_TEMP"
install -m 755 "$RUNNER_TEMP/$name/cargo-leptos" "$HOME/.cargo/bin/cargo-leptos"
cargo leptos --version
