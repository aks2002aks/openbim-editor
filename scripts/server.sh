#!/bin/sh
# Start the organisation server (core/bim-server, in Rust), which serves the built editor too: run
# "npm run build" first.
#
# It listens on this machine alone unless HOST says otherwise, and keeps its data in
# server/data/organisation unless DATA says otherwise:
#
#   PORT=5187 HOST=127.0.0.1 DATA=server/data/organisation sh scripts/server.sh
#   sh scripts/server.sh --recover     # prints a sign-in code for the administrator, if email fails
#
# Needs a Rust toolchain. If CARGO_HOME is unset and the toolchain installed for rvt-web-viewer is next
# door, that is used.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
neighbour="$root/../rvt-web-viewer/.toolchain"
if [ -z "${CARGO_HOME:-}" ] && [ -d "$neighbour/cargo" ]; then
  export CARGO_HOME="$neighbour/cargo" RUSTUP_HOME="$neighbour/rustup"
fi
[ -n "${CARGO_HOME:-}" ] && PATH="$CARGO_HOME/bin:$PATH" && export PATH

export DATA="${DATA:-$root/server/data/organisation}" PAGES="${PAGES:-$root/dist}"
cd "$root/core"
exec cargo run --quiet --release -p bim-server -- "$@"
