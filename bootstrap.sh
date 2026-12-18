#!/bin/sh
# First run on a new macOS or Linux machine: install Rust, dotconfig, and just.
# Afterwards use `just` to reinstall dotconfig and `dotconfig` to apply setup.
set -eu

cd "$(dirname "$0")"

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

cargo install --path . --locked
cargo clean --release
command -v just >/dev/null 2>&1 || cargo install just

echo "Bootstrap complete. Open a new shell, review 'dotconfig --dry-run', then run 'dotconfig'."
