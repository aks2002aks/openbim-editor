#!/bin/sh
# Build the Rust core (core/) to WebAssembly and write its JavaScript bindings
# to core/pkg, which the editor imports.
#
# Needs a Rust toolchain with the wasm32-unknown-unknown target and
# wasm-bindgen-cli 0.2.118 (the version core/bim-core-wasm pins). If CARGO_HOME
# is unset and the toolchain installed for rvt-web-viewer is next door, that is
# used. Pass --offline to build from crates already downloaded.
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
neighbour="$root/../rvt-web-viewer/.toolchain"
if [ -z "${CARGO_HOME:-}" ] && [ -d "$neighbour/cargo" ]; then
  export CARGO_HOME="$neighbour/cargo" RUSTUP_HOME="$neighbour/rustup"
fi
[ -n "${CARGO_HOME:-}" ] && PATH="$CARGO_HOME/bin:$PATH" && export PATH

cd "$root/core"
# Keep this machine's folder names out of the built files.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=~ --remap-path-prefix=$root=."
cargo test "$@" -p bim-core -p bim-pdf-wasm -p bim-share -p bim-ifc-wasm -p bim-mcp -p bim-server
cargo build "$@" --release -p bim-core-wasm -p bim-pdf-wasm -p bim-ifc-wasm --target wasm32-unknown-unknown
rm -rf pkg pkg-pdf pkg-ifc
wasm-bindgen target/wasm32-unknown-unknown/release/bim_core_wasm.wasm \
  --target web --out-dir pkg --out-name bim_core
# The PDF reader is its own module: several megabytes, fetched only when a PDF is linked.
wasm-bindgen target/wasm32-unknown-unknown/release/bim_pdf_wasm.wasm \
  --target web --out-dir pkg-pdf --out-name bim_pdf
# So is the IFC reader.
wasm-bindgen target/wasm32-unknown-unknown/release/bim_ifc_wasm.wasm \
  --target web --out-dir pkg-ifc --out-name bim_ifc
ls -l pkg pkg-pdf pkg-ifc
