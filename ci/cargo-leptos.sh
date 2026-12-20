#!/bin/bash
# Installs the cargo-leptos release that the Dockerfile builds with, checked
# against a pinned hash. Building it from source takes minutes.
set -euo pipefail
version=0.3.11
sha256=1c9cf0e1e3ffae6c8b58d29281d949dab560cea613b80d361f323f93071df7c8
name=cargo-leptos-x86_64-unknown-linux-gnu
curl -fsSL -o "$RUNNER_TEMP/$name.tar.gz" \
  "https://github.com/leptos-rs/cargo-leptos/releases/download/v$version/$name.tar.gz"
echo "$sha256  $RUNNER_TEMP/$name.tar.gz" | sha256sum -c -
tar -xzf "$RUNNER_TEMP/$name.tar.gz" -C "$RUNNER_TEMP"
install -m 755 "$RUNNER_TEMP/$name/cargo-leptos" "$HOME/.cargo/bin/cargo-leptos"
cargo leptos --version
