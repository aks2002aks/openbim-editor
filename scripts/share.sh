#!/bin/sh
# Start the worksharing server (core/bim-share, in Rust).
#
# It listens on this machine alone unless HOST says otherwise, and keeps the
# shared projects in server/data unless DATA says otherwise:
#
#   PORT=5185 HOST=127.0.0.1 DATA=server/data PASSWORD=... sh scripts/share.sh
#
# Needs a Rust toolchain. If CARGO_HOME is unset and the toolchain installed
# for rvt-web-viewer is next door, that is used.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
neighbour="$root/../rvt-web-viewer/.toolchain"
if [ -z "${CARGO_HOME:-}" ] && [ -d "$neighbour/cargo" ]; then
  export CARGO_HOME="$neighbour/cargo" RUSTUP_HOME="$neighbour/rustup"
fi
[ -n "${CARGO_HOME:-}" ] && PATH="$CARGO_HOME/bin:$PATH" && export PATH

export DATA="${DATA:-$root/server/data}"
cd "$root/core"
exec cargo run --quiet --release -p bim-share
