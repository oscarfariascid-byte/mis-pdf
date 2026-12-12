#!/bin/sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"
cd "$(dirname "$(readlink -f "$0")")" && cargo build --release -q && exec ./target/release/visor_pdf "$@"
